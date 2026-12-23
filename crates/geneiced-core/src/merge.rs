//! Merging two records of the same person (suspected duplicates), and
//! marking two persons as distinct.
//!
//! The person the merge is started from has priority: their information is
//! kept, and fields they leave empty are filled from the other record. The
//! other record's children, events and parents move to the kept person: the
//! two families they are children of become one (their children are then
//! full siblings), and the families they are parents in pass to the kept
//! person. When both records have a different parent in the same slot, the
//! merge is refused: those parents must be merged first, from the oldest
//! generation down. The root person always keeps their
//! record, so that the tree keeps its root.

use std::collections::HashSet;

use crate::couple::couple_order_fixes;
use crate::edit::{EditError, orphan_removals};
use crate::event::{Event, EventKind, Participants};
use crate::families::{absorb, family_of_couple, is_useful};
use crate::history::{Command, CommandKind};
use crate::id::PersonId;
use crate::operation::{DistinctPair, Operation};
use crate::person::{Person, Sex};
use crate::tree::{FamilyTree, ModelError};

/// Plans marking `a` and `b` as two different persons.
pub fn plan_mark_distinct(
    tree: &FamilyTree,
    a: PersonId,
    b: PersonId,
) -> Result<Option<Command>, EditError> {
    let pair = DistinctPair::new(a, b).ok_or(EditError::SamePerson)?;
    for person in [a, b] {
        if tree.person(person).is_none() {
            return Err(ModelError::PersonNotFound(person).into());
        }
    }
    if tree.is_distinct(a, b) {
        return Ok(None);
    }
    Ok(Some(Command::new(
        CommandKind::MarkDistinct,
        vec![Operation::MarkDistinct(pair)],
    )))
}

/// Plans merging `other` into `chosen`, whose information has priority.
pub fn plan_merge(
    tree: &FamilyTree,
    chosen: PersonId,
    other: PersonId,
) -> Result<Command, EditError> {
    if chosen == other {
        return Err(EditError::SamePerson);
    }
    let chosen_record = tree
        .person(chosen)
        .ok_or(ModelError::PersonNotFound(chosen))?;
    let other_record = tree
        .person(other)
        .ok_or(ModelError::PersonNotFound(other))?;
    if tree.is_ancestor(chosen, other) || tree.is_ancestor(other, chosen) {
        return Err(EditError::Cycle);
    }
    // The root person cannot be removed: they keep their record.
    let (survivor, removed) = if other == tree.root() {
        (other, chosen)
    } else {
        (chosen, other)
    };
    let mut parent_families = tree.families_as_parent(removed).to_vec();
    parent_families.sort();
    for family in &parent_families {
        if tree
            .family(*family)
            .is_some_and(|family| family.parents.contains(survivor))
        {
            return Err(EditError::SharedChild);
        }
    }

    let mut operations = Vec::new();
    // Persons marked as distinct from the removed record are distinct from
    // the survivor too.
    let pairs = tree.distinct_pairs_of(removed);
    let transferred: Vec<DistinctPair> = pairs
        .iter()
        .filter_map(|pair| pair.other(removed))
        .filter(|other| *other != survivor && !tree.is_distinct(survivor, *other))
        .filter_map(|other| DistinctPair::new(survivor, other))
        .collect();
    operations.extend(pairs.into_iter().map(Operation::UnmarkDistinct));
    operations.extend(transferred.into_iter().map(Operation::MarkDistinct));
    operations.extend(child_family_operations(tree, survivor, removed)?);

    // The families of the removed record as a parent pass to the survivor.
    for family in parent_families {
        let Some(record) = tree.family(family).copied() else {
            continue;
        };
        let Some(slot) = record.parents.slot_of(removed) else {
            continue;
        };
        operations.push(Operation::SetFamilyParent {
            family,
            slot,
            old: Some(removed),
            new: Some(survivor),
        });
        let mut moved = record;
        moved.parents.set(slot, Some(survivor));
        // The survivor and the same partner may already have a family.
        if moved.parents.is_full()
            && let Some(existing) = family_of_couple(tree, &moved.parents)
        {
            operations.extend(absorb(tree, moved, existing, &[]));
        }
    }

    let (old_events, new_events, event_operations) =
        merge_events(tree, survivor, removed, survivor == chosen);
    operations.extend(event_operations);

    let mut merged = merged_person(survivor, chosen_record, other_record);
    if [survivor, removed]
        .into_iter()
        .any(|person| tree.unique_event(person, EventKind::Death).is_some())
    {
        merged.alive = false;
    }
    if let Some(current) = tree.person(survivor)
        && *current != merged
    {
        operations.push(Operation::UpdatePerson {
            old: current.clone(),
            new: merged,
        });
    }
    // The merged sex or the moved links may leave a woman on the left of a
    // man.
    let fixes = couple_order_fixes(tree, &operations);
    operations.extend(fixes);
    if let Some(record) = tree.person(removed) {
        operations.push(Operation::RemovePerson(record.clone()));
    }
    operations.extend(orphan_removals(tree, &old_events, &new_events));
    Ok(Command::new(CommandKind::MergePersons, operations))
}

