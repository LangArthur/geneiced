//! Deleting a person with their ancestors.
//!
//! Deleting a person deletes them and all their ancestors, except the
//! ancestors still linked to the root person through another line (repeated
//! nodes), which are kept. The whole deletion is one command.

use std::collections::{HashSet, VecDeque};

use crate::edit::{EditError, orphan_removals};
use crate::event::Event;
use crate::history::{Command, CommandKind};
use crate::id::PersonId;
use crate::operation::Operation;
use crate::tree::{FamilyTree, ModelError};

/// The persons deleted with `person`, sorted by identifier: themselves and
/// their ancestors that are not reachable from the root person without going
/// through `person`.
pub fn persons_to_delete(tree: &FamilyTree, person: PersonId) -> Result<Vec<PersonId>, EditError> {
    if person == tree.root() {
        return Err(EditError::RootPerson);
    }
    if tree.person(person).is_none() {
        return Err(ModelError::PersonNotFound(person).into());
    }
    // Everyone the root person still reaches once `person` is gone.
    let mut kept: HashSet<PersonId> = HashSet::new();
    let mut queue = VecDeque::from([tree.root()]);
    while let Some(current) = queue.pop_front() {
        if current == person || !kept.insert(current) {
            continue;
        }
        queue.extend(tree.parents(current).iter().map(|(_, parent)| parent));
    }
    let mut deleted: Vec<PersonId> = tree
        .ancestors_and_self(person)
        .into_iter()
        .filter(|id| !kept.contains(id))
        .collect();
    deleted.sort();
    Ok(deleted)
}

/// Plans deleting `person` with their ancestors (see [`persons_to_delete`]).
/// Events involving a deleted person are deleted too, including events
/// shared with a person who stays.
pub fn plan_delete(tree: &FamilyTree, person: PersonId) -> Result<Command, EditError> {
    let deleted = persons_to_delete(tree, person)?;
    let set: HashSet<PersonId> = deleted.iter().copied().collect();
    let mut operations = Vec::new();

    let mut pairs: Vec<_> = tree
        .distinct_pairs()
        .filter(|pair| set.contains(&pair.first()) || set.contains(&pair.second()))
        .collect();
    pairs.sort();
    operations.extend(pairs.into_iter().map(Operation::UnmarkDistinct));

    let mut events: Vec<Event> = tree
        .events()
        .filter(|event| event.participants.iter().any(|id| set.contains(&id)))
        .cloned()
        .collect();
    events.sort_by_key(|event| event.id);
    operations.extend(events.iter().cloned().map(Operation::RemoveEvent));

    for &id in &deleted {
        for (slot, parent) in tree.parents(id).iter() {
            operations.push(Operation::SetParent {
                child: id,
                slot,
                old: Some(parent),
                new: None,
            });
        }
        let mut children: Vec<PersonId> = tree
            .children(id)
            .iter()
            .copied()
            .filter(|child| !set.contains(child))
            .collect();
        children.sort();
        for child in children {
            if let Some(slot) = tree.parents(child).slot_of(id) {
                operations.push(Operation::SetParent {
                    child,
                    slot,
                    old: Some(id),
                    new: None,
                });
            }
        }
    }
    for &id in &deleted {
        if let Some(record) = tree.person(id) {
            operations.push(Operation::RemovePerson(record.clone()));
        }
    }
    operations.extend(orphan_removals(tree, &events, &[]));
    Ok(Command::new(CommandKind::DeletePersons, operations))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{EventKind, EventPlace, Participants, Place};
    use crate::operation::DistinctPair;
    use crate::person::Person;
    use crate::relationship::ParentSlot;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    fn link(child: i64, slot: ParentSlot, parent: i64) -> Operation {
        Operation::SetParent {
            child: id(child),
            slot,
            old: None,
            new: Some(id(parent)),
        }
    }

    /// Root 1; parents 2 and 3; 2's parents 4 and 5; 3's father is 4 too
    /// (pedigree collapse); 5's mother is 6.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        let mut operations = Vec::new();
        for _ in 2..=6 {
            let new = tree.new_person_id();
            operations.push(Operation::InsertPerson(Person::new(new)));
        }
        operations.extend([
            link(1, ParentSlot::First, 2),
            link(1, ParentSlot::Second, 3),
            link(2, ParentSlot::First, 4),
            link(2, ParentSlot::Second, 5),
            link(3, ParentSlot::First, 4),
            link(5, ParentSlot::Second, 6),
        ]);
        tree.apply_all(&operations).unwrap();
        tree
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
                Participants::Couple(id(4), id(5)),
            )
        };
        let birth = Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::Single(id(6)),
        );
        let pair = DistinctPair::new(id(5), id(3)).unwrap();
        tree.apply_all(&[
            Operation::InsertPlace(place.clone()),
            Operation::InsertEvent(shared),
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
        // The marriage with a kept person and the unused place are gone.
        assert_eq!(tree.events().count(), 0);
        assert_eq!(tree.places().count(), 0);
        assert!(tree.distinct_pairs().next().is_none());

        tree.apply_all(&command.inverse().operations).unwrap();
        let after = tree.to_parts();
        assert_eq!(after.persons, before.persons);
        assert_eq!(after.parent_links, before.parent_links);
        assert_eq!(after.events, before.events);
        assert_eq!(after.places, before.places);
        assert_eq!(after.distinct_pairs, before.distinct_pairs);
    }
}
