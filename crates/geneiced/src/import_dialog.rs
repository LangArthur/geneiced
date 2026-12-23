//! The import dialog: a new tree from a GEDCOM file, a GEDZIP archive or a
//! Heredis file.
//!
//! The dialog says what is imported, then asks for the file with the system's
//! open dialog. The file is checked on a background thread and its name
//! proposed for the new tree. GEDCOM files name no root person: theirs is
//! chosen in the dialog, the first person of the file being proposed. The
//! import runs on a background thread too: the tree is built, then written
//! into the library with its pictures, a copy of the file and the report.
//! The application then opens the new tree and shows the summary (see
//! [`ImportSummary`]).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use geneiced_core::{
    EventKind, FamilyTree, Language, Membership, NameIndex, PartialDate, PersonId,
};
use geneiced_gedcom::import::{GedcomError, GedcomFile};
use geneiced_heredis::{HeredisError, ReportHeader};
use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_storage::pictures::MAX_PICTURE_BYTES;
use geneiced_storage::{Library, PictureImport, StorageError, TreeImport};
use iced::widget::{Id, button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length, Task};

use crate::background::{self, JobError};
use crate::clock::current_day;
use crate::modal::{self, Height};
use crate::person_search::{self, PersonSearch};
use crate::shortcuts::Direction;
use crate::tree_page::Notice;
use crate::{errors, theme};

const WIDTH: f32 = 640.0;
const LABEL_WIDTH: f32 = 160.0;
const SUMMARY_WIDTH: f32 = 520.0;
/// The results of the search of the root person leave room for the rest of
/// the dialog.
const RESULTS_HEIGHT: f32 = 160.0;
/// The extension of the Heredis files; any other file is read as GEDCOM.
const HEREDIS_EXTENSION: &str = "heredis";

pub const ROOT_INPUT: Id = Id::new("import-root-search");

#[derive(Debug, Clone)]
pub enum Message {
    /// "Choose a file…": opens the open dialog.
    Choose,
    /// The open dialog closed, with the chosen file unless cancelled.
    Chosen(Option<PathBuf>),
    /// The chosen file was checked.
    Checked {
        path: PathBuf,
        result: Result<CheckedFile, Arc<ImportError>>,
    },
    NameChanged(String),
    /// Searches the root person.
    SearchRoot(String),
    /// Chooses the highlighted result.
    SubmitRoot,
    ChooseRoot(PersonId),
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

/// What the check of a file found.
#[derive(Debug, Clone)]
pub enum CheckedFile {
    Heredis,
    Gedcom(Arc<GedcomCheck>),
}

/// A GEDCOM file, read, with the persons to choose the root person from.
#[derive(Debug)]
pub struct GedcomCheck {
    file: GedcomFile,
    tree: FamilyTree,
    index: NameIndex,
}

/// The import to run, asked by the Import button.
#[derive(Debug, Clone)]
pub struct ImportRequest {
    pub file: PathBuf,
    /// The name of the new tree.
    pub name: String,
    pub source: Source,
}

/// What an import reads.
#[derive(Debug, Clone)]
pub enum Source {
    Heredis,
    Gedcom {
        check: Arc<GedcomCheck>,
        root: PersonId,
    },
}

/// The file chosen and checked.
#[derive(Debug)]
struct ChosenFile {
    path: PathBuf,
    /// The choice of the root person, which Heredis files name themselves.
    root: Option<RootChoice>,
}

#[derive(Debug)]
struct RootChoice {
    check: Arc<GedcomCheck>,
    search: PersonSearch,
    chosen: Option<PersonId>,
}

impl RootChoice {
    fn new(check: Arc<GedcomCheck>, l: &Localizer) -> Self {
        let first = check.tree.root();
        let mut choice = Self {
            check,
            search: PersonSearch::default(),
            chosen: None,
        };
        choice.choose(first, l);
        choice
    }

    fn search(&mut self, query: String) {
        self.search.search(query, &self.check.index);
        self.chosen = None;
    }

    /// Chooses a person; their name replaces the query.
    fn choose(&mut self, person: PersonId, l: &Localizer) {
        if let Some(record) = self.check.tree.person(person) {
            self.search = PersonSearch {
                query: l.person_name(record),
                ..PersonSearch::default()
            };
            self.chosen = Some(person);
        }
    }

