//! Changing the root person of a tree.
//!
//! The root person is the person the tree is built from: Sosa number 1, the
//! start of the generations counted by the statistics, the person the
//! family tree is connected to. Another person of the family tree can take
//! their place; an outside person cannot. The change cannot be undone (see
//! [`Document::change_root`](crate::Document::change_root)).
//!
//! The persons of the family tree are decided by [`Membership`]: today,
//! everyone parent and child links connect to the root person. A new root
//! person chosen among them is linked to the same persons, so nobody leaves
//! the family tree. Who leaves is still computed, from the membership before
//! and after the change, so that the change and its summary keep working
//! if the rule of membership changes.

use crate::edit::EditError;
use crate::history::{Command, CommandKind};
use crate::id::PersonId;
use crate::membership::Membership;
use crate::operation::Operation;
use crate::tree::{FamilyTree, ModelError};

/// What making another person the root person does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootChange {
    pub command: Command,
    /// The persons of the family tree who become outside persons, by
    /// identifier.
    pub leaving: Vec<PersonId>,
}

/// Plans making `person` the root person of `tree`. Refused for the current
/// root person and for an outside person.
pub fn plan_change_root(tree: &FamilyTree, person: PersonId) -> Result<RootChange, EditError> {
    if tree.person(person).is_none() {
        return Err(ModelError::PersonNotFound(person).into());
    }
    let former = tree.root();
    if person == former {
        return Err(EditError::AlreadyRoot);
    }
    let before = Membership::new(tree);
    if !before.in_tree(person) {
        return Err(EditError::OutsideRoot);
    }
    // The command changes nothing but the root person.
    let after = Membership::with_root(tree, person);
    let mut leaving: Vec<PersonId> = tree
        .persons()
        .map(|record| record.id)
        .filter(|id| before.in_tree(*id) && !after.in_tree(*id))
        .collect();
    leaving.sort();
    Ok(RootChange {
        command: Command::new(
            CommandKind::ChangeRoot,
            vec![Operation::SetRoot {
                old: former,
                new: person,
            }],
        ),
        leaving,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::Person;
    use crate::relationship::ParentSlot;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    /// Root 1 with father 2 and mother 3; 4 is the root's child with 5, whose
    /// mother is 6 (the root's daughter-in-law's mother); 7 is an outside
    /// person, with a child 8.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        for raw in 2..=8 {
            tree.apply(&Operation::InsertPerson(Person::new(id(raw))))
                .unwrap();
        }
        tree.link_parent(id(1), ParentSlot::First, id(2)).unwrap();
        tree.link_parent(id(1), ParentSlot::Second, id(3)).unwrap();
        tree.link_parent(id(4), ParentSlot::First, id(1)).unwrap();
        tree.link_parent(id(4), ParentSlot::Second, id(5)).unwrap();
        tree.link_parent(id(5), ParentSlot::Second, id(6)).unwrap();
        tree.link_parent(id(8), ParentSlot::First, id(7)).unwrap();
        tree
    }

    #[test]
    fn a_person_of_the_tree_becomes_the_root_person_and_nobody_leaves() {
        let mut tree = tree();
        // The daughter-in-law's mother, the furthest from the root person.
        let change = plan_change_root(&tree, id(6)).unwrap();
        assert_eq!(change.command.kind, CommandKind::ChangeRoot);
        assert_eq!(
            change.command.operations,
            [Operation::SetRoot {
                old: id(1),
                new: id(6),
            }]
        );
        assert!(change.leaving.is_empty());

        let before = Membership::new(&tree);
        tree.apply_all(&change.command.operations).unwrap();
        assert_eq!(tree.root(), id(6));
        // As planned, the membership lost nobody.
        let after = Membership::new(&tree);
        assert_eq!(after, before);
        assert!(!after.in_tree(id(7)));
    }

    #[test]
    fn the_root_person_and_outside_persons_cannot_become_the_root_person() {
        let tree = tree();
        assert_eq!(plan_change_root(&tree, id(1)), Err(EditError::AlreadyRoot));
        assert_eq!(plan_change_root(&tree, id(7)), Err(EditError::OutsideRoot));
        assert_eq!(plan_change_root(&tree, id(8)), Err(EditError::OutsideRoot));
        assert_eq!(
            plan_change_root(&tree, id(99)),
            Err(EditError::Model(ModelError::PersonNotFound(id(99))))
        );
    }

    #[test]
    fn membership_follows_the_root_it_is_computed_from() {
        let tree = tree();
        // From the outside person, only their own family is connected.
        let outside = Membership::with_root(&tree, id(7));
        assert!(outside.in_tree(id(7)) && outside.in_tree(id(8)));
        assert!(!outside.in_tree(id(1)));
        assert_eq!(outside.tree_count(), 2);
        assert_eq!(outside.outside_count(), 6);
    }
}
