//! Merging two records of the same person (suspected duplicates), and
//! marking two persons as distinct.
//!
//! The person the merge is started from has priority: their information is
//! kept, and fields they leave empty are filled from the other record. The
//! other record's children, events and parents move to the kept person. When
//! both records have a different parent in the same slot, the merge is
//! refused: those parents must be merged first, from the oldest generation
//! down. The root person always keeps their record, so that the tree keeps
//! its root.

use std::collections::HashSet;

use crate::couple::couple_order_fixes;
use crate::edit::{EditError, orphan_removals};
use crate::event::{Event, EventKind, Participants};
use crate::history::{Command, CommandKind};
use crate::id::PersonId;
use crate::operation::{DistinctPair, Operation};
use crate::person::{Person, Sex};
use crate::relationship::ParentSlot;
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
    let survivor_parents = tree.parents(survivor);
    let removed_parents = tree.parents(removed);

    let mut children = tree.children(removed).to_vec();
    children.sort();
    let mut relinked = Vec::new();
    for child in children {
        let parents = tree.parents(child);
        if parents.slot_of(survivor).is_some() {
            return Err(EditError::SharedChild);
        }
        if let Some(slot) = parents.slot_of(removed) {
            relinked.push((child, slot));
        }
    }
    let mut moved_parents = Vec::new();
    for (slot, parent) in removed_parents.iter() {
        if survivor_parents.slot_of(parent).is_some() {
            continue;
        }
        match survivor_parents.get(slot) {
            None => moved_parents.push((slot, parent)),
            Some(_) => return Err(EditError::ParentsDiffer),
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
    for (slot, parent) in removed_parents.iter() {
        operations.push(set_parent(removed, slot, Some(parent), None));
    }
    for (child, slot) in relinked {
        operations.push(set_parent(child, slot, Some(removed), Some(survivor)));
    }
    for (slot, parent) in moved_parents {
        operations.push(set_parent(survivor, slot, None, Some(parent)));
    }

    let (old_events, new_events, event_operations) =
        merge_events(tree, survivor, removed, survivor == chosen);
    operations.extend(event_operations);

    let merged = merged_person(survivor, chosen_record, other_record);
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

fn set_parent(
    child: PersonId,
    slot: ParentSlot,
    old: Option<PersonId>,
    new: Option<PersonId>,
) -> Operation {
    Operation::SetParent {
        child,
        slot,
        old,
        new,
    }
}

/// The operations moving the removed person's events to the survivor, with
/// the events they replace and the new versions (for the orphan check).
/// Births and deaths are combined into one event.
fn merge_events(
    tree: &FamilyTree,
    survivor: PersonId,
    removed: PersonId,
    survivor_has_priority: bool,
) -> (Vec<Event>, Vec<Event>, Vec<Operation>) {
    let mut old_events = Vec::new();
    let mut new_events = Vec::new();
    let mut operations = Vec::new();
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
                    participants: Participants::Single(survivor),
                    ..gone.clone()
                };
                old_events.push(gone.clone());
                new_events.push(moved.clone());
                operations.push(Operation::UpdateEvent {
                    old: gone.clone(),
                    new: moved,
                });
            }
            Some(kept) => {
                let (priority, fallback) = if survivor_has_priority {
                    (kept, gone)
                } else {
                    (gone, kept)
                };
                let combined = Event {
                    id: kept.id,
                    participants: Participants::Single(survivor),
                    ..combined_event(priority, fallback)
                };
                old_events.push(gone.clone());
                operations.push(Operation::RemoveEvent(gone.clone()));
                if combined != *kept {
                    old_events.push(kept.clone());
                    new_events.push(combined.clone());
                    operations.push(Operation::UpdateEvent {
                        old: kept.clone(),
                        new: combined,
                    });
                }
            }
        }
    }
    for event in tree.events_of(removed) {
        if handled.contains(&event.id) {
            continue;
        }
        let swap = |id: PersonId| if id == removed { survivor } else { id };
        let participants = match event.participants {
            Participants::Single(id) => Participants::Single(swap(id)),
            Participants::Couple(a, b) => Participants::Couple(swap(a), swap(b)),
        };
        old_events.push(event.clone());
        match participants {
            // An event shared by the two records of the same person.
            Participants::Couple(a, b) if a == b => {
                operations.push(Operation::RemoveEvent(event.clone()));
            }
            participants => {
                let moved = Event {
                    participants,
                    ..event.clone()
                };
                new_events.push(moved.clone());
                operations.push(Operation::UpdateEvent {
                    old: event.clone(),
                    new: moved,
                });
            }
        }
    }
    (old_events, new_events, operations)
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

fn combined_event(priority: &Event, fallback: &Event) -> Event {
    Event {
        date: if priority.date.is_unknown() {
            fallback.date
        } else {
            priority.date
        },
        place: priority.place.clone().or_else(|| fallback.place.clone()),
        description: joined(&priority.description, &fallback.description, "; "),
        source: joined(&priority.source, &fallback.source, "; "),
        ..priority.clone()
    }
}

/// The merged person: `priority`'s fields, empty ones filled from
/// `fallback`, under the identifier `id`.
fn merged_person(id: PersonId, priority: &Person, fallback: &Person) -> Person {
    let mut nicknames = priority.nicknames.clone();
    for nickname in &fallback.nicknames {
        if !nicknames.contains(nickname) {
            nicknames.push(nickname.clone());
        }
    }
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
        nicknames,
        sex: if priority.sex == Sex::Unknown {
            fallback.sex
        } else {
            priority.sex
        },
        profession: if priority.profession.is_empty() {
            fallback.profession.clone()
        } else {
            priority.profession.clone()
        },
        // Noble when either record is, with the first known title.
        noble_title: match (&priority.noble_title, &fallback.noble_title) {
            (Some(title), Some(other)) if title.is_empty() => Some(other.clone()),
            (Some(title), _) => Some(title.clone()),
            (None, other) => other.clone(),
        },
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
