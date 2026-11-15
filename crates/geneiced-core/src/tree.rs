//! The in-memory family tree and the invariants it enforces.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

use crate::date::compare_chronologically;
use crate::event::{CustomEventType, Event, EventKind, EventPlace, Participants, Place};
use crate::id::{EventId, EventTypeId, IdAllocator, Ids, PersonId, PlaceId};
use crate::operation::{DistinctPair, Operation};
use crate::person::Person;
use crate::relationship::{ParentSlot, Parents};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    #[error("{0} does not exist")]
    PersonNotFound(PersonId),
    #[error("{0} does not exist")]
    EventNotFound(EventId),
    #[error("{0} does not exist")]
    PlaceNotFound(PlaceId),
    #[error("{0} does not exist")]
    EventTypeNotFound(EventTypeId),
    #[error("{0} already exists")]
    PersonExists(PersonId),
    #[error("{0} already exists")]
    EventExists(EventId),
    #[error("{0} already exists")]
    PlaceExists(PlaceId),
    #[error("{0} already exists")]
    EventTypeExists(EventTypeId),
    #[error("the tree has no root person")]
    MissingRoot,
    #[error("the root person cannot be removed")]
    RootPersonRemoval,
    #[error("{0} still has parent links, events or distinct marks")]
    PersonStillLinked(PersonId),
    #[error("{0} is still used by an event")]
    PlaceInUse(PlaceId),
    #[error("{0} is still used by an event")]
    EventTypeInUse(EventTypeId),
    #[error("{parent} cannot be a parent of {child}: a person can never be their own ancestor")]
    Cycle { child: PersonId, parent: PersonId },
    #[error("{parent} is already a parent of {child}")]
    DuplicateParent { child: PersonId, parent: PersonId },
    #[error("{person} already has a {kind:?} event")]
    DuplicateUniqueEvent { person: PersonId, kind: EventKind },
    #[error("{0} has invalid participants for its kind")]
    InvalidParticipants(EventId),
    #[error("the operation does not match the current state of the tree ({0})")]
    Stale(&'static str),
}

/// Raw content of a tree, as read from storage. See [`FamilyTree::from_parts`].
#[derive(Debug, Clone, Default)]
pub struct TreeParts {
    pub name: String,
    pub root: Option<PersonId>,
    pub persons: Vec<Person>,
    /// `(child, slot, parent)` triples.
    pub parent_links: Vec<(PersonId, ParentSlot, PersonId)>,
    pub events: Vec<Event>,
    pub places: Vec<Place>,
    pub event_types: Vec<CustomEventType>,
    /// Pairs of persons marked as not being the same person.
    pub distinct_pairs: Vec<DistinctPair>,
}

/// A family tree: the root person and their ancestors, with events, places
/// and custom event types.
///
/// The tree only changes through [`Operation`]s, which are validated before
/// they apply. It guarantees that:
/// - every reference points to an existing record;
/// - nobody is their own ancestor;
/// - a person has at most two distinct parents, and at most one birth and one
///   death event;
/// - the root person always exists.
#[derive(Debug, Clone)]
pub struct FamilyTree {
    name: String,
    root: PersonId,
    persons: HashMap<PersonId, Person>,
    parents: HashMap<PersonId, Parents>,
    children: HashMap<PersonId, Vec<PersonId>>,
    events: HashMap<EventId, Event>,
    events_by_person: HashMap<PersonId, Vec<EventId>>,
    places: HashMap<PlaceId, Place>,
    event_types: HashMap<EventTypeId, CustomEventType>,
    distinct: HashSet<DistinctPair>,
    ids: IdAllocator,
}

impl FamilyTree {
    /// Creates a tree holding only its root person, with identifier 1.
    pub fn new(name: impl Into<String>, root: Person) -> Self {
        let mut ids = IdAllocator::new();
        let root_id = ids.person();
        let root = Person {
            id: root_id,
            ..root
        };
        Self {
            name: name.into(),
            root: root_id,
            persons: HashMap::from([(root_id, root)]),
            parents: HashMap::new(),
            children: HashMap::new(),
            events: HashMap::new(),
            events_by_person: HashMap::new(),
            places: HashMap::new(),
            event_types: HashMap::new(),
            distinct: HashSet::new(),
            ids,
        }
    }

