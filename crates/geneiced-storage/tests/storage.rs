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
    FamilyTree, History, KindInput, Language, LongNames, NameOrder, Operation, ParentAges,
    ParentSlot, Participants, Person, PersonDraft, PersonId, Place, PlaceInput, Settings, Sex,
    ThemePreference, TreeSettings, WarningKind, WarningKinds,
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
    assert_eq!(a.notes, b.notes);
    assert_eq!(a.tags, b.tags);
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
        professions: vec!["Weaver".into(), " Miller ".into()],
        noble_title: Some("Comtesse de Brumeval".into()),
        alive: true,
        ..Person::new(PersonId::from_raw(0))
    };
    let opened = library.create_tree(" Valbrume family ", root).unwrap();
    assert_eq!(opened.tree.name(), "Valbrume family");
    let root = opened.tree.person(opened.tree.root()).unwrap().clone();
    assert_eq!(root.first_names, ["Zéphyrine", "Aube"]);
    assert_eq!(root.title(), Some("Comtesse de Brumeval"));
    assert!(root.alive);
    assert_eq!(root.professions, ["weaver", "miller"]);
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
    settings.parent_ages = ParentAges::new(0, 150).unwrap();
    settings.check_for_updates = false;
    settings.strict_completion = true;
    settings.card_display.married_name = false;
    settings.card_display.all_first_names = true;
    settings.card_display.long_names = LongNames::ShrinkText;
    settings.card_display.name_order = NameOrder::FirstNamesFirst;
    settings.card_display.hide_alive_when_too_old = false;
    settings.navigation_expanded = false;
    settings
        .warning_kinds
        .set(WarningKind::EventAfterDeath, false);
    settings.warning_kinds.set(WarningKind::ParentTooOld, false);
    library.save_settings(&settings).unwrap();
    let loaded = library.load_settings(defaults).unwrap();
    assert_eq!(loaded.theme, None);
    assert_eq!(loaded.parent_ages, settings.parent_ages);
    assert!(!loaded.check_for_updates);
    assert!(loaded.strict_completion);
    assert!(!loaded.card_display.married_name);
    assert!(loaded.card_display.all_first_names);
    assert_eq!(loaded.card_display.long_names, LongNames::ShrinkText);
    assert_eq!(loaded.card_display.name_order, NameOrder::FirstNamesFirst);
    assert!(!loaded.card_display.hide_alive_when_too_old);
    assert!(!loaded.navigation_expanded);
    assert_eq!(
        loaded.warning_kinds.disabled().collect::<Vec<_>>(),
        [WarningKind::EventAfterDeath, WarningKind::ParentTooOld]
    );
    assert_eq!(loaded, settings);

    // Every kind on again.
    settings.warning_kinds = WarningKinds::ALL;
    library.save_settings(&settings).unwrap();
    assert_eq!(library.load_settings(defaults).unwrap(), settings);
}

#[test]
fn the_skipped_version_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    assert_eq!(library.skipped_version().unwrap(), None);
    library.set_skipped_version("0.2.0").unwrap();
    library.set_skipped_version("0.3.1").unwrap();
    assert_eq!(library.skipped_version().unwrap().as_deref(), Some("0.3.1"));
    // Saving the settings keeps it.
    library
        .save_settings(&Settings::new(Language::English))
        .unwrap();
    assert_eq!(library.skipped_version().unwrap().as_deref(), Some("0.3.1"));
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

/// A fictional imported tree: Ilda (the root person), with an event whose
/// date the import changed, and three persons whose pictures are found, only
/// known by their small copy, or lost.
fn imported_tree() -> FamilyTree {
    let person = |raw: i64, first: &str| Person {
        first_names: vec![first.to_owned()],
        last_name: "Corbel".into(),
        ..Person::new(PersonId::from_raw(raw))
    };
    let birth = Event {
        date: "ABT 1850".parse().unwrap(),
        ..Event::new(
            geneiced_core::EventId::from_raw(1),
            EventKind::Birth,
            Participants::single(PersonId::from_raw(1)),
        )
    };
    FamilyTree::from_parts(geneiced_core::TreeParts {
        name: "Corbel family".into(),
        root: Some(PersonId::from_raw(1)),
        persons: vec![
            person(1, "Ilda"),
            person(2, "Aubin"),
            person(3, "Rose"),
            person(4, "Léon"),
        ],
        events: vec![birth],
        import_warnings: vec![geneiced_core::ImportWarning {
            id: geneiced_core::ImportWarningId::from_raw(1),
            subject: geneiced_core::ImportSubject::EventDate(geneiced_core::EventId::from_raw(1)),
            issue: geneiced_core::ImportIssue::DateQualifierChanged,
            original: "CAL 1850".into(),
        }],
        ..geneiced_core::TreeParts::default()
    })
    .unwrap()
}

