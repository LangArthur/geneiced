//! Changes made to a person and their events from the full card or the
//! add-parent form, and the commands that apply them.
//!
//! Both work on a [`PersonRecord`]: a person with every event they take part
//! in. A [`Change`] edits a record; for a person of the tree, the difference
//! between the record before and after the change becomes one undoable
//! [`Command`] ([`plan_edit`]). The add-parent form keeps its changes in a
//! [`PersonDraft`] until it is saved as a single command
//! ([`plan_add_parent`]).
//!
//! Place records and custom event types are reusable within the tree. A
//! change that leaves one of them unused by every event removes it in the
//! same command, so that the lists offered to the user do not fill up with
//! abandoned entries; undoing the change restores it.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

use crate::couple::couple_order_fixes;
use crate::date::{Date, compare_chronologically};
use crate::event::{Ceremony, CustomEventType, Event, EventKind, EventPlace, Participants, Place};
use crate::families::{self, family_of_couple, with_added};
use crate::history::{Command, CommandKind};
use crate::id::{EventId, EventTypeId, Ids, PersonId, PlaceId};
use crate::operation::Operation;
use crate::person::{Person, PictureFile, Sex};
use crate::relationship::{Family, Parents};
use crate::search::fold;
use crate::tree::{FamilyTree, ModelError};

/// Why an edit is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EditError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("the person already has two parents")]
    BothParentsKnown,
    #[error("this person is already a parent of the child")]
    AlreadyParent,
    #[error("this person is not a parent of the child")]
    NotParent,
    #[error("the two parents are the same person")]
    SameParent,
    #[error("a person can never be their own ancestor")]
    Cycle,
    #[error("the person already has a {0:?} event")]
    UniqueEvent(EventKind),
    #[error("an event type needs a name")]
    EmptyTypeName,
    #[error("the event cannot be shared with a partner")]
    PartnerNotAllowed,
    #[error("the person already takes part in the event")]
    AlreadyInEvent,
    #[error("the event cannot be shared with its other persons")]
    LinkNotAllowed,
    #[error("the person does not take part in the event in this way")]
    NotInEvent,
    #[error("the two persons have different parents")]
    ParentsDiffer,
    #[error("the two persons are parents of the same child")]
    SharedChild,
    #[error("a person cannot be merged with themselves")]
    SamePerson,
    #[error("the root person cannot be deleted")]
    RootPerson,
    #[error("the person is already the root person")]
    AlreadyRoot,
    #[error("an outside person cannot become the root person")]
    OutsideRoot,
}

/// Which event of a person a change is about. The birth and the death are
/// created when they are first given a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventRef {
    Birth,
    Death,
    Event(EventId),
}

/// The place chosen for an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceInput {
    None,
    /// A place record of the tree (or of the draft).
    Existing(PlaceId),
    /// A new place record; an existing record with the same name (ignoring
    /// case and accents) is reused instead.
    New(String),
    /// A one-off place that is not worth a record.
    FreeText(String),
}

/// The type chosen for an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KindInput {
    Existing(EventKind),
    /// A new custom type; an existing type with the same name (ignoring case
    /// and accents) is reused instead.
    NewCustom(String),
}

/// One change made by the user. Text fields hold the text as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// First names, separated by commas: one of them may hold a space.
    FirstNames(String),
    LastName(String),
    MarriedName(String),
    /// Nicknames, separated by commas.
    Nicknames(String),
    Sex(Sex),
    /// Professions, separated by commas.
    Professions(String),
    /// Whether the person is noble. Leaving the nobility clears the title.
    Noble(bool),
    /// The title of nobility; it makes the person noble.
    Title(String),
    /// Whether the person is alive; ignored when their death is recorded.
    Alive(bool),
    Notes(String),
    Picture(Option<PictureFile>),
    Date(EventRef, Date),
    Place(EventRef, PlaceInput),
    Description(EventRef, String),
    Source(EventRef, String),
    Kind(EventId, KindInput),
    /// The partner sharing the event, or `None` for the person alone. The
    /// former partner leaves the event; a partner who was one of its other
    /// persons stops being one.
    Partner(EventId, Option<PersonId>),
    /// Whether a marriage was civil or religious, `None` when unknown.
    Ceremony(EventId, Option<Ceremony>),
    /// Adds a person to the other persons of an event (the birth or death is
    /// created when it does not exist yet).
    AddAssociate(EventRef, PersonId),
    /// Removes a person from the other persons of an event.
    RemoveAssociate(EventRef, PersonId),
    /// Links one of the other persons of a baptism or a custom event to it:
    /// they become one of the persons it is about, after the others, and
    /// the event is part of their life too.
    Link(EventId, PersonId),
    /// Makes a person linked to a baptism or a custom event (other than the
    /// person of the record) one of its other persons again, after the
    /// others.
    Unlink(EventId, PersonId),
    /// Takes a person linked to a baptism or a custom event (other than the
    /// person of the record) out of the event.
    RemoveLinked(EventId, PersonId),
    /// Adds an event. A marriage is shared at once with the person's latest
    /// partner, if they have one.
    AddEvent(KindInput),
    RemoveEvent(EventRef),
    /// Merges the other copies of an event into it
    /// ([`Event::is_duplicate_of`]): it takes in their details
    /// ([`Event::absorb`]), and they are removed.
    MergeDuplicates(EventId),
    /// Renames a place record, for every event that takes place there.
    RenamePlace(PlaceId, String),
}

