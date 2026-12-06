use super::*;
use crate::document::Document;
use crate::event::{Event, EventKind, Participants};
use crate::history::History;
use crate::person::{Person, PictureFile};
use crate::tree::{ModelError, TreeParts};
use crate::warnings::{Warning, WarningChecks, WarningIndex};

fn person(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn warning(raw: i64, subject: ImportSubject, issue: ImportIssue, original: &str) -> ImportWarning {
    ImportWarning {
        id: ImportWarningId::from_raw(raw),
        subject,
        issue,
        original: original.to_owned(),
    }
}

fn marriage_date() -> ImportWarning {
    warning(
        1,
        ImportSubject::EventDate(EventId::from_raw(1)),
        ImportIssue::DateNotUnderstood,
        "vers la Saint-Jean",
    )
}

fn picture() -> ImportWarning {
    warning(
        2,
        ImportSubject::Picture(person(2)),
        ImportIssue::PictureFromThumbnail,
        "C:/Photos/portrait.jpg",
    )
}

/// Root 1 married to 2 (event 1, dated 1850), with a birth of 2 (event 2),
/// and two import warnings: the marriage date and the picture of 2.
fn tree() -> FamilyTree {
    let mut spouse = Person::new(person(2));
    spouse.picture = Some(PictureFile::new("spouse.jpg").unwrap());
    let marriage = Event {
        date: "1850".parse().unwrap(),
        ..Event::new(
            EventId::from_raw(1),
            EventKind::Marriage,
            Participants::couple(person(1), person(2)),
        )
    };
    let birth = Event {
        date: "1825".parse().unwrap(),
        ..Event::new(
            EventId::from_raw(2),
            EventKind::Birth,
            Participants::single(person(2)),
        )
    };
    FamilyTree::from_parts(TreeParts {
        name: "Imported".into(),
        root: Some(person(1)),
        persons: vec![Person::new(person(1)), spouse],
        events: vec![marriage, birth],
        import_warnings: vec![marriage_date(), picture()],
        ..TreeParts::default()
    })
    .unwrap()
}

fn document() -> Document {
    Document::new(tree(), History::DEFAULT_CAPACITY)
}

fn redated(tree: &FamilyTree, event: i64, date: &str) -> Operation {
    let old = tree.event(EventId::from_raw(event)).unwrap().clone();
    let new = Event {
        date: date.parse().unwrap(),
        ..old.clone()
    };
    Operation::UpdateEvent { old, new }
}

#[test]
fn warnings_are_shown_on_the_cards_of_their_subject() {
    let tree = tree();
    assert_eq!(tree.import_warning_count(), 2);
    // The picture first, then the events by date: the warnings of both
    // partners include the marriage.
    assert_eq!(
        tree.import_warnings_of(person(2)),
        [&picture(), &marriage_date()]
    );
    assert_eq!(tree.import_warnings_of(person(1)), [&marriage_date()]);
    assert_eq!(marriage_date().persons(&tree), [person(1), person(2)]);
    assert_eq!(picture().persons(&tree), [person(2)]);
    assert_eq!(
        tree.import_warnings_about(ImportSubject::Picture(person(1))),
        Vec::<&ImportWarning>::new()
    );
    // The tree gives them back, in order.
    assert_eq!(
        tree.to_parts().import_warnings,
        [marriage_date(), picture()]
    );
}

#[test]
fn a_warning_needs_its_subject_and_keeps_it() {
    let mut tree = tree();
    let orphan = warning(
        3,
        ImportSubject::EventDate(EventId::from_raw(9)),
        ImportIssue::JulianDateConverted,
        "@#DJULIAN@ 1 JAN 1500",
    );
    assert_eq!(
        tree.apply(&Operation::InsertImportWarning(orphan)),
        Err(ModelError::EventNotFound(EventId::from_raw(9)))
    );
    assert_eq!(
        tree.apply(&Operation::InsertImportWarning(marriage_date())),
        Err(ModelError::ImportWarningExists(ImportWarningId::from_raw(
            1
        )))
    );

    // Neither the event nor the person goes while a warning is about them.
    let marriage = tree.event(EventId::from_raw(1)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemoveEvent(marriage)),
        Err(ModelError::EventStillLinked(EventId::from_raw(1)))
    );
    let birth = tree.event(EventId::from_raw(2)).unwrap().clone();
    let spouse = tree.person(person(2)).unwrap().clone();
    let marriage = tree.event(EventId::from_raw(1)).unwrap().clone();
    let removal = [
        Operation::RemoveImportWarning(marriage_date()),
        Operation::RemoveEvent(marriage),
        Operation::RemoveEvent(birth),
        Operation::RemovePerson(spouse),
    ];
    assert_eq!(
        tree.apply_all(&removal),
        Err(ModelError::PersonStillLinked(person(2)))
    );
    // Nothing was applied.
    assert_eq!(tree.import_warning_count(), 2);

    let mut stale = picture();
    stale.original = "something else".into();
    assert_eq!(
        tree.apply(&Operation::RemoveImportWarning(stale)),
        Err(ModelError::Stale("import warning"))
    );
}

#[test]
fn fixing_a_date_removes_its_warning_in_the_same_command() {
    let mut document = document();
    let command = Command::new(
        CommandKind::EditEvent,
        vec![redated(document.tree(), 1, "1851")],
    );
    let applied = document.execute(command).unwrap();
    assert_eq!(
        applied.operations[0],
        Operation::RemoveImportWarning(marriage_date())
    );
    assert_eq!(applied.operations.len(), 2);
    assert_eq!(document.tree().import_warning_count(), 1);

    // Undo brings the date and its warning back, redo removes them again.
    document.undo().unwrap().unwrap();
    assert_eq!(
        document.tree().import_warning(ImportWarningId::from_raw(1)),
        Some(&marriage_date())
    );
    document.redo().unwrap().unwrap();
    assert_eq!(document.tree().import_warning_count(), 1);
}

