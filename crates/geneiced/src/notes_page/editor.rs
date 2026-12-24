//! The dialog of a note: its Markdown, styled as it is typed, and its tags.
//!
//! What the dialog shows is a draft, saved as one action when the dialog
//! closes (or before an action that leaves it). Until then, Ctrl+Z and
//! Ctrl+Y go through the steps of the typing.

use std::time::Instant;

use geneiced_core::note::{self, NoteDraft};
use geneiced_core::{FamilyTree, NoteId};
use iced::widget::text_editor;

use crate::text_history::{Edit, EditKind, TextHistory};

/// The most existing tags suggested while a tag is typed.
const MAX_SUGGESTIONS: usize = 8;

#[derive(Debug, Clone)]
pub enum Message {
    Edit(text_editor::Action),
    TagTyped(String),
    /// Enter in the tag field: the tag typed is given to the note.
    SubmitTag,
    /// A suggested tag, or the new one typed, is given to the note.
    AddTag(String),
    /// The tag at this place is taken off the note.
    RemoveTag(usize),
}

/// A tag offered while one is typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suggestion {
    /// A tag of the tree, by its name.
    Existing(String),
    /// A new tag, named as typed.
    New(String),
}

#[derive(Debug)]
pub struct NoteEditor {
    /// The note shown, `None` for a new note not saved yet.
    note: Option<NoteId>,
    /// When a new note is first saved, in seconds since 1970-01-01 UTC.
    created: Option<i64>,
    content: text_editor::Content,
    tags: Vec<String>,
    tag_input: String,
    /// The text before each step typed, and where the cursor was.
    history: TextHistory<(String, text_editor::Cursor), text_editor::Cursor>,
}

impl NoteEditor {
    pub fn new_note() -> Self {
        Self {
            note: None,
            created: None,
            content: text_editor::Content::new(),
            tags: Vec::new(),
            tag_input: String::new(),
            history: TextHistory::default(),
        }
    }

    /// The editor of `note`, `None` when it is gone.
    pub fn open(tree: &FamilyTree, note: NoteId) -> Option<Self> {
        let saved = tree.note(note)?;
        let draft = NoteDraft::of(tree, saved);
        Some(Self {
            note: Some(note),
            created: Some(saved.created),
            content: text_editor::Content::with_text(&draft.text),
            tags: draft.tags,
            tag_input: String::new(),
            history: TextHistory::default(),
        })
    }

    pub fn note(&self) -> Option<NoteId> {
        self.note
    }

    /// When the note was created, once it was saved.
    pub fn created(&self) -> Option<i64> {
        self.created
    }

    /// The note, once it was saved, with when it was created.
    pub fn saved_as(&mut self, note: NoteId, created: i64) {
        self.note = Some(note);
        self.created = Some(created);
    }

    pub fn content(&self) -> &text_editor::Content {
        &self.content
    }

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    pub fn tag_input(&self) -> &str {
        &self.tag_input
    }

    /// The note as shown, to save.
    pub fn draft(&self) -> NoteDraft {
        NoteDraft {
            text: self
                .content
                .text()
                .replace("\r\n", "\n")
                .replace('\r', "\n"),
            tags: self.tags.clone(),
        }
    }

    pub fn update(&mut self, message: Message, tree: &FamilyTree, now: Instant) {
        match message {
            Message::Edit(action) => self.edit(action, now),
            Message::TagTyped(typed) => self.tag_input = typed,
            Message::SubmitTag => {
                let typed = note::tag_name(&self.tag_input).to_owned();
                // A tag of the tree keeps its name, whatever the case typed.
                let name = note::find_tag(tree, &typed).map_or(typed, |tag| tag.name.clone());
                self.add_tag(name);
            }
            Message::AddTag(name) => self.add_tag(name),
            Message::RemoveTag(index) => {
                if index < self.tags.len() {
                    self.tags.remove(index);
                }
            }
        }
    }

    fn add_tag(&mut self, name: String) {
        let name = note::tag_name(&name);
        if !name.is_empty() && !self.tags.iter().any(|tag| note::same_name(tag, name)) {
            self.tags.push(name.to_owned());
        }
        self.tag_input.clear();
    }

    fn edit(&mut self, action: text_editor::Action, now: Instant) {
        let kind = match &action {
            text_editor::Action::Edit(edit) => Some(edit_kind(edit)),
            _ => None,
        };
        let Some(kind) = kind else {
            self.content.perform(action);
            return;
        };
        let cursor = self.content.cursor();
        let selected = cursor
            .selection
            .is_some_and(|selection| selection != cursor.position);
        let before = self.content.text();
        self.content.perform(action);
        if self.content.text() != before {
            let edit = Edit {
                kind: if selected { EditKind::Replacing } else { kind },
                start: cursor,
                end: self.content.cursor(),
            };
            self.history.record(|| (before, cursor), edit, now);
        }
    }

    pub fn can_step_typing(&self, redo: bool) -> bool {
        if redo {
            self.history.can_redo()
        } else {
            self.history.can_undo()
        }
    }

    /// Undoes (or redoes) a step of the typing. Returns whether there was
    /// one.
    pub fn step_typing(&mut self, redo: bool) -> bool {
        let current = (self.content.text(), self.content.cursor());
        let state = if redo {
            self.history.redo(current)
        } else {
            self.history.undo(current)
        };
        let Some((text, cursor)) = state else {
            return false;
        };
        self.content = text_editor::Content::with_text(&text);
        self.content.move_to(cursor);
        true
    }

    /// The tags offered for what is typed in the tag field: the tags of the
    /// tree whose name holds it, ignoring case, and a new tag named as
    /// typed when none has that name.
    pub fn suggestions(&self, tree: &FamilyTree) -> Vec<Suggestion> {
        let typed = note::tag_name(&self.tag_input);
        if typed.is_empty() {
            return Vec::new();
        }
        let wanted = typed.to_lowercase();
        let mut suggestions: Vec<Suggestion> = note::sorted_tags(tree)
            .into_iter()
            .filter(|tag| {
                !self
                    .tags
                    .iter()
                    .any(|given| note::same_name(given, &tag.name))
            })
            .filter(|tag| tag.name.to_lowercase().contains(&wanted))
            .take(MAX_SUGGESTIONS)
            .map(|tag| Suggestion::Existing(tag.name.clone()))
            .collect();
        let known = note::find_tag(tree, typed).is_some()
            || self.tags.iter().any(|given| note::same_name(given, typed));
        if !known {
            suggestions.push(Suggestion::New(typed.to_owned()));
        }
        suggestions
    }
}

/// What an edit of the text does, when nothing is selected.
fn edit_kind(edit: &text_editor::Edit) -> EditKind {
    match edit {
        text_editor::Edit::Insert(_) => EditKind::Typing,
        text_editor::Edit::Enter => EditKind::NewLine,
        text_editor::Edit::Backspace | text_editor::Edit::Delete => EditKind::Deleting,
        text_editor::Edit::Paste(_) | text_editor::Edit::Indent | text_editor::Edit::Unindent => {
            EditKind::Replacing
        }
    }
}