/// A person with every event they take part in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRecord {
    pub person: Person,
    /// Events in chronological order, birth and death included.
    pub events: Vec<Event>,
}

impl PersonRecord {
    pub fn of(tree: &FamilyTree, person: PersonId) -> Option<Self> {
        Some(Self {
            person: tree.person(person)?.clone(),
            events: tree.events_of(person).into_iter().cloned().collect(),
        })
    }

    /// The person's own birth or death event.
    pub fn unique_event(&self, kind: EventKind) -> Option<&Event> {
        self.events
            .iter()
            .find(|event| event.kind == kind && event.participants.is_only(self.person.id))
    }

    pub fn event(&self, event: EventRef) -> Option<&Event> {
        self.index(event).map(|index| &self.events[index])
    }

    /// The person's life as the full card shows it: the birth, the other
    /// events by date (undated ones last), the death, then the events dated
    /// after the death (such as a burial). The birth and the death are
    /// listed even when they are not recorded.
    pub fn life(&self) -> Vec<LifeEntry<'_>> {
        let owner = self.person.id;
        let mut others: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| {
                !(event.kind.is_unique_per_person() && event.participants.is_only(owner))
            })
            .collect();
        others.sort_by(|a, b| compare_chronologically(&a.date, &b.date).then(a.id.cmp(&b.id)));
        let death = self
            .unique_event(EventKind::Death)
            .and_then(|death| death.date.sort_key());
        let after_death = |event: &Event| {
            death.is_some_and(|death| event.date.sort_key().is_some_and(|date| date > death))
        };
        let (after, before): (Vec<&Event>, Vec<&Event>) =
            others.into_iter().partition(|event| after_death(event));
        let mut life = Vec::with_capacity(before.len() + after.len() + 2);
        life.push(LifeEntry::Birth);
        life.extend(before.into_iter().map(LifeEntry::Event));
        life.push(LifeEntry::Death);
        life.extend(after.into_iter().map(LifeEntry::Event));
        life
    }

    fn index(&self, event: EventRef) -> Option<usize> {
        let person = self.person.id;
        self.events.iter().position(|candidate| match event {
            EventRef::Birth => {
                candidate.kind == EventKind::Birth && candidate.participants.is_only(person)
            }
            EventRef::Death => {
                candidate.kind == EventKind::Death && candidate.participants.is_only(person)
            }
            EventRef::Event(id) => candidate.id == id,
        })
    }
}

/// An entry of a person's life, in the order of [`PersonRecord::life`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeEntry<'a> {
    /// The person's own birth, recorded or not.
    Birth,
    /// The person's own death, recorded or not.
    Death,
    /// Another event, possibly shared with a partner.
    Event(&'a Event),
}

/// Place records and event types created by changes and not yet in the tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Created {
    places: Vec<Place>,
    event_types: Vec<CustomEventType>,
}

/// What a change did, for the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChangeEffect {
    /// The event added by [`Change::AddEvent`].
    pub added_event: Option<EventId>,
}

/// Plans `change` on a person of the tree: the command to execute, or `None`
/// when the change does not modify anything.
pub fn plan_edit(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    person: PersonId,
    change: Change,
) -> Result<Option<(Command, ChangeEffect)>, EditError> {
    if let Change::RenamePlace(place, name) = &change {
        return plan_rename_place(tree, *place, name);
    }
    let old = PersonRecord::of(tree, person).ok_or(ModelError::PersonNotFound(person))?;
    let mut new = old.clone();
    let mut created = Created::default();
    let kind = command_kind(&change);
    let effect = apply_change(tree, ids, &mut new, &mut created, None, change)?;

    let mut operations: Vec<Operation> = Vec::new();
    operations.extend(
        created
            .event_types
            .into_iter()
            .map(Operation::InsertEventType),
    );
    operations.extend(created.places.into_iter().map(Operation::InsertPlace));
    if old.person != new.person {
        operations.push(Operation::UpdatePerson {
            old: old.person.clone(),
            new: new.person.clone(),
        });
        if old.person.sex != new.person.sex {
            operations.extend(slot_moves(tree, person, new.person.sex));
            let fixes = couple_order_fixes(tree, &operations);
            operations.extend(fixes);
        }
    }
    let old_events: HashMap<EventId, &Event> =
        old.events.iter().map(|event| (event.id, event)).collect();
    let new_ids: HashSet<EventId> = new.events.iter().map(|event| event.id).collect();
    let mut inserted = false;
    let mut removed = false;
    // Removals first, so that a unique kind they free can be taken.
    for event in &old.events {
        if !new_ids.contains(&event.id) {
            operations.push(Operation::RemoveEvent(event.clone()));
            removed = true;
        }
    }
    for event in &new.events {
        match old_events.get(&event.id) {
            None => {
                operations.push(Operation::InsertEvent(event.clone()));
                inserted = true;
            }
            Some(previous) if *previous != event => operations.push(Operation::UpdateEvent {
                old: (*previous).clone(),
                new: event.clone(),
            }),
            Some(_) => {}
        }
    }
    operations.extend(orphan_removals(tree, &old.events, &new.events));
    if operations.is_empty() {
        return Ok(None);
    }
    let kind = match kind {
        CommandKind::EditEvent if inserted && !removed => CommandKind::AddEvent,
        CommandKind::EditEvent if removed && !inserted => CommandKind::DeleteEvent,
        kind => kind,
    };
    Ok(Some((Command::new(kind, operations), effect)))
}

