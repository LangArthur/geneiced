//! The order of a couple of parents: when one parent is a man and the other a
//! woman, the man is in the first slot (drawn on the left, Sosa number 2n)
//! and the woman in the second.
//!
//! Plans that link parents or change sexes end with the operations restoring
//! this order wherever they would break it ([`couple_order_fixes`]), so that
//! undoing the plan restores the previous order too.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::id::{FamilyId, PersonId};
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

/// The operations swapping the two parents of `family`: no intermediate
/// state has the same parent twice.
fn swap(family: FamilyId, first: PersonId, second: PersonId) -> [Operation; 3] {
    [
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::First,
            old: Some(first),
            new: None,
        },
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::Second,
            old: Some(second),
            new: Some(first),
        },
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::First,
            old: None,
            new: Some(second),
        },
    ]
}

/// The operations to run after `operations` (planned on `tree`) so that
/// every couple they touch has the man on the left: the families whose
/// parents they change, and the families of persons whose sex they change.
pub(crate) fn couple_order_fixes(tree: &FamilyTree, operations: &[Operation]) -> Vec<Operation> {
    let mut sexes: HashMap<PersonId, Sex> = HashMap::new();
    let mut parents: HashMap<FamilyId, Parents> = HashMap::new();
    let mut removed: HashSet<FamilyId> = HashSet::new();
    let mut families: BTreeSet<FamilyId> = BTreeSet::new();
    for operation in operations {
        match operation {
            Operation::InsertPerson(person) => {
                sexes.insert(person.id, person.sex);
            }
            Operation::UpdatePerson { old, new } if old.sex != new.sex => {
                sexes.insert(new.id, new.sex);
                families.extend(tree.families_as_parent(new.id));
            }
            Operation::InsertFamily(family) => {
                parents.insert(family.id, family.parents);
                removed.remove(&family.id);
                families.insert(family.id);
            }
            Operation::RemoveFamily(family) => {
                removed.insert(family.id);
            }
            Operation::SetFamilyParent {
                family, slot, new, ..
            } => {
                parents
                    .entry(*family)
                    .or_insert_with(|| {
                        tree.family(*family)
                            .map(|family| family.parents)
                            .unwrap_or_default()
                    })
                    .set(*slot, *new);
                families.insert(*family);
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
    for family in families {
        if removed.contains(&family) {
            continue;
        }
        let final_parents = parents.get(&family).copied().unwrap_or_else(|| {
            tree.family(family)
                .map(|family| family.parents)
                .unwrap_or_default()
        });
        if reversed(final_parents, sex_of)
            && let (Some(first), Some(second)) = (final_parents.first, final_parents.second)
        {
            fixes.extend(swap(family, first, second));
        }
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::Person;
    use crate::relationship::Family;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    fn person(raw: i64, sex: Sex) -> Person {
        Person {
            sex,
            ..Person::new(id(raw))
        }
    }

    /// Root 1 with a woman (2) in the first slot and a person of unknown sex
    /// (3) in the second, in family 1; person 4 is their other child.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        tree.apply_all(&[
            Operation::InsertPerson(person(2, Sex::Female)),
            Operation::InsertPerson(person(3, Sex::Unknown)),
            Operation::InsertPerson(person(4, Sex::Unknown)),
        ])
        .unwrap();
        tree.link_parent(id(1), ParentSlot::First, id(2)).unwrap();
        tree.link_parent(id(1), ParentSlot::Second, id(3)).unwrap();
        let family = tree.family_of(id(1));
        tree.apply(&Operation::SetChildFamily {
            child: id(4),
            old: None,
            new: family,
        })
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
        // The whole family follows, the other child included.
        for child in [1, 4] {
            let parents = tree.parents(id(child));
            assert_eq!((parents.first, parents.second), (Some(id(3)), Some(id(2))));
        }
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
    fn a_new_family_is_checked_with_the_final_sexes() {
        let tree = FamilyTree::new("Test", Person::new(id(0)));
        let family = Family {
            id: FamilyId::from_raw(1),
            parents: Parents {
                first: Some(id(2)),
                second: Some(id(3)),
            },
        };
        let operations = [
            Operation::InsertPerson(person(2, Sex::Female)),
            Operation::InsertPerson(person(3, Sex::Male)),
            Operation::InsertFamily(family),
            Operation::SetChildFamily {
                child: id(1),
                old: None,
                new: Some(family.id),
            },
        ];
        let fixes = couple_order_fixes(&tree, &operations);
        let mut tree = tree;
        tree.apply_all(&operations).unwrap();
        tree.apply_all(&fixes).unwrap();
        let parents = tree.parents(id(1));
        assert_eq!((parents.first, parents.second), (Some(id(3)), Some(id(2))));
    }

    #[test]
    fn removed_families_are_not_fixed() {
        let tree = tree();
        let record = *tree.family(FamilyId::from_raw(1)).unwrap();
        let operations = [
            Operation::UpdatePerson {
                old: person(3, Sex::Unknown),
                new: person(3, Sex::Male),
            },
            Operation::RemoveFamily(record),
        ];
        assert!(couple_order_fixes(&tree, &operations).is_empty());
    }
}
