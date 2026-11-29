//! Integration tests of the storage: trees, autosave, settings and crash
//! safety. All data is fictional.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use futures_executor::block_on;
use geneiced_core::delete::plan_delete;
use geneiced_core::edit::{
    plan_add_child, plan_add_outside_person, plan_add_parent, plan_link_parent,
};
use geneiced_core::generator::{GeneratorConfig, generate};
use geneiced_core::merge::{plan_mark_distinct, plan_merge};
use geneiced_core::{
    Ceremony, Change, Date, Document, Event, EventKind, EventPlace, EventRef, EventTypeId, Family,
    FamilyTree, History, KindInput, Language, Operation, ParentAges, ParentSlot, Participants,
    Person, PersonDraft, PersonId, Place, PlaceInput, Settings, Sex, ThemePreference, TreeSettings,
};
use geneiced_storage::{Library, StorageError, TreeState, UnavailableReason, pictures};

fn person(id: PersonId, first: &str, last: &str, sex: Sex) -> Person {
    Person {
        first_names: vec![first.to_owned()],
        last_name: last.to_owned(),
        sex,
        ..Person::new(id)
    }
}

fn library(dir: &Path) -> Library {
    Library::open(dir.join("library")).unwrap()
}

/// Asserts that two trees hold exactly the same records.
fn assert_same_tree(a: &FamilyTree, b: &FamilyTree) {
    let (a, b) = (a.to_parts(), b.to_parts());
    assert_eq!(a.name, b.name);
    assert_eq!(a.root, b.root);
    assert_eq!(a.persons, b.persons);
    assert_eq!(a.families, b.families);
    assert_eq!(a.family_children, b.family_children);
    assert_eq!(a.events, b.events);
    assert_eq!(a.places, b.places);
    assert_eq!(a.event_types, b.event_types);
    assert_eq!(a.distinct_pairs, b.distinct_pairs);
    assert_eq!(a.import_warnings, b.import_warnings);
}

/// The operations giving `child`, who has no family yet, a new family with
/// `parent` in `slot`.
fn new_family(
    tree: &mut FamilyTree,
    child: PersonId,
    slot: ParentSlot,
    parent: PersonId,
) -> [Operation; 2] {
    let mut family = Family::new(tree.new_family_id());
    family.parents.set(slot, Some(parent));
    [
        Operation::InsertFamily(family),
        Operation::SetChildFamily {
            child,
            old: None,
            new: Some(family.id),
        },
    ]
}

/// Every record of `tree`, except its root person, as insert operations.
fn insert_operations(tree: &FamilyTree) -> Vec<Operation> {
    let parts = tree.to_parts();
    let mut operations: Vec<Operation> = Vec::new();
    operations.extend(parts.places.into_iter().map(Operation::InsertPlace));
    operations.extend(
        parts
            .persons
            .into_iter()
            .filter(|person| person.id != tree.root())
            .map(Operation::InsertPerson),
    );
    operations.extend(parts.families.into_iter().map(Operation::InsertFamily));
    operations.extend(parts.family_children.into_iter().map(|(child, family)| {
        Operation::SetChildFamily {
            child,
            old: None,
            new: Some(family),
        }
    }));
    operations.extend(parts.events.into_iter().map(Operation::InsertEvent));
    operations
}

#[test]
fn a_created_tree_reopens_identically() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = Person {
        first_names: vec!["  Zéphyrine ".into(), "Aube".into()],
        last_name: "Valbrume".into(),
        nicknames: vec!["Zéphy".into()],
        sex: Sex::Female,
        noble_title: Some("Comtesse de Brumeval".into()),
        ..Person::new(PersonId::from_raw(0))
    };
    let opened = library.create_tree(" Valbrume family ", root).unwrap();
    assert_eq!(opened.tree.name(), "Valbrume family");
    let root = opened.tree.person(opened.tree.root()).unwrap().clone();
    assert_eq!(root.first_names, ["Zéphyrine", "Aube"]);
    assert_eq!(root.title(), Some("Comtesse de Brumeval"));
    assert!(opened.pictures_dir.is_dir());
    let id = opened.id.clone();
    let tree = opened.tree.clone();
    drop(opened);

    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &tree);
    assert_eq!(library.last_tree().unwrap(), Some(id.clone()));

    let trees = library.trees().unwrap();
    assert_eq!(trees.len(), 1);
    assert_eq!(trees[0].id, id);
    assert_eq!(
        trees[0].state,
        TreeState::Available {
            name: "Valbrume family".into()
        }
    );
}