fn command_kind(change: &Change) -> CommandKind {
    match change {
        Change::FirstNames(_)
        | Change::LastName(_)
        | Change::MarriedName(_)
        | Change::Nicknames(_)
        | Change::Sex(_)
        | Change::Professions(_)
        | Change::Noble(_)
        | Change::Title(_)
        | Change::Alive(_)
        | Change::Notes(_)
        | Change::Picture(_) => CommandKind::EditPerson,
        Change::AddEvent(_) => CommandKind::AddEvent,
        Change::RemoveEvent(_) => CommandKind::DeleteEvent,
        Change::MergeDuplicates(_) => CommandKind::MergeEvents,
        Change::RenamePlace(..) => CommandKind::EditPlace,
        Change::Date(..)
        | Change::Place(..)
        | Change::Description(..)
        | Change::Source(..)
        | Change::Kind(..)
        | Change::Partner(..)
        | Change::Ceremony(..)
        | Change::AddAssociate(..)
        | Change::RemoveAssociate(..)
        | Change::Link(..)
        | Change::Unlink(..)
        | Change::RemoveLinked(..) => CommandKind::EditEvent,
    }
}

fn plan_rename_place(
    tree: &FamilyTree,
    place: PlaceId,
    name: &str,
) -> Result<Option<(Command, ChangeEffect)>, EditError> {
    let old = tree.place(place).ok_or(ModelError::PlaceNotFound(place))?;
    let name = name.trim();
    if name.is_empty() || name == old.name {
        return Ok(None);
    }
    let new = Place {
        id: place,
        name: name.to_owned(),
    };
    let command = Command::new(
        CommandKind::EditPlace,
        vec![Operation::UpdatePlace {
            old: old.clone(),
            new,
        }],
    );
    Ok(Some((command, ChangeEffect::default())))
}

/// Moves `parent` to the slot matching their new sex in each of their
/// families, when that slot is free.
fn slot_moves(tree: &FamilyTree, parent: PersonId, sex: Sex) -> Vec<Operation> {
    let mut families = tree.families_as_parent(parent).to_vec();
    families.sort();
    let mut operations = Vec::new();
    for family in families {
        let Some(parents) = tree.family(family).map(|family| family.parents) else {
            continue;
        };
        let (Some(current), Some(target)) = (
            parents.slot_of(parent),
            parents.slot_after_sex_change(parent, sex),
        ) else {
            continue;
        };
        operations.push(Operation::SetFamilyParent {
            family,
            slot: current,
            old: Some(parent),
            new: None,
        });
        operations.push(Operation::SetFamilyParent {
            family,
            slot: target,
            old: None,
            new: Some(parent),
        });
    }
    operations
}

/// Removes the place records and event types that `old_events` used and
/// that no event uses once they are replaced by `new_events`.
pub(crate) fn orphan_removals(
    tree: &FamilyTree,
    old_events: &[Event],
    new_events: &[Event],
) -> Vec<Operation> {
    let replaced: HashSet<EventId> = old_events.iter().map(|event| event.id).collect();
    let mut places: Vec<PlaceId> = Vec::new();
    let mut types: Vec<EventTypeId> = Vec::new();
    for event in old_events {
        if let Some(EventPlace::Record(place)) = event.place
            && !places.contains(&place)
        {
            places.push(place);
        }
        if let EventKind::Custom(event_type) = event.kind
            && !types.contains(&event_type)
        {
            types.push(event_type);
        }
    }
    places.sort();
    types.sort();
    let still_used = |predicate: &dyn Fn(&Event) -> bool| {
        new_events.iter().any(predicate)
            || tree
                .events()
                .any(|event| !replaced.contains(&event.id) && predicate(event))
    };
    let mut operations = Vec::new();
    for place in places {
        if !still_used(&|event| event.place == Some(EventPlace::Record(place)))
            && let Some(record) = tree.place(place)
        {
            operations.push(Operation::RemovePlace(record.clone()));
        }
    }
    for event_type in types {
        if !still_used(&|event| event.kind == EventKind::Custom(event_type))
            && let Some(record) = tree.event_type(event_type)
        {
            operations.push(Operation::RemoveEventType(record.clone()));
        }
    }
    operations
}

/// The new person of the add-parent form, with their events, until the form
/// is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonDraft {
    record: PersonRecord,
    created: Created,
    /// The persons of the tree the new person will be a partner of, the
    /// latest first.
    partners: Vec<PersonId>,
}

impl PersonDraft {
    /// An empty draft for the person `id`, of the given sex.
    pub fn new(id: PersonId, sex: Sex) -> Self {
        Self {
            record: PersonRecord {
                person: Person {
                    sex,
                    ..Person::new(id)
                },
                events: Vec::new(),
            },
            created: Created::default(),
            partners: Vec::new(),
        }
    }

