//! The notes page: the notes of the tree with a preview of their first
//! lines, newest first, filtered by tags. A note opens in a dialog where it
//! is edited, and is deleted with its bin.
//!
//! Every change of a note is one undoable action; a note's dialog saves
//! what was typed when it closes.

pub mod editor;
mod highlighter;
mod view;

use std::collections::{BTreeSet, HashMap};
use std::time::Instant;

use geneiced_core::note::{self, plan_add, plan_delete, plan_delete_tag, plan_edit};
use geneiced_core::{Applied, Command, Document, FamilyTree, NoteId, Operation, Tag, TagId};
use geneiced_i18n::{Localizer, msg};
use iced::Task;
use iced::widget::{markdown, operation};

pub use highlighter::MarkdownHighlighter;
pub use view::view;

use crate::tree_page::Notice;
use editor::NoteEditor;

/// The lines of a note shown in the list.
pub const PREVIEW_LINES: usize = 5;
/// Identifier of the text of the note's dialog.
pub const NOTE_TEXT: &str = "note-text";
/// Identifier of the field of the filter, where a tag is typed.
pub const FILTER_INPUT: &str = "notes-filter-input";
/// Identifier of the field where a tag is typed.
pub const TAG_INPUT: &str = "note-tag-input";

#[derive(Debug, Clone)]
pub enum Message {
    New,
    Open(NoteId),
    Delete(NoteId),
    /// A tag is selected in the filter, or no longer.
    ToggleTag(TagId),
    DeleteTag(TagId),
    /// The name of a tag was typed in the filter: its list opens.
    FilterTyped(String),
    /// Enter in the filter: the tag named as typed, else the first one
    /// listed, is selected.
    SubmitFilter,
    /// The list of the tags of the filter opens, or closes.
    ToggleFilterList,
    /// A press outside the filter closes its list.
    CloseFilterList,
    Editor(editor::Message),
    /// The note's dialog closes (its ×, a click outside): it is saved.
    Close,
}

/// The beginning of a note, drawn from its Markdown.
#[derive(Debug)]
struct Preview {
    /// The Markdown drawn.
    source: String,
    items: Vec<markdown::Item>,
    /// Whether the note goes on after it.
    cut: bool,
}

/// What the page did: the changes to save, the notifications to show and a
/// task to run.
#[derive(Debug)]
pub struct Outcome {
    pub applied: Vec<Applied>,
    pub notices: Vec<Notice>,
    pub task: Task<Message>,
}

impl Default for Outcome {
    fn default() -> Self {
        Self {
            applied: Vec::new(),
            notices: Vec::new(),
            task: Task::none(),
        }
    }
}

#[derive(Debug, Default)]
pub struct NotesView {
    /// The tags of the filter: the notes having one of them are shown.
    selected: BTreeSet<TagId>,
    /// What is typed in the filter, which narrows its list of tags.
    filter_input: String,
    /// Whether the list of the tags of the filter is open.
    filter_open: bool,
    previews: HashMap<NoteId, Preview>,
    /// The revision of the tree the previews were drawn from.
    revision: Option<u64>,
    editor: Option<NoteEditor>,
}

impl NotesView {
    /// Follows the tree after it changed: the previews of the notes whose
    /// text changed are drawn again, and the tags gone leave the filter.
    pub fn refresh(&mut self, document: &Document) {
        if self.revision == Some(document.revision()) {
            return;
        }
        self.revision = Some(document.revision());
        let tree = document.tree();
        self.selected.retain(|tag| tree.tag(*tag).is_some());
        self.previews.retain(|id, _| tree.note(*id).is_some());
        for saved in tree.notes() {
            let shown = note::preview(&saved.text, PREVIEW_LINES);
            let cut = note::is_cut(&saved.text, PREVIEW_LINES);
            match self.previews.get_mut(&saved.id) {
                Some(preview) if preview.source == shown => preview.cut = cut,
                _ => {
                    self.previews.insert(
                        saved.id,
                        Preview {
                            source: shown.to_owned(),
                            items: markdown::parse(shown).collect(),
                            cut,
                        },
                    );
                }
            }
        }
    }

    pub fn selected(&self) -> &BTreeSet<TagId> {
        &self.selected
    }

    pub fn editor(&self) -> Option<&NoteEditor> {
        self.editor.as_ref()
    }

    pub fn filter_input(&self) -> &str {
        &self.filter_input
    }

    pub fn filter_open(&self) -> bool {
        self.filter_open
    }

