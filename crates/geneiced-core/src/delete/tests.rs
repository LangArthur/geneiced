use super::*;
use crate::event::{EventKind, EventPlace, Participants, Place};
use crate::operation::DistinctPair;
use crate::person::Person;
use crate::relationship::{Family, ParentSlot, Parents};

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

/// Root 1; parents 2 and 3; 2's parents 4 and 5; 3's father is 4 too
/// (pedigree collapse); 5's mother is 6.
fn tree() -> FamilyTree {
    let mut tree = FamilyTree::new("Test", Person::new(id(0)));
    for _ in 2..=6 {
        let new = tree.new_person_id();
        tree.apply(&Operation::InsertPerson(Person::new(new)))
            .unwrap();
    }
    for (child, slot, parent) in [
        (1, ParentSlot::First, 2),
        (1, ParentSlot::Second, 3),
        (2, ParentSlot::First, 4),
        (2, ParentSlot::Second, 5),
        (3, ParentSlot::First, 4),
        (5, ParentSlot::Second, 6),
    ] {
        tree.link_parent(id(child), slot, id(parent)).unwrap();
    }
    tree
}

/// Adds person `raw` as a child of `parents`, in a family of their own or
/// the family of the couple.
fn add_child(tree: &mut FamilyTree, raw: i64, parents: Parents) {
    let family = crate::families::family_of_couple(tree, &parents);
    let mut operations = vec![Operation::InsertPerson(Person::new(id(raw)))];
    let family = match family {
        Some(family) => family,
        None => {
            let family = Family {
                id: tree.new_family_id(),
                parents,
            };
            operations.push(Operation::InsertFamily(family));
            family.id
        }
    };
    operations.push(Operation::SetChildFamily {
        child: id(raw),
        old: None,
        new: Some(family),
    });
    tree.apply_all(&operations).unwrap();
}

fn couple(first: i64, second: Option<i64>) -> Parents {
    Parents {
        first: Some(id(first)),
        second: second.map(id),
    }
}

#[test]
fn ancestors_linked_through_another_line_are_kept() {
    let tree = tree();
    assert_eq!(
        persons_to_delete(&tree, id(2)).unwrap(),
        [id(2), id(5), id(6)]
    );
    assert_eq!(persons_to_delete(&tree, id(3)).unwrap(), [id(3)]);
    assert_eq!(persons_to_delete(&tree, id(4)).unwrap(), [id(4)]);
    assert_eq!(persons_to_delete(&tree, id(1)), Err(EditError::RootPerson));
    assert_eq!(
        persons_to_delete(&tree, id(42)),
        Err(EditError::Model(ModelError::PersonNotFound(id(42))))
    );
}

#[test]
fn persons_hanging_only_from_the_deleted_person_go_with_them() {
    let mut tree = tree();
    // 7 is a sibling of 5 (child of 6), 8 a child of 7.
    add_child(
        &mut tree,
        7,
        Parents {
            first: None,
            second: Some(id(6)),
        },
    );
    add_child(&mut tree, 8, couple(7, None));
    // 9 is a sibling of the root person, who stays.
    add_child(&mut tree, 9, couple(2, Some(3)));
    assert_eq!(
        persons_to_delete(&tree, id(5)).unwrap(),
        [id(5), id(6), id(7), id(8)]
    );
    // Deleting the father keeps the root's sibling, linked through the
    // mother.
    assert!(!persons_to_delete(&tree, id(2)).unwrap().contains(&id(9)));
    // Deleting a sibling deletes their descendants.
    assert_eq!(persons_to_delete(&tree, id(7)).unwrap(), [id(7), id(8)]);
}