    /// The draft of a person who will be a partner of `partners` (for
    /// example the other parent of the child they are added to), the latest
    /// first: a marriage added to the draft is shared with the first one.
    pub fn with_partners(mut self, partners: Vec<PersonId>) -> Self {
        self.partners = partners;
        self
    }

    pub fn record(&self) -> &PersonRecord {
        &self.record
    }

    /// Gives the new person a last name without making it a change of the
    /// form, for example the one a child takes from their father.
    pub fn set_last_name(&mut self, last_name: String) {
        self.record.person.last_name = last_name;
    }

    /// The persons of the tree the new person will be a partner of, the
    /// latest first.
    pub fn partners(&self) -> &[PersonId] {
        &self.partners
    }

    /// A place record of the tree or created in the draft.
    pub fn place<'a>(&'a self, tree: &'a FamilyTree, id: PlaceId) -> Option<&'a Place> {
        tree.place(id)
            .or_else(|| self.created.places.iter().find(|place| place.id == id))
    }

    /// Place records created in the draft and still used by its events.
    pub fn new_places(&self) -> impl Iterator<Item = &Place> {
        self.created
            .places
            .iter()
            .filter(|place| self.uses_place(place.id))
    }

    /// An event type of the tree or created in the draft.
    pub fn event_type<'a>(
        &'a self,
        tree: &'a FamilyTree,
        id: EventTypeId,
    ) -> Option<&'a CustomEventType> {
        tree.event_type(id).or_else(|| {
            self.created
                .event_types
                .iter()
                .find(|event_type| event_type.id == id)
        })
    }

    /// Event types created in the draft and still used by its events.
    pub fn new_event_types(&self) -> impl Iterator<Item = &CustomEventType> {
        self.created
            .event_types
            .iter()
            .filter(|event_type| self.uses_type(event_type.id))
    }

    fn uses_place(&self, place: PlaceId) -> bool {
        self.record
            .events
            .iter()
            .any(|event| event.place == Some(EventPlace::Record(place)))
    }

    fn uses_type(&self, event_type: EventTypeId) -> bool {
        self.record
            .events
            .iter()
            .any(|event| event.kind == EventKind::Custom(event_type))
    }

    /// Applies a change to the draft: all of it, or nothing when it fails.
    pub fn apply(
        &mut self,
        tree: &FamilyTree,
        ids: &mut Ids<'_>,
        change: Change,
    ) -> Result<ChangeEffect, EditError> {
        if matches!(change, Change::RenamePlace(..)) {
            // Renaming a record of the tree is not part of adding a person.
            return Ok(ChangeEffect::default());
        }
        let mut record = self.record.clone();
        let mut created = self.created.clone();
        let effect = apply_change(
            tree,
            ids,
            &mut record,
            &mut created,
            Some(&self.partners),
            change,
        )?;
        self.record = record;
        self.created = created;
        Ok(effect)
    }
}

/// The operations inserting the person of `draft`, with the place records
/// and event types it created, but not its events: they may involve persons
/// linked by the operations that follow.
fn draft_person_operations(
    tree: &FamilyTree,
    draft: &PersonDraft,
) -> Result<Vec<Operation>, EditError> {
    let person = &draft.record.person;
    if tree.person(person.id).is_some() {
        return Err(ModelError::PersonExists(person.id).into());
    }
    let mut operations: Vec<Operation> = draft
        .new_event_types()
        .cloned()
        .map(Operation::InsertEventType)
        .collect();
    operations.extend(draft.new_places().cloned().map(Operation::InsertPlace));
    operations.push(Operation::InsertPerson(person.clone().normalized()));
    Ok(operations)
}

fn draft_event_operations(draft: &PersonDraft) -> impl Iterator<Item = Operation> + '_ {
    draft
        .record
        .events
        .iter()
        .cloned()
        .map(Operation::InsertEvent)
}

/// Plans adding the person of `draft` as a parent of `child`, and so of the
/// child's full siblings. The slot follows the draft person's sex; a man
/// joining a woman in the first slot takes it and she moves to the second.
pub fn plan_add_parent(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    draft: &PersonDraft,
) -> Result<Command, EditError> {
    if tree.person(child).is_none() {
        return Err(ModelError::PersonNotFound(child).into());
    }
    let person = &draft.record.person;
    let slot = tree
        .parents(child)
        .slot_for_new_parent(person.sex)
        .ok_or(EditError::BothParentsKnown)?;
    let mut operations = draft_person_operations(tree, draft)?;
    operations.extend(families::link_parent(tree, ids, child, slot, person.id));
    let fixes = couple_order_fixes(tree, &operations);
    operations.extend(fixes);
    operations.extend(draft_event_operations(draft));
    Ok(Command::new(CommandKind::AddParent, operations))
}

/// Plans making the existing person `parent` a parent of `child` (and of
/// their full siblings): they may then appear in the tree as a repeated
/// node, or join it when they were an outside person.
pub fn plan_link_parent(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    parent: PersonId,
) -> Result<Command, EditError> {
    for person in [child, parent] {
        if tree.person(person).is_none() {
            return Err(ModelError::PersonNotFound(person).into());
        }
    }
    if tree.parents(child).contains(parent) {
        return Err(EditError::AlreadyParent);
    }
    let operations = join_parents(tree, ids, child, &[parent], false)?;
    Ok(Command::new(CommandKind::AddParent, operations))
}

