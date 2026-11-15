//! The order of a couple of parents: when one parent is a man and the other a
//! woman, the man is in the first slot (drawn on the left, Sosa number 2n)
//! and the woman in the second.
//!
//! Plans that link parents or change sexes end with the operations restoring
//! this order wherever they would break it ([`couple_order_fixes`]), so that
//! undoing the plan restores the previous order too.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::id::PersonId;
use crate::operation::Operation;
use crate::person::Sex;
use crate::relationship::{ParentSlot, Parents};
use crate::tree::FamilyTree;

/// Whether `parents` are a woman in the first slot and a man in the second.
fn reversed(parents: Parents, sex_of: impl Fn(PersonId) -> Sex) -> bool {
    match (parents.first, parents.second) {
        (Some(first), Some(second)) => sex_of(first) == Sex::Female && sex_of(second) == Sex::Male,
        _ => false,
    }
}

/// The operations swapping the two parents of `child`: no intermediate state
/// has the same parent twice.
fn swap(child: PersonId, first: PersonId, second: PersonId) -> [Operation; 3] {
    [
        Operation::SetParent {
            child,
            slot: ParentSlot::First,
            old: Some(first),
            new: None,
        },
        Operation::SetParent {
            child,
            slot: ParentSlot::Second,
            old: Some(second),
            new: Some(first),
        },
        Operation::SetParent {
            child,
            slot: ParentSlot::First,
            old: None,
            new: Some(second),
        },
    ]
}

/// The operations to run after `operations` (planned on `tree`) so that
/// every couple of parents they touch has the man on the left: the children
/// whose parent links they change, and the children of persons whose sex
/// they change.
pub(crate) fn couple_order_fixes(tree: &FamilyTree, operations: &[Operation]) -> Vec<Operation> {
    let mut sexes: HashMap<PersonId, Sex> = HashMap::new();
    let mut parents: HashMap<PersonId, Parents> = HashMap::new();
    let mut removed: HashSet<PersonId> = HashSet::new();
    let mut children: BTreeSet<PersonId> = BTreeSet::new();
    for operation in operations {
        match operation {
            Operation::InsertPerson(person) => {
                sexes.insert(person.id, person.sex);
                removed.remove(&person.id);
            }
            Operation::RemovePerson(person) => {
                removed.insert(person.id);
            }
            Operation::UpdatePerson { old, new } if old.sex != new.sex => {
                sexes.insert(new.id, new.sex);
                children.extend(tree.children(new.id));
            }
            Operation::SetParent {
                child, slot, new, ..
            } => {
                parents
                    .entry(*child)
                    .or_insert_with(|| tree.parents(*child))
                    .set(*slot, *new);
                children.insert(*child);
            }
            _ => {}
        }
    }
    let sex_of = |person: PersonId| {
        sexes
            .get(&person)
            .copied()
            .or_else(|| tree.person(person).map(|person| person.sex))
            .unwrap_or_default()
    };
    let mut fixes = Vec::new();
    for child in children {
        if removed.contains(&child) {
            continue;
        }
        let final_parents = parents
            .get(&child)
            .copied()
            .unwrap_or_else(|| tree.parents(child));
        if reversed(final_parents, sex_of)
            && let (Some(first), Some(second)) = (final_parents.first, final_parents.second)
        {
            fixes.extend(swap(child, first, second));
        }
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::Person;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    fn person(raw: i64, sex: Sex) -> Person {
        Person {
            sex,
            ..Person::new(id(raw))
        }
    }

    fn link(child: i64, slot: ParentSlot, parent: i64) -> Operation {
        Operation::SetParent {
            child: id(child),
            slot,
            old: None,
            new: Some(id(parent)),
        }
    }

    /// Root 1 with a woman (2) in the first slot and a person of unknown sex
    /// (3) in the second.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        tree.apply_all(&[
            Operation::InsertPerson(person(2, Sex::Female)),
            Operation::InsertPerson(person(3, Sex::Unknown)),
            link(1, ParentSlot::First, 2),
            link(1, ParentSlot::Second, 3),
        ])
        .unwrap();
        tree
    }

    #[test]
    fn a_man_and_a_woman_are_swapped_when_reversed() {
        let mut tree = tree();
        let update = Operation::UpdatePerson {
            old: person(3, Sex::Unknown),
            new: person(3, Sex::Male),
        };
        let mut operations = vec![update];
        let fixes = couple_order_fixes(&tree, &operations);
        assert_eq!(fixes.len(), 3);
        operations.extend(fixes);
        tree.apply_all(&operations).unwrap();
        let parents = tree.parents(id(1));
        assert_eq!((parents.first, parents.second), (Some(id(3)), Some(id(2))));
    }

    #[test]
    fn other_couples_keep_their_order() {
        let tree = tree();
        for sex in [Sex::Female, Sex::Unknown] {
            let update = Operation::UpdatePerson {
                old: person(3, Sex::Unknown),
                new: person(3, sex),
            };
            assert!(couple_order_fixes(&tree, &[update]).is_empty());
        }
        // The man already on the left.
        let update = Operation::UpdatePerson {
            old: person(2, Sex::Female),
            new: person(2, Sex::Male),
        };
        assert!(couple_order_fixes(&tree, &[update]).is_empty());
        // No change of sex or links: nothing to check.
        let rename = Operation::UpdatePerson {
            old: person(3, Sex::Unknown),
            new: Person {
                last_name: "Corbel".into(),
                ..person(3, Sex::Unknown)
            },
        };
        assert!(couple_order_fixes(&tree, &[rename]).is_empty());
    }

    #[test]
    fn a_new_parent_link_is_checked_with_the_final_sexes() {
        let tree = FamilyTree::new("Test", Person::new(id(0)));
        let operations = [
            Operation::InsertPerson(person(2, Sex::Female)),
            Operation::InsertPerson(person(3, Sex::Male)),
            link(1, ParentSlot::First, 2),
            link(1, ParentSlot::Second, 3),
        ];
        let fixes = couple_order_fixes(&tree, &operations);
        let mut tree = tree;
        tree.apply_all(&operations).unwrap();
        tree.apply_all(&fixes).unwrap();
        let parents = tree.parents(id(1));
        assert_eq!((parents.first, parents.second), (Some(id(3)), Some(id(2))));
    }
}