fn image_bytes(format: image::ImageFormat) -> Vec<u8> {
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        6,
        4,
        image::Rgb([120, 80, 40]),
    ));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

#[test]
fn an_import_writes_the_tree_its_pictures_the_original_and_the_report() {
    use geneiced_core::{ImportIssue, ImportSubject};
    use geneiced_storage::{PictureImport, TreeImport};

    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let source = dir.path().join("source");
    std::fs::create_dir_all(&source).unwrap();
    let original = source.join("Corbel.heredis");
    std::fs::write(&original, b"a fictional Heredis file").unwrap();
    let portrait = source.join("aubin.png");
    std::fs::write(&portrait, image_bytes(image::ImageFormat::Png)).unwrap();
    let missing = source.join("missing.jpg");

    let import = TreeImport {
        tree: imported_tree(),
        pictures: vec![
            PictureImport {
                person: PersonId::from_raw(2),
                locations: vec![missing.clone(), portrait],
                thumbnail: None,
                original: "C:/Photos/aubin.png".into(),
            },
            PictureImport {
                person: PersonId::from_raw(3),
                locations: vec![missing.clone()],
                thumbnail: Some(image_bytes(image::ImageFormat::Jpeg)),
                original: "C:/Photos/rose.jpg".into(),
            },
            PictureImport {
                person: PersonId::from_raw(4),
                locations: vec![missing],
                thumbnail: Some(b"not a picture".to_vec()),
                original: "C:/Photos/leon.jpg".into(),
            },
        ],
        original: original.clone(),
    };
    let imported = library
        .import_tree(import, |tree| {
            format!("{} import warnings", tree.import_warning_count())
        })
        .unwrap();
    assert_eq!(imported.pictures, 2);
    let tree = &imported.opened.tree;
    assert_eq!(tree.name(), "Corbel family");
    let pictures_dir = &imported.opened.pictures_dir;
    for raw in [2, 3] {
        let picture = tree
            .person(PersonId::from_raw(raw))
            .unwrap()
            .picture
            .clone()
            .unwrap();
        assert!(pictures::picture_path(pictures_dir, &picture).is_file());
        assert!(pictures::thumbnail_path(pictures_dir, &picture).is_file());
    }
    assert_eq!(tree.person(PersonId::from_raw(4)).unwrap().picture, None);

    // The small copy and the lost picture are warned about, numbered after
    // the warnings of the import.
    let warnings: Vec<_> = tree
        .import_warnings()
        .map(|warning| {
            (
                warning.id.raw(),
                warning.subject,
                warning.issue,
                warning.original.clone(),
            )
        })
        .collect();
    assert_eq!(
        warnings[1..],
        [
            (
                2,
                ImportSubject::Picture(PersonId::from_raw(3)),
                ImportIssue::PictureFromThumbnail,
                "C:/Photos/rose.jpg".to_owned(),
            ),
            (
                3,
                ImportSubject::Picture(PersonId::from_raw(4)),
                ImportIssue::PictureNotImported,
                "C:/Photos/leon.jpg".to_owned(),
            ),
        ]
    );

    // The report is written from the tree as saved, beside the original.
    assert_eq!(
        std::fs::read_to_string(&imported.report).unwrap(),
        "3 import warnings"
    );
    let import_dir = imported.report.parent().unwrap();
    assert_eq!(
        std::fs::read(import_dir.join("Corbel.heredis")).unwrap(),
        b"a fictional Heredis file"
    );
    let entries: Vec<String> = std::fs::read_dir(import_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries.len(), 2, "{entries:?}");

    let id = imported.opened.id.clone();
    let expected = tree.clone();
    drop(imported);
    let reopened = library.open_tree(&id).unwrap();
    assert_same_tree(&reopened.tree, &expected);
    assert_eq!(library.trees().unwrap().len(), 1);
}

#[test]
fn a_failed_import_leaves_nothing_behind() {
    use geneiced_storage::TreeImport;

    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let import = TreeImport {
        tree: imported_tree(),
        pictures: Vec::new(),
        original: dir.path().join("gone.heredis"),
    };
    assert!(matches!(
        library.import_tree(import, |_| String::new()),
        Err(StorageError::Io { .. })
    ));
    assert!(library.trees().unwrap().is_empty());
    let trees_dir = dir.path().join("library").join("trees");
    if trees_dir.is_dir() {
        assert_eq!(std::fs::read_dir(trees_dir).unwrap().count(), 0);
    }
}