#[test]
fn autosaved_changes_survive_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let mut opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let tree = &mut opened.tree;
    let root = tree.root();
    let father = tree.new_person_id();
    let place = Place {
        id: tree.new_place_id(),
        name: "Brumeval".into(),
    };
    let birth = Event {
        date: Date::exact(1890, 2, 14).unwrap(),
        place: Some(EventPlace::Record(place.id)),
        description: "Born at the mill".into(),
        source: "Parish register, folio 12".into(),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(father),
        )
    };
    let marriage = Event {
        date: "BET 1910 AND 1912".parse().unwrap(),
        place: Some(EventPlace::FreeText("at sea".into())),
        ceremony: Some(Ceremony::Religious),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Marriage,
            Participants::single(father),
        )
    };
    let mut first_batch = vec![Operation::InsertPerson(Person {
        // Noble with an unknown title.
        noble_title: Some(String::new()),
        ..person(father, "Odon", "Corbel", Sex::Male)
    })];
    first_batch.extend(new_family(tree, root, ParentSlot::First, father));
    let batches = vec![
        first_batch,
        vec![
            Operation::InsertPlace(place),
            Operation::InsertEvent(birth),
            Operation::InsertEvent(marriage),
        ],
        vec![Operation::RenameTree {
            old: "Test".into(),
            new: "Corbel".into(),
        }],
    ];
    for batch in batches {
        tree.apply_all(&batch).unwrap();
        block_on(opened.autosaver.persist(batch)).unwrap();
    }
    block_on(opened.autosaver.flush()).unwrap();
    let expected = opened.tree.clone();
    let id = opened.id.clone();
    drop(opened);

    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &expected);
}

#[test]
fn edits_merges_and_deletions_are_saved() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let id = opened.id.clone();
    let autosaver = opened.autosaver;
    let mut document = Document::new(opened.tree, History::DEFAULT_CAPACITY);
    let root = document.tree().root();
    let save = |applied: geneiced_core::Applied| {
        block_on(autosaver.persist(applied.operations)).unwrap();
    };

    // Two records of the same grandfather, one of them with a picture.
    let source = dir.path().join("portrait.png");
    image::RgbImage::from_pixel(30, 30, image::Rgb([10, 120, 60]))
        .save(&source)
        .unwrap();
    let picture = pictures::import_picture(&opened.pictures_dir, &source).unwrap();
    let father = document.new_person_id();
    let mut draft = PersonDraft::new(father, Sex::Male);
    for change in [
        Change::FirstNames("Odon".into()),
        Change::LastName("Corbel".into()),
        Change::Picture(Some(picture.clone())),
        Change::Date(EventRef::Birth, "ABT 1860".parse().unwrap()),
        Change::Place(EventRef::Birth, PlaceInput::New("Brumeval".into())),
        Change::AddEvent(KindInput::NewCustom("Military service".into())),
    ] {
        document
            .with_ids(|tree, ids| draft.apply(tree, ids, change))
            .unwrap();
    }
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, root, &draft))
        .unwrap();
    save(document.execute(command).unwrap());
    let grandfather = |document: &mut Document, child: PersonId| {
        let id = document.new_person_id();
        let mut draft = PersonDraft::new(id, Sex::Male);
        document
            .with_ids(|tree, ids| draft.apply(tree, ids, Change::LastName("Ardal".into())))
            .unwrap();
        let command = document
            .with_ids(|tree, ids| plan_add_parent(tree, ids, child, &draft))
            .unwrap();
        (id, document.execute(command).unwrap())
    };
    let mother_id = document.new_person_id();
    let mother = PersonDraft::new(mother_id, Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, root, &mother))
        .unwrap();
    save(document.execute(command).unwrap());
    let (first, applied) = grandfather(&mut document, father);
    save(applied);
    let (second, applied) = grandfather(&mut document, mother_id);
    save(applied);
    let (applied, _) = document
        .edit(second, Change::Notes("Seen in the 1901 census.".into()))
        .unwrap()
        .unwrap();
    save(applied);
    let command = plan_mark_distinct(document.tree(), first, mother_id)
        .unwrap()
        .unwrap();
    save(document.execute(command).unwrap());
    let command = plan_merge(document.tree(), first, second).unwrap();
    save(document.execute(command).unwrap());
    // The merged grandfather is an ancestor through both parents now.
    assert_eq!(document.tree().children(first).len(), 2);
    assert!(
        document
            .with_ids(|tree, ids| plan_link_parent(tree, ids, first, root))
            .is_err()
    );

    let place = document.tree().places().next().unwrap().id;
    let (applied, _) = document
        .edit(
            father,
            Change::RenamePlace(place, "Brumeval-sur-Mer".into()),
        )
        .unwrap()
        .unwrap();
    save(applied);
    let command = plan_delete(document.tree(), mother_id).unwrap();
    save(document.execute(command).unwrap());
    block_on(autosaver.flush()).unwrap();
    let expected = document.tree().clone();
    assert_eq!(expected.person_count(), 3);
    drop(autosaver);

    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &expected);
    let father = reopened.tree.person(father).unwrap();
    assert_eq!(father.picture.as_ref(), Some(&picture));
    assert!(pictures::thumbnail_path(&reopened.pictures_dir, &picture).is_file());
    assert_eq!(reopened.tree.event_types().count(), 1);
}

