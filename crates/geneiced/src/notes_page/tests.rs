use std::sync::Arc;
use std::time::Duration;

use geneiced_core::note::{NoteDraft, find_tag};
use geneiced_core::{CommandKind, FamilyTree, History, Language, Person, PersonId};
use iced::Theme;
use iced::widget::text_editor::{Action, Edit};
use iced_test::simulator;

use super::editor::Suggestion;
use super::*;

fn document() -> Document {
    Document::new(
        FamilyTree::new("Valbrume", Person::new(PersonId::from_raw(1))),
        History::DEFAULT_CAPACITY,
    )
}

fn localizer() -> Localizer {
    Localizer::new(Language::English)
}

/// The time new notes are created at in these tests.
const CREATED: i64 = 1_766_400_000;

struct Page {
    view: NotesView,
    document: Document,
    localizer: Localizer,
    now: Instant,
}

impl Page {
    fn new() -> Self {
        Self {
            view: NotesView::default(),
            document: document(),
            localizer: localizer(),
            now: Instant::now(),
        }
    }

    fn update(&mut self, message: Message) -> Outcome {
        let outcome = self.view.update(
            message,
            &mut self.document,
            &self.localizer,
            self.now,
            CREATED,
        );
        self.view.refresh(&self.document);
        outcome
    }

    fn editor(&mut self, message: editor::Message) {
        let _ = self.update(Message::Editor(message));
    }

    /// Pastes `text` in the note's text, then waits for the next typing to
    /// be a step of its own.
    fn paste(&mut self, text: &str) {
        self.editor(editor::Message::Edit(Action::Edit(Edit::Paste(Arc::new(
            text.to_owned(),
        )))));
        self.now += Duration::from_secs(2);
    }

    fn type_tag(&mut self, name: &str) {
        self.editor(editor::Message::TagTyped(name.to_owned()));
        self.editor(editor::Message::SubmitTag);
    }

    /// Writes a new note and closes its dialog.
    fn write(&mut self, text: &str, tags: &[&str]) -> NoteId {
        let _ = self.update(Message::New);
        self.paste(text);
        for tag in tags {
            self.type_tag(tag);
        }
        let outcome = self.update(Message::Close);
        assert_eq!(outcome.applied.len(), 1, "{text}");
        self.newest()
    }

    fn newest(&self) -> NoteId {
        self.document
            .tree()
            .notes()
            .map(|note| note.id)
            .max()
            .unwrap()
    }

    fn draft(&self, note: NoteId) -> NoteDraft {
        let tree = self.document.tree();
        NoteDraft::of(tree, tree.note(note).unwrap())
    }

    /// The texts of the notes shown, in order.
    fn shown(&self) -> Vec<String> {
        note::filter(self.document.tree(), self.view.selected())
            .into_iter()
            .map(|note| note.text.clone())
            .collect()
    }

    /// The Markdown drawn as the preview of `note`, and whether it is cut.
    fn preview(&self, note: NoteId) -> Option<(&str, bool)> {
        self.view
            .previews
            .get(&note)
            .map(|preview| (preview.source.as_str(), preview.cut))
    }

    fn tag(&self, name: &str) -> TagId {
        find_tag(self.document.tree(), name).unwrap().id
    }

    fn shows(&self, label: &str) -> bool {
        let theme = Theme::Light;
        simulator(view(
            &self.view,
            self.document.tree(),
            &self.localizer,
            &theme,
        ))
        .find(label)
        .is_ok()
    }

    fn click(&self, label: &str) -> Vec<Message> {
        let theme = Theme::Light;
        let mut ui = simulator(view(
            &self.view,
            self.document.tree(),
            &self.localizer,
            &theme,
        ));
        if let Err(error) = ui.click(label) {
            panic!("cannot click {label:?}: {error}");
        }
        ui.into_messages().collect()
    }
}