/// The operations giving the survivor the family the removed record is a
/// child of: the two families become one, with the parents of both.
fn child_family_operations(
    tree: &FamilyTree,
    survivor: PersonId,
    removed: PersonId,
) -> Result<Vec<Operation>, EditError> {
    let Some(gone) = tree.family_of(removed) else {
        return Ok(Vec::new());
    };
    let gone_record = *tree.family(gone).ok_or(ModelError::FamilyNotFound(gone))?;
    let leave = Operation::SetChildFamily {
        child: removed,
        old: Some(gone),
        new: None,
    };
    let Some(kept) = tree.family_of(survivor) else {
        return Ok(vec![
            leave,
            Operation::SetChildFamily {
                child: survivor,
                old: None,
                new: Some(gone),
            },
        ]);
    };
    let kept_record = *tree.family(kept).ok_or(ModelError::FamilyNotFound(kept))?;
    if kept == gone {
        // Two siblings were the same person.
        let mut operations = vec![leave];
        let children = tree.family_children(kept).len() - 1;
        if !is_useful(kept_record.parents.count(), children) {
            operations.push(Operation::SetChildFamily {
                child: survivor,
                old: Some(kept),
                new: None,
            });
            operations.push(Operation::RemoveFamily(kept_record));
        }
        return Ok(operations);
    }
    // Each parent of the removed record keeps their slot, which must be free
    // or hold the same person.
    let mut parents = kept_record.parents;
    let mut placed = Vec::new();
    for (slot, parent) in gone_record.parents.iter() {
        if parents.contains(parent) {
            continue;
        }
        if parents.get(slot).is_some() {
            return Err(EditError::ParentsDiffer);
        }
        parents.set(slot, Some(parent));
        placed.push((slot, parent));
    }
    let mut operations = vec![leave];
    operations.extend(absorb(tree, gone_record, kept, &[removed]));
    operations.extend(
        placed
            .into_iter()
            .map(|(slot, parent)| Operation::SetFamilyParent {
                family: kept,
                slot,
                old: None,
                new: Some(parent),
            }),
    );
    // The couple may now be the one of a third family.
    if parents.is_full()
        && let Some(third) = family_of_couple(tree, &parents)
        && third != kept
        && third != gone
        && let Some(third_record) = tree.family(third).copied()
    {
        operations.extend(absorb(tree, third_record, kept, &[]));
    }
    Ok(operations)
}

/// The events a merge changes: the versions they replace and their new
/// versions (for the orphan check), and the operations.
struct EventChanges {
    survivor: PersonId,
    removed: PersonId,
    old: Vec<Event>,
    new: Vec<Event>,
    operations: Vec<Operation>,
}

impl EventChanges {
    /// Replaces `old` with `new`, where the survivor takes the removed
    /// record's place among the other persons.
    fn update(&mut self, old: &Event, mut new: Event) {
        new.replace_associate(self.removed, self.survivor);
        if new != *old {
            self.old.push(old.clone());
            self.new.push(new.clone());
            self.operations.push(Operation::UpdateEvent {
                old: old.clone(),
                new,
            });
        }
    }

    fn remove(&mut self, event: &Event) {
        self.old.push(event.clone());
        self.operations.push(Operation::RemoveEvent(event.clone()));
    }
}