/// Plans adding the person of `draft` as a child of `parent` and, when
/// given, of `other_parent`: in the family of that couple (so as a full
/// sibling of its children), or in a new family.
pub fn plan_add_child(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    parent: PersonId,
    other_parent: Option<PersonId>,
    draft: &PersonDraft,
) -> Result<Command, EditError> {
    let couple = couple(tree, parent, other_parent)?;
    let child = draft.record.person.id;
    let mut operations = draft_person_operations(tree, draft)?;
    let family = match family_of_couple(tree, &couple) {
        Some(family) => family,
        None => {
            let family = Family {
                id: ids.family(),
                parents: couple,
            };
            operations.push(Operation::InsertFamily(family));
            family.id
        }
    };
    operations.push(Operation::SetChildFamily {
        child,
        old: None,
        new: Some(family),
    });
    let fixes = couple_order_fixes(tree, &operations);
    operations.extend(fixes);
    operations.extend(draft_event_operations(draft));
    Ok(Command::new(CommandKind::AddChild, operations))
}

/// Plans making the existing person `child` a child of `parent` and, when
/// given, of `other_parent`. A child without a family joins the family of
/// that couple (or a new one); a child with a family gets the missing
/// parents in it, so that their full siblings get them too.
pub fn plan_link_child(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    parent: PersonId,
    other_parent: Option<PersonId>,
    child: PersonId,
) -> Result<Command, EditError> {
    couple(tree, parent, other_parent)?;
    if tree.person(child).is_none() {
        return Err(ModelError::PersonNotFound(child).into());
    }
    if tree.parents(child).contains(parent) {
        return Err(EditError::AlreadyParent);
    }
    let wanted: Vec<PersonId> = std::iter::once(parent).chain(other_parent).collect();
    let operations = join_parents(tree, ids, child, &wanted, true)?;
    Ok(Command::new(CommandKind::AddChild, operations))
}

/// Plans adding the person of `draft` as an outside person, linked to
/// nobody.
pub fn plan_add_outside_person(
    tree: &FamilyTree,
    draft: &PersonDraft,
) -> Result<Command, EditError> {
    let mut operations = draft_person_operations(tree, draft)?;
    operations.extend(draft_event_operations(draft));
    Ok(Command::new(CommandKind::AddOutsidePerson, operations))
}

/// Plans adding the person of `draft` to the other persons of `person`'s
/// event `target`, the birth or death being created when it does not exist
/// yet. The event links the new person to nobody: without other links to
/// the family tree, they are an outside person.
pub fn plan_add_associate(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    person: PersonId,
    target: EventRef,
    draft: &PersonDraft,
) -> Result<Command, EditError> {
    let added = draft.record.person.id;
    let mut record = PersonRecord::of(tree, person).ok_or(ModelError::PersonNotFound(person))?;
    let event = event_mut(ids, &mut record, target, true)?.ok_or(EditError::NotInEvent)?;
    event.associates.push(added);
    let event = event.clone();
    let mut operations = draft_person_operations(tree, draft)?;
    operations.push(match tree.event(event.id) {
        Some(old) => Operation::UpdateEvent {
            old: old.clone(),
            new: event,
        },
        None => Operation::InsertEvent(event),
    });
    operations.extend(draft_event_operations(draft));
    Ok(Command::new(CommandKind::AddOutsidePerson, operations))
}

/// Plans adding the person of `draft` as the partner of `person` in their
/// marriage `marriage`, in place of its partner if it has one. The marriage
/// links the new spouse to nobody else: without other links to the family
/// tree, they are an outside person.
pub fn plan_add_spouse(
    tree: &FamilyTree,
    person: PersonId,
    marriage: EventId,
    draft: &PersonDraft,
) -> Result<Command, EditError> {
    let event = tree
        .event(marriage)
        .ok_or(ModelError::EventNotFound(marriage))?;
    if !event.kind.has_partner() || !event.participants.contains(person) {
        return Err(EditError::PartnerNotAllowed);
    }
    let mut operations = draft_person_operations(tree, draft)?;
    operations.push(Operation::UpdateEvent {
        old: event.clone(),
        new: Event {
            participants: Participants::couple(person, draft.record.person.id),
            ..event.clone()
        },
    });
    operations.extend(draft_event_operations(draft));
    Ok(Command::new(CommandKind::AddSpouse, operations))
}

/// The parents of a new family of `parent` and `other_parent`, each in the
/// slot of their sex.
fn couple(
    tree: &FamilyTree,
    parent: PersonId,
    other_parent: Option<PersonId>,
) -> Result<Parents, EditError> {
    if other_parent == Some(parent) {
        return Err(EditError::SameParent);
    }
    let couple: Vec<PersonId> = std::iter::once(parent).chain(other_parent).collect();
    for &person in &couple {
        if tree.person(person).is_none() {
            return Err(ModelError::PersonNotFound(person).into());
        }
    }
    with_added(tree, Parents::default(), &couple)
        .map(|(parents, _)| parents)
        .ok_or(EditError::BothParentsKnown)
}

