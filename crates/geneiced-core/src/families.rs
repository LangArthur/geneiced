//! Planning changes to families: linking a parent to a child's family,
//! finding the family of a couple, and moving the children of a family into
//! another one.
//!
//! A family is a couple of parents and their children, who are full
//! siblings: a couple has a single family. Two families holding the same two
//! known parents are merged by the plans that would create them. Families
//! with a single known parent are never merged, because their unknown
//! parents may differ.

use std::collections::{HashMap, HashSet};

use crate::id::{FamilyId, Ids, PersonId};
use crate::operation::Operation;
use crate::relationship::{Family, ParentSlot, Parents};
use crate::tree::FamilyTree;

/// The operations making `parent` the parent of `child` in `slot`: in the
/// child's family (so of their full siblings too), or in a new family when
/// the child has none. The slot must be free.
pub fn link_parent(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    child: PersonId,
    slot: ParentSlot,
    parent: PersonId,
) -> Vec<Operation> {
    match tree.family_of(child) {
        Some(family) => vec![Operation::SetFamilyParent {
            family,
            slot,
            old: None,
            new: Some(parent),
        }],
        None => {
            let mut family = Family::new(ids.family());
            family.parents.set(slot, Some(parent));
            vec![
                Operation::InsertFamily(family),
                Operation::SetChildFamily {
                    child,
                    old: None,
                    new: Some(family.id),
                },
            ]
        }
    }
}

/// The operations linking each `(child, slot, parent)` in order, as
/// [`link_parent`] one after the other would: the first link of a child
/// without a family creates it, the next ones fill its slots. For tests and
/// generated trees.
#[cfg(any(test, feature = "test-support"))]
pub fn parent_link_operations(
    tree: &FamilyTree,
    ids: &mut Ids<'_>,
    links: &[(PersonId, ParentSlot, PersonId)],
) -> Vec<Operation> {
    let mut created: HashMap<PersonId, FamilyId> = HashMap::new();
    let mut operations = Vec::new();
    for &(child, slot, parent) in links {
        match tree
            .family_of(child)
            .or_else(|| created.get(&child).copied())
        {
            Some(family) => operations.push(Operation::SetFamilyParent {
                family,
                slot,
                old: None,
                new: Some(parent),
            }),
            None => {
                let mut family = Family::new(ids.family());
                family.parents.set(slot, Some(parent));
                created.insert(child, family.id);
                operations.push(Operation::InsertFamily(family));
                operations.push(Operation::SetChildFamily {
                    child,
                    old: None,
                    new: Some(family.id),
                });
            }
        }
    }
    operations
}

/// The family whose known parents are exactly `parents`, whatever their
/// slots (the smallest identifier when there are several). `None` when no
/// parent is known: such families are not found by their couple.
pub fn family_of_couple(tree: &FamilyTree, parents: &Parents) -> Option<FamilyId> {
    let (_, someone) = parents.iter().next()?;
    tree.families_as_parent(someone)
        .iter()
        .copied()
        .filter(|id| {
            tree.family(*id)
                .is_some_and(|family| family.parents.same_couple(parents))
        })
        .min()
}

/// Whether a family with this many known parents and children is worth
/// keeping: a child with a known parent, or several children (siblings).
pub(crate) fn is_useful(parents: usize, children: usize) -> bool {
    children >= 2 || (children >= 1 && parents >= 1)
}

/// `parents` with each person of `added` in the slot the slot rules give
/// them, or `None` when they do not fit in the free slots. Persons already
/// there are skipped.
pub(crate) fn with_added(
    tree: &FamilyTree,
    mut parents: Parents,
    added: &[PersonId],
) -> Option<(Parents, Vec<(ParentSlot, PersonId)>)> {
    let mut placed = Vec::new();
    for &person in added {
        if parents.contains(person) {
            continue;
        }
        let sex = tree
            .person(person)
            .map(|person| person.sex)
            .unwrap_or_default();
        let slot = parents.slot_for_new_parent(sex)?;
        parents.set(slot, Some(person));
        placed.push((slot, person));
    }
    Some((parents, placed))
}

/// The operations moving every child of `from` into `into`, then removing
/// `from`, whose record is `from_record` once its children are gone.
pub(crate) fn absorb(
    tree: &FamilyTree,
    from_record: Family,
    into: FamilyId,
    skipped: &[PersonId],
) -> Vec<Operation> {
    let mut children: Vec<PersonId> = tree
        .family_children(from_record.id)
        .iter()
        .copied()
        .filter(|child| !skipped.contains(child))
        .collect();
    children.sort();
    let mut operations: Vec<Operation> = children
        .into_iter()
        .map(|child| Operation::SetChildFamily {
            child,
            old: Some(from_record.id),
            new: Some(into),
        })
        .collect();
    operations.push(Operation::RemoveFamily(from_record));
    operations
}

