//! The in-memory family tree and the invariants it enforces.

use std::collections::{BTreeMap, HashMap, HashSet};

use thiserror::Error;

use crate::date::{DateSortKey, compare_chronologically};
use crate::event::{CustomEventType, Event, EventKind, EventPlace, Place};
use crate::id::{
    EventId, EventTypeId, FamilyId, IdAllocator, Ids, ImportWarningId, NoteId, PersonId, PlaceId,
    TagId,
};
use crate::import_warning::{ImportSubject, ImportWarning};
use crate::note::{Note, Tag};
use crate::operation::{DistinctPair, Operation};
use crate::person::Person;
use crate::relationship::{Family, ParentSlot, Parents};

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
    #[error("{0} does not exist")]
    FamilyNotFound(FamilyId),
    #[error("{0} already exists")]
    PersonExists(PersonId),
    #[error("{0} already exists")]
    EventExists(EventId),
    #[error("{0} already exists")]
    PlaceExists(PlaceId),
    #[error("{0} already exists")]
    EventTypeExists(EventTypeId),
    #[error("{0} already exists")]
    FamilyExists(FamilyId),
    #[error("the tree has no root person")]
    MissingRoot,
    #[error("the root person cannot be removed")]
    RootPersonRemoval,
    #[error("{0} already exists")]
    ImportWarningExists(ImportWarningId),
    #[error("{0} does not exist")]
    ImportWarningNotFound(ImportWarningId),
    #[error("{0} still belongs to a family, or has events, distinct marks or import warnings")]
    PersonStillLinked(PersonId),
    #[error("{0} still has import warnings about its date")]
    EventStillLinked(EventId),
    #[error("{0} still has children")]
    FamilyStillLinked(FamilyId),
    #[error("{0} is still used by an event")]
    PlaceInUse(PlaceId),
    #[error("{0} is still used by an event")]
    EventTypeInUse(EventTypeId),
    #[error("{parent} cannot be a parent of {child}: a person can never be their own ancestor")]
    Cycle { child: PersonId, parent: PersonId },
    #[error("{parent} is already a parent of {family}")]
    DuplicateParent { family: FamilyId, parent: PersonId },
    #[error("{person} already has a {kind:?} event")]
    DuplicateUniqueEvent { person: PersonId, kind: EventKind },
    #[error("{0} has invalid persons for its kind, or other persons listed twice")]
    InvalidParticipants(EventId),
    #[error("{0} has a ceremony but is not a marriage")]
    CeremonyNotAllowed(EventId),
    #[error("{0} does not exist")]
    NoteNotFound(NoteId),
    #[error("{0} already exists")]
    NoteExists(NoteId),
    #[error("{0} has a tag twice")]
    DuplicateNoteTag(NoteId),
    #[error("{0} does not exist")]
    TagNotFound(TagId),
    #[error("{0} already exists")]
    TagExists(TagId),
    #[error("{0} is still given to a note")]
    TagInUse(TagId),
    #[error("the operation does not match the current state of the tree ({0})")]
    Stale(&'static str),
}

/// Raw content of a tree, as read from storage. See [`FamilyTree::from_parts`].
#[derive(Debug, Clone, Default)]
pub struct TreeParts {
    pub name: String,
    pub root: Option<PersonId>,
    pub persons: Vec<Person>,
    pub families: Vec<Family>,
    /// `(child, family)` pairs.
    pub family_children: Vec<(PersonId, FamilyId)>,
    pub events: Vec<Event>,
    pub places: Vec<Place>,
    pub event_types: Vec<CustomEventType>,
    /// Pairs of persons marked as not being the same person.
    pub distinct_pairs: Vec<DistinctPair>,
    pub import_warnings: Vec<ImportWarning>,
    pub notes: Vec<Note>,
    pub tags: Vec<Tag>,
}