#[test]
fn other_changes_keep_the_warning() {
    let mut document = document();
    let old = document.tree().event(EventId::from_raw(1)).unwrap().clone();
    let new = Event {
        description: "At the town hall".into(),
        ..old.clone()
    };
    let applied = document
        .execute(Command::new(
            CommandKind::EditEvent,
            vec![Operation::UpdateEvent { old, new }],
        ))
        .unwrap();
    assert_eq!(applied.operations.len(), 1);
    assert_eq!(document.tree().import_warning_count(), 2);

    let old = document.tree().person(person(2)).unwrap().clone();
    let new = Person {
        professions: vec!["Weaver".into()],
        ..old.clone()
    };
    document
        .execute(Command::new(
            CommandKind::EditPerson,
            vec![Operation::UpdatePerson { old, new }],
        ))
        .unwrap();
    assert_eq!(document.tree().import_warning_count(), 2);
}

#[test]
fn a_new_picture_or_a_removed_record_takes_its_warnings_away() {
    let mut document = document();
    let old = document.tree().person(person(2)).unwrap().clone();
    let new = Person {
        picture: Some(PictureFile::new("better.jpg").unwrap()),
        ..old.clone()
    };
    let applied = document
        .execute(Command::new(
            CommandKind::EditPerson,
            vec![Operation::UpdatePerson { old, new }],
        ))
        .unwrap();
    assert_eq!(
        applied.operations[0],
        Operation::RemoveImportWarning(picture())
    );
    document.undo().unwrap().unwrap();

    // Removing the spouse, their events and the marriage: both warnings go
    // first.
    let tree = document.tree();
    let operations = vec![
        Operation::RemoveEvent(tree.event(EventId::from_raw(1)).unwrap().clone()),
        Operation::RemoveEvent(tree.event(EventId::from_raw(2)).unwrap().clone()),
        Operation::RemovePerson(tree.person(person(2)).unwrap().clone()),
    ];
    let applied = document
        .execute(Command::new(CommandKind::DeletePersons, operations))
        .unwrap();
    assert_eq!(
        applied.operations[..2],
        [
            Operation::RemoveImportWarning(marriage_date()),
            Operation::RemoveImportWarning(picture()),
        ]
    );
    assert_eq!(document.tree().import_warning_count(), 0);
    document.undo().unwrap().unwrap();
    assert_eq!(document.tree().import_warning_count(), 2);
}

#[test]
fn dismissing_is_undoable() {
    let mut document = document();
    let applied = document
        .dismiss_import_warning(ImportWarningId::from_raw(2))
        .unwrap()
        .unwrap();
    assert_eq!(applied.kind, CommandKind::DismissImportWarning);
    assert_eq!(
        applied.operations,
        [Operation::RemoveImportWarning(picture())]
    );
    assert_eq!(document.tree().import_warning_count(), 1);
    assert_eq!(
        document.dismiss_import_warning(ImportWarningId::from_raw(2)),
        Ok(None)
    );
    document.undo().unwrap().unwrap();
    assert_eq!(document.tree().import_warning_count(), 2);
}

#[test]
fn a_command_removing_a_warning_itself_gets_no_second_removal() {
    let tree = tree();
    let operations = [
        Operation::RemoveImportWarning(marriage_date()),
        redated(&tree, 1, "1852"),
    ];
    assert!(stale_import_warnings(&tree, &operations).is_empty());
}

#[test]
fn warnings_flag_the_cards() {
    let mut tree = tree();
    let checks = WarningChecks::default();
    assert_eq!(
        crate::warnings::warnings_of(&tree, person(1), checks),
        [Warning::Import(ImportWarningId::from_raw(1))]
    );
    let mut index = WarningIndex::new(&tree, checks);
    assert!(index.has_warnings(person(1)));
    assert!(index.has_warnings(person(2)));

    let operations = [Operation::RemoveImportWarning(marriage_date())];
    tree.apply_all(&operations).unwrap();
    index.apply(&tree, &operations);
    assert!(!index.has_warnings(person(1)));
    assert!(index.has_warnings(person(2)));

    let operations = [Operation::RemoveImportWarning(picture())];
    tree.apply_all(&operations).unwrap();
    index.apply(&tree, &operations);
    assert!(index.is_empty());
}

#[test]
fn the_list_shows_the_closest_persons_first() {
    // Event 2 (a birth of person 2, a partner who is not linked to the root
    // person by a child) gets a warning too: person 2 is an outside person.
    let mut tree = tree();
    let birth = warning(
        3,
        ImportSubject::EventDate(EventId::from_raw(2)),
        ImportIssue::JulianDateKept,
        "@#DJULIAN@ 1825",
    );
    tree.apply(&Operation::InsertImportWarning(birth)).unwrap();
    let listed = listed(&tree);
    let entry = |person: i64, warning: i64| ListedWarning {
        person: PersonId::from_raw(person),
        warning: ImportWarningId::from_raw(warning),
    };
    // The marriage is listed under the root person, its first person.
    assert_eq!(listed, [entry(1, 1), entry(2, 2), entry(2, 3)]);
    assert!(super::listed(&FamilyTree::new("Empty", Person::new(person(1)))).is_empty());
}