#[test]
fn outside_persons_are_deleted_alone() {
    let mut tree = tree();
    tree.apply(&Operation::InsertPerson(Person::new(id(10))))
        .unwrap();
    add_child(&mut tree, 11, couple(10, None));
    assert_eq!(persons_to_delete(&tree, id(10)).unwrap(), [id(10)]);
    let command = plan_delete(&tree, id(10)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert!(tree.person(id(11)).is_some());
    // Their family had a single child left without parents: it is gone.
    assert_eq!(tree.family_of(id(11)), None);
}

#[test]
fn deleting_a_child_removes_the_family_of_a_childless_couple() {
    let mut tree = tree();
    // The root's child 7, with a partner 8 who is linked only through them.
    tree.apply(&Operation::InsertPerson(Person::new(id(8))))
        .unwrap();
    add_child(&mut tree, 7, couple(1, Some(8)));
    assert_eq!(persons_to_delete(&tree, id(7)).unwrap(), [id(7), id(8)]);
    let families = tree.family_count();
    let command = plan_delete(&tree, id(7)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.family_count(), families - 1);
    assert!(tree.families_as_parent(id(1)).is_empty());
}

#[test]
fn deletion_is_one_undoable_command() {
    let mut tree = tree();
    let place = Place {
        id: tree.new_place_id(),
        name: "Lyon".into(),
    };
    let shared = Event {
        place: Some(EventPlace::Record(place.id)),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Marriage,
            Participants::couple(id(4), id(5)),
        )
    };
    let birth = Event {
        place: Some(EventPlace::FreeText("At sea".into())),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(id(6)),
        )
    };
    let pair = DistinctPair::new(id(5), id(3)).unwrap();
    tree.apply_all(&[
        Operation::InsertPlace(place.clone()),
        Operation::InsertEvent(shared.clone()),
        Operation::InsertEvent(birth),
        Operation::MarkDistinct(pair),
    ])
    .unwrap();
    let before = tree.to_parts();

    let command = plan_delete(&tree, id(2)).unwrap();
    assert_eq!(command.kind, CommandKind::DeletePersons);
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.person_count(), 3);
    assert!(tree.person(id(4)).is_some());
    assert!(tree.parents(id(1)).first.is_none());
    assert_eq!(tree.children(id(4)), [id(3)]);
    // The person who stays keeps the marriage, and its place.
    let events: Vec<&Event> = tree.events().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].participants, Participants::single(id(4)));
    assert_eq!(tree.places().count(), 1);
    assert!(tree.distinct_pairs().next().is_none());
    // The couple 4 and 5 lost their only child: their family is gone.
    assert_eq!(tree.families_as_parent(id(4)).len(), 1);

    tree.apply_all(&command.inverse().operations).unwrap();
    let after = tree.to_parts();
    assert_eq!(after.persons, before.persons);
    assert_eq!(after.families, before.families);
    assert_eq!(after.family_children, before.family_children);
    assert_eq!(after.events, before.events);
    assert_eq!(after.places, before.places);
    assert_eq!(after.distinct_pairs, before.distinct_pairs);
}

#[test]
fn events_left_without_anybody_are_deleted_with_their_unused_records() {
    let mut tree = tree();
    let place = Place {
        id: tree.new_place_id(),
        name: "Lyon".into(),
    };
    let birth = Event {
        place: Some(EventPlace::Record(place.id)),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(id(6)),
        )
    };
    tree.apply_all(&[Operation::InsertPlace(place), Operation::InsertEvent(birth)])
        .unwrap();
    let command = plan_delete(&tree, id(5)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.events().count(), 0);
    assert_eq!(tree.places().count(), 0);
}

#[test]
fn deleted_persons_leave_the_events_they_were_present_at() {
    let mut tree = tree();
    // The root person's baptism with 5 and 4 present; 6's birth with the
    // root person present.
    let baptism = Event {
        associates: vec![id(5), id(4)],
        ..Event::new(
            tree.new_event_id(),
            EventKind::Baptism,
            Participants::single(id(1)),
        )
    };
    let birth = Event {
        associates: vec![id(1)],
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(id(6)),
        )
    };
    tree.apply_all(&[
        Operation::InsertEvent(baptism.clone()),
        Operation::InsertEvent(birth.clone()),
    ])
    .unwrap();
    // 5 and 6 are deleted; 4 stays, linked through 3.
    let command = plan_delete(&tree, id(5)).unwrap();
    tree.apply_all(&command.operations).unwrap();
    assert_eq!(tree.event(baptism.id).unwrap().associates, [id(4)]);
    assert!(tree.event(birth.id).is_none());
    assert!(tree.events_with_associate(id(1)).is_empty());
    for operation in command.operations.iter().rev() {
        tree.apply(&operation.inverse()).unwrap();
    }
    assert_eq!(tree.event(baptism.id), Some(&baptism));
    assert_eq!(tree.event(birth.id), Some(&birth));
}