impl TreeParts {
    /// Replaces the families with the ones `(child, slot, parent)` links
    /// describe: the children of the same known parents, a single known
    /// parent included, share a family, whose slots follow its first child
    /// in link order. Families are numbered from 1.
    pub fn set_parent_links(
        &mut self,
        links: impl IntoIterator<Item = (PersonId, ParentSlot, PersonId)>,
    ) {
        let mut order: Vec<PersonId> = Vec::new();
        let mut parents: HashMap<PersonId, Parents> = HashMap::new();
        for (child, slot, parent) in links {
            parents
                .entry(child)
                .or_insert_with(|| {
                    order.push(child);
                    Parents::default()
                })
                .set(slot, Some(parent));
        }
        let mut families: Vec<Family> = Vec::new();
        let mut by_couple: HashMap<[Option<PersonId>; 2], FamilyId> = HashMap::new();
        let mut family_children = Vec::with_capacity(order.len());
        for child in order {
            let couple = parents.get(&child).copied().unwrap_or_default();
            let mut key = [couple.first, couple.second];
            key.sort();
            let family = *by_couple.entry(key).or_insert_with(|| {
                let id = FamilyId::from_raw(i64::try_from(families.len() + 1).unwrap_or(i64::MAX));
                families.push(Family {
                    id,
                    parents: couple,
                });
                id
            });
            family_children.push((child, family));
        }
        self.families = families;
        self.family_children = family_children;
    }
}

/// A sibling of a person: a child of the same family (full) or of another
/// family of one of their parents (half).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sibling {
    pub person: PersonId,
    pub full: bool,
}

/// A family tree: the root person, the persons linked to them as parents and
/// children through families, and outside persons, with events, places and
/// custom event types.
///
/// The tree only changes through [`Operation`]s, which are validated before
/// they apply. It guarantees that:
/// - every reference points to an existing record;
/// - nobody is their own ancestor;
/// - a person is a child of at most one family, whose two parents are
///   distinct;
/// - a person has at most one birth and one death event, and each event is
///   about distinct persons, as many as its kind allows, with distinct
///   other persons who are not among them;
/// - an import warning is about an existing event or person, which cannot
///   be removed while the warning is left;
/// - the tags of a note exist, each given once;
/// - the root person always exists.
#[derive(Debug, Clone)]
pub struct FamilyTree {
    name: String,
    root: PersonId,
    persons: HashMap<PersonId, Person>,
    families: HashMap<FamilyId, Family>,
    /// The family each person is a child of.
    family_of: HashMap<PersonId, FamilyId>,
    family_children: HashMap<FamilyId, Vec<PersonId>>,
    /// The families each person is a parent in, in the order they joined.
    parent_families: HashMap<PersonId, Vec<FamilyId>>,
    /// Children of each parent, through all their families.
    children: HashMap<PersonId, Vec<PersonId>>,
    events: HashMap<EventId, Event>,
    /// The events each person is a participant of.
    events_by_person: HashMap<PersonId, Vec<EventId>>,
    /// The events each person is one of the other persons of.
    events_by_associate: HashMap<PersonId, Vec<EventId>>,
    places: HashMap<PlaceId, Place>,
    event_types: HashMap<EventTypeId, CustomEventType>,
    distinct: HashSet<DistinctPair>,
    import_warnings: BTreeMap<ImportWarningId, ImportWarning>,
    /// The import warnings about each subject.
    import_warnings_by_subject: HashMap<ImportSubject, Vec<ImportWarningId>>,
    notes: BTreeMap<NoteId, Note>,
    tags: BTreeMap<TagId, Tag>,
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
            families: HashMap::new(),
            family_of: HashMap::new(),
            family_children: HashMap::new(),
            parent_families: HashMap::new(),
            children: HashMap::new(),
            events: HashMap::new(),
            events_by_person: HashMap::new(),
            events_by_associate: HashMap::new(),
            places: HashMap::new(),
            event_types: HashMap::new(),
            distinct: HashSet::new(),
            import_warnings: BTreeMap::new(),
            import_warnings_by_subject: HashMap::new(),
            notes: BTreeMap::new(),
            tags: BTreeMap::new(),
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
            families: HashMap::with_capacity(parts.families.len()),
            family_of: HashMap::with_capacity(parts.family_children.len()),
            family_children: HashMap::with_capacity(parts.families.len()),
            parent_families: HashMap::with_capacity(parts.families.len()),
            children: HashMap::with_capacity(parts.families.len()),
            events: HashMap::with_capacity(parts.events.len()),
            events_by_person: HashMap::with_capacity(parts.persons.len()),
            events_by_associate: HashMap::new(),
            places: HashMap::with_capacity(parts.places.len()),
            event_types: HashMap::with_capacity(parts.event_types.len()),
            distinct: HashSet::with_capacity(parts.distinct_pairs.len()),
            import_warnings: BTreeMap::new(),
            import_warnings_by_subject: HashMap::with_capacity(parts.import_warnings.len()),
            notes: BTreeMap::new(),
            tags: BTreeMap::new(),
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
        for family in parts.families {
            tree.insert_family(family)?;
        }
        // Children are checked for cycles once all of them are known:
        // checking each link on insertion would be quadratic on large trees.
        for (child, family) in parts.family_children {
            tree.add_child_unchecked(child, family)?;
        }
        tree.check_acyclic()?;
        for event in parts.events {
            tree.insert_event(event)?;
        }
        for pair in parts.distinct_pairs {
            tree.mark_distinct(pair)?;
        }
        for warning in parts.import_warnings {
            tree.insert_import_warning(warning)?;
        }
        for tag in parts.tags {
            tree.insert_tag(tag)?;
        }
        for note in parts.notes {
            tree.insert_note(note)?;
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

    /// The parents of `child`: those of the family they are a child of.
    pub fn parents(&self, child: PersonId) -> Parents {
        self.family_of
            .get(&child)
            .and_then(|family| self.families.get(family))
            .map(|family| family.parents)
            .unwrap_or_default()
    }

    /// Every `(child, slot, parent)` link of the tree.
    pub fn parent_links(&self) -> impl Iterator<Item = (PersonId, ParentSlot, PersonId)> + '_ {
        self.family_of.iter().flat_map(|(child, family)| {
            let parents = self
                .families
                .get(family)
                .map(|family| family.parents)
                .unwrap_or_default();
            ParentSlot::ALL
                .into_iter()
                .filter_map(move |slot| parents.get(slot).map(|parent| (*child, slot, parent)))
        })
    }

