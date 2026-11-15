use super::*;
use crate::date::Date;
use crate::event::{EventPlace, Place};

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn named(raw: i64, first: &str, last: &str) -> Person {
    Person {
        first_names: vec![first.to_owned()],
        last_name: last.to_owned(),
        ..Person::new(id(raw))
    }
}

fn link(child: i64, slot: ParentSlot, parent: i64) -> Operation {
    set_parent(id(child), slot, None, Some(id(parent)))
}

/// Root 1 with parents 2 (father) and 3 (mother). 4 is the father of 2 and 5
/// the father of 3; 4 and 5 are two records of "Jean Martin". 6 is the
/// mother of 5.
fn tree() -> FamilyTree {
    let mut tree = FamilyTree::new("Test", named(0, "Aube", "Valbrume"));
    let persons = [
        named(2, "Odon", "Valbrume"),
        named(3, "Ilda", "Martin"),
        Person {
            sex: Sex::Male,
            profession: "Baker".into(),
            noble_title: Some(String::new()),
            ..named(4, "Jean", "Martin")
        },
        Person {
            married_name: Some("Unused".into()),
            noble_title: Some("Seigneur de Brume".into()),
            notes: "From the census.".into(),
            ..named(5, "Jean", "Martin")
        },
        named(6, "Rose", "Lenoir"),
    ];
    let mut operations: Vec<Operation> = persons.into_iter().map(Operation::InsertPerson).collect();
    operations.extend([
        link(1, ParentSlot::First, 2),
        link(1, ParentSlot::Second, 3),
        link(2, ParentSlot::First, 4),
        link(3, ParentSlot::First, 5),
        link(5, ParentSlot::Second, 6),
    ]);
    tree.apply_all(&operations).unwrap();
    tree
}

fn event(tree: &mut FamilyTree, kind: EventKind, participants: Participants) -> Event {
    Event::new(tree.new_event_id(), kind, participants)
}

#[test]
fn merging_moves_children_parents_and_events() {
    let mut tree = tree();
    let place = Place {
        id: tree.new_place_id(),
        name: "Lyon".into(),
    };
    let kept_birth = Event {
        date: Date::exact(1800, 1, 2).unwrap(),
        ..event(&mut tree, EventKind::Birth, Participants::Single(id(4)))
    };
    let gone_birth = Event {
        place: Some(EventPlace::Record(place.id)),
        source: "Register".into(),
        ..event(&mut tree, EventKind::Birth, Participants::Single(id(5)))
    };
    let marriage = event(
        &mut tree,
        EventKind::Marriage,
        Participants::Couple(id(5), id(6)),
    );
    let pair = DistinctPair::new(id(5), id(2)).unwrap();
    tree.apply_all(&[
        Operation::InsertPlace(place.clone()),
        Operation::InsertEvent(kept_birth.clone()),
        Operation::InsertEvent(gone_birth),
        Operation::InsertEvent(marriage.clone()),
        Operation::MarkDistinct(pair),
    ])
    .unwrap();
    let before = tree.to_parts();

    let command = plan_merge(&tree, id(4), id(5)).unwrap();
    assert_eq!(command.kind, CommandKind::MergePersons);
    tree.apply_all(&command.operations).unwrap();

    assert!(tree.person(id(5)).is_none());
    let merged = tree.person(id(4)).unwrap();
    assert_eq!(merged.profession, "Baker");
    assert_eq!(merged.married_name.as_deref(), Some("Unused"));
    assert_eq!(merged.notes, "From the census.");
    assert_eq!(merged.sex, Sex::Male);
    // Noble in both records: the known title fills the unknown one.
    assert_eq!(merged.title(), Some("Seigneur de Brume"));
    let mut children = tree.children(id(4)).to_vec();
    children.sort();
    assert_eq!(children, [id(2), id(3)]);
    assert_eq!(tree.parents(id(4)).second, Some(id(6)));
    let birth = tree.unique_event(id(4), EventKind::Birth).unwrap();
    assert_eq!(birth.id, kept_birth.id);
    assert_eq!(birth.date, kept_birth.date);
    assert_eq!(birth.place, Some(EventPlace::Record(place.id)));
    assert_eq!(birth.source, "Register");
    assert_eq!(
        tree.event(marriage.id).unwrap().participants,
        Participants::Couple(id(4), id(6))
    );
    assert!(tree.is_distinct(id(4), id(2)));

    tree.apply_all(&command.inverse().operations).unwrap();
    let after = tree.to_parts();
    assert_eq!(after.persons, before.persons);
    assert_eq!(after.parent_links, before.parent_links);
    assert_eq!(after.events, before.events);
    assert_eq!(after.distinct_pairs, before.distinct_pairs);
}