fn create(library: &Library, name: &str) -> geneiced_storage::TreeId {
    let opened = library
        .create_tree(
            name,
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    opened.id.clone()
}

fn recent_names(library: &Library) -> Vec<String> {
    library
        .recent_trees()
        .unwrap()
        .into_iter()
        .map(|tree| tree.name)
        .collect()
}

#[test]
fn recently_opened_trees_come_first() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    assert!(library.recent_trees().unwrap().is_empty());
    let first = create(&library, "First");
    let second = create(&library, "Second");
    create(&library, "Third");
    assert_eq!(recent_names(&library), ["Third", "Second", "First"]);

    drop(library.open_tree(&first).unwrap());
    assert_eq!(recent_names(&library), ["First", "Third", "Second"]);
    assert_eq!(library.last_tree().unwrap(), Some(first));

    // A tree removed since is left out.
    std::fs::remove_dir_all(library.root().join("trees").join(second.as_str())).unwrap();
    assert_eq!(recent_names(&library), ["First", "Third"]);
}

#[test]
fn only_the_latest_recent_trees_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    for number in 0..22 {
        create(&library, &format!("Tree {number}"));
    }
    let names = recent_names(&library);
    assert_eq!(names.len(), 20);
    assert_eq!(names.first().map(String::as_str), Some("Tree 21"));
    assert_eq!(names.last().map(String::as_str), Some("Tree 2"));
}

#[test]
fn a_library_without_the_list_offers_its_last_tree() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    create(&library, "Kept");
    // As written by a version that did not keep the list.
    let connection = rusqlite::Connection::open(library.root().join("library.sqlite")).unwrap();
    connection
        .execute("DELETE FROM setting WHERE key = 'recent_trees'", [])
        .unwrap();
    drop(connection);
    assert_eq!(recent_names(&library), ["Kept"]);
}

#[test]
fn a_copy_holds_the_tree_its_pictures_and_its_import_folder() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let mut opened = library
        .create_tree(
            "Corbel",
            person(PersonId::from_raw(0), "Ilda", "Corbel", Sex::Female),
        )
        .unwrap();
    let source = dir.path().join("portrait.png");
    std::fs::write(&source, image_bytes(image::ImageFormat::Png)).unwrap();
    let picture = pictures::import_picture(&opened.pictures_dir, &source).unwrap();
    let root = opened.tree.person(opened.tree.root()).unwrap().clone();
    let batch = vec![Operation::UpdatePerson {
        old: root.clone(),
        new: Person {
            picture: Some(picture.clone()),
            ..root
        },
    }];
    opened.tree.apply_all(&batch).unwrap();
    block_on(opened.autosaver.persist(batch)).unwrap();
    block_on(opened.autosaver.flush()).unwrap();
    let import_dir = library
        .root()
        .join("trees")
        .join(opened.id.as_str())
        .join("import");
    std::fs::create_dir_all(&import_dir).unwrap();
    std::fs::write(import_dir.join("import-report.txt"), "a report").unwrap();

    // Copied while the tree is open, its writer running.
    let copy = library.copy_tree(&opened.id, " Corbel (copy) ").unwrap();
    assert_ne!(copy, opened.id);
    let copy_dir = library.root().join("trees").join(copy.as_str());
    assert_eq!(
        std::fs::read_to_string(copy_dir.join("import").join("import-report.txt")).unwrap(),
        "a report"
    );
    let copied = library.open_tree(&copy).unwrap();
    assert_eq!(copied.tree.name(), "Corbel (copy)");
    let copied_root = copied.tree.person(copied.tree.root()).unwrap();
    assert_eq!(copied_root.picture.as_ref(), Some(&picture));
    assert!(pictures::picture_path(&copied.pictures_dir, &picture).is_file());
    assert!(pictures::thumbnail_path(&copied.pictures_dir, &picture).is_file());
    let mut expected = opened.tree.clone();
    expected
        .apply_all(&[Operation::RenameTree {
            old: "Corbel".into(),
            new: "Corbel (copy)".into(),
        }])
        .unwrap();
    assert_same_tree(&copied.tree, &expected);
    drop(copied);

    // The original is unchanged, and both trees are listed.
    let original = opened.id.clone();
    drop(opened);
    assert_eq!(library.open_tree(&original).unwrap().tree.name(), "Corbel");
    assert_eq!(library.trees().unwrap().len(), 2);
}

#[test]
fn copying_a_missing_tree_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let id = create(&library, "Gone");
    std::fs::remove_dir_all(library.root().join("trees").join(id.as_str())).unwrap();
    assert!(matches!(
        library.copy_tree(&id, "Copy"),
        Err(StorageError::TreeNotFound(_))
    ));
    let trees_dir = library.root().join("trees");
    assert_eq!(std::fs::read_dir(trees_dir).unwrap().count(), 0);
}