#[test]
fn a_new_root_person_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let id = opened.id.clone();
    let autosaver = opened.autosaver;
    let mut document = Document::new(opened.tree, History::DEFAULT_CAPACITY);
    let former = document.tree().root();
    let save = |applied: geneiced_core::Applied| {
        block_on(autosaver.persist(applied.operations)).unwrap();
    };
    let father = document.new_person_id();
    let draft = PersonDraft::new(father, Sex::Male);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, former, &draft))
        .unwrap();
    save(document.execute(command).unwrap());

    let (applied, leaving) = document.change_root(father).unwrap();
    assert!(leaving.is_empty());
    save(applied);
    // The former root person is an ordinary person now: deleting them
    // keeps their father, the root person.
    let command = plan_delete(document.tree(), former).unwrap();
    save(document.execute(command).unwrap());
    block_on(autosaver.flush()).unwrap();
    let expected = document.tree().clone();
    drop(autosaver);

    let reopened = library.open_tree(&id).unwrap();
    assert_eq!(reopened.tree.root(), father);
    assert_eq!(reopened.tree.person_count(), 1);
    assert_same_tree(&reopened.tree, &expected);
}

#[test]
fn undoing_changes_is_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let mut opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let original = opened.tree.clone();
    let mother = opened.tree.new_person_id();
    let root = opened.tree.root();
    let mut operations = vec![Operation::InsertPerson(person(
        mother,
        "Rozenn",
        "Ardal",
        Sex::Female,
    ))];
    operations.extend(new_family(
        &mut opened.tree,
        root,
        ParentSlot::Second,
        mother,
    ));
    opened.tree.apply_all(&operations).unwrap();
    // Not awaited: the undo is queued behind it and must apply after it.
    let first = opened.autosaver.persist(operations.clone());
    let inverse = geneiced_core::operation::invert_all(&operations);
    opened.tree.apply_all(&inverse).unwrap();
    block_on(opened.autosaver.persist(inverse)).unwrap();
    block_on(first).unwrap();
    let id = opened.id.clone();
    drop(opened);

    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &original);
}

#[test]
fn a_failed_write_changes_nothing_and_blocks_later_writes() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let mut opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let original = opened.tree.clone();
    let ghost = PersonId::from_raw(99);
    // The parent does not exist in the database: the foreign key fails.
    let mut broken = vec![Operation::InsertPerson(person(
        PersonId::from_raw(2),
        "Odon",
        "Corbel",
        Sex::Male,
    ))];
    broken.extend(new_family(
        &mut opened.tree,
        original.root(),
        ParentSlot::First,
        ghost,
    ));
    let error = block_on(opened.autosaver.persist(broken)).unwrap_err();
    assert!(matches!(error, StorageError::Sqlite(_)), "{error}");

    let valid = vec![Operation::RenameTree {
        old: "Test".into(),
        new: "Renamed".into(),
    }];
    // Waits behind the broken batch, which keeps failing.
    let later = opened.autosaver.persist(valid);
    assert!(matches!(
        block_on(opened.autosaver.flush()),
        Err(StorageError::SaveFailed(_))
    ));
    let id = opened.id.clone();
    drop(opened);
    drop(later);

    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &original);
}