    /// Children of `parent`, through all their families.
    pub fn children(&self, parent: PersonId) -> &[PersonId] {
        self.children.get(&parent).map_or(&[], Vec::as_slice)
    }

    pub fn family(&self, id: FamilyId) -> Option<&Family> {
        self.families.get(&id)
    }

    pub fn families(&self) -> impl Iterator<Item = &Family> {
        self.families.values()
    }

    pub fn family_count(&self) -> usize {
        self.families.len()
    }

    /// The family `child` is a child of.
    pub fn family_of(&self, child: PersonId) -> Option<FamilyId> {
        self.family_of.get(&child).copied()
    }

    /// The children of a family.
    pub fn family_children(&self, family: FamilyId) -> &[PersonId] {
        self.family_children.get(&family).map_or(&[], Vec::as_slice)
    }

    /// The families `person` is a parent in, in the order they joined them.
    pub fn families_as_parent(&self, person: PersonId) -> &[FamilyId] {
        self.parent_families.get(&person).map_or(&[], Vec::as_slice)
    }

    /// The partners of `person`, each once, by identifier: the other parents
    /// of their children and the other partners of their marriages.
    pub fn partners(&self, person: PersonId) -> Vec<PersonId> {
        let mut partners: Vec<PersonId> = self
            .families_as_parent(person)
            .iter()
            .filter_map(|family| self.families.get(family))
            .filter_map(|family| family.parents.partner_of(person))
            .chain(
                self.marriages_of(person)
                    .flat_map(|marriage| marriage.participants.others(person)),
            )
            .collect();
        partners.sort();
        partners.dedup();
        partners
    }