/// The operations making every person of `wanted` a parent of `child`.
///
/// A child with a family gets them in its free slots, and their full
/// siblings with them; when the family then holds the same couple as
/// another family, its children move to that family. A child without a
/// family joins the family of the couple when `join_couple` is set and it
/// exists, else a new family.
fn join_parents(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    wanted: &[PersonId],
    join_couple: bool,
) -> Result<Vec<Operation>, EditError> {
    let family = tree.family_of(child);
    let siblings: Vec<PersonId> = match family {
        Some(family) => tree.family_children(family).to_vec(),
        None => vec![child],
    };
    for &parent in wanted {
        if siblings
            .iter()
            .any(|sibling| *sibling == parent || tree.is_ancestor(*sibling, parent))
        {
            return Err(EditError::Cycle);
        }
    }
    let mut operations = Vec::new();
    match family {
        Some(family) => {
            let record = *tree
                .family(family)
                .ok_or(ModelError::FamilyNotFound(family))?;
            let (parents, placed) =
                with_added(tree, record.parents, wanted).ok_or(EditError::BothParentsKnown)?;
            let existing = family_of_couple(tree, &parents).filter(|other| *other != family);
            match existing {
                Some(other) if parents.is_full() => {
                    operations.extend(families::absorb(tree, record, other, &[]));
                }
                _ => operations.extend(placed.into_iter().map(|(slot, parent)| {
                    Operation::SetFamilyParent {
                        family,
                        slot,
                        old: None,
                        new: Some(parent),
                    }
                })),
            }
        }
        None => {
            let (parents, _) =
                with_added(tree, Parents::default(), wanted).ok_or(EditError::BothParentsKnown)?;
            let existing = join_couple
                .then(|| family_of_couple(tree, &parents))
                .flatten();
            let family = match existing {
                Some(family) => family,
                None => {
                    let family = Family {
                        id: ids.family(),
                        parents,
                    };
                    operations.push(Operation::InsertFamily(family));
                    family.id
                }
            };
            operations.push(Operation::SetChildFamily {
                child,
                old: None,
                new: Some(family),
            });
        }
    }
    let fixes = couple_order_fixes(tree, &operations);
    operations.extend(fixes);
    Ok(operations)
}

/// The sex suggested for a new parent of `child`: female when their only
/// parent is a man, male otherwise.
pub fn suggested_parent_sex(tree: &FamilyTree, child: PersonId) -> Sex {
    let parents = tree.parents(child);
    let only = match (parents.first, parents.second) {
        (Some(only), None) | (None, Some(only)) => tree.person(only).map(|parent| parent.sex),
        _ => None,
    };
    match only {
        Some(Sex::Male) => Sex::Female,
        _ => Sex::Male,
    }
}

/// The partner a new marriage of `owner` is shared with: the first of
/// `draft_partners` for a draft, else the latest partner of the person of the
/// tree.
fn default_partner(
    tree: &FamilyTree,
    owner: PersonId,
    draft_partners: Option<&[PersonId]>,
) -> Option<PersonId> {
    match draft_partners {
        Some(partners) => partners
            .iter()
            .copied()
            .find(|partner| *partner != owner && tree.person(*partner).is_some()),
        None => tree.partners_by_recency(owner).into_iter().next(),
    }
}