#[test]
fn large_trees_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let generated = generate(GeneratorConfig {
        generations: 12,
        parent_probability: 95,
        seed: 42,
    })
    .unwrap();
    let root = generated.person(generated.root()).unwrap().clone();
    let mut opened = library.create_tree(generated.name(), root).unwrap();
    let operations = insert_operations(&generated);
    opened.tree.apply_all(&operations).unwrap();
    block_on(opened.autosaver.persist(operations)).unwrap();
    assert_same_tree(&opened.tree, &generated);
    let id = opened.id.clone();
    drop(opened);

    let reopened = library.open_tree(&id).unwrap();
    assert!(reopened.tree.person_count() > 500);
    assert_same_tree(&reopened.tree, &generated);
}

#[test]
fn settings_round_trip_and_default() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let defaults = Settings::new(Language::French);
    assert_eq!(library.load_settings(defaults).unwrap(), defaults);

    let mut settings = Settings::new(Language::English);
    settings.theme = Some(ThemePreference::Dark);
    settings.set_undo_history_size(35);
    library.save_settings(&settings).unwrap();
    assert_eq!(library.load_settings(defaults).unwrap(), settings);

    settings.theme = None;
    settings.parent_ages = ParentAges::new(14, 70).unwrap();
    library.save_settings(&settings).unwrap();
    let loaded = library.load_settings(defaults).unwrap();
    assert_eq!(loaded.theme, None);
    assert_eq!(loaded.parent_ages, settings.parent_ages);
}

#[test]
fn tree_view_options_are_saved_with_the_tree() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    assert_eq!(opened.settings, TreeSettings::default());
    let mut settings = TreeSettings::default();
    settings.tree_view.set_max_generations(Some(7));
    let custom = EventKind::Custom(EventTypeId::from_raw(12));
    settings.timeline.set_shown(EventKind::Baptism, false);
    settings.timeline.set_shown(custom, false);
    block_on(opened.autosaver.save_settings(settings.clone())).unwrap();
    let id = opened.id.clone();
    drop(opened);

    let reopened = library.open_tree(&id).unwrap();
    assert_eq!(reopened.settings, settings);
    assert_eq!(reopened.settings.tree_view.max_generations(), Some(7));
    assert!(!reopened.settings.timeline.is_shown(custom));
    block_on(reopened.autosaver.save_settings(TreeSettings::default())).unwrap();
    drop(reopened);
    assert_eq!(
        library.open_tree(&id).unwrap().settings,
        TreeSettings::default()
    );
}

#[test]
fn newer_trees_are_listed_but_not_opened() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let opened = library
        .create_tree(
            "Future",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let id = opened.id.clone();
    let path = opened.autosaver.path().to_owned();
    drop(opened);

    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.pragma_update(None, "user_version", 99).unwrap();
    drop(connection);

    let trees = library.trees().unwrap();
    assert_eq!(
        trees[0].state,
        TreeState::Unavailable {
            reason: UnavailableReason::NewerFormat
        }
    );
    assert!(matches!(
        library.open_tree(&id),
        Err(StorageError::NewerFormat { found: 99, .. })
    ));
}

#[test]
fn missing_last_tree_is_forgotten() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    assert_eq!(library.last_tree().unwrap(), None);
    let opened = library
        .create_tree(
            "Gone",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let id = opened.id.clone();
    drop(opened);
    std::fs::remove_dir_all(library.root().join("trees").join(id.as_str())).unwrap();
    assert_eq!(library.last_tree().unwrap(), None);
    assert!(matches!(
        library.open_tree(&id),
        Err(StorageError::TreeNotFound(_))
    ));
}

const CRASH_CHILD_ENV: &str = "GENEICED_CRASH_TEST_LIBRARY";
const CRASH_BATCHES: i64 = 200;