    /// Rebuilds a tree from its raw content, checking every invariant.
    pub fn from_parts(parts: TreeParts) -> Result<Self, ModelError> {
        let root = parts.root.ok_or(ModelError::MissingRoot)?;
        let mut tree = Self {
            name: parts.name,
            root,
            persons: HashMap::with_capacity(parts.persons.len()),
            parents: HashMap::with_capacity(parts.parent_links.len() / 2 + 1),
            children: HashMap::with_capacity(parts.parent_links.len()),
            events: HashMap::with_capacity(parts.events.len()),
            events_by_person: HashMap::with_capacity(parts.persons.len()),
            places: HashMap::with_capacity(parts.places.len()),
            event_types: HashMap::with_capacity(parts.event_types.len()),
            distinct: HashSet::with_capacity(parts.distinct_pairs.len()),
            ids: IdAllocator::new(),
        };
        for event_type in parts.event_types {
            tree.insert_event_type(event_type)?;
        }
        for place in parts.places {
            tree.insert_place(place)?;
        }
        for person in parts.persons {
            tree.insert_person(person)?;
        }
        if !tree.persons.contains_key(&root) {
            return Err(ModelError::PersonNotFound(root));
        }
        // Links are checked for cycles once all of them are known: checking
        // each link on insertion would be quadratic on large trees.
        for (child, slot, parent) in parts.parent_links {
            tree.link_parent_unchecked(child, slot, parent)?;
        }
        tree.check_acyclic()?;
        for event in parts.events {
            tree.insert_event(event)?;
        }
        for pair in parts.distinct_pairs {
            tree.mark_distinct(pair)?;
        }
        let orphans = tree.persons.len() - tree.ancestors_and_self(root).len();
        if orphans > 0 {
            tracing::warn!(orphans, "some persons are not ancestors of the root person");
        }
        Ok(tree)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn root(&self) -> PersonId {
        self.root
    }

    pub fn person(&self, id: PersonId) -> Option<&Person> {
        self.persons.get(&id)
    }

    pub fn persons(&self) -> impl Iterator<Item = &Person> {
        self.persons.values()
    }

    pub fn person_count(&self) -> usize {
        self.persons.len()
    }

    pub fn parents(&self, child: PersonId) -> Parents {
        self.parents.get(&child).copied().unwrap_or_default()
    }

    /// Every `(child, slot, parent)` link of the tree.
    pub fn parent_links(&self) -> impl Iterator<Item = (PersonId, ParentSlot, PersonId)> + '_ {
        self.parents.iter().flat_map(|(child, parents)| {
            parents
                .iter()
                .map(move |(slot, parent)| (*child, slot, parent))
        })
    }

    /// Children of `parent` present in the tree.
    pub fn children(&self, parent: PersonId) -> &[PersonId] {
        self.children.get(&parent).map_or(&[], Vec::as_slice)
    }

    pub fn event(&self, id: EventId) -> Option<&Event> {
        self.events.get(&id)
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.values()
    }

    /// Events of a person, in chronological order (unknown dates last).
    pub fn events_of(&self, person: PersonId) -> Vec<&Event> {
        let mut events: Vec<&Event> = self
            .events_by_person
            .get(&person)
            .into_iter()
            .flatten()
            .filter_map(|id| self.events.get(id))
            .collect();
        events.sort_by(|a, b| compare_chronologically(&a.date, &b.date).then(a.id.cmp(&b.id)));
        events
    }

    /// The event of the given unique kind (birth or death) of a person.
    pub fn unique_event(&self, person: PersonId, kind: EventKind) -> Option<&Event> {
        self.events_by_person
            .get(&person)?
            .iter()
            .filter_map(|id| self.events.get(id))
            .find(|event| event.kind == kind && event.participants == Participants::Single(person))
    }

    pub fn place(&self, id: PlaceId) -> Option<&Place> {
        self.places.get(&id)
    }

    pub fn places(&self) -> impl Iterator<Item = &Place> {
        self.places.values()
    }

    pub fn event_type(&self, id: EventTypeId) -> Option<&CustomEventType> {
        self.event_types.get(&id)
    }

    pub fn event_types(&self) -> impl Iterator<Item = &CustomEventType> {
        self.event_types.values()
    }

    /// Whether `a` and `b` were marked as not being the same person.
    pub fn is_distinct(&self, a: PersonId, b: PersonId) -> bool {
        DistinctPair::new(a, b).is_some_and(|pair| self.distinct.contains(&pair))
    }

