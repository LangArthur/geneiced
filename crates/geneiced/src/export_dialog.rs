//! The export dialog: the whole tree to a GEDCOM 7 file or a GEDZIP archive.
//!
//! The dialog says what the export holds, offers the two formats, and asks
//! for the destination with the system's save dialog. The file is written
//! on a background thread from a copy of the tree, so that the interface
//! stays responsive and later edits do not change an export in progress.

use std::path::PathBuf;
use std::sync::Arc;

use geneiced_core::Document;
use geneiced_gedcom::{Contents, ExportError, ExportReport, ExportRequest, Format, Timestamp};
use geneiced_i18n::{Localizer, MessageId, msg};
use iced::widget::{button, column, container, radio, row, text};
use iced::{Element, Length, Task};

use crate::modal::{self, Height};
use crate::tree_page::Notice;
use crate::{background, errors, theme};

const WIDTH: f32 = 600.0;
const LABEL_WIDTH: f32 = 160.0;

#[derive(Debug, Clone)]
pub enum Message {
    FormatSelected(Format),
    /// The Export button: opens the save dialog.
    Export,
    /// The save dialog closed, with the chosen file unless cancelled.
    DestinationChosen(Option<PathBuf>),
    /// An export finished. It may come from another tree's dialog, if the
    /// tree was switched meanwhile: it is still reported.
    Exported {
        destination: PathBuf,
        result: Result<ExportReport, Arc<ExportError>>,
    },
}

/// What the dialog is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Activity {
    Idle,
    /// The save dialog is open.
    Choosing,
    /// The tree is being written to this file.
    Exporting(PathBuf),
}

#[derive(Debug)]
pub struct ExportView {
    format: Format,
    /// The folder of the tree's pictures, copied into GEDZIP archives.
    pictures_dir: PathBuf,
    contents: Option<Contents>,
    /// Revision of the document the contents were counted from.
    built_from: Option<u64>,
    activity: Activity,
}

impl ExportView {
    pub fn new(pictures_dir: PathBuf) -> Self {
        Self {
            format: Format::default(),
            pictures_dir,
            contents: None,
            built_from: None,
            activity: Activity::Idle,
        }
    }

    /// Counts what the export holds again if the tree changed since.
    pub fn refresh(&mut self, document: &Document) {
        if self.built_from != Some(document.revision()) {
            self.contents = Some(Contents::of(document.tree()));
            self.built_from = Some(document.revision());
        }
    }

    pub fn update(
        &mut self,
        message: Message,
        document: &Document,
        l: &Localizer,
    ) -> (Task<Message>, Vec<Notice>) {
        match message {
            Message::FormatSelected(format) => {
                if self.activity == Activity::Idle {
                    self.format = format;
                }
            }
            Message::Export => {
                if self.activity == Activity::Idle {
                    self.activity = Activity::Choosing;
                    return (
                        choose_destination(self.format, document.tree().name(), l),
                        Vec::new(),
                    );
                }
            }
            Message::DestinationChosen(destination) => {
                if self.activity != Activity::Choosing {
                    return (Task::none(), Vec::new());
                }
                let Some(destination) = destination else {
                    self.activity = Activity::Idle;
                    return (Task::none(), Vec::new());
                };
                self.activity = Activity::Exporting(destination.clone());
                let tree = document.tree().clone();
                let request = ExportRequest {
                    format: self.format,
                    destination: destination.clone(),
                    pictures_dir: self.pictures_dir.clone(),
                    created: Timestamp::now(),
                };
                return (
                    Task::perform(
                        background::run(move || geneiced_gedcom::export(&tree, &request)),
                        move |result| Message::Exported {
                            destination: destination.clone(),
                            result: result.map_err(Arc::new),
                        },
                    ),
                    Vec::new(),
                );
            }
            Message::Exported {
                destination,
                result,
            } => {
                if self.activity == Activity::Exporting(destination.clone()) {
                    self.activity = Activity::Idle;
                }
                let path = destination.display().to_string();
                return (Task::none(), outcome_notices(&result, path, l));
            }
        }
        (Task::none(), Vec::new())
    }

    #[cfg(test)]
    pub fn is_busy(&self) -> bool {
        self.activity != Activity::Idle
    }

    #[cfg(test)]
    pub fn contents(&self) -> Option<Contents> {
        self.contents
    }

    #[cfg(test)]
    pub fn format(&self) -> Format {
        self.format
    }
}

