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

    /// The largest number of persons an event of this kind is about: the
    /// person concerned for a birth or a death, the two partners of a
    /// marriage, any number for the kinds whose other persons can be linked
    /// ([`can_be_linked`](Self::can_be_linked)). Any number of other persons
    /// can be present ([`Event::associates`]).
    pub fn max_participants(self) -> usize {
        match self {
            EventKind::Birth | EventKind::Death => 1,
            EventKind::Marriage => 2,
            EventKind::Baptism | EventKind::Custom(_) => usize::MAX,
        }
    }

    /// Whether the persons an event of this kind is about are a person and
    /// their partner: a marriage.
    pub fn has_partner(self) -> bool {
        self == EventKind::Marriage
    }

    /// Whether the other persons of an event of this kind can be linked to
    /// it (a baptism, a custom event): the event becomes part of their life
    /// too, so that editing it from the card of any of its persons changes
    /// it for all of them.
    pub fn can_be_linked(self) -> bool {
        matches!(self, EventKind::Baptism | EventKind::Custom(_))
    }

    /// Whether an event of this kind can be about `count` persons.
    pub fn allows_participants(self, count: usize) -> bool {
        (1..=self.max_participants()).contains(&count)
    }
}

/// How a marriage was celebrated, when this is known. A civil and a
/// religious ceremony of the same couple are two marriages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ceremony {
    Civil,
    Religious,
}

impl Ceremony {
    pub const ALL: [Ceremony; 2] = [Ceremony::Civil, Ceremony::Religious];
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

/// The persons an event is about, in order: the person it was created
/// from comes first, then the partner of a marriage or the persons linked to
/// a baptism or a custom event, in the order they were linked. Never empty,
/// and each person appears once (checked by the tree). The event is part of
/// the life of each of them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Participants(Vec<PersonId>);

impl Participants {
    pub fn single(person: PersonId) -> Self {
        Self(vec![person])
    }

    pub fn couple(first: PersonId, second: PersonId) -> Self {
        Self(vec![first, second])
    }

    /// The given persons, in order, or `None` when there is none.
    pub fn new(persons: Vec<PersonId>) -> Option<Self> {
        (!persons.is_empty()).then_some(Self(persons))
    }

    /// The first person, the one the event was created from.
    pub fn first(&self) -> PersonId {
        self.0[0]
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Always `false`: an event involves at least one person.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_slice(&self) -> &[PersonId] {
        &self.0
    }

    pub fn contains(&self, person: PersonId) -> bool {
        self.0.contains(&person)
    }

    /// Whether `person` is the only person involved.
    pub fn is_only(&self, person: PersonId) -> bool {
        self.0 == [person]
    }

    /// Whether both are about the same persons, in any order.
    pub fn same_persons(&self, other: &Participants) -> bool {
        self.len() == other.len() && self.iter().all(|person| other.contains(person))
    }

    /// Whether some person appears twice.
    pub fn has_duplicates(&self) -> bool {
        self.0
            .iter()
            .enumerate()
            .any(|(index, person)| self.0[..index].contains(person))
    }

    pub fn iter(&self) -> impl Iterator<Item = PersonId> + '_ {
        self.0.iter().copied()
    }

    /// The persons other than `person`, in order.
    pub fn others(&self, person: PersonId) -> impl Iterator<Item = PersonId> + '_ {
        self.iter().filter(move |id| *id != person)
    }

    /// The participants with `from` replaced by `to`, each person kept once
    /// (at their first place).
    pub fn replaced(&self, from: PersonId, to: PersonId) -> Self {
        let mut persons: Vec<PersonId> = Vec::with_capacity(self.0.len());
        for id in self.iter().map(|id| if id == from { to } else { id }) {
            if !persons.contains(&id) {
                persons.push(id);
            }
        }
        Self(persons)
    }

    /// The participants with `person` added after the others, unless they
    /// already are one of them.
    pub fn with(&self, person: PersonId) -> Self {
        let mut persons = self.0.clone();
        if !persons.contains(&person) {
            persons.push(person);
        }
        Self(persons)
    }

