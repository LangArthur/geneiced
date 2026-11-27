//! Deleting a person.
//!
//! Deleting a person of the family tree deletes them and everyone the
//! deletion cuts off from the root person: their ancestors that are not
//! linked to the root person through another line (repeated nodes), and the
//! siblings, partners or descendants hanging only from them. Nobody becomes
//! an outside person by surprise. Deleting an outside person deletes only
//! them. The whole deletion is one command.

use std::collections::HashSet;

use crate::edit::{EditError, orphan_removals};
use crate::event::Event;
use crate::families::is_useful;
use crate::history::{Command, CommandKind};
use crate::id::{FamilyId, PersonId};
use crate::membership::connected;
use crate::operation::Operation;
use crate::tree::{FamilyTree, ModelError};

/// The persons deleted with `person`, sorted by identifier.
pub fn persons_to_delete(tree: &FamilyTree, person: PersonId) -> Result<Vec<PersonId>, EditError> {
    if person == tree.root() {
        return Err(EditError::RootPerson);
    }
    if tree.person(person).is_none() {
        return Err(ModelError::PersonNotFound(person).into());
    }
    let before = connected(tree, tree.root(), None);
    if !before.contains(&person) {
        return Ok(vec![person]);
    }
    let after = connected(tree, tree.root(), Some(person));
    let mut deleted: Vec<PersonId> = before
        .into_iter()
        .filter(|id| !after.contains(id))
        .collect();
    deleted.sort();
    Ok(deleted)
}

/// Plans deleting `person` (see [`persons_to_delete`]). The deleted persons
/// leave their events, and events left without anybody they are about are
/// deleted (with their other persons); they leave the events they were
/// present at; they leave their families, and families left without a
/// child with a parent (or without several children) are deleted.
pub fn plan_delete(tree: &FamilyTree, person: PersonId) -> Result<Command, EditError> {
    let deleted = persons_to_delete(tree, person)?;
    let set: HashSet<PersonId> = deleted.iter().copied().collect();
    let gone = |id: PersonId| set.contains(&id);
    let mut operations = Vec::new();

    let mut pairs: Vec<_> = tree
        .distinct_pairs()
        .filter(|pair| gone(pair.first()) || gone(pair.second()))
        .collect();
    pairs.sort();
    operations.extend(pairs.into_iter().map(Operation::UnmarkDistinct));

    let mut touched: Vec<&Event> = tree
        .events()
        .filter(|event| event.persons().any(gone))
        .collect();
    touched.sort_by_key(|event| event.id);
    let mut removed_events = Vec::new();
    for event in touched {
        match event.participants.without(gone) {
            Some(participants) => operations.push(Operation::UpdateEvent {
                old: event.clone(),
                new: Event {
                    participants,
                    associates: event
                        .associates
                        .iter()
                        .copied()
                        .filter(|id| !gone(*id))
                        .collect(),
                    ..event.clone()
                },
            }),
            None => {
                removed_events.push(event.clone());
                operations.push(Operation::RemoveEvent(event.clone()));
            }
        }
    }

    let mut families: Vec<FamilyId> = deleted
        .iter()
        .flat_map(|id| {
            tree.family_of(*id)
                .into_iter()
                .chain(tree.families_as_parent(*id).iter().copied())
        })
        .collect();
    families.sort();
    families.dedup();
    for family in families {
        let Some(record) = tree.family(family).copied() else {
            continue;
        };
        let mut children = tree.family_children(family).to_vec();
        children.sort();
        let children_left = children.iter().filter(|child| !gone(**child)).count();
        let parents_left = record
            .parents
            .iter()
            .filter(|(_, parent)| !gone(*parent))
            .count();
        let keep = is_useful(parents_left, children_left);
        for child in children {
            if gone(child) || !keep {
                operations.push(Operation::SetChildFamily {
                    child,
                    old: Some(family),
                    new: None,
                });
            }
        }
        if keep {
            for (slot, parent) in record.parents.iter() {
                if gone(parent) {
                    operations.push(Operation::SetFamilyParent {
                        family,
                        slot,
                        old: Some(parent),
                        new: None,
                    });
                }
            }
        } else {
            operations.push(Operation::RemoveFamily(record));
        }
    }

    for &id in &deleted {
        if let Some(record) = tree.person(id) {
            operations.push(Operation::RemovePerson(record.clone()));
        }
    }
    operations.extend(orphan_removals(tree, &removed_events, &[]));
    Ok(Command::new(CommandKind::DeletePersons, operations))
}

#[cfg(test)]
mod tests;