fn outcome_notices(
    result: &Result<ExportReport, Arc<ExportError>>,
    path: String,
    l: &Localizer,
) -> Vec<Notice> {
    match result {
        Ok(report) => {
            let mut notices = vec![Notice::Info(
                l.format(msg::NOTIFY_EXPORTED, &[("path", path.into())]),
            )];
            if report.missing_pictures > 0 {
                notices.push(Notice::Error(l.format(
                    msg::NOTIFY_EXPORT_MISSING_PICTURES,
                    &[("count", report.missing_pictures.into())],
                )));
            }
            notices
        }
        Err(error) => {
            tracing::error!(%error, "export failed");
            vec![Notice::Error(l.format(
                msg::NOTIFY_EXPORT_FAILED,
                &[("error", errors::export(l, error).into())],
            ))]
        }
    }
}

/// Opens the system's save dialog, suggesting a file named after the tree.
fn choose_destination(format: Format, tree_name: &str, l: &Localizer) -> Task<Message> {
    let title = l.text(msg::EXPORT_DIALOG_TITLE);
    let filter = l.text(match format {
        Format::Gedcom => msg::EXPORT_DIALOG_FILTER_GEDCOM,
        Format::Gedzip => msg::EXPORT_DIALOG_FILTER_GEDZIP,
    });
    let file_name = format.suggested_file_name(tree_name);
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(&title)
                .add_filter(&filter, &[format.extension()])
                .set_file_name(&file_name)
                .save_file()
                .await
                .map(|file| file.path().to_path_buf())
        },
        Message::DestinationChosen,
    )
}

/// The export dialog; `wrap` turns its messages into the application's,
/// and `close` closes it. An export in progress goes on once it is closed.
pub fn view<'a, M: Clone + 'a>(
    page: &'a ExportView,
    l: &'a Localizer,
    wrap: fn(Message) -> M,
    close: M,
) -> Element<'a, M> {
    let mut content = column![text(l.text(msg::EXPORT_INTRO))].spacing(20);
    if let Some(contents) = &page.contents {
        content = content.push(contents_card(contents, l));
    }
    content = content.push(formats(page, l));

    let (label, on_press) = match page.activity {
        Activity::Idle => (msg::EXPORT_BUTTON, Some(Message::Export)),
        Activity::Choosing => (msg::EXPORT_BUTTON, None),
        Activity::Exporting(_) => (msg::EXPORT_BUSY, None),
    };
    let export: Element<'a, Message> = button(text(l.text(label)))
        .style(button::primary)
        .padding([8, 16])
        .on_press_maybe(on_press)
        .into();
    let close = button(text(l.text(msg::DIALOG_CLOSE)))
        .style(button::secondary)
        .padding([8, 16])
        .on_press(close);
    modal::frame(
        l.text(msg::EXPORT_TITLE),
        Element::from(content).map(wrap),
        vec![close.into(), export.map(wrap)],
        WIDTH,
        Height::Contents,
    )
}

fn contents_card<'a>(contents: &Contents, l: &'a Localizer) -> Element<'a, Message> {
    let rows: [(MessageId, usize); 5] = [
        (msg::EXPORT_PERSONS, contents.persons),
        (msg::EXPORT_FAMILIES, contents.families),
        (msg::EXPORT_EVENTS, contents.events),
        (msg::EXPORT_SOURCES, contents.sources),
        (msg::EXPORT_PICTURES, contents.pictures),
    ];
    let mut table = column![text(l.text(msg::EXPORT_CONTENTS)).size(18)].spacing(6);
    for (label, count) in rows {
        let count = u128::try_from(count).unwrap_or(u128::MAX);
        table = table.push(row![
            text(l.text(label)).width(LABEL_WIDTH),
            text(l.integer(count)),
        ]);
    }
    container(table)
        .padding(16)
        .width(Length::Fill)
        .style(theme::section_card)
        .into()
}

fn formats<'a>(page: &'a ExportView, l: &'a Localizer) -> Element<'a, Message> {
    let mut list = column![text(l.text(msg::EXPORT_FORMAT)).size(18)].spacing(12);
    for format in Format::ALL {
        let (label, help) = match format {
            Format::Gedcom => (msg::EXPORT_FORMAT_GEDCOM, msg::EXPORT_FORMAT_GEDCOM_HELP),
            Format::Gedzip => (msg::EXPORT_FORMAT_GEDZIP, msg::EXPORT_FORMAT_GEDZIP_HELP),
        };
        list = list.push(
            column![
                radio(
                    l.text(label),
                    format,
                    Some(page.format),
                    Message::FormatSelected
                ),
                text(l.text(help)).size(13).style(theme::muted),
            ]
            .spacing(4),
        );
    }
    list.into()
}