/// The operations moving the removed person's events to the survivor, with
/// the events they replace and the new versions (for the orphan check).
/// Births and deaths are combined into one event. Where the removed record
/// is one of the other persons of an event, the survivor takes their place
/// (unless they already belong to the event).
fn merge_events(
    tree: &FamilyTree,
    survivor: PersonId,
    removed: PersonId,
    survivor_has_priority: bool,
) -> (Vec<Event>, Vec<Event>, Vec<Operation>) {
    let mut changes = EventChanges {
        survivor,
        removed,
        old: Vec::new(),
        new: Vec::new(),
        operations: Vec::new(),
    };
    let mut handled: HashSet<_> = HashSet::new();
    for kind in [EventKind::Birth, EventKind::Death] {
        let kept = tree.unique_event(survivor, kind);
        let Some(gone) = tree.unique_event(removed, kind) else {
            continue;
        };
        handled.insert(gone.id);
        match kept {
            None => {
                let moved = Event {
                    participants: Participants::single(survivor),
                    ..gone.clone()
                };
                changes.update(gone, moved);
            }
            Some(kept) => {
                handled.insert(kept.id);
                let (priority, fallback) = if survivor_has_priority {
                    (kept, gone)
                } else {
                    (gone, kept)
                };
                let combined = Event {
                    id: kept.id,
                    participants: Participants::single(survivor),
                    ..combined_event(priority, fallback)
                };
                changes.remove(gone);
                changes.update(kept, combined);
            }
        }
    }
    for event in tree.events_of(removed) {
        if handled.contains(&event.id) {
            continue;
        }
        let participants = event.participants.replaced(removed, survivor);
        // A marriage of the two records of the same person. A linked event
        // they alone shared stays, as an event of the survivor.
        if event.kind.has_partner()
            && event.participants.contains(survivor)
            && participants.len() == 1
        {
            changes.remove(event);
        } else {
            let moved = Event {
                participants,
                ..event.clone()
            };
            changes.update(event, moved);
        }
    }
    for event in tree.events_with_associate(removed) {
        if !handled.contains(&event.id) {
            changes.update(event, event.clone());
        }
    }
    (changes.old, changes.new, changes.operations)
}

/// Joins two texts, keeping both when they differ.
fn joined(priority: &str, fallback: &str, separator: &str) -> String {
    if priority.is_empty() || priority == fallback {
        fallback.to_owned()
    } else if fallback.is_empty() {
        priority.to_owned()
    } else {
        format!("{priority}{separator}{fallback}")
    }
}

/// `priority`'s fields, empty ones filled from `fallback`; differing texts
/// are both kept, and the other persons of both are listed.
fn combined_event(priority: &Event, fallback: &Event) -> Event {
    let mut associates = priority.associates.clone();
    for person in &fallback.associates {
        if !associates.contains(person) {
            associates.push(*person);
        }
    }
    Event {
        date: if priority.date.is_unknown() {
            fallback.date
        } else {
            priority.date
        },
        place: priority.place.clone().or_else(|| fallback.place.clone()),
        description: joined(&priority.description, &fallback.description, "; "),
        source: joined(&priority.source, &fallback.source, "; "),
        associates,
        ..priority.clone()
    }
}

/// The merged person: `priority`'s fields, empty ones filled from
/// `fallback`, under the identifier `id`.
fn merged_person(id: PersonId, priority: &Person, fallback: &Person) -> Person {
    // Nicknames and professions are joined.
    let united = |priority: &[String], fallback: &[String]| {
        let mut list = priority.to_vec();
        for item in fallback {
            if !list.contains(item) {
                list.push(item.clone());
            }
        }
        list
    };
    Person {
        id,
        first_names: if priority.first_names.is_empty() {
            fallback.first_names.clone()
        } else {
            priority.first_names.clone()
        },
        last_name: if priority.last_name.is_empty() {
            fallback.last_name.clone()
        } else {
            priority.last_name.clone()
        },
        married_name: priority
            .married_name
            .clone()
            .or_else(|| fallback.married_name.clone()),
        nicknames: united(&priority.nicknames, &fallback.nicknames),
        sex: if priority.sex == Sex::Unknown {
            fallback.sex
        } else {
            priority.sex
        },
        professions: united(&priority.professions, &fallback.professions),
        // Noble when either record is, with the first known title.
        noble_title: match (&priority.noble_title, &fallback.noble_title) {
            (Some(title), Some(other)) if title.is_empty() => Some(other.clone()),
            (Some(title), _) => Some(title.clone()),
            (None, other) => other.clone(),
        },
        alive: priority.alive || fallback.alive,
        picture: priority
            .picture
            .clone()
            .or_else(|| fallback.picture.clone()),
        notes: joined(&priority.notes, &fallback.notes, "\n\n"),
    }
    .normalized()
}

#[cfg(test)]
mod tests;