/// The persons whose record, parents or children `operations` change, read
/// from `tree` once they applied: inserted, removed and updated persons,
/// the parents of inserted and removed families, the persons a family
/// parent replaces and the children of that family, and the children moved
/// between families with the parents of both families.
pub fn touched_persons(tree: &FamilyTree, operations: &[Operation]) -> HashSet<PersonId> {
    // Families removed by the operations are no longer in the tree.
    let mut records: HashMap<FamilyId, Parents> = HashMap::new();
    for operation in operations {
        if let Operation::InsertFamily(family) | Operation::RemoveFamily(family) = operation {
            records.insert(family.id, family.parents);
        }
    }
    let parents_of = |family: FamilyId| {
        tree.family(family)
            .map(|family| family.parents)
            .or_else(|| records.get(&family).copied())
            .unwrap_or_default()
    };
    let mut touched = HashSet::new();
    for operation in operations {
        match operation {
            Operation::InsertPerson(person)
            | Operation::RemovePerson(person)
            | Operation::UpdatePerson { new: person, .. } => {
                touched.insert(person.id);
            }
            Operation::InsertFamily(family) | Operation::RemoveFamily(family) => {
                touched.extend(family.parents.iter().map(|(_, parent)| parent));
            }
            Operation::SetFamilyParent {
                family, old, new, ..
            } => {
                touched.extend(old.iter().chain(new.iter()).copied());
                touched.extend(tree.family_children(*family).iter().copied());
            }
            Operation::SetChildFamily { child, old, new } => {
                touched.insert(*child);
                for family in old.iter().chain(new.iter()) {
                    touched.extend(parents_of(*family).iter().map(|(_, parent)| parent));
                }
            }
            _ => {}
        }
    }
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::{Person, Sex};

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        for (raw, sex) in [(2, Sex::Male), (3, Sex::Female), (4, Sex::Unknown)] {
            tree.apply(&Operation::InsertPerson(Person {
                sex,
                ..Person::new(id(raw))
            }))
            .unwrap();
        }
        tree.link_parent(id(1), ParentSlot::First, id(2)).unwrap();
        tree.link_parent(id(1), ParentSlot::Second, id(3)).unwrap();
        tree
    }

    #[test]
    fn a_parent_joins_the_family_or_a_new_one() {
        let mut tree = tree();
        let family = tree.family_of(id(1)).unwrap();
        // Person 4 has no family yet: a new one is created.
        let operations =
            tree.with_ids(|tree, ids| link_parent(tree, ids, id(4), ParentSlot::First, id(2)));
        assert!(matches!(operations[0], Operation::InsertFamily(_)));
        tree.apply_all(&operations).unwrap();
        assert_ne!(tree.family_of(id(4)), Some(family));
        assert_eq!(tree.parents(id(4)).first, Some(id(2)));
    }

    #[test]
    fn couples_are_found_whatever_their_slots() {
        let tree = tree();
        let family = tree.family_of(id(1));
        let swapped = Parents {
            first: Some(id(3)),
            second: Some(id(2)),
        };
        assert_eq!(family_of_couple(&tree, &swapped), family);
        let alone = Parents {
            first: Some(id(2)),
            second: None,
        };
        assert_eq!(family_of_couple(&tree, &alone), None);
        assert_eq!(family_of_couple(&tree, &Parents::default()), None);
    }

    #[test]
    fn added_parents_take_the_slots_of_their_sex() {
        let tree = tree();
        let only_mother = Parents {
            first: None,
            second: Some(id(3)),
        };
        let (parents, placed) = with_added(&tree, only_mother, &[id(2)]).unwrap();
        assert_eq!(parents.first, Some(id(2)));
        assert_eq!(placed, [(ParentSlot::First, id(2))]);
        let full = tree.parents(id(1));
        assert!(with_added(&tree, full, &[id(4)]).is_none());
        assert_eq!(with_added(&tree, full, &[id(2)]).unwrap().1, []);
    }

    #[test]
    fn useful_families_link_a_child_to_a_parent_or_siblings() {
        assert!(is_useful(1, 1));
        assert!(is_useful(0, 2));
        assert!(!is_useful(0, 1));
        assert!(!is_useful(2, 0));
    }
}