/// Applies `change` to `record`. `draft_partners` holds the partners of a
/// draft's person (see [`PersonDraft::with_partners`]), `None` for a person
/// of the tree.
fn apply_change(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    record: &mut PersonRecord,
    created: &mut Created,
    draft_partners: Option<&[PersonId]>,
    change: Change,
) -> Result<ChangeEffect, EditError> {
    let person = &mut record.person;
    let mut effect = ChangeEffect::default();
    match change {
        Change::FirstNames(text) => {
            person.first_names = text.split(',').map(str::to_owned).collect();
        }
        Change::LastName(text) => person.last_name = text,
        Change::MarriedName(text) => person.married_name = Some(text),
        Change::Nicknames(text) => {
            person.nicknames = text.split(',').map(str::to_owned).collect();
        }
        Change::Sex(sex) => person.sex = sex,
        Change::Professions(text) => {
            person.professions = text.split(',').map(str::to_owned).collect();
        }
        Change::Noble(noble) => {
            person.noble_title = match (noble, person.noble_title.take()) {
                (false, _) => None,
                (true, title) => Some(title.unwrap_or_default()),
            };
        }
        Change::Title(text) => person.noble_title = Some(text),
        Change::Alive(alive) => person.alive = alive,
        Change::Notes(text) => person.notes = text,
        Change::Picture(picture) => person.picture = picture,
        Change::Date(target, date) => {
            if let Some(event) = event_mut(ids, record, target, !date.is_unknown())? {
                event.date = date;
            }
            drop_empty_unique(record, target);
        }
        Change::Place(target, input) => {
            let place = resolve_place(tree, ids, created, input);
            if let Some(event) = event_mut(ids, record, target, place.is_some())? {
                event.place = place;
            }
            drop_empty_unique(record, target);
        }
        Change::Description(target, text) => {
            let text = text.trim().to_owned();
            if let Some(event) = event_mut(ids, record, target, !text.is_empty())? {
                event.description = text;
            }
            drop_empty_unique(record, target);
        }
        Change::Source(target, text) => {
            let text = text.trim().to_owned();
            if let Some(event) = event_mut(ids, record, target, !text.is_empty())? {
                event.source = text;
            }
            drop_empty_unique(record, target);
        }
        Change::Kind(id, input) => {
            let kind = resolve_kind(tree, ids, created, input)?;
            let owner = record.person.id;
            if kind.is_unique_per_person()
                && record.events.iter().any(|event| {
                    event.id != id && event.kind == kind && event.participants.contains(owner)
                })
            {
                return Err(EditError::UniqueEvent(kind));
            }
            let index = record
                .index(EventRef::Event(id))
                .ok_or(ModelError::EventNotFound(id))?;
            // An event becoming a marriage is shared with the latest
            // partner, as a new one would be.
            let becomes_marriage = kind == EventKind::Marriage
                && record.events[index].kind != EventKind::Marriage
                && record.events[index].participants.is_only(owner);
            let partner = becomes_marriage
                .then(|| default_partner(tree, owner, draft_partners))
                .flatten();
            let event = &mut record.events[index];
            event.kind = kind;
            if kind != EventKind::Marriage {
                event.ceremony = None;
            }
            if let Some(partner) = partner {
                event.associates.retain(|id| *id != partner);
                event.participants = Participants::couple(owner, partner);
            }
            if !kind.allows_participants(event.participants.len()) {
                // The owner first, then the others while the kind allows;
                // those left over become the first other persons.
                let mut kept: Vec<PersonId> = std::iter::once(owner)
                    .chain(event.participants.others(owner))
                    .collect();
                let mut associates = kept.split_off(kind.max_participants().min(kept.len()));
                for person in event.associates.drain(..) {
                    if !associates.contains(&person) {
                        associates.push(person);
                    }
                }
                event.participants =
                    Participants::new(kept).unwrap_or_else(|| Participants::single(owner));
                event.associates = associates;
            }
        }
        Change::Partner(id, partner) => {
            let owner = record.person.id;
            let index = record
                .index(EventRef::Event(id))
                .ok_or(ModelError::EventNotFound(id))?;
            let event = &mut record.events[index];
            if !event.kind.has_partner() {
                return Err(EditError::PartnerNotAllowed);
            }
            event.participants = match partner {
                None => Participants::single(owner),
                Some(partner) => {
                    if partner == owner {
                        return Err(EditError::PartnerNotAllowed);
                    }
                    if tree.person(partner).is_none() {
                        return Err(ModelError::PersonNotFound(partner).into());
                    }
                    event.associates.retain(|id| *id != partner);
                    Participants::couple(owner, partner)
                }
            };
        }
        Change::Ceremony(id, ceremony) => {
            let index = record
                .index(EventRef::Event(id))
                .ok_or(ModelError::EventNotFound(id))?;
            let event = &mut record.events[index];
            if ceremony.is_some() && event.kind != EventKind::Marriage {
                return Err(ModelError::CeremonyNotAllowed(id).into());
            }
            event.ceremony = ceremony;
        }
        Change::AddAssociate(target, person) => {
            if tree.person(person).is_none() {
                return Err(ModelError::PersonNotFound(person).into());
            }
            if person == record.person.id {
                return Err(EditError::AlreadyInEvent);
            }
            if let Some(event) = event_mut(ids, record, target, true)? {
                if event.participants.contains(person) {
                    return Err(EditError::AlreadyInEvent);
                }
                if !event.associates.contains(&person) {
                    event.associates.push(person);
                }
            }
        }
        Change::RemoveAssociate(target, person) => {
            if let Some(index) = record.index(target) {
                record.events[index].associates.retain(|id| *id != person);
            }
            drop_empty_unique(record, target);
        }
        Change::Link(id, person) => {
            let event = linkable_event(record, id)?;
            if !event.associates.contains(&person) {
                return Err(EditError::NotInEvent);
            }
            event.associates.retain(|id| *id != person);
            event.participants = event.participants.with(person);
        }
        Change::Unlink(id, person) => {
            unlink(record, id, person)?.associates.push(person);
        }
        Change::RemoveLinked(id, person) => {
            unlink(record, id, person)?;
        }
        Change::AddEvent(input) => {
            let kind = resolve_kind(tree, ids, created, input)?;
            let owner = record.person.id;
            if kind.is_unique_per_person() && record.unique_event(kind).is_some() {
                return Err(EditError::UniqueEvent(kind));
            }
            let participants = match kind {
                EventKind::Marriage => match default_partner(tree, owner, draft_partners) {
                    Some(partner) => Participants::couple(owner, partner),
                    None => Participants::single(owner),
                },
                _ => Participants::single(owner),
            };
            let event = Event::new(ids.event(), kind, participants);
            effect.added_event = Some(event.id);
            record.events.push(event);
        }
        Change::RemoveEvent(target) => {
            if let Some(index) = record.index(target) {
                record.events.remove(index);
            }
        }
        Change::MergeDuplicates(id) => {
            let kept = record
                .index(EventRef::Event(id))
                .ok_or(ModelError::EventNotFound(id))?;
            let mut merged = record.events[kept].clone();
            let copies: Vec<Event> = record
                .events
                .iter()
                .filter(|event| event.is_duplicate_of(&merged))
                .cloned()
                .collect();
            for copy in &copies {
                merged.absorb(copy);
            }
            record.events[kept] = merged;
            record
                .events
                .retain(|event| !copies.iter().any(|copy| copy.id == event.id));
        }
        Change::RenamePlace(..) => {}
    }
    record.person = record.person.clone().normalized();
    if record.unique_event(EventKind::Death).is_some() {
        record.person.alive = false;
    }
    Ok(effect)
}

