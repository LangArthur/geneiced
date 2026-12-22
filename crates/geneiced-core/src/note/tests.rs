use std::collections::BTreeSet;

use super::*;
use crate::document::Document;
use crate::history::History;
use crate::id::PersonId;
use crate::person::Person;
use crate::tree::ModelError;

fn document() -> Document {
    Document::new(
        FamilyTree::new("Notes", Person::new(PersonId::from_raw(1))),
        History::DEFAULT_CAPACITY,
    )
}

fn draft(text: &str, tags: &[&str]) -> NoteDraft {
    NoteDraft {
        text: text.to_owned(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
    }
}

/// Adds a note made of `draft` at `created`, and gives its identifier.
fn add(document: &mut Document, created: i64, draft: &NoteDraft) -> NoteId {
    let command = document
        .with_ids(|tree, ids| plan_add(tree, ids, created, draft))
        .unwrap();
    let applied = document.execute(command).unwrap();
    applied
        .operations
        .iter()
        .find_map(|operation| match operation {
            Operation::InsertNote(note) => Some(note.id),
            _ => None,
        })
        .unwrap()
}

fn tag_id(document: &Document, name: &str) -> TagId {
    find_tag(document.tree(), name).unwrap().id
}

fn texts(notes: &[&Note]) -> Vec<String> {
    notes.iter().map(|note| note.text.clone()).collect()
}

#[test]
fn a_new_note_creates_its_new_tags_once() {
    let mut document = document();
    let note = add(
        &mut document,
        100,
        &draft("Ask the archives", &["Archives", " archives ", "", "To do"]),
    );
    let tree = document.tree();
    let names: Vec<&str> = sorted_tags(tree)
        .iter()
        .map(|tag| tag.name.as_str())
        .collect();
    assert_eq!(names, ["Archives", "To do"]);
    let saved = tree.note(note).unwrap();
    assert_eq!(saved.created, 100);
    assert_eq!(saved.text, "Ask the archives");
    assert_eq!(
        saved.tags,
        [tag_id(&document, "archives"), tag_id(&document, "TO DO")]
    );
    assert_eq!(
        NoteDraft::of(tree, saved),
        draft("Ask the archives", &["Archives", "To do"])
    );

    // An existing tag is reused, whatever its case.
    let other = add(&mut document, 200, &draft("", &["to do"]));
    assert_eq!(
        document.tree().note(other).unwrap().tags,
        [tag_id(&document, "To do")]
    );
    assert_eq!(document.tree().tags().count(), 2);
}

#[test]
fn an_empty_note_is_not_created() {
    let mut document = document();
    assert!(
        document
            .with_ids(|tree, ids| plan_add(tree, ids, 1, &draft(" \n\t", &[" "])))
            .is_none()
    );
    assert!(NoteDraft::default().is_empty());
    assert!(!draft("", &["tag"]).is_empty());
}

#[test]
fn editing_a_note_is_one_undoable_action() {
    let mut document = document();
    let note = add(&mut document, 1, &draft("First", &["A"]));
    let edited = draft("First\n\nSecond", &["B", "A"]);
    let command = document
        .with_ids(|tree, ids| plan_edit(tree, ids, note, &edited))
        .unwrap();
    assert_eq!(command.kind, CommandKind::EditNote);
    document.execute(command).unwrap();
    let tree = document.tree();
    assert_eq!(NoteDraft::of(tree, tree.note(note).unwrap()), edited);
    assert_eq!(tree.note(note).unwrap().created, 1);

    // Undone: the text comes back and the new tag goes.
    document.undo().unwrap().unwrap();
    let tree = document.tree();
    assert_eq!(
        NoteDraft::of(tree, tree.note(note).unwrap()),
        draft("First", &["A"])
    );
    assert!(find_tag(tree, "B").is_none());

    // Nothing to save when nothing changed, or the note is gone.
    assert!(
        document
            .with_ids(|tree, ids| plan_edit(tree, ids, note, &draft("First", &["a"])))
            .is_none()
    );
    assert!(
        document
            .with_ids(|tree, ids| plan_edit(tree, ids, NoteId::from_raw(9), &edited))
            .is_none()
    );
}

#[test]
fn deleting_a_note_keeps_its_tags() {
    let mut document = document();
    let note = add(&mut document, 1, &draft("Gone", &["Kept"]));
    let command = plan_delete(document.tree(), note).unwrap();
    assert_eq!(command.kind, CommandKind::DeleteNote);
    document.execute(command).unwrap();
    assert!(document.tree().note(note).is_none());
    assert!(find_tag(document.tree(), "Kept").is_some());
    assert!(plan_delete(document.tree(), note).is_none());

    document.undo().unwrap().unwrap();
    assert_eq!(document.tree().note(note).unwrap().text, "Gone");
}

#[test]
fn deleting_a_tag_takes_it_off_its_notes() {
    let mut document = document();
    let first = add(&mut document, 1, &draft("1", &["Gone", "Kept"]));
    let second = add(&mut document, 2, &draft("2", &["Gone"]));
    let gone = tag_id(&document, "Gone");
    let command = plan_delete_tag(document.tree(), gone).unwrap();
    assert_eq!(command.kind, CommandKind::DeleteTag);
    document.execute(command).unwrap();
    let tree = document.tree();
    assert!(tree.tag(gone).is_none());
    assert_eq!(tree.note(first).unwrap().tags, [tag_id(&document, "Kept")]);
    assert!(tree.note(second).unwrap().tags.is_empty());
    assert!(plan_delete_tag(tree, gone).is_none());

    document.undo().unwrap().unwrap();
    assert_eq!(document.tree().note(second).unwrap().tags, [gone]);
}

#[test]
fn the_tree_keeps_its_notes_consistent() {
    let mut document = document();
    let note = add(&mut document, 1, &draft("Text", &["Tag"]));
    let tag = document
        .tree()
        .tag(tag_id(&document, "Tag"))
        .unwrap()
        .clone();
    let saved = document.tree().note(note).unwrap().clone();
    let mut tree = document.tree().clone();
    assert_eq!(
        tree.apply(&Operation::RemoveTag(tag.clone())),
        Err(ModelError::TagInUse(tag.id))
    );
    assert_eq!(
        tree.apply(&Operation::InsertNote(saved.clone())),
        Err(ModelError::NoteExists(note))
    );
    let twice = Note {
        tags: vec![tag.id, tag.id],
        ..saved.clone()
    };
    assert_eq!(
        tree.apply(&Operation::UpdateNote {
            old: saved.clone(),
            new: twice,
        }),
        Err(ModelError::DuplicateNoteTag(note))
    );
    let unknown = Note {
        id: NoteId::from_raw(50),
        tags: vec![TagId::from_raw(50)],
        ..saved.clone()
    };
    assert_eq!(
        tree.apply(&Operation::InsertNote(unknown)),
        Err(ModelError::TagNotFound(TagId::from_raw(50)))
    );

    // Saved and read back whole, and new identifiers follow the old ones.
    let mut copy = FamilyTree::from_parts(tree.to_parts()).unwrap();
    assert_eq!(copy.note(note), Some(&saved));
    assert_eq!(copy.tag(tag.id), Some(&tag));
    let (new_note, new_tag) = copy.with_ids(|_, ids| (ids.note(), ids.tag()));
    assert!(new_note > note && new_tag > tag.id);
}

#[test]
fn the_filter_shows_notes_having_the_most_selected_tags_first() {
    let mut document = document();
    add(&mut document, 10, &draft("old, a", &["A"]));
    add(&mut document, 30, &draft("new, b", &["B"]));
    add(&mut document, 20, &draft("a and b", &["B", "A"]));
    add(&mut document, 40, &draft("newest, none", &[]));
    add(&mut document, 40, &draft("newest, c", &["C"]));
    let tree = document.tree();
    let (a, b) = (tag_id(&document, "A"), tag_id(&document, "B"));

    assert_eq!(
        texts(&filter(tree, &BTreeSet::new())),
        ["newest, c", "newest, none", "new, b", "a and b", "old, a"]
    );
    assert_eq!(
        texts(&filter(tree, &BTreeSet::from([a]))),
        ["a and b", "old, a"]
    );
    assert_eq!(
        texts(&filter(tree, &BTreeSet::from([a, b]))),
        ["a and b", "new, b", "old, a"]
    );
}

#[test]
fn the_preview_is_the_first_lines() {
    let text = "\n  \n# Title\nline 1\nline 2\n\nline 4\n";
    assert_eq!(preview(text, 2), "# Title\nline 1");
    assert!(is_cut(text, 2));
    assert_eq!(preview(text, 5), "# Title\nline 1\nline 2\n\nline 4");
    assert!(!is_cut(text, 5));
    assert_eq!(preview("", 3), "");
    assert!(!is_cut("one line", 1));
    assert_eq!(preview("été\nà", 1), "été");
}