    /// The participants without the persons `removed` matches, or `None`
    /// when nobody is left.
    pub fn without(&self, removed: impl Fn(PersonId) -> bool) -> Option<Self> {
        Self::new(self.iter().filter(|id| !removed(*id)).collect())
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
    /// For a marriage, whether it was civil or religious, when known; always
    /// `None` for the other kinds (checked by the tree).
    pub ceremony: Option<Ceremony>,
    pub participants: Participants,
    /// The other persons of the event, in the order they were added: those
    /// who were present (witnesses, godparents, a declarant...), whose role
    /// is not recorded. The event is not part of their own life; linking one
    /// of them to a baptism or a custom event makes them a participant. Each
    /// person appears once and is not one of the participants (checked by
    /// the tree).
    pub associates: Vec<PersonId>,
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
            ceremony: None,
            participants,
            associates: Vec::new(),
        }
    }

    /// Whether the ceremony suits the kind: only a marriage has one.
    pub fn ceremony_is_valid(&self) -> bool {
        self.ceremony.is_none() || self.kind == EventKind::Marriage
    }

    /// Whether `other` is another copy of this event: of the same kind, with
    /// the same known date, about the same persons. Undated events are never
    /// copies of each other.
    pub fn is_duplicate_of(&self, other: &Event) -> bool {
        self.id != other.id
            && self.kind == other.kind
            && !self.date.is_unknown()
            && self.date == other.date
            && self.participants.same_persons(&other.participants)
    }

    /// Takes in the details of `other`, a copy of this event: the place and
    /// ceremony this event leaves empty come from it, its description and
    /// source are joined to this event's when they differ, and its other
    /// persons are added after this event's.
    pub fn absorb(&mut self, other: &Event) {
        if self.place.is_none() {
            self.place = other.place.clone();
        }
        if self.ceremony.is_none() {
            self.ceremony = other.ceremony;
        }
        join_text(&mut self.description, &other.description);
        join_text(&mut self.source, &other.source);
        for person in &other.associates {
            if !self.involves(*person) {
                self.associates.push(*person);
            }
        }
    }

    /// Whether `person` is one of the persons the event is about or one of
    /// its other persons.
    pub fn involves(&self, person: PersonId) -> bool {
        self.participants.contains(person) || self.associates.contains(&person)
    }

    /// The participants, then the other persons.
    pub fn persons(&self) -> impl Iterator<Item = PersonId> + '_ {
        self.participants
            .iter()
            .chain(self.associates.iter().copied())
    }

    /// Whether the other persons are distinct and none of them is a
    /// participant.
    pub fn associates_are_valid(&self) -> bool {
        self.associates.iter().enumerate().all(|(index, person)| {
            !self.participants.contains(*person) && !self.associates[..index].contains(person)
        })
    }

    /// Gives `person`'s place among the other persons to `survivor`, and
    /// leaves out the other persons who are participants or listed twice.
    pub fn replace_associate(&mut self, person: PersonId, survivor: PersonId) {
        let mut associates = Vec::with_capacity(self.associates.len());
        for id in self.associates.iter().copied() {
            let id = if id == person { survivor } else { id };
            if !self.participants.contains(id) && !associates.contains(&id) {
                associates.push(id);
            }
        }
        self.associates = associates;
    }
}