    pub fn distinct_pairs(&self) -> impl Iterator<Item = DistinctPair> + '_ {
        self.distinct.iter().copied()
    }

    /// The pairs marked as distinct that include `person`.
    pub fn distinct_pairs_of(&self, person: PersonId) -> Vec<DistinctPair> {
        let mut pairs: Vec<DistinctPair> = self
            .distinct
            .iter()
            .copied()
            .filter(|pair| pair.contains(person))
            .collect();
        pairs.sort();
        pairs
    }

    /// Whether some event takes place at `place`.
    pub fn place_in_use(&self, place: PlaceId) -> bool {
        self.events
            .values()
            .any(|event| event.place == Some(EventPlace::Record(place)))
    }

    /// Whether some event has the custom type `event_type`.
    pub fn event_type_in_use(&self, event_type: EventTypeId) -> bool {
        self.events
            .values()
            .any(|event| event.kind == EventKind::Custom(event_type))
    }

    pub fn new_person_id(&mut self) -> PersonId {
        self.ids.person()
    }

    /// Runs `plan` with read access to the tree and an allocator of new
    /// identifiers, so that a change can be planned (and its new records
    /// numbered) before it is applied.
    pub fn with_ids<R>(&mut self, plan: impl FnOnce(&FamilyTree, &mut Ids<'_>) -> R) -> R {
        let mut allocator = std::mem::take(&mut self.ids);
        let result = plan(self, &mut Ids(&mut allocator));
        self.ids = allocator;
        result
    }

    pub fn new_event_id(&mut self) -> EventId {
        self.ids.event()
    }

    pub fn new_place_id(&mut self) -> PlaceId {
        self.ids.place()
    }

    pub fn new_event_type_id(&mut self) -> EventTypeId {
        self.ids.event_type()
    }

    /// Whether `ancestor` is a (direct or indirect) ancestor of `person`.
    pub fn is_ancestor(&self, ancestor: PersonId, person: PersonId) -> bool {
        let mut stack: Vec<PersonId> = self.parents(person).iter().map(|(_, id)| id).collect();
        let mut seen = HashSet::new();
        while let Some(current) = stack.pop() {
            if current == ancestor {
                return true;
            }
            if seen.insert(current) {
                stack.extend(self.parents(current).iter().map(|(_, id)| id));
            }
        }
        false
    }

    /// `person` and all their ancestors, each once.
    pub fn ancestors_and_self(&self, person: PersonId) -> HashSet<PersonId> {
        let mut seen = HashSet::new();
        let mut stack = vec![person];
        while let Some(current) = stack.pop() {
            if seen.insert(current) {
                stack.extend(self.parents(current).iter().map(|(_, id)| id));
            }
        }
        seen
    }

    /// Applies all operations, or none of them.
    pub fn apply_all(&mut self, operations: &[Operation]) -> Result<(), ModelError> {
        for (index, operation) in operations.iter().enumerate() {
            if let Err(error) = self.apply(operation) {
                for applied in operations[..index].iter().rev() {
                    if let Err(rollback_error) = self.apply(&applied.inverse()) {
                        // Inverting an operation that just applied restores the
                        // exact previous state, so this indicates a bug.
                        tracing::error!(%rollback_error, ?applied, "rollback failed");
                    }
                }
                return Err(error);
            }
        }
        Ok(())
    }

    /// Applies a single operation after checking it.
    pub fn apply(&mut self, operation: &Operation) -> Result<(), ModelError> {
        match operation {
            Operation::RenameTree { old, new } => {
                if *old != self.name {
                    return Err(ModelError::Stale("tree name"));
                }
                self.name.clone_from(new);
                Ok(())
            }
            Operation::InsertPerson(person) => self.insert_person(person.clone()),
            Operation::RemovePerson(person) => self.remove_person(person),
            Operation::UpdatePerson { old, new } => self.update_person(old, new),
            Operation::SetParent {
                child,
                slot,
                old,
                new,
            } => self.set_parent(*child, *slot, *old, *new),
            Operation::InsertEvent(event) => self.insert_event(event.clone()),
            Operation::RemoveEvent(event) => self.remove_event(event),
            Operation::UpdateEvent { old, new } => self.update_event(old, new),
            Operation::InsertPlace(place) => self.insert_place(place.clone()),
            Operation::RemovePlace(place) => self.remove_place(place),
            Operation::UpdatePlace { old, new } => {
                if old.id != new.id {
                    return Err(ModelError::Stale("place identifier changed"));
                }
                let current = self
                    .places
                    .get_mut(&old.id)
                    .ok_or(ModelError::PlaceNotFound(old.id))?;
                if current != old {
                    return Err(ModelError::Stale("place"));
                }
                *current = new.clone();
                Ok(())
            }
            Operation::InsertEventType(event_type) => self.insert_event_type(event_type.clone()),
            Operation::RemoveEventType(event_type) => self.remove_event_type(event_type),
            Operation::UpdateEventType { old, new } => {
                if old.id != new.id {
                    return Err(ModelError::Stale("event type identifier changed"));
                }
                let current = self
                    .event_types
                    .get_mut(&old.id)
                    .ok_or(ModelError::EventTypeNotFound(old.id))?;
                if current != old {
                    return Err(ModelError::Stale("event type"));
                }
                *current = new.clone();
                Ok(())
            }
            Operation::MarkDistinct(pair) => self.mark_distinct(*pair),
            Operation::UnmarkDistinct(pair) => {
                if self.distinct.remove(pair) {
                    Ok(())
                } else {
                    Err(ModelError::Stale("distinct pair"))
                }
            }
        }
    }

    fn mark_distinct(&mut self, pair: DistinctPair) -> Result<(), ModelError> {
        for person in [pair.first(), pair.second()] {
            if !self.persons.contains_key(&person) {
                return Err(ModelError::PersonNotFound(person));
            }
        }
        if self.distinct.insert(pair) {
            Ok(())
        } else {
            Err(ModelError::Stale("distinct pair"))
        }
    }

    fn insert_person(&mut self, person: Person) -> Result<(), ModelError> {
        if self.persons.contains_key(&person.id) {
            return Err(ModelError::PersonExists(person.id));
        }
        self.ids.observe_person(person.id);
        self.persons.insert(person.id, person);
        Ok(())
    }

    fn remove_person(&mut self, person: &Person) -> Result<(), ModelError> {
        let id = person.id;
        if id == self.root {
            return Err(ModelError::RootPersonRemoval);
        }
        if self.persons.get(&id) != Some(person) {
            return match self.persons.contains_key(&id) {
                true => Err(ModelError::Stale("person")),
                false => Err(ModelError::PersonNotFound(id)),
            };
        }
        let linked = !self.parents(id).is_empty()
            || !self.children(id).is_empty()
            || self
                .events_by_person
                .get(&id)
                .is_some_and(|e| !e.is_empty())
            || self.distinct.iter().any(|pair| pair.contains(id));
        if linked {
            return Err(ModelError::PersonStillLinked(id));
        }
        self.persons.remove(&id);
        self.parents.remove(&id);
        self.children.remove(&id);
        self.events_by_person.remove(&id);
        Ok(())
    }

    fn update_person(&mut self, old: &Person, new: &Person) -> Result<(), ModelError> {
        if old.id != new.id {
            return Err(ModelError::Stale("person identifier changed"));
        }
        let current = self
            .persons
            .get_mut(&old.id)
            .ok_or(ModelError::PersonNotFound(old.id))?;
        if current != old {
            return Err(ModelError::Stale("person"));
        }
        *current = new.clone();
        Ok(())
    }

    fn set_parent(
        &mut self,
        child: PersonId,
        slot: ParentSlot,
        old: Option<PersonId>,
        new: Option<PersonId>,
    ) -> Result<(), ModelError> {
        if !self.persons.contains_key(&child) {
            return Err(ModelError::PersonNotFound(child));
        }
        let parents = self.parents(child);
        if parents.get(slot) != old {
            return Err(ModelError::Stale("parent link"));
        }
        if let Some(parent) = new {
            if !self.persons.contains_key(&parent) {
                return Err(ModelError::PersonNotFound(parent));
            }
            if parents.get(slot.other()) == Some(parent) {
                return Err(ModelError::DuplicateParent { child, parent });
            }
            if parent == child || self.is_ancestor(child, parent) {
                return Err(ModelError::Cycle { child, parent });
            }
        }
        if let Some(previous) = old {
            self.unlink_child(previous, child);
        }
        let entry = self.parents.entry(child).or_default();
        entry.set(slot, new);
        if entry.is_empty() {
            self.parents.remove(&child);
        }
        if let Some(parent) = new {
            self.children.entry(parent).or_default().push(child);
        }
        Ok(())
    }

    fn link_parent_unchecked(
        &mut self,
        child: PersonId,
        slot: ParentSlot,
        parent: PersonId,
    ) -> Result<(), ModelError> {
        for id in [child, parent] {
            if !self.persons.contains_key(&id) {
                return Err(ModelError::PersonNotFound(id));
            }
        }
        if parent == child {
            return Err(ModelError::Cycle { child, parent });
        }
        let entry = self.parents.entry(child).or_default();
        if entry.get(slot).is_some() {
            return Err(ModelError::Stale("parent slot linked twice"));
        }
        if entry.get(slot.other()) == Some(parent) {
            return Err(ModelError::DuplicateParent { child, parent });
        }
        entry.set(slot, Some(parent));
        self.children.entry(parent).or_default().push(child);
        Ok(())
    }

    fn unlink_child(&mut self, parent: PersonId, child: PersonId) {
        if let Some(children) = self.children.get_mut(&parent) {
            if let Some(position) = children.iter().position(|id| *id == child) {
                children.swap_remove(position);
            }
            if children.is_empty() {
                self.children.remove(&parent);
            }
        }
    }

    /// Fails when some person is their own ancestor (iterative depth-first
    /// search, so that very deep trees cannot overflow the stack).
    fn check_acyclic(&self) -> Result<(), ModelError> {
        #[derive(Clone, Copy, PartialEq)]
        enum Mark {
            InProgress,
            Done,
        }
        let mut marks: HashMap<PersonId, Mark> = HashMap::with_capacity(self.persons.len());
        for &start in self.parents.keys() {
            if marks.contains_key(&start) {
                continue;
            }
            // Each frame is a person and the parents still to visit.
            let mut stack: Vec<(PersonId, Parents)> = vec![(start, self.parents(start))];
            marks.insert(start, Mark::InProgress);
            while let Some((person, remaining)) = stack.last_mut() {
                let next = remaining.iter().next();
                match next {
                    Some((slot, parent)) => {
                        remaining.set(slot, None);
                        let child = *person;
                        match marks.get(&parent) {
                            Some(Mark::InProgress) => {
                                return Err(ModelError::Cycle { child, parent });
                            }
                            Some(Mark::Done) => {}
                            None => {
                                marks.insert(parent, Mark::InProgress);
                                stack.push((parent, self.parents(parent)));
                            }
                        }
                    }
                    None => {
                        marks.insert(*person, Mark::Done);
                        stack.pop();
                    }
                }
            }
        }
        Ok(())
    }

    fn check_event(&self, event: &Event) -> Result<(), ModelError> {
        if let EventKind::Custom(type_id) = event.kind
            && !self.event_types.contains_key(&type_id)
        {
            return Err(ModelError::EventTypeNotFound(type_id));
        }
        if let Some(EventPlace::Record(place_id)) = event.place
            && !self.places.contains_key(&place_id)
        {
            return Err(ModelError::PlaceNotFound(place_id));
        }
        match event.participants {
            Participants::Couple(a, b) if a == b || !event.kind.allows_couple() => {
                return Err(ModelError::InvalidParticipants(event.id));
            }
            _ => {}
        }
        for person in event.participants.iter() {
            if !self.persons.contains_key(&person) {
                return Err(ModelError::PersonNotFound(person));
            }
            if event.kind.is_unique_per_person() {
                let duplicate = self.events_by_person.get(&person).is_some_and(|ids| {
                    ids.iter()
                        .filter(|id| **id != event.id)
                        .filter_map(|id| self.events.get(id))
                        .any(|other| other.kind == event.kind)
                });
                if duplicate {
                    return Err(ModelError::DuplicateUniqueEvent {
                        person,
                        kind: event.kind,
                    });
                }
            }
        }
        Ok(())
    }

    fn insert_event(&mut self, event: Event) -> Result<(), ModelError> {
        if self.events.contains_key(&event.id) {
            return Err(ModelError::EventExists(event.id));
        }
        self.check_event(&event)?;
        self.ids.observe_event(event.id);
        for person in event.participants.iter() {
            self.events_by_person
                .entry(person)
                .or_default()
                .push(event.id);
        }
        self.events.insert(event.id, event);
        Ok(())
    }

    fn remove_event(&mut self, event: &Event) -> Result<(), ModelError> {
        match self.events.get(&event.id) {
            None => return Err(ModelError::EventNotFound(event.id)),
            Some(current) if current != event => return Err(ModelError::Stale("event")),
            Some(_) => {}
        }
        self.events.remove(&event.id);
        self.unindex_event(event);
        Ok(())
    }

    fn update_event(&mut self, old: &Event, new: &Event) -> Result<(), ModelError> {
        if old.id != new.id {
            return Err(ModelError::Stale("event identifier changed"));
        }
        match self.events.get(&old.id) {
            None => return Err(ModelError::EventNotFound(old.id)),
            Some(current) if current != old => return Err(ModelError::Stale("event")),
            Some(_) => {}
        }
        self.check_event(new)?;
        self.unindex_event(old);
        for person in new.participants.iter() {
            self.events_by_person
                .entry(person)
                .or_default()
                .push(new.id);
        }
        self.events.insert(new.id, new.clone());
        Ok(())
    }

    fn unindex_event(&mut self, event: &Event) {
        for person in event.participants.iter() {
            if let Some(ids) = self.events_by_person.get_mut(&person) {
                ids.retain(|id| *id != event.id);
                if ids.is_empty() {
                    self.events_by_person.remove(&person);
                }
            }
        }
    }

    fn insert_place(&mut self, place: Place) -> Result<(), ModelError> {
        if self.places.contains_key(&place.id) {
            return Err(ModelError::PlaceExists(place.id));
        }
        self.ids.observe_place(place.id);
        self.places.insert(place.id, place);
        Ok(())
    }

    fn remove_place(&mut self, place: &Place) -> Result<(), ModelError> {
        match self.places.get(&place.id) {
            None => return Err(ModelError::PlaceNotFound(place.id)),
            Some(current) if current != place => return Err(ModelError::Stale("place")),
            Some(_) => {}
        }
        if self.place_in_use(place.id) {
            return Err(ModelError::PlaceInUse(place.id));
        }
        self.places.remove(&place.id);
        Ok(())
    }

    fn insert_event_type(&mut self, event_type: CustomEventType) -> Result<(), ModelError> {
        if self.event_types.contains_key(&event_type.id) {
            return Err(ModelError::EventTypeExists(event_type.id));
        }
        self.ids.observe_event_type(event_type.id);
        self.event_types.insert(event_type.id, event_type);
        Ok(())
    }

    fn remove_event_type(&mut self, event_type: &CustomEventType) -> Result<(), ModelError> {
        match self.event_types.get(&event_type.id) {
            None => return Err(ModelError::EventTypeNotFound(event_type.id)),
            Some(current) if current != event_type => {
                return Err(ModelError::Stale("event type"));
            }
            Some(_) => {}
        }
        if self.event_type_in_use(event_type.id) {
            return Err(ModelError::EventTypeInUse(event_type.id));
        }
        self.event_types.remove(&event_type.id);
        Ok(())
    }

    /// Raw content of the tree, the inverse of [`FamilyTree::from_parts`].
    pub fn to_parts(&self) -> TreeParts {
        let mut persons: Vec<Person> = self.persons.values().cloned().collect();
        persons.sort_by_key(|person| person.id);
        let mut parent_links: Vec<_> = self.parent_links().collect();
        parent_links.sort();
        let mut events: Vec<Event> = self.events.values().cloned().collect();
        events.sort_by_key(|event| event.id);
        let mut places: Vec<Place> = self.places.values().cloned().collect();
        places.sort_by_key(|place| place.id);
        let mut event_types: Vec<CustomEventType> = self.event_types.values().cloned().collect();
        event_types.sort_by_key(|event_type| event_type.id);
        let mut distinct_pairs: Vec<DistinctPair> = self.distinct.iter().copied().collect();
        distinct_pairs.sort();
        TreeParts {
            name: self.name.clone(),
            root: Some(self.root),
            persons,
            parent_links,
            events,
            places,
            event_types,
            distinct_pairs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::person::Sex;

    fn named(id: PersonId, first: &str, last: &str, sex: Sex) -> Person {
        Person {
            first_names: vec![first.to_owned()],
            last_name: last.to_owned(),
            sex,
            ..Person::new(id)
        }
    }

    /// Root person 1 with parents 2 (first slot) and 3 (second slot).
    fn small_tree() -> FamilyTree {
        let mut tree = FamilyTree::new(
            "Test",
            named(PersonId::from_raw(0), "Léa", "Durand", Sex::Female),
        );
        let root = tree.root();
        let father = tree.new_person_id();
        let mother = tree.new_person_id();
        tree.apply_all(&[
            Operation::InsertPerson(named(father, "Paul", "Durand", Sex::Male)),
            Operation::SetParent {
                child: root,
                slot: ParentSlot::First,
                old: None,
                new: Some(father),
            },
            Operation::InsertPerson(named(mother, "Anne", "Morel", Sex::Female)),
            Operation::SetParent {
                child: root,
                slot: ParentSlot::Second,
                old: None,
                new: Some(mother),
            },
        ])
        .unwrap();
        tree
    }

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    #[test]
    fn new_tree_holds_its_root_person() {
        let tree = small_tree();
        assert_eq!(tree.root(), id(1));
        assert_eq!(tree.person_count(), 3);
        assert_eq!(tree.parents(id(1)).first, Some(id(2)));
        assert_eq!(tree.parents(id(1)).second, Some(id(3)));
        assert_eq!(tree.children(id(2)), [id(1)]);
        assert!(tree.is_ancestor(id(3), id(1)));
        assert!(!tree.is_ancestor(id(1), id(3)));
    }

    #[test]
    fn refuses_cycles() {
        let mut tree = small_tree();
        let result = tree.apply(&Operation::SetParent {
            child: id(2),
            slot: ParentSlot::First,
            old: None,
            new: Some(id(1)),
        });
        assert_eq!(
            result,
            Err(ModelError::Cycle {
                child: id(2),
                parent: id(1)
            })
        );
        let result = tree.apply(&Operation::SetParent {
            child: id(2),
            slot: ParentSlot::First,
            old: None,
            new: Some(id(2)),
        });
        assert!(matches!(result, Err(ModelError::Cycle { .. })));
    }

    #[test]
    fn refuses_the_same_parent_twice() {
        let mut tree = small_tree();
        let result = tree.apply(&Operation::SetParent {
            child: id(1),
            slot: ParentSlot::Second,
            old: Some(id(3)),
            new: Some(id(2)),
        });
        assert_eq!(
            result,
            Err(ModelError::DuplicateParent {
                child: id(1),
                parent: id(2)
            })
        );
    }

    #[test]
    fn refuses_stale_operations() {
        let mut tree = small_tree();
        let result = tree.apply(&Operation::SetParent {
            child: id(1),
            slot: ParentSlot::First,
            old: None,
            new: Some(id(3)),
        });
        assert_eq!(result, Err(ModelError::Stale("parent link")));

        let wrong_old = named(id(2), "Pierre", "Durand", Sex::Male);
        let result = tree.apply(&Operation::UpdatePerson {
            old: wrong_old.clone(),
            new: wrong_old,
        });
        assert_eq!(result, Err(ModelError::Stale("person")));
    }

    #[test]
    fn a_shared_ancestor_has_several_children() {
        let mut tree = small_tree();
        // Person 2 also becomes the father of person 3 (pedigree collapse is
        // allowed as long as nobody is their own ancestor).
        tree.apply(&Operation::SetParent {
            child: id(3),
            slot: ParentSlot::First,
            old: None,
            new: Some(id(2)),
        })
        .unwrap();
        let mut children = tree.children(id(2)).to_vec();
        children.sort();
        assert_eq!(children, [id(1), id(3)]);
    }

    #[test]
    fn linked_persons_and_the_root_cannot_be_removed() {
        let mut tree = small_tree();
        let root = tree.person(id(1)).unwrap().clone();
        assert_eq!(
            tree.apply(&Operation::RemovePerson(root)),
            Err(ModelError::RootPersonRemoval)
        );
        let father = tree.person(id(2)).unwrap().clone();
        assert_eq!(
            tree.apply(&Operation::RemovePerson(father.clone())),
            Err(ModelError::PersonStillLinked(id(2)))
        );
        tree.apply_all(&[
            Operation::SetParent {
                child: id(1),
                slot: ParentSlot::First,
                old: Some(id(2)),
                new: None,
            },
            Operation::RemovePerson(father),
        ])
        .unwrap();
        assert!(tree.person(id(2)).is_none());
        assert!(tree.children(id(2)).is_empty());
    }

    #[test]
    fn apply_all_rolls_back_on_failure() {
        let mut tree = small_tree();
        let before = tree.to_parts();
        let new_id = tree.new_person_id();
        let result = tree.apply_all(&[
            Operation::InsertPerson(named(new_id, "Jules", "Morel", Sex::Male)),
            Operation::SetParent {
                child: id(3),
                slot: ParentSlot::First,
                old: None,
                new: Some(new_id),
            },
            // Fails: person 1 is a descendant of person 3.
            Operation::SetParent {
                child: id(3),
                slot: ParentSlot::Second,
                old: None,
                new: Some(id(1)),
            },
        ]);
        assert!(matches!(result, Err(ModelError::Cycle { .. })));
        let after = tree.to_parts();
        assert_eq!(after.persons, before.persons);
        assert_eq!(after.parent_links, before.parent_links);
        assert!(tree.children(new_id).is_empty());
    }

    #[test]
    fn a_person_has_at_most_one_birth() {
        let mut tree = small_tree();
        let first = tree.new_event_id();
        let second = tree.new_event_id();
        let birth = |event_id| Event {
            date: Date::exact(1990, 5, 2).unwrap(),
            ..Event::new(event_id, EventKind::Birth, Participants::Single(id(1)))
        };
        tree.apply(&Operation::InsertEvent(birth(first))).unwrap();
        assert_eq!(
            tree.apply(&Operation::InsertEvent(birth(second))),
            Err(ModelError::DuplicateUniqueEvent {
                person: id(1),
                kind: EventKind::Birth
            })
        );
        // Updating the existing birth is fine.
        let updated = Event {
            description: "At home".into(),
            ..birth(first)
        };
        tree.apply(&Operation::UpdateEvent {
            old: birth(first),
            new: updated,
        })
        .unwrap();
        assert_eq!(
            tree.unique_event(id(1), EventKind::Birth).map(|e| e.id),
            Some(first)
        );
    }

    #[test]
    fn shared_events_are_stored_once_for_both_partners() {
        let mut tree = small_tree();
        let marriage = Event::new(
            tree.new_event_id(),
            EventKind::Marriage,
            Participants::Couple(id(2), id(3)),
        );
        tree.apply(&Operation::InsertEvent(marriage.clone()))
            .unwrap();
        assert_eq!(tree.events_of(id(2)), [&marriage]);
        assert_eq!(tree.events_of(id(3)), [&marriage]);

        let invalid = Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::Couple(id(2), id(3)),
        );
        assert!(matches!(
            tree.apply(&Operation::InsertEvent(invalid)),
            Err(ModelError::InvalidParticipants(_))
        ));
        let person = tree.person(id(2)).unwrap().clone();
        assert_eq!(
            tree.apply(&Operation::RemovePerson(person)),
            Err(ModelError::PersonStillLinked(id(2)))
        );
    }

    #[test]
    fn places_and_event_types_in_use_are_kept() {
        let mut tree = small_tree();
        let place = Place {
            id: tree.new_place_id(),
            name: "Lyon".into(),
        };
        let event_type = CustomEventType {
            id: tree.new_event_type_id(),
            name: "Military service".into(),
        };
        let event = Event {
            place: Some(EventPlace::Record(place.id)),
            ..Event::new(
                tree.new_event_id(),
                EventKind::Custom(event_type.id),
                Participants::Single(id(2)),
            )
        };
        tree.apply_all(&[
            Operation::InsertPlace(place.clone()),
            Operation::InsertEventType(event_type.clone()),
            Operation::InsertEvent(event.clone()),
        ])
        .unwrap();
        assert_eq!(
            tree.apply(&Operation::RemovePlace(place.clone())),
            Err(ModelError::PlaceInUse(place.id))
        );
        assert_eq!(
            tree.apply(&Operation::RemoveEventType(event_type.clone())),
            Err(ModelError::EventTypeInUse(event_type.id))
        );
        tree.apply_all(&[
            Operation::RemoveEvent(event),
            Operation::RemovePlace(place),
            Operation::RemoveEventType(event_type),
        ])
        .unwrap();
        assert_eq!(tree.places().count(), 0);
        assert_eq!(tree.event_types().count(), 0);
    }

    #[test]
    fn distinct_marks_link_existing_persons() {
        let mut tree = small_tree();
        let pair = DistinctPair::new(id(2), id(3)).unwrap();
        tree.apply(&Operation::MarkDistinct(pair)).unwrap();
        assert!(tree.is_distinct(id(3), id(2)));
        assert_eq!(tree.distinct_pairs_of(id(2)), [pair]);
        assert_eq!(
            tree.apply(&Operation::MarkDistinct(pair)),
            Err(ModelError::Stale("distinct pair"))
        );
        let missing = DistinctPair::new(id(2), id(99)).unwrap();
        assert_eq!(
            tree.apply(&Operation::MarkDistinct(missing)),
            Err(ModelError::PersonNotFound(id(99)))
        );
        // A marked person cannot be removed until the mark is.
        tree.apply_all(&[Operation::SetParent {
            child: id(1),
            slot: ParentSlot::Second,
            old: Some(id(3)),
            new: None,
        }])
        .unwrap();
        let mother = tree.person(id(3)).unwrap().clone();
        assert_eq!(
            tree.apply(&Operation::RemovePerson(mother.clone())),
            Err(ModelError::PersonStillLinked(id(3)))
        );
        tree.apply_all(&[
            Operation::UnmarkDistinct(pair),
            Operation::RemovePerson(mother),
        ])
        .unwrap();
        assert!(!tree.is_distinct(id(2), id(3)));
        assert_eq!(
            tree.apply(&Operation::UnmarkDistinct(pair)),
            Err(ModelError::Stale("distinct pair"))
        );
    }

    #[test]
    fn parts_round_trip() {
        let tree = small_tree();
        let rebuilt = FamilyTree::from_parts(tree.to_parts()).unwrap();
        assert_eq!(rebuilt.to_parts().persons, tree.to_parts().persons);
        assert_eq!(
            rebuilt.to_parts().parent_links,
            tree.to_parts().parent_links
        );
        assert_eq!(rebuilt.name(), "Test");
        let mut marked = small_tree();
        let pair = DistinctPair::new(id(2), id(3)).unwrap();
        marked.apply(&Operation::MarkDistinct(pair)).unwrap();
        let rebuilt_marked = FamilyTree::from_parts(marked.to_parts()).unwrap();
        assert_eq!(rebuilt_marked.to_parts().distinct_pairs, [pair]);
        // New identifiers never collide with loaded ones.
        let mut rebuilt = rebuilt;
        assert_eq!(rebuilt.new_person_id(), id(4));
    }

    #[test]
    fn from_parts_rejects_cycles_and_dangling_links() {
        let mut parts = small_tree().to_parts();
        parts.parent_links.push((id(2), ParentSlot::First, id(1)));
        assert!(matches!(
            FamilyTree::from_parts(parts),
            Err(ModelError::Cycle { .. })
        ));

        let mut parts = small_tree().to_parts();
        parts.parent_links.push((id(2), ParentSlot::First, id(99)));
        assert_eq!(
            FamilyTree::from_parts(parts).err(),
            Some(ModelError::PersonNotFound(id(99)))
        );

        let mut parts = small_tree().to_parts();
        parts.root = Some(id(99));
        assert_eq!(
            FamilyTree::from_parts(parts).err(),
            Some(ModelError::PersonNotFound(id(99)))
        );
    }

    #[test]
    fn cycle_detection_handles_very_deep_trees() {
        let mut parts = TreeParts {
            name: "Deep".into(),
            root: Some(id(1)),
            ..TreeParts::default()
        };
        let depth = 100_000;
        for raw in 1..=depth {
            parts.persons.push(Person::new(id(raw)));
            if raw > 1 {
                parts
                    .parent_links
                    .push((id(raw - 1), ParentSlot::First, id(raw)));
            }
        }
        let tree = FamilyTree::from_parts(parts.clone()).unwrap();
        assert!(tree.is_ancestor(id(depth), id(1)));

        parts
            .parent_links
            .push((id(depth), ParentSlot::First, id(1)));
        assert!(matches!(
            FamilyTree::from_parts(parts),
            Err(ModelError::Cycle { .. })
        ));
    }
}
