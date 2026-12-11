//! The import dialog: a new tree from a Heredis file.
//!
//! The dialog says what is imported, then asks for the file with the system's
//! open dialog. The file is checked on a background thread and its name
//! proposed for the new tree. The import runs on a background thread too:
//! the Heredis file is read, the tree built, then written into the library
//! with its pictures, a copy of the file and the report. The application
//! then opens the new tree and shows the summary (see [`ImportSummary`]).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use geneiced_core::{FamilyTree, Language, Membership, PartialDate};
use geneiced_heredis::{HeredisError, ReportHeader};
use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_storage::{Library, PictureImport, StorageError, TreeImport};
use iced::widget::{button, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Length, Task};

use crate::background::{self, JobError};
use crate::clock::current_day;
use crate::modal::{self, Height};
use crate::tree_page::Notice;
use crate::{errors, theme};

const WIDTH: f32 = 640.0;
const LABEL_WIDTH: f32 = 160.0;
const SUMMARY_WIDTH: f32 = 520.0;

#[derive(Debug, Clone)]
pub enum Message {
    /// "Choose a file…": opens the open dialog.
    Choose,
    /// The open dialog closed, with the chosen file unless cancelled.
    Chosen(Option<PathBuf>),
    /// The chosen file was checked.
    Checked {
        path: PathBuf,
        result: Result<(), Arc<ImportError>>,
    },
    NameChanged(String),
    /// The Import button: the application starts the import.
    Import,
    /// "Open the report" in the summary.
    OpenReport(PathBuf),
    /// Closes the summary.
    CloseSummary,
}

/// What the dialog is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Activity {
    Idle,
    /// The open dialog is open.
    Choosing,
    /// The chosen file is being checked.
    Checking(PathBuf),
    /// The import runs.
    Importing,
}

/// The import to run, asked by the Import button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRequest {
    pub file: PathBuf,
    /// The name of the new tree.
    pub name: String,
}

#[derive(Debug)]
pub struct ImportView {
    /// The Heredis file chosen and checked.
    file: Option<PathBuf>,
    name: String,
    activity: Activity,
}

impl Default for ImportView {
    fn default() -> Self {
        Self {
            file: None,
            name: String::new(),
            activity: Activity::Idle,
        }
    }
}

impl ImportView {
    /// Handles a message of the dialog. Returns the task to run, the notices to
    /// show and, for the Import button, the import the application must
    /// start. [`Message::OpenReport`] and [`Message::CloseSummary`] are the
    /// application's.
    pub fn update(
        &mut self,
        message: Message,
        l: &Localizer,
    ) -> (Task<Message>, Vec<Notice>, Option<ImportRequest>) {
        match message {
            Message::Choose => {
                if self.activity == Activity::Idle {
                    self.activity = Activity::Choosing;
                    return (choose_file(l), Vec::new(), None);
                }
            }
            Message::Chosen(path) => {
                if self.activity != Activity::Choosing {
                    return (Task::none(), Vec::new(), None);
                }
                let Some(path) = path else {
                    self.activity = Activity::Idle;
                    return (Task::none(), Vec::new(), None);
                };
                self.activity = Activity::Checking(path.clone());
                let checked = path.clone();
                return (
                    Task::perform(
                        background::run(move || {
                            geneiced_heredis::reader::check(&checked).map_err(ImportError::from)
                        }),
                        move |result| Message::Checked {
                            path: path.clone(),
                            result: result.map_err(Arc::new),
                        },
                    ),
                    Vec::new(),
                    None,
                );
            }
            Message::Checked { path, result } => {
                if self.activity != Activity::Checking(path.clone()) {
                    return (Task::none(), Vec::new(), None);
                }
                self.activity = Activity::Idle;
                match result {
                    Ok(()) => {
                        self.name = default_name(&path);
                        self.file = Some(path);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "not an importable Heredis file");
                        return (
                            Task::none(),
                            vec![Notice::Error(l.format(
                                msg::NOTIFY_IMPORT_FAILED,
                                &[("error", errors::import(l, &error).into())],
                            ))],
                            None,
                        );
                    }
                }
            }
            Message::NameChanged(name) => {
                if self.activity == Activity::Idle {
                    self.name = name;
                }
            }
            Message::Import => {
                if let Some(request) = self.request() {
                    self.activity = Activity::Importing;
                    return (Task::none(), Vec::new(), Some(request));
                }
            }
            Message::OpenReport(_) | Message::CloseSummary => {}
        }
        (Task::none(), Vec::new(), None)
    }

    /// The import the Import button would start, if it can.
    fn request(&self) -> Option<ImportRequest> {
        let file = self.file.clone()?;
        let name = self.name.trim();
        (self.activity == Activity::Idle && !name.is_empty()).then(|| ImportRequest {
            file,
            name: name.to_owned(),
        })
    }

    /// The import ended: the dialog is ready for another file.
    pub fn finished(&mut self, succeeded: bool) {
        self.activity = Activity::Idle;
        if succeeded {
            self.file = None;
            self.name.clear();
        }
    }

    #[cfg(test)]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    #[cfg(test)]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[cfg(test)]
    pub fn is_busy(&self) -> bool {
        self.activity != Activity::Idle
    }
}