    /// The partners of `person` (see [`partners`](Self::partners)), the
    /// latest first: by the most recent date among the births and baptisms
    /// of their common children and their marriages. The partners without
    /// such a date come last, the one recorded last (largest identifier)
    /// first.
    pub fn partners_by_recency(&self, person: PersonId) -> Vec<PersonId> {
        let mut latest: HashMap<PersonId, Option<DateSortKey>> = self
            .partners(person)
            .into_iter()
            .map(|partner| (partner, None))
            .collect();
        let mut note = |partner: PersonId, event: &Event| {
            if let (Some(entry), Some(key)) = (latest.get_mut(&partner), event.date.sort_key()) {
                *entry = (*entry).max(Some(key));
            }
        };
        for family in self.families_as_parent(person) {
            let Some(partner) = self
                .families
                .get(family)
                .and_then(|family| family.parents.partner_of(person))
            else {
                continue;
            };
            for child in self.family_children(*family) {
                // A baptism may be shared, for example by twins.
                for event in self.events_of(*child) {
                    if matches!(event.kind, EventKind::Birth | EventKind::Baptism) {
                        note(partner, event);
                    }
                }
            }
        }
        for marriage in self.marriages_of(person) {
            for partner in marriage.participants.others(person) {
                note(partner, marriage);
            }
        }
        let mut partners: Vec<(PersonId, Option<DateSortKey>)> = latest.into_iter().collect();
        partners.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
        partners.into_iter().map(|(partner, _)| partner).collect()
    }

    /// The marriages `person` is one of the partners of.
    fn marriages_of(&self, person: PersonId) -> impl Iterator<Item = &Event> {
        self.events_by_person
            .get(&person)
            .into_iter()
            .flatten()
            .filter_map(|id| self.events.get(id))
            .filter(|event| event.kind == EventKind::Marriage)
    }

    /// The siblings of `person`, by identifier: the other children of their
    /// family (full) and the children of their parents' other families
    /// (half).
    pub fn siblings(&self, person: PersonId) -> Vec<Sibling> {
        let Some(own) = self.family_of(person) else {
            return Vec::new();
        };
        let mut siblings: Vec<Sibling> = self
            .family_children(own)
            .iter()
            .filter(|child| **child != person)
            .map(|child| Sibling {
                person: *child,
                full: true,
            })
            .collect();
        for (_, parent) in self.parents(person).iter() {
            for family in self.families_as_parent(parent) {
                if *family == own {
                    continue;
                }
                for child in self.family_children(*family) {
                    if !siblings.iter().any(|sibling| sibling.person == *child) {
                        siblings.push(Sibling {
                            person: *child,
                            full: false,
                        });
                    }
                }
            }
        }
        siblings.sort_by_key(|sibling| sibling.person);
        siblings
    }

    pub fn event(&self, id: EventId) -> Option<&Event> {
        self.events.get(&id)
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.values()
    }

    /// Events of a person (those they are a participant of), in
    /// chronological order (unknown dates last).
    pub fn events_of(&self, person: PersonId) -> Vec<&Event> {
        self.sorted_events(self.events_by_person.get(&person))
    }

    /// The events `person` is one of the other persons of, in chronological
    /// order (unknown dates last).
    pub fn events_with_associate(&self, person: PersonId) -> Vec<&Event> {
        self.sorted_events(self.events_by_associate.get(&person))
    }

    fn sorted_events(&self, ids: Option<&Vec<EventId>>) -> Vec<&Event> {
        let mut events: Vec<&Event> = ids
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
            .find(|event| event.kind == kind && event.participants.is_only(person))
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

    pub fn import_warning(&self, id: ImportWarningId) -> Option<&ImportWarning> {
        self.import_warnings.get(&id)
    }

    /// Every import warning, by identifier.
    pub fn import_warnings(&self) -> impl Iterator<Item = &ImportWarning> {
        self.import_warnings.values()
    }

    pub fn import_warning_count(&self) -> usize {
        self.import_warnings.len()
    }

    /// The import warnings about `subject`, by identifier.
    pub fn import_warnings_about(&self, subject: ImportSubject) -> Vec<&ImportWarning> {
        let mut warnings: Vec<&ImportWarning> = self
            .import_warnings_by_subject
            .get(&subject)
            .into_iter()
            .flatten()
            .filter_map(|id| self.import_warnings.get(id))
            .collect();
        // An undone removal puts a warning back at the end of its subject.
        warnings.sort_by_key(|warning| warning.id);
        warnings
    }

    /// The import warnings shown on the card of `person`: about their
    /// picture, then about the dates of their events in chronological order.
    pub fn import_warnings_of(&self, person: PersonId) -> Vec<&ImportWarning> {
        if self.import_warnings.is_empty() {
            return Vec::new();
        }
        let mut warnings = self.import_warnings_about(ImportSubject::Picture(person));
        for event in self.events_of(person) {
            warnings.extend(self.import_warnings_about(ImportSubject::EventDate(event.id)));
        }
        warnings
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

    pub fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.get(&id)
    }

    /// The notes, by identifier.
    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.values()
    }

