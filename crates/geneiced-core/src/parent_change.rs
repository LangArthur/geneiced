//! Removing or replacing a parent of one person. Only that person changes
//! family: their full siblings keep their parents.

use crate::couple::couple_order_fixes;
use crate::edit::EditError;
use crate::families::{family_of_couple, is_useful, with_added};
use crate::history::{Command, CommandKind};
use crate::id::{Ids, PersonId};
use crate::operation::Operation;
use crate::relationship::{Family, ParentSlot, Parents};
use crate::tree::{FamilyTree, ModelError};

/// Plans removing `parent` from the parents of `child`. The child leaves
/// their family; their other parent, if any, stays their parent in a family
/// of their own, since families with a single known parent are never merged.
pub fn plan_remove_parent(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    parent: PersonId,
) -> Result<Command, EditError> {
    let (mut parents, slot) = parents_with(tree, child, parent)?;
    parents.set(slot, None);
    let operations = move_child(tree, ids, child, parents)?;
    Ok(Command::new(CommandKind::RemoveParent, operations))
}

/// Plans making the existing person `new` a parent of `child` in place of
/// `old`. The child leaves their family for the family of their new couple
/// of parents when it exists, else for a new one.
pub fn plan_replace_parent(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    old: PersonId,
    new: PersonId,
) -> Result<Command, EditError> {
    let (mut parents, slot) = parents_with(tree, child, old)?;
    if tree.person(new).is_none() {
        return Err(ModelError::PersonNotFound(new).into());
    }
    if parents.contains(new) {
        return Err(EditError::AlreadyParent);
    }
    if new == child || tree.is_ancestor(child, new) {
        return Err(EditError::Cycle);
    }
    parents.set(slot, None);
    let (parents, _) = with_added(tree, parents, &[new]).ok_or(EditError::BothParentsKnown)?;
    let mut operations = move_child(tree, ids, child, parents)?;
    let fixes = couple_order_fixes(tree, &operations);
    operations.extend(fixes);
    Ok(Command::new(CommandKind::ReplaceParent, operations))
}

/// The parents of `child`, and the slot of `parent` among them.
fn parents_with(
    tree: &FamilyTree,
    child: PersonId,
    parent: PersonId,
) -> Result<(Parents, ParentSlot), EditError> {
    for person in [child, parent] {
        if tree.person(person).is_none() {
            return Err(ModelError::PersonNotFound(person).into());
        }
    }
    let parents = tree.parents(child);
    let slot = parents.slot_of(parent).ok_or(EditError::NotParent)?;
    Ok((parents, slot))
}

/// The operations moving `child` from their family to a family of
/// `parents`: the family of that couple when both are known and it exists,
/// else a new one, or none when no parent is known. Their former family is
/// removed once it is no longer useful.
fn move_child(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    parents: Parents,
) -> Result<Vec<Operation>, EditError> {
    let family = tree.family_of(child).ok_or(EditError::NotParent)?;
    let record = *tree
        .family(family)
        .ok_or(ModelError::FamilyNotFound(family))?;
    let mut operations = Vec::new();
    let existing = if parents.is_full() {
        family_of_couple(tree, &parents)
    } else {
        None
    };
    let target = match existing {
        Some(existing) => Some(existing),
        None if parents.is_empty() => None,
        None => {
            let new_family = Family {
                id: ids.family(),
                parents,
            };
            operations.push(Operation::InsertFamily(new_family));
            Some(new_family.id)
        }
    };
    operations.push(Operation::SetChildFamily {
        child,
        old: Some(family),
        new: target,
    });
    let children_left = tree.family_children(family).len().saturating_sub(1);
    if !is_useful(record.parents.count(), children_left) {
        operations.push(Operation::RemoveFamily(record));
    }
    Ok(operations)
}

#[cfg(test)]
mod tests;