/// Run in a child process by `a_crash_never_corrupts_a_tree`: writes changes
/// and aborts the process abruptly, without any cleanup, while writing.
#[test]
fn crash_child() {
    let Ok(root) = std::env::var(CRASH_CHILD_ENV) else {
        return;
    };
    let library = Library::open(root).unwrap();
    let mut opened = library
        .create_tree(
            "Crash",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let mut child = opened.tree.root();
    for index in 0..CRASH_BATCHES {
        let parent = opened.tree.new_person_id();
        let mut batch = vec![Operation::InsertPerson(person(
            parent,
            "Odon",
            &format!("Corbel {index}"),
            Sex::Male,
        ))];
        batch.extend(new_family(
            &mut opened.tree,
            child,
            ParentSlot::First,
            parent,
        ));
        opened.tree.apply_all(&batch).unwrap();
        let pending = opened.autosaver.persist(batch);
        if index == CRASH_BATCHES / 2 {
            // Make sure some changes are on disk, then crash while the rest
            // are being written.
            block_on(pending).unwrap();
        } else {
            drop(pending);
        }
        child = parent;
    }
    std::process::abort();
}

#[test]
fn a_crash_never_corrupts_a_tree() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_child", "--nocapture", "--test-threads=1"])
        .env(CRASH_CHILD_ENV, &root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!status.success(), "the child process should have aborted");

    let library = Library::open(&root).unwrap();
    let id = library.last_tree().unwrap().expect("the tree was created");
    let reopened = library.open_tree(&id).unwrap();
    let tree = &reopened.tree;
    // Whatever was written is a consistent prefix of the changes: a single
    // line of ancestors, each linked to the previous one.
    let count = i64::try_from(tree.person_count()).unwrap();
    assert!(count > CRASH_BATCHES / 2, "saved {count} persons");
    assert!(count <= CRASH_BATCHES + 1);
    assert_eq!(
        tree.ancestors_and_self(tree.root()).len(),
        tree.person_count()
    );
}

#[test]
fn siblings_outside_persons_and_shared_events_are_saved() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let opened = library
        .create_tree(
            "Test",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let id = opened.id.clone();
    let autosaver = opened.autosaver;
    let mut document = Document::new(opened.tree, History::DEFAULT_CAPACITY);
    let root = document.tree().root();
    let save = |applied: geneiced_core::Applied| {
        block_on(autosaver.persist(applied.operations)).unwrap();
    };

    let father = document.new_person_id();
    let draft = PersonDraft::new(father, Sex::Male);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, root, &draft))
        .unwrap();
    save(document.execute(command).unwrap());
    // A sibling of the root person, and an outside person.
    let sibling = document.new_person_id();
    let draft = PersonDraft::new(sibling, Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_child(tree, ids, father, None, &draft))
        .unwrap();
    save(document.execute(command).unwrap());
    let outside = document.new_person_id();
    let draft = PersonDraft::new(outside, Sex::Unknown);
    let command = plan_add_outside_person(document.tree(), &draft).unwrap();
    save(document.execute(command).unwrap());
    // A census of the root person with the two others present, shared with
    // the outside person, and a birth created by its other person.
    let (applied, effect) = document
        .edit(
            root,
            Change::AddEvent(KindInput::NewCustom("Census".into())),
        )
        .unwrap()
        .unwrap();
    save(applied);
    let census = effect.added_event.unwrap();
    for (event, person) in [
        (EventRef::Event(census), sibling),
        (EventRef::Event(census), outside),
        (EventRef::Birth, father),
    ] {
        let (applied, _) = document
            .edit(root, Change::AddAssociate(event, person))
            .unwrap()
            .unwrap();
        save(applied);
    }
    let (applied, _) = document
        .edit(root, Change::Link(census, outside))
        .unwrap()
        .unwrap();
    save(applied);
    block_on(autosaver.flush()).unwrap();
    let expected = document.tree().clone();
    drop(autosaver);

    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &expected);
    assert_eq!(
        reopened.tree.family_of(sibling),
        reopened.tree.family_of(root)
    );
    let census = reopened.tree.event(census).unwrap();
    assert_eq!(census.participants.as_slice(), [root, outside]);
    assert_eq!(census.associates, [sibling]);
    assert_eq!(reopened.tree.events_of(outside), [census]);
    assert_eq!(
        reopened
            .tree
            .unique_event(root, EventKind::Birth)
            .unwrap()
            .associates,
        [father]
    );
}