    pub fn tag(&self, id: TagId) -> Option<&Tag> {
        self.tags.get(&id)
    }

    /// The tags, by identifier.
    pub fn tags(&self) -> impl Iterator<Item = &Tag> {
        self.tags.values()
    }

    /// Whether some note has `tag`.
    pub fn tag_in_use(&self, tag: TagId) -> bool {
        self.notes.values().any(|note| note.tags.contains(&tag))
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

    pub fn new_family_id(&mut self) -> FamilyId {
        self.ids.family()
    }

    /// Makes `parent` the parent of `child` in `slot`, in the child's family
    /// (so of their full siblings too), or in a new family when the child
    /// has none. A shortcut for tests and generated trees.
    #[cfg(any(test, feature = "test-support"))]
    pub fn link_parent(
        &mut self,
        child: PersonId,
        slot: ParentSlot,
        parent: PersonId,
    ) -> Result<(), ModelError> {
        let operations =
            self.with_ids(|tree, ids| crate::families::link_parent(tree, ids, child, slot, parent));
        self.apply_all(&operations)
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

    /// `person` and all their descendants, each once.
    pub fn descendants_and_self(&self, person: PersonId) -> HashSet<PersonId> {
        let mut seen = HashSet::new();
        let mut stack = vec![person];
        while let Some(current) = stack.pop() {
            if seen.insert(current) {
                stack.extend_from_slice(self.children(current));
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
            Operation::SetRoot { old, new } => {
                if *old != self.root {
                    return Err(ModelError::Stale("root person"));
                }
                if !self.persons.contains_key(new) {
                    return Err(ModelError::PersonNotFound(*new));
                }
                self.root = *new;
                Ok(())
            }
            Operation::InsertPerson(person) => self.insert_person(person.clone()),
            Operation::RemovePerson(person) => self.remove_person(person),
            Operation::UpdatePerson { old, new } => self.update_person(old, new),
            Operation::InsertFamily(family) => self.insert_family(*family),
            Operation::RemoveFamily(family) => self.remove_family(family),
            Operation::SetFamilyParent {
                family,
                slot,
                old,
                new,
            } => self.set_family_parent(*family, *slot, *old, *new),
            Operation::SetChildFamily { child, old, new } => {
                self.set_child_family(*child, *old, *new)
            }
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
            Operation::InsertImportWarning(warning) => self.insert_import_warning(warning.clone()),
            Operation::RemoveImportWarning(warning) => self.remove_import_warning(warning),
            Operation::InsertNote(note) => self.insert_note(note.clone()),
            Operation::RemoveNote(note) => {
                match self.notes.get(&note.id) {
                    None => return Err(ModelError::NoteNotFound(note.id)),
                    Some(current) if current != note => return Err(ModelError::Stale("note")),
                    Some(_) => {}
                }
                self.notes.remove(&note.id);
                Ok(())
            }
            Operation::UpdateNote { old, new } => {
                if old.id != new.id {
                    return Err(ModelError::Stale("note identifier changed"));
                }
                match self.notes.get(&old.id) {
                    None => return Err(ModelError::NoteNotFound(old.id)),
                    Some(current) if current != old => return Err(ModelError::Stale("note")),
                    Some(_) => {}
                }
                self.check_note(new)?;
                self.notes.insert(new.id, new.clone());
                Ok(())
            }
            Operation::InsertTag(tag) => self.insert_tag(tag.clone()),
            Operation::RemoveTag(tag) => {
                match self.tags.get(&tag.id) {
                    None => return Err(ModelError::TagNotFound(tag.id)),
                    Some(current) if current != tag => return Err(ModelError::Stale("tag")),
                    Some(_) => {}
                }
                if self.tag_in_use(tag.id) {
                    return Err(ModelError::TagInUse(tag.id));
                }
                self.tags.remove(&tag.id);
                Ok(())
            }
        }
    }

    fn insert_note(&mut self, note: Note) -> Result<(), ModelError> {
        if self.notes.contains_key(&note.id) {
            return Err(ModelError::NoteExists(note.id));
        }
        self.check_note(&note)?;
        self.ids.observe_note(note.id);
        self.notes.insert(note.id, note);
        Ok(())
    }

    fn check_note(&self, note: &Note) -> Result<(), ModelError> {
        for (index, tag) in note.tags.iter().enumerate() {
            if !self.tags.contains_key(tag) {
                return Err(ModelError::TagNotFound(*tag));
            }
            if note.tags[..index].contains(tag) {
                return Err(ModelError::DuplicateNoteTag(note.id));
            }
        }
        Ok(())
    }

    fn insert_tag(&mut self, tag: Tag) -> Result<(), ModelError> {
        if self.tags.contains_key(&tag.id) {
            return Err(ModelError::TagExists(tag.id));
        }
        self.ids.observe_tag(tag.id);
        self.tags.insert(tag.id, tag);
        Ok(())
    }

    fn insert_import_warning(&mut self, warning: ImportWarning) -> Result<(), ModelError> {
        if self.import_warnings.contains_key(&warning.id) {
            return Err(ModelError::ImportWarningExists(warning.id));
        }
        match warning.subject {
            ImportSubject::EventDate(event) if !self.events.contains_key(&event) => {
                return Err(ModelError::EventNotFound(event));
            }
            ImportSubject::Picture(person) if !self.persons.contains_key(&person) => {
                return Err(ModelError::PersonNotFound(person));
            }
            _ => {}
        }
        self.import_warnings_by_subject
            .entry(warning.subject)
            .or_default()
            .push(warning.id);
        self.import_warnings.insert(warning.id, warning);
        Ok(())
    }

    fn remove_import_warning(&mut self, warning: &ImportWarning) -> Result<(), ModelError> {
        match self.import_warnings.get(&warning.id) {
            None => return Err(ModelError::ImportWarningNotFound(warning.id)),
            Some(current) if current != warning => return Err(ModelError::Stale("import warning")),
            Some(_) => {}
        }
        self.import_warnings.remove(&warning.id);
        if let Some(ids) = self.import_warnings_by_subject.get_mut(&warning.subject) {
            ids.retain(|id| *id != warning.id);
            if ids.is_empty() {
                self.import_warnings_by_subject.remove(&warning.subject);
            }
        }
        Ok(())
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
        let linked = self.family_of.contains_key(&id)
            || !self.families_as_parent(id).is_empty()
            || self.events_by_person.contains_key(&id)
            || self.events_by_associate.contains_key(&id)
            || self.distinct.iter().any(|pair| pair.contains(id))
            || self
                .import_warnings_by_subject
                .contains_key(&ImportSubject::Picture(id));
        if linked {
            return Err(ModelError::PersonStillLinked(id));
        }
        self.persons.remove(&id);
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

    /// Adds a family with no child. Its parents cannot form a cycle yet.
    fn insert_family(&mut self, family: Family) -> Result<(), ModelError> {
        if self.families.contains_key(&family.id) {
            return Err(ModelError::FamilyExists(family.id));
        }
        for (_, parent) in family.parents.iter() {
            if !self.persons.contains_key(&parent) {
                return Err(ModelError::PersonNotFound(parent));
            }
        }
        if let (Some(first), Some(second)) = (family.parents.first, family.parents.second)
            && first == second
        {
            return Err(ModelError::DuplicateParent {
                family: family.id,
                parent: first,
            });
        }
        self.ids.observe_family(family.id);
        for (_, parent) in family.parents.iter() {
            self.parent_families
                .entry(parent)
                .or_default()
                .push(family.id);
        }
        self.families.insert(family.id, family);
        Ok(())
    }

    fn remove_family(&mut self, family: &Family) -> Result<(), ModelError> {
        match self.families.get(&family.id) {
            None => return Err(ModelError::FamilyNotFound(family.id)),
            Some(current) if current != family => return Err(ModelError::Stale("family")),
            Some(_) => {}
        }
        if !self.family_children(family.id).is_empty() {
            return Err(ModelError::FamilyStillLinked(family.id));
        }
        for (_, parent) in family.parents.iter() {
            self.unindex_parent_family(parent, family.id);
        }
        self.families.remove(&family.id);
        self.family_children.remove(&family.id);
        Ok(())
    }

    fn set_family_parent(
        &mut self,
        family: FamilyId,
        slot: ParentSlot,
        old: Option<PersonId>,
        new: Option<PersonId>,
    ) -> Result<(), ModelError> {
        let current = *self
            .families
            .get(&family)
            .ok_or(ModelError::FamilyNotFound(family))?;
        if current.parents.get(slot) != old {
            return Err(ModelError::Stale("family parent"));
        }
        if let Some(parent) = new {
            if !self.persons.contains_key(&parent) {
                return Err(ModelError::PersonNotFound(parent));
            }
            if current.parents.get(slot.other()) == Some(parent) {
                return Err(ModelError::DuplicateParent { family, parent });
            }
            for &child in self.family_children(family) {
                if parent == child || self.is_ancestor(child, parent) {
                    return Err(ModelError::Cycle { child, parent });
                }
            }
        }
        let children = self.family_children(family).to_vec();
        if let Some(previous) = old {
            self.unindex_parent_family(previous, family);
            for &child in &children {
                self.unlink_child(previous, child);
            }
        }
        if let Some(entry) = self.families.get_mut(&family) {
            entry.parents.set(slot, new);
        }
        if let Some(parent) = new {
            self.parent_families.entry(parent).or_default().push(family);
            self.children.entry(parent).or_default().extend(children);
        }
        Ok(())
    }

    fn set_child_family(
        &mut self,
        child: PersonId,
        old: Option<FamilyId>,
        new: Option<FamilyId>,
    ) -> Result<(), ModelError> {
        if !self.persons.contains_key(&child) {
            return Err(ModelError::PersonNotFound(child));
        }
        if self.family_of(child) != old {
            return Err(ModelError::Stale("child family"));
        }
        if let Some(family) = new {
            let target = self
                .families
                .get(&family)
                .ok_or(ModelError::FamilyNotFound(family))?;
            for (_, parent) in target.parents.iter() {
                if parent == child || self.is_ancestor(child, parent) {
                    return Err(ModelError::Cycle { child, parent });
                }
            }
        }
        if let Some(previous) = old {
            self.remove_from_family(child, previous);
        }
        if let Some(family) = new {
            self.add_to_family(child, family);
        }
        Ok(())
    }

    /// Adds `child` to `family` while loading, before the cycle check.
    fn add_child_unchecked(&mut self, child: PersonId, family: FamilyId) -> Result<(), ModelError> {
        if !self.persons.contains_key(&child) {
            return Err(ModelError::PersonNotFound(child));
        }
        let parents = self
            .families
            .get(&family)
            .ok_or(ModelError::FamilyNotFound(family))?
            .parents;
        if parents.contains(child) {
            return Err(ModelError::Cycle {
                child,
                parent: child,
            });
        }
        if self.family_of.contains_key(&child) {
            return Err(ModelError::Stale("person in two families"));
        }
        self.add_to_family(child, family);
        Ok(())
    }

    fn add_to_family(&mut self, child: PersonId, family: FamilyId) {
        self.family_of.insert(child, family);
        self.family_children.entry(family).or_default().push(child);
        let parents = self.families.get(&family).map(|f| f.parents);
        for (_, parent) in parents.unwrap_or_default().iter() {
            self.children.entry(parent).or_default().push(child);
        }
    }

    fn remove_from_family(&mut self, child: PersonId, family: FamilyId) {
        self.family_of.remove(&child);
        if let Some(children) = self.family_children.get_mut(&family) {
            children.retain(|id| *id != child);
            if children.is_empty() {
                self.family_children.remove(&family);
            }
        }
        let parents = self.families.get(&family).map(|f| f.parents);
        for (_, parent) in parents.unwrap_or_default().iter() {
            self.unlink_child(parent, child);
        }
    }

    fn unindex_parent_family(&mut self, parent: PersonId, family: FamilyId) {
        if let Some(families) = self.parent_families.get_mut(&parent) {
            families.retain(|id| *id != family);
            if families.is_empty() {
                self.parent_families.remove(&parent);
            }
        }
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
        for &start in self.family_of.keys() {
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
        if !event.kind.allows_participants(event.participants.len())
            || event.participants.has_duplicates()
            || !event.associates_are_valid()
        {
            return Err(ModelError::InvalidParticipants(event.id));
        }
        if !event.ceremony_is_valid() {
            return Err(ModelError::CeremonyNotAllowed(event.id));
        }
        if let Some(person) = event
            .associates
            .iter()
            .find(|person| !self.persons.contains_key(person))
        {
            return Err(ModelError::PersonNotFound(*person));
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
        self.index_event(&event);
        self.events.insert(event.id, event);
        Ok(())
    }

    fn remove_event(&mut self, event: &Event) -> Result<(), ModelError> {
        match self.events.get(&event.id) {
            None => return Err(ModelError::EventNotFound(event.id)),
            Some(current) if current != event => return Err(ModelError::Stale("event")),
            Some(_) => {}
        }
        if self
            .import_warnings_by_subject
            .contains_key(&ImportSubject::EventDate(event.id))
        {
            return Err(ModelError::EventStillLinked(event.id));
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
        self.index_event(new);
        self.events.insert(new.id, new.clone());
        Ok(())
    }

    fn index_event(&mut self, event: &Event) {
        for person in event.participants.iter() {
            self.events_by_person
                .entry(person)
                .or_default()
                .push(event.id);
        }
        for person in &event.associates {
            self.events_by_associate
                .entry(*person)
                .or_default()
                .push(event.id);
        }
    }

    fn unindex_event(&mut self, event: &Event) {
        fn unindex(index: &mut HashMap<PersonId, Vec<EventId>>, person: PersonId, event: EventId) {
            if let Some(ids) = index.get_mut(&person) {
                ids.retain(|id| *id != event);
                if ids.is_empty() {
                    index.remove(&person);
                }
            }
        }
        for person in event.participants.iter() {
            unindex(&mut self.events_by_person, person, event.id);
        }
        for person in &event.associates {
            unindex(&mut self.events_by_associate, *person, event.id);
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
        let mut families: Vec<Family> = self.families.values().copied().collect();
        families.sort_by_key(|family| family.id);
        let mut family_children: Vec<(PersonId, FamilyId)> = self
            .family_of
            .iter()
            .map(|(child, family)| (*child, *family))
            .collect();
        family_children.sort();
        let mut events: Vec<Event> = self.events.values().cloned().collect();
        events.sort_by_key(|event| event.id);
        let mut places: Vec<Place> = self.places.values().cloned().collect();
        places.sort_by_key(|place| place.id);
        let mut event_types: Vec<CustomEventType> = self.event_types.values().cloned().collect();
        event_types.sort_by_key(|event_type| event_type.id);
        let mut distinct_pairs: Vec<DistinctPair> = self.distinct.iter().copied().collect();
        distinct_pairs.sort();
        let import_warnings = self.import_warnings.values().cloned().collect();
        let notes = self.notes.values().cloned().collect();
        let tags = self.tags.values().cloned().collect();
        TreeParts {
            name: self.name.clone(),
            root: Some(self.root),
            persons,
            families,
            family_children,
            events,
            places,
            event_types,
            distinct_pairs,
            import_warnings,
            notes,
            tags,
        }
    }
}

#[cfg(test)]
mod tests;
