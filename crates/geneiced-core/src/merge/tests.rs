use super::*;
use crate::date::Date;
use crate::event::{CustomEventType, EventPlace, Place};
use crate::relationship::{Family, ParentSlot, Parents};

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

fn link(tree: &mut FamilyTree, child: i64, slot: ParentSlot, parent: i64) {
    tree.link_parent(id(child), slot, id(parent)).unwrap();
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
            professions: vec!["Baker".into()],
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
    let operations: Vec<Operation> = persons.into_iter().map(Operation::InsertPerson).collect();
    tree.apply_all(&operations).unwrap();
    link(&mut tree, 1, ParentSlot::First, 2);
    link(&mut tree, 1, ParentSlot::Second, 3);
    link(&mut tree, 2, ParentSlot::First, 4);
    link(&mut tree, 3, ParentSlot::First, 5);
    link(&mut tree, 5, ParentSlot::Second, 6);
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
        ..event(&mut tree, EventKind::Birth, Participants::single(id(4)))
    };
    let gone_birth = Event {
        place: Some(EventPlace::Record(place.id)),
        source: "Register".into(),
        ..event(&mut tree, EventKind::Birth, Participants::single(id(5)))
    };
    let marriage = event(
        &mut tree,
        EventKind::Marriage,
        Participants::couple(id(5), id(6)),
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
    assert_eq!(merged.professions, ["baker"]);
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
        Participants::couple(id(4), id(6))
    );
    assert!(tree.is_distinct(id(4), id(2)));

    tree.apply_all(&command.inverse().operations).unwrap();
    let after = tree.to_parts();
    assert_eq!(after.persons, before.persons);
    assert_eq!(after.families, before.families);
    assert_eq!(after.family_children, before.family_children);
    assert_eq!(after.events, before.events);
    assert_eq!(after.distinct_pairs, before.distinct_pairs);
}

#[test]
fn different_parents_in_the_same_slot_are_refused() {
    let mut tree = tree();
    let other = tree.new_person_id();
    tree.apply(&Operation::InsertPerson(Person::new(other)))
        .unwrap();
    link(&mut tree, 4, ParentSlot::Second, other.raw());
    assert_eq!(
        plan_merge(&tree, id(4), id(5)).err(),
        Some(EditError::ParentsDiffer)
    );
    // The same parent in both records is not a conflict.
    let family = tree.family_of(id(4)).unwrap();
    tree.apply_all(&[
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::Second,
            old: Some(other),
            new: None,
        },
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::Second,
            old: None,
            new: Some(id(6)),
        },
    ])
    .unwrap();
    let command = plan_merge(&tree, id(4), id(5)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.parents(id(4)).second, Some(id(6)));
    assert_eq!(tree.children(id(6)), [id(4)]);
    // The removed record's family is gone.
    assert_eq!(tree.families_as_parent(id(6)), [family]);
}

#[test]
fn the_families_of_both_records_become_one() {
    // Root 1 is the child of 2; 3 and 4 are two records of the same
    // person: 3 a child of 2 with sibling 5, 4 a child of 6 with sibling 7.
    let mut tree = FamilyTree::new("Test", named(0, "Aube", "Valbrume"));
    for raw in 2..=7 {
        tree.apply(&Operation::InsertPerson(named(raw, "X", "Y")))
            .unwrap();
    }
    let father = Family {
        id: tree.new_family_id(),
        parents: Parents {
            first: Some(id(2)),
            second: None,
        },
    };
    let mother = Family {
        id: tree.new_family_id(),
        parents: Parents {
            first: None,
            second: Some(id(6)),
        },
    };
    let join = |child: i64, family: &Family| Operation::SetChildFamily {
        child: id(child),
        old: None,
        new: Some(family.id),
    };
    tree.apply_all(&[
        Operation::InsertFamily(father),
        Operation::InsertFamily(mother),
        join(1, &father),
        join(3, &father),
        join(5, &father),
        join(4, &mother),
        join(7, &mother),
    ])
    .unwrap();
    let before = tree.to_parts();
    let command = plan_merge(&tree, id(3), id(4)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.family_of(id(3)), Some(father.id));
    assert!(tree.family(mother.id).is_none());
    let parents = tree.parents(id(7));
    assert_eq!((parents.first, parents.second), (Some(id(2)), Some(id(6))));
    let mut siblings: Vec<PersonId> = tree.family_children(father.id).to_vec();
    siblings.sort();
    assert_eq!(siblings, [id(1), id(3), id(5), id(7)]);

    tree.apply_all(&command.inverse().operations).unwrap();
    let after = tree.to_parts();
    assert_eq!(after.families, before.families);
    assert_eq!(after.family_children, before.family_children);
}