/// The event a change applies to. The birth or death is created when it does
/// not exist yet and `create` is set (the change gives it a value).
fn event_mut<'a>(
    ids: &mut Ids<'_>,
    record: &'a mut PersonRecord,
    target: EventRef,
    create: bool,
) -> Result<Option<&'a mut Event>, EditError> {
    if let Some(index) = record.index(target) {
        return Ok(Some(&mut record.events[index]));
    }
    let kind = match target {
        EventRef::Birth => EventKind::Birth,
        EventRef::Death => EventKind::Death,
        EventRef::Event(id) => return Err(ModelError::EventNotFound(id).into()),
    };
    if !create {
        return Ok(None);
    }
    let owner = record.person.id;
    record
        .events
        .push(Event::new(ids.event(), kind, Participants::single(owner)));
    Ok(record.events.last_mut())
}

/// The event `id` of the record, when its other persons can be linked to it.
fn linkable_event(record: &mut PersonRecord, id: EventId) -> Result<&mut Event, EditError> {
    let index = record
        .index(EventRef::Event(id))
        .ok_or(ModelError::EventNotFound(id))?;
    let event = &mut record.events[index];
    if !event.kind.can_be_linked() {
        return Err(EditError::LinkNotAllowed);
    }
    Ok(event)
}

/// Takes `person`, linked to the event `id` of the record, out of the
/// persons it is about, and returns the event. The person of the record
/// stays, so that the event is still part of their life.
fn unlink(
    record: &mut PersonRecord,
    id: EventId,
    person: PersonId,
) -> Result<&mut Event, EditError> {
    let owner = record.person.id;
    let event = linkable_event(record, id)?;
    if person == owner || !event.participants.contains(person) {
        return Err(EditError::NotInEvent);
    }
    if let Some(participants) = event.participants.without(|id| id == person) {
        event.participants = participants;
    }
    Ok(event)
}

/// A birth or death left without any information nor other person is
/// removed.
fn drop_empty_unique(record: &mut PersonRecord, target: EventRef) {
    if !matches!(target, EventRef::Birth | EventRef::Death) {
        return;
    }
    if let Some(index) = record.index(target) {
        let event = &record.events[index];
        let empty = event.date.is_unknown()
            && event.place.is_none()
            && event.description.is_empty()
            && event.source.is_empty()
            && event.associates.is_empty();
        if empty {
            record.events.remove(index);
        }
    }
}

fn resolve_place(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    created: &mut Created,
    input: PlaceInput,
) -> Option<EventPlace> {
    match input {
        PlaceInput::None => None,
        PlaceInput::Existing(id) => {
            let known = tree.place(id).is_some() || created.places.iter().any(|p| p.id == id);
            known.then_some(EventPlace::Record(id))
        }
        PlaceInput::FreeText(text) => {
            let text = text.trim();
            (!text.is_empty()).then(|| EventPlace::FreeText(text.to_owned()))
        }
        PlaceInput::New(name) => {
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            let folded = fold(name);
            let existing = tree
                .places()
                .chain(created.places.iter())
                .filter(|place| fold(&place.name) == folded)
                .map(|place| place.id)
                .min();
            let id = existing.unwrap_or_else(|| {
                let place = Place {
                    id: ids.place(),
                    name: name.to_owned(),
                };
                let id = place.id;
                created.places.push(place);
                id
            });
            Some(EventPlace::Record(id))
        }
    }
}

fn resolve_kind(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    created: &mut Created,
    input: KindInput,
) -> Result<EventKind, EditError> {
    match input {
        KindInput::Existing(EventKind::Custom(id)) => {
            let known =
                tree.event_type(id).is_some() || created.event_types.iter().any(|t| t.id == id);
            if known {
                Ok(EventKind::Custom(id))
            } else {
                Err(ModelError::EventTypeNotFound(id).into())
            }
        }
        KindInput::Existing(kind) => Ok(kind),
        KindInput::NewCustom(name) => {
            let name = name.trim();
            if name.is_empty() {
                return Err(EditError::EmptyTypeName);
            }
            let folded = fold(name);
            let existing = tree
                .event_types()
                .chain(created.event_types.iter())
                .filter(|event_type| fold(&event_type.name) == folded)
                .map(|event_type| event_type.id)
                .min();
            let id = existing.unwrap_or_else(|| {
                let event_type = CustomEventType {
                    id: ids.event_type(),
                    name: name.to_owned(),
                };
                let id = event_type.id;
                created.event_types.push(event_type);
                id
            });
            Ok(EventKind::Custom(id))
        }
    }
}

#[cfg(test)]
mod tests;