/// Adds `other` on a new line of `text`, unless `text` already holds it.
fn join_text(text: &mut String, other: &str) {
    let other = other.trim();
    if other.is_empty() || text.contains(other) {
        return;
    }
    if text.trim().is_empty() {
        *text = other.to_owned();
    } else {
        text.push('\n');
        text.push_str(other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_have_the_same_kind_known_date_and_persons() {
        let (a, b, c) = (
            PersonId::from_raw(1),
            PersonId::from_raw(2),
            PersonId::from_raw(3),
        );
        let marriage = |id: i64, date: &str, participants: Participants| Event {
            date: date.parse().unwrap(),
            ..Event::new(EventId::from_raw(id), EventKind::Marriage, participants)
        };
        let first = marriage(1, "ABT 1850", Participants::couple(a, b));
        assert!(marriage(2, "ABT 1850", Participants::couple(b, a)).is_duplicate_of(&first));
        assert!(
            !first.is_duplicate_of(&first),
            "an event is not its own copy"
        );
        assert!(!marriage(2, "1850", Participants::couple(a, b)).is_duplicate_of(&first));
        assert!(!marriage(2, "ABT 1850", Participants::couple(a, c)).is_duplicate_of(&first));
        assert!(!marriage(2, "ABT 1850", Participants::single(a)).is_duplicate_of(&first));
        let baptism = Event {
            kind: EventKind::Baptism,
            ..marriage(2, "ABT 1850", Participants::couple(a, b))
        };
        assert!(!baptism.is_duplicate_of(&first));
        let undated = |id| {
            Event::new(
                EventId::from_raw(id),
                EventKind::Marriage,
                Participants::single(a),
            )
        };
        assert!(!undated(2).is_duplicate_of(&undated(1)));
    }

    #[test]
    fn a_copy_fills_the_blanks_and_joins_the_texts() {
        let (a, b, c) = (
            PersonId::from_raw(1),
            PersonId::from_raw(2),
            PersonId::from_raw(3),
        );
        let mut kept = Event {
            description: "Civil wedding".into(),
            associates: vec![b],
            ..Event::new(
                EventId::from_raw(1),
                EventKind::Marriage,
                Participants::single(a),
            )
        };
        let copy = Event {
            place: Some(EventPlace::FreeText("Lyon".into())),
            ceremony: Some(Ceremony::Civil),
            description: "Two witnesses".into(),
            source: "  Register 12 ".into(),
            associates: vec![c, b, a],
            ..Event::new(
                EventId::from_raw(2),
                EventKind::Marriage,
                Participants::single(a),
            )
        };
        kept.absorb(&copy);
        assert_eq!(kept.place, Some(EventPlace::FreeText("Lyon".into())));
        assert_eq!(kept.ceremony, Some(Ceremony::Civil));
        assert_eq!(kept.description, "Civil wedding\nTwo witnesses");
        assert_eq!(kept.source, "Register 12");
        assert_eq!(kept.associates, [b, c]);
        assert!(kept.associates_are_valid());

        // Its own values win, and a text already there is not repeated.
        let other = Event {
            place: Some(EventPlace::FreeText("Paris".into())),
            ceremony: Some(Ceremony::Religious),
            description: "Two witnesses".into(),
            ..copy.clone()
        };
        kept.absorb(&other);
        assert_eq!(kept.place, Some(EventPlace::FreeText("Lyon".into())));
        assert_eq!(kept.ceremony, Some(Ceremony::Civil));
        assert_eq!(kept.description, "Civil wedding\nTwo witnesses");
    }

    #[test]
    fn participants_list_every_person_once() {
        let a = PersonId::from_raw(1);
        let b = PersonId::from_raw(2);
        assert_eq!(Participants::single(a).iter().collect::<Vec<_>>(), [a]);
        let couple = Participants::couple(a, b);
        assert_eq!(couple.iter().collect::<Vec<_>>(), [a, b]);
        assert!(couple.contains(b));
        assert!(!Participants::single(a).contains(b));
        assert!(Participants::single(a).is_only(a));
        assert!(!couple.is_only(a));
        assert_eq!(couple.first(), a);
        assert_eq!(couple.others(a).collect::<Vec<_>>(), [b]);
        assert_eq!(Participants::new(Vec::new()), None);
        assert!(Participants::couple(a, a).has_duplicates());
        assert!(!couple.has_duplicates());
    }

    #[test]
    fn participants_are_replaced_and_removed() {
        let (a, b, c) = (
            PersonId::from_raw(1),
            PersonId::from_raw(2),
            PersonId::from_raw(3),
        );
        let group = Participants::new(vec![a, b, c]).unwrap();
        assert_eq!(group.replaced(b, c).as_slice(), [a, c]);
        assert_eq!(group.replaced(b, PersonId::from_raw(9)).len(), 3);
        assert_eq!(group.without(|id| id == a).unwrap().as_slice(), [b, c]);
        assert_eq!(group.without(|_| true), None);
        let d = PersonId::from_raw(4);
        assert_eq!(group.with(d).as_slice(), [a, b, c, d]);
        assert_eq!(group.with(b), group);
    }

    #[test]
    fn kinds_limit_their_persons() {
        let custom = EventKind::Custom(EventTypeId::from_raw(1));
        assert!(EventKind::Birth.is_unique_per_person());
        assert!(EventKind::Death.is_unique_per_person());
        assert!(!EventKind::Marriage.is_unique_per_person());
        assert!(!custom.is_unique_per_person());
        for kind in [EventKind::Birth, EventKind::Death] {
            assert!(kind.allows_participants(1));
            assert!(!kind.allows_participants(2));
            assert!(!kind.allows_participants(0));
            assert!(!kind.has_partner());
            assert!(!kind.can_be_linked());
        }
        assert!(EventKind::Marriage.allows_participants(1));
        assert!(EventKind::Marriage.allows_participants(2));
        assert!(!EventKind::Marriage.allows_participants(3));
        assert!(EventKind::Marriage.has_partner());
        assert!(!EventKind::Marriage.can_be_linked());
        for kind in [EventKind::Baptism, custom] {
            assert!(kind.allows_participants(1));
            assert!(kind.allows_participants(12));
            assert!(!kind.allows_participants(0));
            assert!(!kind.has_partner());
            assert!(kind.can_be_linked());
        }
    }

    #[test]
    fn only_marriages_have_a_ceremony() {
        let mut event = Event::new(
            EventId::from_raw(1),
            EventKind::Marriage,
            Participants::single(PersonId::from_raw(1)),
        );
        assert!(event.ceremony_is_valid());
        event.ceremony = Some(Ceremony::Religious);
        assert!(event.ceremony_is_valid());
        event.kind = EventKind::Baptism;
        assert!(!event.ceremony_is_valid());
        event.ceremony = None;
        assert!(event.ceremony_is_valid());
    }

    #[test]
    fn other_persons_are_distinct_from_the_participants() {
        let (a, b, c, d) = (
            PersonId::from_raw(1),
            PersonId::from_raw(2),
            PersonId::from_raw(3),
            PersonId::from_raw(4),
        );
        let mut event = Event::new(
            EventId::from_raw(1),
            EventKind::Baptism,
            Participants::single(a),
        );
        assert!(event.associates_are_valid());
        event.associates = vec![b, c];
        assert!(event.associates_are_valid());
        assert!(event.involves(a) && event.involves(c) && !event.involves(d));
        assert_eq!(event.persons().collect::<Vec<_>>(), [a, b, c]);
        event.associates = vec![b, b];
        assert!(!event.associates_are_valid());
        event.associates = vec![b, a];
        assert!(!event.associates_are_valid());

        event.associates = vec![b, c, d];
        event.replace_associate(c, d);
        assert_eq!(event.associates, [b, d]);
        event.replace_associate(b, a);
        assert_eq!(event.associates, [d]);
        let other = PersonId::from_raw(9);
        event.replace_associate(d, other);
        assert_eq!(event.associates, [other]);
    }
}
