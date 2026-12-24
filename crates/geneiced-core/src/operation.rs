//! Primitive, reversible changes to a tree.
//!
//! Every change of a tree, in memory and in storage, is expressed as a list of
//! operations. Each operation carries the state it replaces, so that it can be
//! inverted for undo and checked against the current state before it applies.

use crate::event::{CustomEventType, Event, Place};
use crate::id::{FamilyId, PersonId};
use crate::import_warning::ImportWarning;
use crate::note::{Note, Tag};
use crate::person::Person;
use crate::relationship::{Family, ParentSlot};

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
    /// Makes another existing person the root person.
    SetRoot {
        old: PersonId,
        new: PersonId,
    },
    InsertPerson(Person),
    /// Removes a person that belongs to no family and has no event left.
    RemovePerson(Person),
    UpdatePerson {
        old: Person,
        new: Person,
    },
    /// Adds a family, with its parents and no child.
    InsertFamily(Family),
    /// Removes a family that has no child left.
    RemoveFamily(Family),
    /// Changes the parent in one slot of a family, for all its children.
    SetFamilyParent {
        family: FamilyId,
        slot: ParentSlot,
        old: Option<PersonId>,
        new: Option<PersonId>,
    },
    /// Changes the family a person is a child of.
    SetChildFamily {
        child: PersonId,
        old: Option<FamilyId>,
        new: Option<FamilyId>,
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
    /// Adds a warning about a value an import could not read or had to
    /// change. Only an import creates them; undo can restore them.
    InsertImportWarning(ImportWarning),
    /// Removes an import warning: dismissed, or its subject fixed or gone.
    RemoveImportWarning(ImportWarning),
    InsertNote(Note),
    RemoveNote(Note),
    UpdateNote {
        old: Note,
        new: Note,
    },
    InsertTag(Tag),
    /// Removes a tag no note has.
    RemoveTag(Tag),
}

impl Operation {
    /// The operation that cancels this one.
    pub fn inverse(&self) -> Operation {
        match self {
            Operation::RenameTree { old, new } => Operation::RenameTree {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::SetRoot { old, new } => Operation::SetRoot {
                old: *new,
                new: *old,
            },
            Operation::InsertPerson(person) => Operation::RemovePerson(person.clone()),
            Operation::RemovePerson(person) => Operation::InsertPerson(person.clone()),
            Operation::UpdatePerson { old, new } => Operation::UpdatePerson {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::InsertFamily(family) => Operation::RemoveFamily(*family),
            Operation::RemoveFamily(family) => Operation::InsertFamily(*family),
            Operation::SetFamilyParent {
                family,
                slot,
                old,
                new,
            } => Operation::SetFamilyParent {
                family: *family,
                slot: *slot,
                old: *new,
                new: *old,
            },
            Operation::SetChildFamily { child, old, new } => Operation::SetChildFamily {
                child: *child,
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
            Operation::InsertImportWarning(warning) => {
                Operation::RemoveImportWarning(warning.clone())
            }
            Operation::RemoveImportWarning(warning) => {
                Operation::InsertImportWarning(warning.clone())
            }
            Operation::InsertNote(note) => Operation::RemoveNote(note.clone()),
            Operation::RemoveNote(note) => Operation::InsertNote(note.clone()),
            Operation::UpdateNote { old, new } => Operation::UpdateNote {
                old: new.clone(),
                new: old.clone(),
            },
            Operation::InsertTag(tag) => Operation::RemoveTag(tag.clone()),
            Operation::RemoveTag(tag) => Operation::InsertTag(tag.clone()),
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
    use crate::id::{NoteId, PersonId, TagId};

    #[test]
    fn inverse_is_an_involution() {
        let person = Person::new(PersonId::from_raw(1));
        let renamed = Person {
            last_name: "Martin".into(),
            ..person.clone()
        };
        let note = Note {
            id: NoteId::from_raw(1),
            created: 0,
            text: "Text".into(),
            tags: Vec::new(),
        };
        let operations = [
            Operation::RenameTree {
                old: "a".into(),
                new: "b".into(),
            },
            Operation::SetRoot {
                old: PersonId::from_raw(1),
                new: PersonId::from_raw(2),
            },
            Operation::InsertPerson(person.clone()),
            Operation::UpdatePerson {
                old: person,
                new: renamed,
            },
            Operation::InsertFamily(Family::new(FamilyId::from_raw(1))),
            Operation::SetFamilyParent {
                family: FamilyId::from_raw(1),
                slot: ParentSlot::First,
                old: None,
                new: Some(PersonId::from_raw(2)),
            },
            Operation::SetChildFamily {
                child: PersonId::from_raw(1),
                old: None,
                new: Some(FamilyId::from_raw(1)),
            },
            Operation::InsertNote(note.clone()),
            Operation::UpdateNote {
                old: note.clone(),
                new: Note {
                    text: "Edited".into(),
                    ..note
                },
            },
            Operation::InsertTag(Tag {
                id: TagId::from_raw(1),
                name: "Sources".into(),
            }),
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