fn draft(text: &str, tags: &[&str]) -> NoteDraft {
    NoteDraft {
        text: text.to_owned(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
    }
}

#[test]
fn a_new_note_is_saved_when_its_dialog_closes() {
    let mut page = Page::new();
    let _ = page.update(Message::New);
    assert!(page.view.has_editor());
    page.paste("# Archives\nAsk for the 1850 register.");
    page.type_tag("To do");
    // Nothing is saved while the dialog is open.
    assert_eq!(page.document.tree().notes().count(), 0);

    let outcome = page.update(Message::Close);
    assert!(!page.view.has_editor());
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(outcome.applied[0].kind, CommandKind::AddNote);
    let note = page.newest();
    assert_eq!(
        page.draft(note),
        draft("# Archives\nAsk for the 1850 register.", &["To do"])
    );
    assert_eq!(page.document.tree().note(note).unwrap().created, CREATED);
}

#[test]
fn an_empty_new_note_is_dropped() {
    let mut page = Page::new();
    let _ = page.update(Message::New);
    page.paste("  \n ");
    let outcome = page.update(Message::Close);
    assert!(outcome.applied.is_empty());
    assert_eq!(page.document.tree().notes().count(), 0);
}

#[test]
fn a_note_opens_as_it_was_saved_and_its_changes_are_one_action() {
    let mut page = Page::new();
    let note = page.write("line one\nline two", &["Sources"]);
    let _ = page.update(Message::Open(note));
    // Opened and closed unchanged: nothing to save, the text is as it was.
    let outcome = page.update(Message::Close);
    assert!(outcome.applied.is_empty());

    let _ = page.update(Message::Open(note));
    page.paste("more ");
    page.editor(editor::Message::RemoveTag(0));
    page.type_tag("to do");
    let outcome = page.update(Message::Close);
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(outcome.applied[0].kind, CommandKind::EditNote);
    assert_eq!(
        page.draft(note),
        draft("more line one\nline two", &["to do"])
    );
    // The tag taken off the note stays.
    assert!(find_tag(page.document.tree(), "Sources").is_some());
}

#[test]
fn saving_before_an_action_keeps_the_note_open_and_saves_it_once() {
    let mut page = Page::new();
    let _ = page.update(Message::New);
    page.paste("Draft");
    let outcome = page
        .view
        .commit(&mut page.document, &page.localizer, CREATED);
    assert_eq!(outcome.applied.len(), 1);
    assert!(page.view.has_editor());
    page.paste(", continued");
    let outcome = page.update(Message::Close);
    assert_eq!(outcome.applied[0].kind, CommandKind::EditNote);
    assert_eq!(page.document.tree().notes().count(), 1);
    assert_eq!(page.draft(page.newest()).text, "Draft, continued");
}

#[test]
fn ctrl_z_goes_through_the_typing_of_the_open_note() {
    let mut page = Page::new();
    assert_eq!(page.view.step_typing(false), None);
    let _ = page.update(Message::New);
    page.paste("one");
    page.paste(" two");
    assert_eq!(page.view.step_typing(false), Some(true));
    let text = |page: &Page| page.view.editor().unwrap().draft().text;
    assert_eq!(text(&page), "one");
    assert_eq!(page.view.step_typing(false), Some(true));
    assert_eq!(text(&page), "");
    assert_eq!(page.view.step_typing(false), Some(false));
    assert_eq!(page.view.step_typing(true), Some(true));
    assert_eq!(text(&page), "one");
}

#[test]
fn tags_are_suggested_and_keep_the_name_they_have() {
    let mut page = Page::new();
    page.write("first", &["Archives", "To do"]);
    let _ = page.update(Message::New);
    page.editor(editor::Message::TagTyped("ARCH".into()));
    let suggestions = page
        .view
        .editor()
        .unwrap()
        .suggestions(page.document.tree());
    assert_eq!(
        suggestions,
        [
            Suggestion::Existing("Archives".into()),
            Suggestion::New("ARCH".into())
        ]
    );
    page.editor(editor::Message::TagTyped("archives".into()));
    page.editor(editor::Message::SubmitTag);
    assert_eq!(page.view.editor().unwrap().tags(), ["Archives"]);
    assert_eq!(page.view.editor().unwrap().tag_input(), "");
    // A tag given already is neither suggested nor given twice.
    page.editor(editor::Message::TagTyped("arch".into()));
    assert!(
        page.view
            .editor()
            .unwrap()
            .suggestions(page.document.tree())
            .iter()
            .all(|suggestion| matches!(suggestion, Suggestion::New(_)))
    );
    page.editor(editor::Message::AddTag("ARCHIVES".into()));
    assert_eq!(page.view.editor().unwrap().tags(), ["Archives"]);
    // A blank tag is not given.
    page.type_tag("  ");
    assert_eq!(page.view.editor().unwrap().tags(), ["Archives"]);
}

#[test]
fn the_filter_and_deletions() {
    let mut page = Page::new();
    let first = page.write("first", &["A"]);
    let second = page.write("second", &["B"]);
    let (a, b) = (page.tag("A"), page.tag("B"));
    let _ = page.update(Message::ToggleTag(a));
    assert!(page.view.selected().contains(&a));
    assert_eq!(page.shown(), ["first"]);
    let _ = page.update(Message::ToggleTag(a));
    assert!(page.view.selected().is_empty());

    // A deleted tag leaves the filter and the notes.
    let _ = page.update(Message::ToggleTag(b));
    let outcome = page.update(Message::DeleteTag(b));
    assert_eq!(outcome.applied[0].kind, CommandKind::DeleteTag);
    assert!(matches!(
        outcome.notices.as_slice(),
        [Notice::Info(text)] if text == "The tag “B” was deleted."
    ));
    assert!(page.view.selected().is_empty());
    assert!(page.draft(second).tags.is_empty());

    // A note deleted while open closes its dialog.
    let _ = page.update(Message::Open(first));
    let outcome = page.update(Message::Delete(first));
    assert_eq!(outcome.applied[0].kind, CommandKind::DeleteNote);
    assert!(!page.view.has_editor());
    assert!(page.document.tree().note(first).is_none());
    assert!(page.preview(first).is_none());
    // The undo brings it back, and its preview.
    page.document.undo().unwrap().unwrap();
    page.view.refresh(&page.document);
    assert_eq!(page.preview(first), Some(("first", false)));
}

#[test]
fn the_page_shows_previews_dates_and_tags() {
    let mut page = Page::new();
    assert!(page.shows(
        "No notes yet. Keep here your leads, the records to look for and what is left to do."
    ));
    assert!(!page.shows("No tags yet: give a note its first one."));
    let _ = page.update(Message::ToggleFilterList);
    assert!(page.shows("No tags yet: give a note its first one."));
    let _ = page.update(Message::ToggleFilterList);
    let long = "\n# Leads\n**Odon** was born in *Lyon*.\n3\n4\n5\nsixth line";
    let note = page.write(long, &["Sources"]);
    assert_eq!(
        page.preview(note),
        Some(("# Leads\n**Odon** was born in *Lyon*.\n3\n4\n5", true))
    );
    assert!(page.shows("…"));
    let empty = page.write("", &["Empty"]);
    assert!(page.shows("Empty note"));
    assert!(page.shows("Created on 22 December 2025"));
    assert!(page.shows("Sources"));

    // The preview follows the text.
    let _ = page.update(Message::Open(note));
    page.paste("Short\n");
    let _ = page.update(Message::Close);
    assert_eq!(
        page.preview(note).map(|(source, _)| source.lines().next()),
        Some(Some("Short"))
    );

    assert!(matches!(page.click("New note").as_slice(), [Message::New]));
    assert!(matches!(
        page.click("Empty note").as_slice(),
        [Message::Open(id)] if *id == empty
    ));
}

#[test]
fn the_dialog_shows_the_note_and_offers_new_tags() {
    let mut page = Page::new();
    let note = page.write("Text", &["Sources"]);
    let _ = page.update(Message::Open(note));
    assert!(page.shows("Note"));
    assert!(page.shows("Created on 22 December 2025"));
    page.editor(editor::Message::TagTyped("Census".into()));
    assert!(page.shows("Create the tag “Census”"));
    assert!(matches!(
        page.click("Create the tag “Census”").as_slice(),
        [Message::Editor(editor::Message::AddTag(name))] if name == "Census"
    ));
}

#[test]
fn tags_are_typed_or_ticked_in_the_filter() {
    let mut page = Page::new();
    page.write("archives", &["Archives"]);
    page.write("census", &["Census"]);
    page.write("both", &["Archives", "Census"]);
    // A tag no note has: only the list of the filter shows it.
    let spare = page.write("spare", &["Spare"]);
    let _ = page.update(Message::Delete(spare));
    let (archives, census) = (page.tag("Archives"), page.tag("Census"));
    // Empty, its list closed, by default: every note is shown.
    assert!(page.view.selected().is_empty());
    assert!(!page.view.filter_open());
    assert!(!page.shows("Spare"));

    // Typing opens the list, narrowed to the tags holding what is typed.
    let _ = page.update(Message::FilterTyped("S".into()));
    assert!(page.view.filter_open());
    let listed = |page: &Page| -> Vec<String> {
        page.view
            .listed_tags(page.document.tree())
            .iter()
            .map(|tag| tag.name.clone())
            .collect()
    };
    assert_eq!(listed(&page), ["Archives", "Census", "Spare"]);
    // Enter selects the tag named as typed, else the first one listed;
    // nothing when nothing is typed.
    let _ = page.update(Message::FilterTyped(" ".into()));
    let _ = page.update(Message::SubmitFilter);
    assert!(page.view.selected().is_empty());
    let _ = page.update(Message::FilterTyped("census".into()));
    let _ = page.update(Message::SubmitFilter);
    assert!(page.view.selected().contains(&census));
    assert_eq!(page.view.filter_input(), "");
    let _ = page.update(Message::FilterTyped("s".into()));
    let _ = page.update(Message::SubmitFilter);
    assert!(page.view.selected().contains(&archives));
    assert_eq!(page.shown(), ["both", "census", "archives"]);
    // Nothing typed that matches: nothing selected, the text stays.
    let _ = page.update(Message::FilterTyped("zzz".into()));
    assert!(page.shows("No tag matches."));
    let _ = page.update(Message::SubmitFilter);
    assert_eq!(page.view.selected().len(), 2);
    assert_eq!(page.view.filter_input(), "zzz");

    // Ticked in the list, taken out with the × of its label.
    let _ = page.update(Message::FilterTyped(String::new()));
    assert!(matches!(
        page.click("Spare").as_slice(),
        [Message::ToggleTag(tag)] if *tag == page.tag("Spare")
    ));
    let _ = page.update(Message::ToggleTag(census));
    assert_eq!(page.shown(), ["both", "archives"]);

    // Escape, or a press outside, closes the list.
    assert!(page.view.escape());
    assert!(!page.view.escape());
    let _ = page.update(Message::ToggleFilterList);
    let _ = page.update(Message::CloseFilterList);
    assert!(!page.view.filter_open());
}
