//! Typed identifiers of the records of a tree.
//!
//! Identifiers are allocated by [`FamilyTree`](crate::tree::FamilyTree) and are
//! stable for the whole life of a record, so that undoing a deletion restores
//! the record under the same identifier. They are stored as SQLite integers,
//! hence the `i64` representation.

use std::fmt;

macro_rules! entity_id {
    ($(#[$meta:meta])* $name:ident, $label:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(i64);

        impl $name {
            pub const fn from_raw(raw: i64) -> Self {
                Self(raw)
            }

            pub const fn raw(self) -> i64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{} {}", $label, self.0)
            }
        }
    };
}

entity_id!(
    /// Identifies a [`Person`](crate::person::Person).
    PersonId,
    "person"
);
entity_id!(
    /// Identifies an [`Event`](crate::event::Event).
    EventId,
    "event"
);
entity_id!(
    /// Identifies a [`Place`](crate::event::Place).
    PlaceId,
    "place"
);
entity_id!(
    /// Identifies a [`CustomEventType`](crate::event::CustomEventType).
    EventTypeId,
    "event type"
);
entity_id!(
    /// Identifies a [`Family`](crate::relationship::Family).
    FamilyId,
    "family"
);
entity_id!(
    /// Identifies an [`ImportWarning`](crate::import_warning::ImportWarning).
    /// Import warnings are only created by an import, which numbers them:
    /// the tree never allocates these identifiers.
    ImportWarningId,
    "import warning"
);
entity_id!(
    /// Identifies a [`Note`](crate::note::Note).
    NoteId,
    "note"
);
entity_id!(
    /// Identifies a [`Tag`](crate::note::Tag) of the notes.
    TagId,
    "tag"
);

/// Hands out identifiers that were never used in the tree.
///
/// Counters only move forward: an identifier freed by a deletion is never
/// reused during the session, so a redo can always recreate a record under its
/// original identifier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IdAllocator {
    next_person: i64,
    next_event: i64,
    next_place: i64,
    next_event_type: i64,
    next_family: i64,
    next_note: i64,
    next_tag: i64,
}

impl IdAllocator {
    pub(crate) fn new() -> Self {
        Self {
            next_person: 1,
            next_event: 1,
            next_place: 1,
            next_event_type: 1,
            next_family: 1,
            next_note: 1,
            next_tag: 1,
        }
    }

    pub(crate) fn person(&mut self) -> PersonId {
        PersonId(Self::take(&mut self.next_person))
    }

    pub(crate) fn event(&mut self) -> EventId {
        EventId(Self::take(&mut self.next_event))
    }

    pub(crate) fn place(&mut self) -> PlaceId {
        PlaceId(Self::take(&mut self.next_place))
    }

    pub(crate) fn event_type(&mut self) -> EventTypeId {
        EventTypeId(Self::take(&mut self.next_event_type))
    }

    pub(crate) fn family(&mut self) -> FamilyId {
        FamilyId(Self::take(&mut self.next_family))
    }

    pub(crate) fn note(&mut self) -> NoteId {
        NoteId(Self::take(&mut self.next_note))
    }

    pub(crate) fn tag(&mut self) -> TagId {
        TagId(Self::take(&mut self.next_tag))
    }

    pub(crate) fn observe_person(&mut self, id: PersonId) {
        Self::observe(&mut self.next_person, id.0);
    }

    pub(crate) fn observe_event(&mut self, id: EventId) {
        Self::observe(&mut self.next_event, id.0);
    }

    pub(crate) fn observe_place(&mut self, id: PlaceId) {
        Self::observe(&mut self.next_place, id.0);
    }

    pub(crate) fn observe_event_type(&mut self, id: EventTypeId) {
        Self::observe(&mut self.next_event_type, id.0);
    }

    pub(crate) fn observe_family(&mut self, id: FamilyId) {
        Self::observe(&mut self.next_family, id.0);
    }

    pub(crate) fn observe_note(&mut self, id: NoteId) {
        Self::observe(&mut self.next_note, id.0);
    }

    pub(crate) fn observe_tag(&mut self, id: TagId) {
        Self::observe(&mut self.next_tag, id.0);
    }

    fn take(counter: &mut i64) -> i64 {
        let id = *counter;
        *counter = counter.saturating_add(1);
        id
    }

    fn observe(counter: &mut i64, used: i64) {
        if used >= *counter {
            *counter = used.saturating_add(1);
        }
    }
}

/// Hands out new identifiers while a change is planned against a tree. See
/// [`FamilyTree::with_ids`](crate::tree::FamilyTree::with_ids).
#[derive(Debug)]
pub struct Ids<'a>(pub(crate) &'a mut IdAllocator);

impl Ids<'_> {
    pub fn person(&mut self) -> PersonId {
        self.0.person()
    }

    pub fn event(&mut self) -> EventId {
        self.0.event()
    }

    pub fn place(&mut self) -> PlaceId {
        self.0.place()
    }

    pub fn event_type(&mut self) -> EventTypeId {
        self.0.event_type()
    }

    pub fn family(&mut self) -> FamilyId {
        self.0.family()
    }

    pub fn note(&mut self) -> NoteId {
        self.0.note()
    }

    pub fn tag(&mut self) -> TagId {
        self.0.tag()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocator_starts_at_one_and_moves_forward() {
        let mut ids = IdAllocator::new();
        assert_eq!(ids.person(), PersonId(1));
        assert_eq!(ids.person(), PersonId(2));
        assert_eq!(ids.event(), EventId(1));
        assert_eq!(ids.place(), PlaceId(1));
        assert_eq!(ids.event_type(), EventTypeId(1));
        assert_eq!(ids.family(), FamilyId(1));
    }

    #[test]
    fn allocator_skips_observed_identifiers() {
        let mut ids = IdAllocator::new();
        ids.observe_person(PersonId(41));
        ids.observe_person(PersonId(7));
        assert_eq!(ids.person(), PersonId(42));
    }

    #[test]
    fn display_names_the_kind_of_record() {
        assert_eq!(PersonId(3).to_string(), "person 3");
        assert_eq!(EventTypeId(9).to_string(), "event type 9");
        assert_eq!(FamilyId(4).to_string(), "family 4");
    }
}