    fn view<'a>(&self, l: &Localizer, enabled: bool) -> Element<'a, Message> {
        let tree = &self.check.tree;
        let mut input = text_input(&l.text(msg::TREE_SEARCH_PLACEHOLDER), &self.search.query)
            .id(ROOT_INPUT)
            .padding(8);
        if enabled {
            input = input
                .on_input(Message::SearchRoot)
                .on_submit(Message::SubmitRoot);
        }
        let mut picker =
            column![input.width(Length::Fixed(person_search::RESULTS_WIDTH))].spacing(4);
        if self.search.open {
            let results = person_search::results(&self.search, tree, l, Message::ChooseRoot);
            picker = picker.push(container(results).max_height(RESULTS_HEIGHT));
        } else {
            if let Some(person) = self.chosen {
                let birth = tree
                    .unique_event(person, EventKind::Birth)
                    .map_or_else(|| l.text(msg::UNKNOWN), |event| l.date(&event.date));
                picker = picker.push(
                    text(l.format(msg::TREE_SEARCH_RESULT_BIRTH, &[("date", birth.into())]))
                        .size(12)
                        .style(theme::muted),
                );
            }
            picker = picker.push(
                text(l.text(msg::IMPORT_ROOT_HELP))
                    .size(13)
                    .style(theme::muted),
            );
        }
        row![
            container(text(l.text(msg::IMPORT_ROOT)))
                .padding([8, 0])
                .width(LABEL_WIDTH),
            picker.width(Length::Fill),
        ]
        .spacing(12)
        .into()
    }
}

#[derive(Debug)]
pub struct ImportView {
    file: Option<ChosenFile>,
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
                let language = l.language();
                return (
                    Task::perform(
                        background::run(move || check(&checked, language)),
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
                    Ok(CheckedFile::Heredis) => {
                        self.name = default_name(&path);
                        self.file = Some(ChosenFile { path, root: None });
                    }
                    Ok(CheckedFile::Gedcom(check)) => {
                        self.name = check
                            .file
                            .tree_name()
                            .map_or_else(|| default_name(&path), str::to_owned);
                        let root = Some(RootChoice::new(check, l));
                        self.file = Some(ChosenFile { path, root });
                    }
                    Err(error) => {
                        tracing::warn!(%error, "not an importable file");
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
            Message::SearchRoot(query) => {
                if let Some(choice) = self.root_choice() {
                    choice.search(query);
                }
            }
            Message::SubmitRoot => {
                if let Some(choice) = self.root_choice()
                    && let Some(person) = choice.search.highlighted()
                {
                    choice.choose(person, l);
                }
            }
            Message::ChooseRoot(person) => {
                if let Some(choice) = self.root_choice() {
                    choice.choose(person, l);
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

    /// The choice of the root person, while it can change.
    fn root_choice(&mut self) -> Option<&mut RootChoice> {
        self.file
            .as_mut()
            .filter(|_| self.activity == Activity::Idle)?
            .root
            .as_mut()
    }

    /// Closes the search results. Returns whether they were open.
    pub fn escape(&mut self) -> bool {
        self.root_choice()
            .is_some_and(|choice| std::mem::take(&mut choice.search.open))
    }

    /// Moves the highlighted search result.
    pub fn move_highlight(&mut self, direction: Direction) {
        let down = match direction {
            Direction::Up => false,
            Direction::Down => true,
            Direction::Left | Direction::Right => return,
        };
        if let Some(choice) = self.root_choice() {
            choice.search.move_highlight(down);
        }
    }

    /// The import the Import button would start, if it can.
    fn request(&self) -> Option<ImportRequest> {
        let file = self.file.as_ref()?;
        let name = self.name.trim();
        if self.activity != Activity::Idle || name.is_empty() {
            return None;
        }
        let source = match &file.root {
            None => Source::Heredis,
            Some(choice) => Source::Gedcom {
                check: Arc::clone(&choice.check),
                root: choice.chosen?,
            },
        };
        Some(ImportRequest {
            file: file.path.clone(),
            name: name.to_owned(),
            source,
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
        self.file.as_ref().map(|file| file.path.as_path())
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

/// Checks that a file can be imported, by its extension.
pub fn check(path: &Path, language: Language) -> Result<CheckedFile, ImportError> {
    let is_heredis = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(HEREDIS_EXTENSION));
    if is_heredis {
        geneiced_heredis::reader::check(path)?;
        return Ok(CheckedFile::Heredis);
    }
    let file = GedcomFile::read(path)?;
    let l = Localizer::new(language);
    let tree = geneiced_gedcom::import::build_tree(&file, "", None, &l)?.tree;
    let index = NameIndex::new(&tree);
    Ok(CheckedFile::Gedcom(Arc::new(GedcomCheck {
        file,
        tree,
        index,
    })))
}

/// Opens the system's open dialog on the files that can be imported.
fn choose_file(l: &Localizer) -> Task<Message> {
    let title = l.text(msg::IMPORT_DIALOG_TITLE);
    let filter = l.text(msg::IMPORT_DIALOG_FILTER);
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(&title)
                .add_filter(&filter, &["ged", "gdz", HEREDIS_EXTENSION, "GED", "GDZ"])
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
    Gedcom(#[from] GedcomError),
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
    let l = Localizer::new(language);
    match &request.source {
        Source::Heredis => import_heredis(library, request, &l),
        Source::Gedcom { check, root } => import_gedcom(library, request, &check.file, *root, &l),
    }
}

fn import_heredis(
    library: &Library,
    request: &ImportRequest,
    l: &Localizer,
) -> Result<ImportOutcome, ImportError> {
    let file = geneiced_heredis::reader::read(&request.file)?;
    let built = geneiced_heredis::build_tree(&file, &request.name, l)?;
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
    let header = report_header(request, file.version_text.clone());
    let left_out = built.leftovers.len();
    let leftovers = built.leftovers;
    let import = TreeImport {
        tree: built.tree,
        pictures,
        original: request.file.clone(),
    };
    let imported = library.import_tree(import, |tree| {
        geneiced_heredis::report(l, tree, &leftovers, &header)
    })?;
    Ok(ImportOutcome { imported, left_out })
}

fn import_gedcom(
    library: &Library,
    request: &ImportRequest,
    file: &GedcomFile,
    root: PersonId,
    l: &Localizer,
) -> Result<ImportOutcome, ImportError> {
    let built = geneiced_gedcom::import::build_tree(file, &request.name, Some(root), l)?;
    // Removed at the end, once the library has its own copies.
    let folder =
        tempfile::tempdir().map_err(|error| GedcomError::Read(std::env::temp_dir(), error))?;
    let locations = file.locate_pictures(&built.pictures, folder.path(), MAX_PICTURE_BYTES)?;
    let pictures = built
        .pictures
        .into_iter()
        .zip(locations)
        .map(|(picture, locations)| PictureImport {
            person: picture.person,
            locations,
            thumbnail: None,
            original: picture.file,
        })
        .collect();
    let header = report_header(request, file.version_text());
    let leftovers = built.leftovers;
    let import = TreeImport {
        tree: built.tree,
        pictures,
        original: request.file.clone(),
    };
    let imported = library.import_tree(import, |tree| {
        geneiced_gedcom::import::report::report(l, tree, &leftovers, &header)
    })?;
    Ok(ImportOutcome {
        imported,
        left_out: leftovers.len(),
    })
}

fn report_header(request: &ImportRequest, version: String) -> ReportHeader {
    ReportHeader {
        file_name: request
            .file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        version,
        imported_on: PartialDate::from_day_number(current_day()),
    }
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
        let open_report = button(text(l.text(msg::IMPORT_SUMMARY_OPEN_REPORT)))
            .style(button::primary)
            .padding([8, 16])
            .on_press(Message::OpenReport(self.report.clone()));
        let body = column![
            text(l.format(
                msg::IMPORT_SUMMARY_TREE,
                &[("name", self.name.as_str().into())]
            )),
            table,
            text(l.format(msg::IMPORT_SUMMARY_REPORT, &[("path", report.into())]))
                .size(13)
                .style(theme::muted),
        ]
        .spacing(16);
        modal::frame(
            l,
            l.text(msg::IMPORT_SUMMARY_TITLE),
            body,
            vec![open_report.into()],
            SUMMARY_WIDTH,
            Height::Contents,
            Some(Message::CloseSummary),
        )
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
    let card = || {
        container(
            column![
                text(l.text(msg::IMPORT_ORIGINAL)).size(13),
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
    let mut content = column![text(l.text(msg::IMPORT_INTRO)), card(),].spacing(20);

    let idle = page.activity == Activity::Idle;
    let choose_label = match page.activity {
        Activity::Checking(_) => msg::IMPORT_CHECKING,
        _ => msg::IMPORT_CHOOSE,
    };
    let mut file_row = row![text(l.text(msg::IMPORT_FILE)).width(LABEL_WIDTH)]
        .spacing(12)
        .align_y(Alignment::Center);
    if let Some(file) = &page.file {
        file_row = file_row.push(
            text(file.path.display().to_string())
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
        );
    }
    file_row = file_row.push(
        button(text(l.text(choose_label)))
            .style(button::secondary)
            .on_press_maybe(idle.then_some(Message::Choose)),
    );
    content = content.push(file_row);

    let mut buttons = Vec::new();
    if let Some(file) = &page.file {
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
        if let Some(root) = &file.root {
            content = content.push(root.view(l, idle));
        }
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
        l,
        l.text(msg::IMPORT_TITLE),
        Element::from(content).map(wrap),
        buttons,
        WIDTH,
        Height::Contents,
        Some(close),
    )
}

#[cfg(test)]
mod tests;
