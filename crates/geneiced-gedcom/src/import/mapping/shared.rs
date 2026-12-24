//! Events shared by several persons. GEDCOM has no such thing: Geneiced
//! exports them in the record of each person, the others as `ASSO`.

use std::collections::HashMap;

use geneiced_core::{
    Date, Event, EventId, EventKind, EventPlace, ImportSubject, PersonId, PlaceId,
};

use super::Builder;
use crate::import::report::PersonLeftover;

/// What the copies of a shared event have in common.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Copy {
    kind: EventKind,
    date: Date,
    place: Option<PlaceId>,
    description: String,
    source: String,
    /// The person of the record and those it names, in order.
    persons: Vec<PersonId>,
}

impl Copy {
    fn of(event: &Event) -> Self {
        let mut persons: Vec<PersonId> = event.persons().collect();
        persons.sort();
        Self {
            kind: event.kind,
            date: event.date,
            place: match event.place {
                Some(EventPlace::Record(place)) => Some(place),
                Some(EventPlace::FreeText(_)) | None => None,
            },
            description: event.description.clone(),
            source: event.source.clone(),
            persons,
        }
    }
}

impl Builder<'_> {
    /// Joins the copies of an event found in the records of several persons,
    /// each naming the same persons, into one event about all of them.
    pub(super) fn merge_shared_events(&mut self) {
        let mut copies: HashMap<Copy, usize> = HashMap::new();
        let mut replaced: HashMap<EventId, EventId> = HashMap::new();
        let mut kept: Vec<Event> = Vec::with_capacity(self.events.len());
        for event in self.events.drain(..) {
            if event.kind.can_be_linked() && !event.associates.is_empty() {
                let person = event.participants.first();
                let index = *copies.entry(Copy::of(&event)).or_insert(kept.len());
                if let Some(first) = kept.get_mut(index)
                    && !first.participants.contains(person)
                {
                    first.participants = first.participants.with(person);
                    first.associates.retain(|associate| *associate != person);
                    replaced.insert(event.id, first.id);
                    continue;
                }
            }
            kept.push(event);
        }
        self.events = kept;
        if replaced.is_empty() {
            return;
        }
        // The copies have the same date: the warnings of the first say it all.
        self.warnings.retain(|warning| match warning.subject {
            ImportSubject::EventDate(event) => !replaced.contains_key(&event),
            ImportSubject::Picture(_) => true,
        });
        for leftover in self.leftovers.persons.values_mut().flatten() {
            if let PersonLeftover::Event { event, .. } | PersonLeftover::EventMedia { event, .. } =
                leftover
                && let Some(first) = replaced.get(event)
            {
                *event = *first;
            }
        }
    }
}