/// The name proposed for a new tree: the file's name without its extension.
fn default_name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().trim().to_owned())
        .unwrap_or_default()
}

/// Opens the system's open dialog on Heredis files.
fn choose_file(l: &Localizer) -> Task<Message> {
    let title = l.text(msg::IMPORT_DIALOG_TITLE);
    let filter = l.text(msg::IMPORT_DIALOG_FILTER);
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(&title)
                .add_filter(&filter, &["heredis"])
                .pick_file()
                .await
                .map(|file| file.path().to_path_buf())
        },
        Message::Chosen,
    )
}

/// Why an import failed.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error(transparent)]
    Heredis(#[from] HeredisError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("the import was interrupted")]
    Interrupted,
}

impl JobError for ImportError {
    fn interrupted() -> Self {
        ImportError::Interrupted
    }
}

/// A finished import: the new tree, open, and what the summary needs.
#[derive(Debug)]
pub struct ImportOutcome {
    pub imported: geneiced_storage::ImportedTree,
    /// How many things were not imported.
    pub left_out: usize,
}

/// Runs an import on a background thread. The texts the import writes
/// (descriptions, sources, the report) are in `language`.
pub fn run(
    library: Library,
    request: ImportRequest,
    language: Language,
) -> impl Future<Output = Result<ImportOutcome, ImportError>> + Send + 'static {
    background::run(move || import(&library, &request, language))
}

fn import(
    library: &Library,
    request: &ImportRequest,
    language: Language,
) -> Result<ImportOutcome, ImportError> {
    let file = geneiced_heredis::reader::read(&request.file)?;
    let l = Localizer::new(language);
    let built = geneiced_heredis::build_tree(&file, &request.name, &l)?;
    let pictures = built
        .pictures
        .iter()
        .map(|picture| PictureImport {
            person: picture.person,
            locations: picture.locations(&request.file),
            thumbnail: picture.thumbnail.clone(),
            original: if picture.path.is_empty() {
                picture.file_name.clone()
            } else {
                picture.path.clone()
            },
        })
        .collect();
    let header = ReportHeader {
        file_name: request
            .file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        version: file.version_text.clone(),
        imported_on: PartialDate::from_day_number(current_day()),
    };
    let left_out = built.leftovers.len();
    let leftovers = built.leftovers;
    let import = TreeImport {
        tree: built.tree,
        pictures,
        original: request.file.clone(),
    };
    let imported = library.import_tree(import, |tree| {
        geneiced_heredis::report(&l, tree, &leftovers, &header)
    })?;
    Ok(ImportOutcome { imported, left_out })
}

/// What the summary dialog shows after an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSummary {
    name: String,
    in_tree: usize,
    outside: usize,
    events: usize,
    places: usize,
    pictures: usize,
    warnings: usize,
    left_out: usize,
    report: PathBuf,
}

impl ImportSummary {
    pub fn new(tree: &FamilyTree, pictures: usize, left_out: usize, report: PathBuf) -> Self {
        let outside = Membership::new(tree).outside_count();
        Self {
            name: tree.name().to_owned(),
            in_tree: tree.person_count() - outside,
            outside,
            events: tree.events().count(),
            places: tree.places().count(),
            pictures,
            warnings: tree.import_warning_count(),
            left_out,
            report,
        }
    }