#[test]
fn a_parent_record_passes_its_families_to_the_survivor() {
    // 2 and 3 are records of the same man; 2 is the root's father with 4,
    // 3 the father of 5 with 4 too: the two couples become one family.
    let mut tree = FamilyTree::new("Test", named(0, "Aube", "Valbrume"));
    for raw in 2..=5 {
        tree.apply(&Operation::InsertPerson(named(raw, "X", "Y")))
            .unwrap();
    }
    link(&mut tree, 1, ParentSlot::First, 2);
    link(&mut tree, 1, ParentSlot::Second, 4);
    link(&mut tree, 5, ParentSlot::First, 3);
    link(&mut tree, 5, ParentSlot::Second, 4);
    assert_ne!(tree.family_of(id(1)), tree.family_of(id(5)));
    let command = plan_merge(&tree, id(2), id(3)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.family_of(id(1)), tree.family_of(id(5)));
    assert_eq!(tree.families_as_parent(id(4)).len(), 1);
    assert_eq!(tree.family_count(), 1);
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
        professions: vec!["Weaver".into()],
        sex: Sex::Male,
        ..named(2, "Jean", "Martin")
    };
    tree.apply(&Operation::InsertPerson(duplicate)).unwrap();
    let command = plan_merge(&tree, id(2), id(1)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.person_count(), 1);
    let root = tree.person(tree.root()).unwrap();
    assert_eq!(root.id, id(1));
    assert_eq!(root.professions, ["weaver"]);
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
    ])
    .unwrap();
    link(&mut tree, 1, ParentSlot::First, 2);
    link(&mut tree, 1, ParentSlot::Second, 3);
    let command = plan_merge(&tree, id(2), id(4)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.person(id(2)).unwrap().sex, Sex::Female);
    let parents = tree.parents(id(1));
    assert_eq!((parents.first, parents.second), (Some(id(3)), Some(id(2))));
}

#[test]
fn the_survivor_takes_the_place_of_the_removed_record_among_other_persons() {
    let mut tree = tree();
    let with = |event: Event, associates: &[i64]| Event {
        associates: associates.iter().copied().map(id).collect(),
        ..event
    };
    // 5 is present at 4's birth; both births have other persons.
    let kept_birth = with(
        event(&mut tree, EventKind::Birth, Participants::single(id(4))),
        &[6, 5],
    );
    let gone_birth = with(
        event(&mut tree, EventKind::Birth, Participants::single(id(5))),
        &[2, 6],
    );
    let root_baptism = with(
        event(&mut tree, EventKind::Baptism, Participants::single(id(1))),
        &[5, 3],
    );
    let father_baptism = with(
        event(&mut tree, EventKind::Baptism, Participants::single(id(2))),
        &[4, 5],
    );
    tree.apply_all(&[
        Operation::InsertEvent(kept_birth.clone()),
        Operation::InsertEvent(gone_birth),
        Operation::InsertEvent(root_baptism.clone()),
        Operation::InsertEvent(father_baptism.clone()),
    ])
    .unwrap();
    let before = tree.to_parts();

    let command = plan_merge(&tree, id(4), id(5)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    let associates = |event: &Event| tree.event(event.id).unwrap().associates.clone();
    assert_eq!(associates(&kept_birth), [id(6), id(2)]);
    assert_eq!(associates(&root_baptism), [id(4), id(3)]);
    assert_eq!(associates(&father_baptism), [id(4)]);
    assert!(tree.events_with_associate(id(5)).is_empty());

    tree.apply_all(&command.inverse().operations).unwrap();
    assert_eq!(tree.to_parts().events, before.events);
}

#[test]
fn linked_events_follow_the_survivor() {
    let mut tree = tree();
    let census_type = CustomEventType {
        id: tree.new_event_type_id(),
        name: "Census".into(),
    };
    let census = EventKind::Custom(census_type.id);
    // Shared by the two records alone, then by 5 and 3 with 4 present.
    let both = Event {
        associates: vec![id(6)],
        ..event(&mut tree, census, Participants::couple(id(5), id(4)))
    };
    let with_other = Event {
        associates: vec![id(4)],
        ..event(&mut tree, census, Participants::couple(id(5), id(3)))
    };
    tree.apply_all(&[
        Operation::InsertEventType(census_type),
        Operation::InsertEvent(both.clone()),
        Operation::InsertEvent(with_other.clone()),
    ])
    .unwrap();
    let before = tree.to_parts();

    let command = plan_merge(&tree, id(4), id(5)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    let merged = tree.event(both.id).unwrap();
    assert_eq!(merged.participants, Participants::single(id(4)));
    assert_eq!(merged.associates, [id(6)]);
    let merged = tree.event(with_other.id).unwrap();
    assert_eq!(merged.participants, Participants::couple(id(4), id(3)));
    assert!(merged.associates.is_empty());

    tree.apply_all(&command.inverse().operations).unwrap();
    assert_eq!(tree.to_parts().events, before.events);
}

#[test]
fn a_merged_person_is_alive_unless_a_death_is_recorded() {
    for (alive, dead, expected) in [
        (None, None, false),
        (Some(4), None, true),
        (Some(5), None, true),
        (Some(4), Some(5), false),
        (Some(5), Some(4), false),
    ] {
        let mut tree = tree();
        let mut operations = Vec::new();
        if let Some(alive) = alive {
            let old = tree.person(id(alive)).unwrap().clone();
            operations.push(Operation::UpdatePerson {
                new: Person {
                    alive: true,
                    ..old.clone()
                },
                old,
            });
        }
        if let Some(dead) = dead {
            let death = event(&mut tree, EventKind::Death, Participants::single(id(dead)));
            operations.push(Operation::InsertEvent(death));
        }
        tree.apply_all(&operations).unwrap();
        let command = plan_merge(&tree, id(4), id(5)).unwrap();
        tree.apply_all(&command.operations).unwrap();
        let merged = tree.person(id(4)).unwrap();
        assert_eq!(merged.alive, expected, "{alive:?} {dead:?}");
    }
}
