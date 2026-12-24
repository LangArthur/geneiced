//! Notes: Markdown texts the user keeps about the tree while researching,
//! sorted with tags.
//!
//! Notes and tags are records of the tree, changed through operations like
//! the rest of it, so that their edits are undoable and saved. A tag stays
//! until it is deleted, even when no note has it any more.

pub mod markup;

use std::cmp::Reverse;
use std::collections::BTreeSet;

use crate::history::{Command, CommandKind};
use crate::id::{Ids, NoteId, TagId};
use crate::operation::Operation;
use crate::tree::FamilyTree;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: NoteId,
    /// When the note was created, in seconds since 1970-01-01 UTC.
    pub created: i64,
    /// The Markdown source of the note.
    pub text: String,
    /// Its tags, each once, in the order they were given.
    pub tags: Vec<TagId>,
}

/// A note as edited: its text and the names of its tags, existing ones or
/// new ones to create.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteDraft {
    pub text: String,
    pub tags: Vec<String>,
}

impl NoteDraft {
    /// The draft showing `note` as it is.
    pub fn of(tree: &FamilyTree, note: &Note) -> Self {
        Self {
            text: note.text.clone(),
            tags: note
                .tags
                .iter()
                .filter_map(|tag| tree.tag(*tag))
                .map(|tag| tag.name.clone())
                .collect(),
        }
    }

    /// Whether the draft holds nothing: only blanks, and no tag.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.tags.iter().all(|tag| tag_name(tag).is_empty())
    }

    /// Whether the draft has a tag named `name`, ignoring case.
    pub fn has_tag(&self, name: &str) -> bool {
        self.tags.iter().any(|tag| same_name(tag, name))
    }
}

/// The name of a tag as typed, without the blanks around it.
pub fn tag_name(typed: &str) -> &str {
    typed.trim()
}

/// Whether two tag names are the same, ignoring case and the blanks around
/// them.
pub fn same_name(a: &str, b: &str) -> bool {
    tag_name(a).to_lowercase() == tag_name(b).to_lowercase()
}

/// The tag of the tree named `name`, ignoring case.
pub fn find_tag<'a>(tree: &'a FamilyTree, name: &str) -> Option<&'a Tag> {
    tree.tags().find(|tag| same_name(&tag.name, name))
}

/// The tags of the tree, by name.
pub fn sorted_tags(tree: &FamilyTree) -> Vec<&Tag> {
    let mut tags: Vec<&Tag> = tree.tags().collect();
    tags.sort_by_cached_key(|tag| (tag.name.to_lowercase(), tag.id));
    tags
}

/// Plans a new note made of `draft`, created at `created` (seconds since
/// 1970-01-01 UTC). The tags not in the tree yet are created with it.
/// `None` when the draft is empty.
pub fn plan_add(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    created: i64,
    draft: &NoteDraft,
) -> Option<Command> {
    if draft.is_empty() {
        return None;
    }
    let mut operations = Vec::new();
    let tags = resolve_tags(tree, ids, &draft.tags, &mut operations);
    operations.push(Operation::InsertNote(Note {
        id: ids.note(),
        created,
        text: draft.text.clone(),
        tags,
    }));
    Some(Command::new(CommandKind::AddNote, operations))
}

/// Plans the change of `note` into `draft`, creating the tags not in the
/// tree yet. `None` when nothing changes, or the note is gone.
pub fn plan_edit(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    note: NoteId,
    draft: &NoteDraft,
) -> Option<Command> {
    let old = tree.note(note)?;
    if NoteDraft::of(tree, old) == *draft {
        return None;
    }
    let mut operations = Vec::new();
    let tags = resolve_tags(tree, ids, &draft.tags, &mut operations);
    let new = Note {
        text: draft.text.clone(),
        tags,
        ..old.clone()
    };
    if new == *old {
        return None;
    }
    operations.push(Operation::UpdateNote {
        old: old.clone(),
        new,
    });
    Some(Command::new(CommandKind::EditNote, operations))
}

/// Plans the deletion of `note`; its tags stay. `None` when it is gone.
pub fn plan_delete(tree: &FamilyTree, note: NoteId) -> Option<Command> {
    let note = tree.note(note)?;
    Some(Command::new(
        CommandKind::DeleteNote,
        vec![Operation::RemoveNote(note.clone())],
    ))
}

/// Plans the deletion of `tag`, taken off the notes that have it first.
/// `None` when it is gone.
pub fn plan_delete_tag(tree: &FamilyTree, tag: TagId) -> Option<Command> {
    let removed = tree.tag(tag)?;
    let mut operations: Vec<Operation> = tree
        .notes()
        .filter(|note| note.tags.contains(&tag))
        .map(|note| Operation::UpdateNote {
            old: note.clone(),
            new: Note {
                tags: note.tags.iter().copied().filter(|t| *t != tag).collect(),
                ..note.clone()
            },
        })
        .collect();
    operations.push(Operation::RemoveTag(removed.clone()));
    Some(Command::new(CommandKind::DeleteTag, operations))
}

/// The tags named `names`, each once: those of the tree, or new ones whose
/// insertion is added to `operations`. Blank names are left out.
fn resolve_tags(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    names: &[String],
    operations: &mut Vec<Operation>,
) -> Vec<TagId> {
    let mut tags: Vec<TagId> = Vec::new();
    let mut created: Vec<Tag> = Vec::new();
    for name in names {
        let name = tag_name(name);
        if name.is_empty() {
            continue;
        }
        let id = match find_tag(tree, name)
            .or_else(|| created.iter().find(|tag| same_name(&tag.name, name)))
        {
            Some(tag) => tag.id,
            None => {
                let tag = Tag {
                    id: ids.tag(),
                    name: name.to_owned(),
                };
                let id = tag.id;
                created.push(tag);
                id
            }
        };
        if !tags.contains(&id) {
            tags.push(id);
        }
    }
    operations.extend(created.into_iter().map(Operation::InsertTag));
    tags
}

/// The notes shown for the `selected` tags: every note when none is
/// selected, else those having at least one of them, those having the most
/// first. Newest first otherwise.
pub fn filter<'a>(tree: &'a FamilyTree, selected: &BTreeSet<TagId>) -> Vec<&'a Note> {
    let matches = |note: &Note| {
        note.tags
            .iter()
            .filter(|tag| selected.contains(tag))
            .count()
    };
    let mut notes: Vec<(usize, &Note)> = tree
        .notes()
        .map(|note| (matches(note), note))
        .filter(|(count, _)| selected.is_empty() || *count > 0)
        .collect();
    notes.sort_by_key(|(count, note)| (Reverse(*count), Reverse(note.created), Reverse(note.id)));
    notes.into_iter().map(|(_, note)| note).collect()
}

/// The beginning of a note shown in the list of notes: at most `lines`
/// lines, from its first line that is not blank.
pub fn preview(text: &str, lines: usize) -> &str {
    text[preview_range(text, lines)].trim_end()
}

/// Whether the note goes on after its [`preview`].
pub fn is_cut(text: &str, lines: usize) -> bool {
    !text[preview_range(text, lines).end..].trim().is_empty()
}

fn preview_range(text: &str, lines: usize) -> std::ops::Range<usize> {
    let start = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
        .map(str::len)
        .sum::<usize>();
    let length = text[start..]
        .split_inclusive('\n')
        .take(lines)
        .map(str::len)
        .sum::<usize>();
    start..start + length
}

#[cfg(test)]
mod tests;