#[cfg(test)]
mod tests {
    use geneiced_core::generator::{GeneratorConfig, generate};
    use geneiced_core::{Language, Person};

    use super::*;

    /// A destination in a folder that does not exist: building the export
    /// task starts the background thread at once, and the export must fail
    /// without writing anything.
    fn nowhere(dir: &tempfile::TempDir, name: &str) -> PathBuf {
        dir.path().join("missing").join(name)
    }

    fn document() -> Document {
        let tree = generate(GeneratorConfig {
            generations: 4,
            ..GeneratorConfig::default()
        })
        .expect("a generated tree");
        Document::new(tree, 20)
    }

    #[test]
    fn contents_follow_the_document() {
        let document = document();
        let mut page = ExportView::new(PathBuf::new());
        assert_eq!(page.contents(), None);
        page.refresh(&document);
        assert_eq!(page.contents(), Some(Contents::of(document.tree())));
        assert_eq!(
            page.contents().map(|contents| contents.persons),
            Some(document.tree().person_count())
        );
    }

    #[test]
    fn an_export_goes_from_the_dialog_to_a_notification() {
        let document = document();
        let l = Localizer::new(Language::English);
        let mut page = ExportView::new(PathBuf::new());

        let _ = page.update(Message::FormatSelected(Format::Gedzip), &document, &l);
        assert_eq!(page.format(), Format::Gedzip);

        // Cancelling the dialog goes back to the start.
        let _ = page.update(Message::Export, &document, &l);
        assert!(page.is_busy());
        let _ = page.update(Message::DestinationChosen(None), &document, &l);
        assert!(!page.is_busy());

        let _ = page.update(Message::Export, &document, &l);
        let dir = tempfile::tempdir().expect("a temporary folder");
        let destination = nowhere(&dir, "family.gdz");
        let _ = page.update(
            Message::DestinationChosen(Some(destination.clone())),
            &document,
            &l,
        );
        assert_eq!(page.activity, Activity::Exporting(destination.clone()));
        // The format cannot change while exporting.
        let _ = page.update(Message::FormatSelected(Format::Gedcom), &document, &l);
        assert_eq!(page.format(), Format::Gedzip);

        let report = ExportReport {
            contents: Contents::of(document.tree()),
            missing_pictures: 2,
        };
        let (_, notices) = page.update(
            Message::Exported {
                destination: destination.clone(),
                result: Ok(report),
            },
            &document,
            &l,
        );
        assert!(!page.is_busy());
        assert_eq!(
            notices,
            [
                Notice::Info(format!(
                    "The tree was exported to {}.",
                    destination.display()
                )),
                Notice::Error("2 pictures were not found and were left out.".into()),
            ]
        );
    }

    #[test]
    fn failures_are_described() {
        let document = Document::new(
            geneiced_core::FamilyTree::new(
                "Tree",
                Person::new(geneiced_core::PersonId::from_raw(1)),
            ),
            20,
        );
        let l = Localizer::new(Language::French);
        let dir = tempfile::tempdir().expect("a temporary folder");
        let mut page = ExportView::new(PathBuf::new());
        let _ = page.update(Message::Export, &document, &l);
        let _ = page.update(
            Message::DestinationChosen(Some(nowhere(&dir, "arbre.ged"))),
            &document,
            &l,
        );
        let error = ExportError::Archive("broken".into());
        let (_, notices) = page.update(
            Message::Exported {
                destination: nowhere(&dir, "arbre.ged"),
                result: Err(Arc::new(error)),
            },
            &document,
            &l,
        );
        assert_eq!(
            notices,
            [Notice::Error(
                "L’arbre n’a pas pu être exporté\u{a0}: l’archive n’a pas pu être créée".into()
            )]
        );
        assert!(!page.is_busy());

        // The result of another export (made from another tree) is
        // reported, without ending the export in progress.
        let _ = page.update(Message::Export, &document, &l);
        let _ = page.update(
            Message::DestinationChosen(Some(nowhere(&dir, "b.ged"))),
            &document,
            &l,
        );
        let (_, notices) = page.update(
            Message::Exported {
                destination: nowhere(&dir, "a.ged"),
                result: Err(Arc::new(ExportError::Interrupted)),
            },
            &document,
            &l,
        );
        assert_eq!(
            notices,
            [Notice::Error(
                "L’arbre n’a pas pu être exporté\u{a0}: l’opération a été interrompue".into()
            )]
        );
        assert!(page.is_busy());
    }
}