    /// The tags listed by the filter: those whose name holds what is typed,
    /// ignoring case, by name.
    pub fn listed_tags<'a>(&self, tree: &'a FamilyTree) -> Vec<&'a Tag> {
        let typed = note::tag_name(&self.filter_input).to_lowercase();
        note::sorted_tags(tree)
            .into_iter()
            .filter(|tag| tag.name.to_lowercase().contains(&typed))
            .collect()
    }

    /// Closes the list of the filter. Returns whether it was open.
    pub fn escape(&mut self) -> bool {
        std::mem::replace(&mut self.filter_open, false)
    }

    pub fn has_editor(&self) -> bool {
        self.editor.is_some()
    }

    /// The Markdown items of the beginning of `note`, and whether the note
    /// goes on after them.
    fn preview(&self, note: NoteId) -> Option<(&[markdown::Item], bool)> {
        self.previews
            .get(&note)
            .map(|preview| (preview.items.as_slice(), preview.cut))
    }

    /// Handles a message; `created` is the time a new note would be
    /// created at, in seconds since 1970-01-01 UTC.
    pub fn update(
        &mut self,
        message: Message,
        document: &mut Document,
        localizer: &Localizer,
        now: Instant,
        created: i64,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        match message {
            Message::New => {
                outcome = self.close_editor(document, localizer, created);
                self.editor = Some(NoteEditor::new_note());
                outcome.task = operation::focus(NOTE_TEXT);
            }
            Message::Open(id) => {
                outcome = self.close_editor(document, localizer, created);
                self.editor = NoteEditor::open(document.tree(), id);
                if self.editor.is_some() {
                    outcome.task = operation::focus(NOTE_TEXT);
                }
            }
            Message::Delete(id) => {
                if self.editor.as_ref().and_then(NoteEditor::note) == Some(id) {
                    self.editor = None;
                }
                if execute(
                    document,
                    plan_delete(document.tree(), id),
                    localizer,
                    &mut outcome,
                ) {
                    outcome
                        .notices
                        .push(Notice::Info(localizer.text(msg::NOTIFY_NOTE_DELETED)));
                }
            }
            Message::ToggleTag(tag) => {
                if !self.selected.remove(&tag) {
                    self.selected.insert(tag);
                }
            }
            Message::DeleteTag(tag) => {
                let name = document.tree().tag(tag).map(|tag| tag.name.clone());
                let planned = plan_delete_tag(document.tree(), tag);
                if execute(document, planned, localizer, &mut outcome)
                    && let Some(name) = name
                {
                    self.selected.remove(&tag);
                    outcome.notices.push(Notice::Info(
                        localizer.format(msg::NOTIFY_TAG_DELETED, &[("name", name.into())]),
                    ));
                }
            }
            Message::Editor(message) => {
                if let Some(editor) = &mut self.editor {
                    editor.update(message, document.tree(), now);
                }
            }
            Message::FilterTyped(typed) => {
                self.filter_input = typed;
                self.filter_open = true;
            }
            Message::SubmitFilter if note::tag_name(&self.filter_input).is_empty() => {}
            Message::SubmitFilter => {
                let typed = note::tag_name(&self.filter_input);
                let listed = self.listed_tags(document.tree());
                let chosen = listed
                    .iter()
                    .find(|tag| note::same_name(&tag.name, typed))
                    .or_else(|| listed.iter().find(|tag| !self.selected.contains(&tag.id)))
                    .map(|tag| tag.id);
                if let Some(tag) = chosen {
                    self.selected.insert(tag);
                    self.filter_input.clear();
                }
            }
            Message::ToggleFilterList => self.filter_open = !self.filter_open,
            Message::CloseFilterList => self.filter_open = false,
            Message::Close => outcome = self.close_editor(document, localizer, created),
        }
        outcome
    }

    /// Saves the note being edited, which stays open.
    pub fn commit(
        &mut self,
        document: &mut Document,
        localizer: &Localizer,
        created: i64,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        let Some(editor) = &mut self.editor else {
            return outcome;
        };
        let draft = editor.draft();
        match editor.note() {
            Some(id) => {
                let planned = document.with_ids(|tree, ids| plan_edit(tree, ids, id, &draft));
                execute(document, planned, localizer, &mut outcome);
            }
            None => {
                let planned = document.with_ids(|tree, ids| plan_add(tree, ids, created, &draft));
                execute(document, planned, localizer, &mut outcome);
                let saved = outcome
                    .applied
                    .iter()
                    .flat_map(|applied| &applied.operations)
                    .find_map(|operation| match operation {
                        Operation::InsertNote(saved) => Some((saved.id, saved.created)),
                        _ => None,
                    });
                if let Some((id, created)) = saved {
                    editor.saved_as(id, created);
                }
            }
        }
        outcome
    }

    /// Saves the note being edited and closes its dialog.
    pub fn close_editor(
        &mut self,
        document: &mut Document,
        localizer: &Localizer,
        created: i64,
    ) -> Outcome {
        let outcome = self.commit(document, localizer, created);
        self.editor = None;
        outcome
    }

    /// Whether [`step_typing`](Self::step_typing) would find a step; `None`
    /// when no dialog is open.
    pub fn can_step_typing(&self, redo: bool) -> Option<bool> {
        self.editor
            .as_ref()
            .map(|editor| editor.can_step_typing(redo))
    }

    /// Undoes (or redoes) a step of the typing in the note's dialog.
    /// `None` when no dialog is open, else whether there was a step.
    pub fn step_typing(&mut self, redo: bool) -> Option<bool> {
        self.editor.as_mut().map(|editor| editor.step_typing(redo))
    }
}

/// Executes a planned command; `None` (nothing to do) is not a failure.
/// Returns whether the command was applied.
fn execute(
    document: &mut Document,
    planned: Option<Command>,
    localizer: &Localizer,
    outcome: &mut Outcome,
) -> bool {
    let Some(command) = planned else {
        return false;
    };
    match document.execute(command) {
        Ok(applied) => {
            outcome.applied.push(applied);
            true
        }
        Err(error) => {
            tracing::error!(%error, "note change failed");
            outcome
                .notices
                .push(Notice::Error(localizer.text(msg::NOTIFY_EDIT_FAILED)));
            false
        }
    }
}

#[cfg(test)]
mod tests;
