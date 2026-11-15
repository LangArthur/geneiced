//! Events (birth, marriage, custom facts...) and places they refer to.

use crate::date::Date;
use crate::id::{EventId, EventTypeId, PersonId, PlaceId};

/// The type of an event. Ordered as listed: built-in types first, then
/// custom types by identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    Birth,
    Baptism,
    Marriage,
    Death,
    /// A type created by the user, reusable within the tree.
    Custom(EventTypeId),
}

impl EventKind {
    /// The built-in types, in display order.
    pub const BUILT_IN: [EventKind; 4] = [
        EventKind::Birth,
        EventKind::Baptism,
        EventKind::Marriage,
        EventKind::Death,
    ];

    /// Whether a person can have at most one event of this kind.
    pub fn is_unique_per_person(self) -> bool {
        matches!(self, EventKind::Birth | EventKind::Death)
    }

    /// Whether an event of this kind can be shared by two partners.
    pub fn allows_couple(self) -> bool {
        matches!(self, EventKind::Marriage | EventKind::Custom(_))
    }
}

/// An event type created by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomEventType {
    pub id: EventTypeId,
    pub name: String,
}

/// A reusable place record, shared by the events of a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub id: PlaceId,
    pub name: String,
}

/// Where an event happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventPlace {
    /// A place record of the tree.
    Record(PlaceId),
    /// A one-off place, not worth a record (for example "at sea").
    FreeText(String),
}

/// The persons an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Participants {
    Single(PersonId),
    /// Two partners. A shared event is stored once for both.
    Couple(PersonId, PersonId),
}

impl Participants {
    pub fn contains(self, person: PersonId) -> bool {
        match self {
            Participants::Single(id) => id == person,
            Participants::Couple(a, b) => a == person || b == person,
        }
    }

    pub fn iter(self) -> impl Iterator<Item = PersonId> {
        let (first, second) = match self {
            Participants::Single(id) => (id, None),
            Participants::Couple(a, b) => (a, Some(b)),
        };
        std::iter::once(first).chain(second)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: EventId,
    pub kind: EventKind,
    pub date: Date,
    pub place: Option<EventPlace>,
    pub description: String,
    /// Free-text source; the user decides how precise it is.
    pub source: String,
    pub participants: Participants,
}

impl Event {
    pub fn new(id: EventId, kind: EventKind, participants: Participants) -> Self {
        Self {
            id,
            kind,
            date: Date::Unknown,
            place: None,
            description: String::new(),
            source: String::new(),
            participants,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn participants_list_every_person_once() {
        let a = PersonId::from_raw(1);
        let b = PersonId::from_raw(2);
        assert_eq!(Participants::Single(a).iter().collect::<Vec<_>>(), [a]);
        assert_eq!(
            Participants::Couple(a, b).iter().collect::<Vec<_>>(),
            [a, b]
        );
        assert!(Participants::Couple(a, b).contains(b));
        assert!(!Participants::Single(a).contains(b));
    }

    #[test]
    fn only_some_kinds_are_unique_or_shared() {
        let custom = EventKind::Custom(EventTypeId::from_raw(1));
        assert!(EventKind::Birth.is_unique_per_person());
        assert!(EventKind::Death.is_unique_per_person());
        assert!(!EventKind::Marriage.is_unique_per_person());
        assert!(!custom.is_unique_per_person());
        assert!(EventKind::Marriage.allows_couple());
        assert!(custom.allows_couple());
        assert!(!EventKind::Birth.allows_couple());
        assert!(!EventKind::Baptism.allows_couple());
    }
}