#[test]
fn different_parents_in_the_same_slot_are_refused() {
    let mut tree = tree();
    let other = tree.new_person_id();
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(other)),
        link(4, ParentSlot::Second, other.raw()),
    ])
    .unwrap();
    assert_eq!(
        plan_merge(&tree, id(4), id(5)).err(),
        Some(EditError::ParentsDiffer)
    );
    // The same parent in both records is not a conflict.
    tree.apply_all(&[
        set_parent(id(4), ParentSlot::Second, Some(other), None),
        link(4, ParentSlot::Second, 6),
    ])
    .unwrap();
    let command = plan_merge(&tree, id(4), id(5)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.parents(id(4)).second, Some(id(6)));
    assert_eq!(tree.children(id(6)), [id(4)]);
}

#[test]
fn ancestors_shared_children_and_self_merges_are_refused() {
    let tree = tree();
    assert_eq!(
        plan_merge(&tree, id(2), id(4)).err(),
        Some(EditError::Cycle)
    );
    assert_eq!(
        plan_merge(&tree, id(1), id(5)).err(),
        Some(EditError::Cycle)
    );
    assert_eq!(
        plan_merge(&tree, id(4), id(4)).err(),
        Some(EditError::SamePerson)
    );
    // 2 and 3 are both parents of the root.
    assert_eq!(
        plan_merge(&tree, id(2), id(3)).err(),
        Some(EditError::SharedChild)
    );
}

#[test]
fn the_root_person_keeps_their_record() {
    let mut tree = FamilyTree::new("Test", named(0, "Jean", "Martin"));
    let duplicate = Person {
        profession: "Weaver".into(),
        sex: Sex::Male,
        ..named(2, "Jean", "Martin")
    };
    tree.apply(&Operation::InsertPerson(duplicate)).unwrap();
    let command = plan_merge(&tree, id(2), id(1)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.person_count(), 1);
    let root = tree.person(tree.root()).unwrap();
    assert_eq!(root.id, id(1));
    assert_eq!(root.profession, "Weaver");
    assert_eq!(root.sex, Sex::Male);
}

#[test]
fn persons_can_be_marked_as_distinct_once() {
    let mut tree = tree();
    let command = plan_mark_distinct(&tree, id(5), id(4)).unwrap().unwrap();
    assert_eq!(command.kind, CommandKind::MarkDistinct);
    tree.apply_all(&command.operations).unwrap();
    assert!(tree.is_distinct(id(4), id(5)));
    assert_eq!(plan_mark_distinct(&tree, id(4), id(5)), Ok(None));
    assert_eq!(
        plan_mark_distinct(&tree, id(4), id(4)),
        Err(EditError::SamePerson)
    );
}

#[test]
fn texts_are_joined_when_both_records_have_one() {
    assert_eq!(joined("a", "", "; "), "a");
    assert_eq!(joined("", "b", "; "), "b");
    assert_eq!(joined("a", "a", "; "), "a");
    assert_eq!(joined("a", "b", "; "), "a; b");
}

#[test]
fn a_merge_keeps_the_man_on_the_left() {
    // Root 1 with a parent of unknown sex (2) on the left and a man (3) on
    // the right; 4 is another record of 2, known as a woman.
    let mut tree = FamilyTree::new("Test", named(0, "Aube", "Valbrume"));
    tree.apply_all(&[
        Operation::InsertPerson(named(2, "Ilda", "Martin")),
        Operation::InsertPerson(Person {
            sex: Sex::Male,
            ..named(3, "Odon", "Valbrume")
        }),
        Operation::InsertPerson(Person {
            sex: Sex::Female,
            ..named(4, "Ilda", "Martin")
        }),
        link(1, ParentSlot::First, 2),
        link(1, ParentSlot::Second, 3),
    ])
    .unwrap();
    let command = plan_merge(&tree, id(2), id(4)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.person(id(2)).unwrap().sex, Sex::Female);
    let parents = tree.parents(id(1));
    assert_eq!((parents.first, parents.second), (Some(id(3)), Some(id(2))));
}
