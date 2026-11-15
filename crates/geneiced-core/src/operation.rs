//! Primitive, reversible changes to a tree.
//!
//! Every change of a tree, in memory and in storage, is expressed as a list of
//! operations. Each operation carries the state it replaces, so that it can be
//! inverted for undo and checked against the current state before it applies.

use crate::event::{CustomEventType, Event, Place};
use crate::id::PersonId;
use crate::person::Person;
use crate::relationship::ParentSlot;

/// Two different persons, in a canonical order so that a pair has a single
/// representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DistinctPair {
    first: PersonId,
    second: PersonId,
}

impl DistinctPair {
    /// The pair of `a` and `b`, or `None` when they are the same person.
    pub fn new(a: PersonId, b: PersonId) -> Option<Self> {
        match a.cmp(&b) {
            std::cmp::Ordering::Less => Some(Self {
                first: a,
                second: b,
            }),
            std::cmp::Ordering::Greater => Some(Self {
                first: b,
                second: a,
            }),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// The person with the smaller identifier.
    pub fn first(self) -> PersonId {
        self.first
    }

    pub fn second(self) -> PersonId {
        self.second
    }

    pub fn contains(self, person: PersonId) -> bool {
        self.first == person || self.second == person
    }

    /// The other person of the pair, when `person` belongs to it.
    pub fn other(self, person: PersonId) -> Option<PersonId> {
        if self.first == person {
            Some(self.second)
        } else if self.second == person {
            Some(self.first)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    RenameTree {
        old: String,
        new: String,
    },
    InsertPerson(Person),
    /// Removes a person that has no parent link and no event left.
    RemovePerson(Person),
    UpdatePerson {
        old: Person,
        new: Person,
    },
    SetParent {
        child: PersonId,
        slot: ParentSlot,
        old: Option<PersonId>,
        new: Option<PersonId>,
    },
    InsertEvent(Event),
    RemoveEvent(Event),
    UpdateEvent {
        old: Event,
        new: Event,
    },
    InsertPlace(Place),
    /// Removes a place no event refers to.
    RemovePlace(Place),
    UpdatePlace {
        old: Place,
        new: Place,
    },
    InsertEventType(CustomEventType),
    /// Removes an event type no event uses.
    RemoveEventType(CustomEventType),
    UpdateEventType {
        old: CustomEventType,
        new: CustomEventType,
    },
    /// Records that two persons are not the same person, so that they are no
    /// longer suspected duplicates.
    MarkDistinct(DistinctPair),
    /// Forgets that two persons were marked as distinct.
    UnmarkDistinct(DistinctPair),
}

impl Operation {
    /// The operation that cancels this one.
    pub fn inverse(&self) -> Operation {
        match self {
            Operation::RenameTree { old, new } => Operation::RenameTree {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::InsertPerson(person) => Operation::RemovePerson(person.clone()),
            Operation::RemovePerson(person) => Operation::InsertPerson(person.clone()),
            Operation::UpdatePerson { old, new } => Operation::UpdatePerson {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::SetParent {
                child,
                slot,
                old,
                new,
            } => Operation::SetParent {
                child: *child,
                slot: *slot,
                old: *new,
                new: *old,
            },
            Operation::InsertEvent(event) => Operation::RemoveEvent(event.clone()),
            Operation::RemoveEvent(event) => Operation::InsertEvent(event.clone()),
            Operation::UpdateEvent { old, new } => Operation::UpdateEvent {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::InsertPlace(place) => Operation::RemovePlace(place.clone()),
            Operation::RemovePlace(place) => Operation::InsertPlace(place.clone()),
            Operation::UpdatePlace { old, new } => Operation::UpdatePlace {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::InsertEventType(event_type) => {
                Operation::RemoveEventType(event_type.clone())
            }
            Operation::RemoveEventType(event_type) => {
                Operation::InsertEventType(event_type.clone())
            }
            Operation::UpdateEventType { old, new } => Operation::UpdateEventType {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::MarkDistinct(pair) => Operation::UnmarkDistinct(*pair),
            Operation::UnmarkDistinct(pair) => Operation::MarkDistinct(*pair),
        }
    }
}

/// Inverts a sequence of operations: inverse operations in reverse order.
pub fn invert_all(operations: &[Operation]) -> Vec<Operation> {
    operations.iter().rev().map(Operation::inverse).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::PersonId;

    #[test]
    fn inverse_is_an_involution() {
        let person = Person::new(PersonId::from_raw(1));
        let renamed = Person {
            last_name: "Martin".into(),
            ..person.clone()
        };
        let operations = [
            Operation::RenameTree {
                old: "a".into(),
                new: "b".into(),
            },
            Operation::InsertPerson(person.clone()),
            Operation::UpdatePerson {
                old: person,
                new: renamed,
            },
            Operation::SetParent {
                child: PersonId::from_raw(1),
                slot: ParentSlot::First,
                old: None,
                new: Some(PersonId::from_raw(2)),
            },
        ];
        for operation in &operations {
            assert_ne!(&operation.inverse(), operation);
            assert_eq!(&operation.inverse().inverse(), operation);
        }
    }

    #[test]
    fn distinct_pairs_are_canonical() {
        let (a, b) = (PersonId::from_raw(4), PersonId::from_raw(2));
        let pair = DistinctPair::new(a, b).unwrap();
        assert_eq!(Some(pair), DistinctPair::new(b, a));
        assert_eq!((pair.first(), pair.second()), (b, a));
        assert_eq!(pair.other(a), Some(b));
        assert_eq!(pair.other(PersonId::from_raw(9)), None);
        assert!(DistinctPair::new(a, a).is_none());
        let operation = Operation::MarkDistinct(pair);
        assert_eq!(operation.inverse(), Operation::UnmarkDistinct(pair));
        assert_eq!(operation.inverse().inverse(), operation);
    }

    #[test]
    fn invert_all_reverses_the_order() {
        let a = Person::new(PersonId::from_raw(1));
        let b = Person::new(PersonId::from_raw(2));
        let inverted = invert_all(&[
            Operation::InsertPerson(a.clone()),
            Operation::InsertPerson(b.clone()),
        ]);
        assert_eq!(
            inverted,
            [Operation::RemovePerson(b), Operation::RemovePerson(a)]
        );
    }
}