    pub fn view<'a>(&'a self, l: &'a Localizer) -> Element<'a, Message> {
        let rows: [(MessageId, usize); 7] = [
            (msg::IMPORT_SUMMARY_PERSONS, self.in_tree),
            (msg::IMPORT_SUMMARY_OUTSIDE, self.outside),
            (msg::IMPORT_SUMMARY_EVENTS, self.events),
            (msg::IMPORT_SUMMARY_PLACES, self.places),
            (msg::IMPORT_SUMMARY_PICTURES, self.pictures),
            (msg::IMPORT_SUMMARY_WARNINGS, self.warnings),
            (msg::IMPORT_SUMMARY_LEFT_OUT, self.left_out),
        ];
        let table = rows
            .into_iter()
            .fold(column![].spacing(6), |table, (label, count)| {
                table.push(row![
                    text(l.text(label)).width(Length::Fill),
                    text(l.integer(count as u128)),
                ])
            });
        let report = self.report.display().to_string();
        let actions = row![
            space::horizontal(),
            button(text(l.text(msg::DIALOG_CLOSE)))
                .style(button::secondary)
                .padding([8, 16])
                .on_press(Message::CloseSummary),
            button(text(l.text(msg::IMPORT_SUMMARY_OPEN_REPORT)))
                .style(button::primary)
                .padding([8, 16])
                .on_press(Message::OpenReport(self.report.clone())),
        ]
        .spacing(8);
        container(
            column![
                text(l.text(msg::IMPORT_SUMMARY_TITLE)).size(22),
                text(l.format(
                    msg::IMPORT_SUMMARY_TREE,
                    &[("name", self.name.as_str().into())]
                )),
                table,
                text(l.format(msg::IMPORT_SUMMARY_REPORT, &[("path", report.into())]))
                    .size(13)
                    .style(theme::muted),
                actions,
            ]
            .spacing(16),
        )
        .padding(24)
        .width(Length::Fixed(SUMMARY_WIDTH))
        .style(theme::panel)
        .into()
    }

    #[cfg(test)]
    pub fn counts(&self) -> [usize; 7] {
        [
            self.in_tree,
            self.outside,
            self.events,
            self.places,
            self.pictures,
            self.warnings,
            self.left_out,
        ]
    }
}

/// The import dialog; `wrap` turns its messages into the application's,
/// and `close` closes it. An import in progress goes on once it is closed.
pub fn view<'a, M: Clone + 'a>(
    page: &'a ImportView,
    l: &'a Localizer,
    wrap: fn(Message) -> M,
    close: M,
) -> Element<'a, M> {
    let card = |title: MessageId, body: MessageId| {
        container(
            column![
                text(l.text(title)).size(18),
                text(l.text(body)),
                text(l.text(msg::IMPORT_ORIGINAL)),
                text(l.text(msg::IMPORT_WARNINGS_HELP))
                    .size(13)
                    .style(theme::muted),
            ]
            .spacing(8),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::section_card)
    };
    let mut content = column![
        text(l.text(msg::IMPORT_INTRO)),
        card(msg::IMPORT_CONTENTS_TITLE, msg::IMPORT_CONTENTS),
    ]
    .spacing(20);

    let idle = page.activity == Activity::Idle;
    let choose_label = match page.activity {
        Activity::Checking(_) => msg::IMPORT_CHECKING,
        _ => msg::IMPORT_CHOOSE,
    };
    let mut file_row = row![text(l.text(msg::IMPORT_FILE)).width(LABEL_WIDTH)]
        .spacing(12)
        .align_y(Alignment::Center);
    if let Some(file) = &page.file {
        file_row = file_row.push(text(file.display().to_string()).width(Length::Fill));
    }
    file_row = file_row.push(
        button(text(l.text(choose_label)))
            .style(button::secondary)
            .on_press_maybe(idle.then_some(Message::Choose)),
    );
    content = content.push(file_row);

    let mut buttons = vec![
        button(text(l.text(msg::DIALOG_CLOSE)))
            .style(button::secondary)
            .padding([8, 16])
            .on_press(close)
            .into(),
    ];
    if page.file.is_some() {
        let mut name = text_input("", &page.name).padding(8);
        if idle {
            name = name
                .on_input(Message::NameChanged)
                .on_submit(Message::Import);
        }
        content = content.push(
            row![
                text(l.text(msg::IMPORT_NAME)).width(LABEL_WIDTH),
                name.width(Length::Fill)
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
        let (label, on_press) = match page.activity {
            Activity::Importing => (msg::IMPORT_BUSY, None),
            _ => (msg::IMPORT_BUTTON, page.request().map(|_| Message::Import)),
        };
        let import: Element<'a, Message> = button(text(l.text(label)))
            .style(button::primary)
            .padding([8, 16])
            .on_press_maybe(on_press)
            .into();
        buttons.push(import.map(wrap));
    }
    modal::frame(
        l.text(msg::IMPORT_TITLE),
        Element::from(content).map(wrap),
        buttons,
        WIDTH,
        Height::Contents,
    )
}

#[cfg(test)]
mod tests;
