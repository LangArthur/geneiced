//! Sosa-Stradonitz numbering.
//!
//! The root person is number 1. For a person numbered n, the parent in the
//! first slot is 2n and the parent in the second slot is 2n + 1. A number is
//! therefore the path from the root person to an ancestor, written in binary:
//! after the leading 1, each bit is a parent slot (0 for the first slot, 1 for
//! the second). A repeated ancestor has one number per path.
//!
//! Numbers double at each generation and exceed 64 bits after 64
//! generations, so they are arbitrary-precision integers.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::id::PersonId;
use crate::relationship::ParentSlot;
use crate::tree::FamilyTree;

/// A Sosa-Stradonitz number, never zero.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Sosa(Repr);

#[derive(Clone, PartialEq, Eq, Hash)]
enum Repr {
    /// Numbers that fit in 64 bits, the common case: no allocation.
    Small(u64),
    /// Little-endian 64-bit limbs; the last limb is never zero and there are
    /// at least two limbs.
    Large(Box<[u64]>),
}

impl Sosa {
    /// The root person.
    pub const ROOT: Sosa = Sosa(Repr::Small(1));

    /// The number `value`, or `None` for zero.
    pub fn new(value: u64) -> Option<Sosa> {
        (value > 0).then_some(Sosa(Repr::Small(value)))
    }

    fn from_limbs(mut limbs: Vec<u64>) -> Sosa {
        while limbs.len() > 1 && limbs.last() == Some(&0) {
            limbs.pop();
        }
        match limbs.as_slice() {
            [] => Sosa::ROOT,
            [single] => Sosa(Repr::Small(*single)),
            _ => Sosa(Repr::Large(limbs.into_boxed_slice())),
        }
    }

    fn limbs(&self) -> &[u64] {
        match &self.0 {
            Repr::Small(value) => std::slice::from_ref(value),
            Repr::Large(limbs) => limbs,
        }
    }

    /// The number of the parent in `slot`: 2n or 2n + 1.
    pub fn parent(&self, slot: ParentSlot) -> Sosa {
        let bit = u64::from(slot == ParentSlot::Second);
        if let Repr::Small(value) = self.0
            && value < 1 << 63
        {
            return Sosa(Repr::Small(value << 1 | bit));
        }
        let limbs = self.limbs();
        let mut shifted = Vec::with_capacity(limbs.len() + 1);
        let mut carry = bit;
        for limb in limbs {
            shifted.push(limb << 1 | carry);
            carry = limb >> 63;
        }
        shifted.push(carry);
        Sosa::from_limbs(shifted)
    }

    /// The number of the child this ancestor descends to, `None` for the root
    /// person.
    pub fn child(&self) -> Option<Sosa> {
        match &self.0 {
            Repr::Small(value) => Sosa::new(value >> 1),
            Repr::Large(limbs) => {
                let mut shifted = vec![0; limbs.len()];
                let mut carry = 0;
                for (index, limb) in limbs.iter().enumerate().rev() {
                    shifted[index] = limb >> 1 | carry;
                    carry = limb << 63;
                }
                Some(Sosa::from_limbs(shifted))
            }
        }
    }

    /// The slot this ancestor occupies for their child, `None` for the root
    /// person.
    pub fn slot(&self) -> Option<ParentSlot> {
        if self.is_root() {
            return None;
        }
        Some(match self.limbs()[0] & 1 {
            0 => ParentSlot::First,
            _ => ParentSlot::Second,
        })
    }

    pub fn is_root(&self) -> bool {
        self.0 == Repr::Small(1)
    }

    /// Number of generations between the root person and this ancestor: 0
    /// for the root person, 1 for the parents, and so on.
    pub fn generation(&self) -> u32 {
        let limbs = self.limbs();
        let last = limbs[limbs.len() - 1];
        let full_limbs = u32::try_from(limbs.len() - 1).unwrap_or(u32::MAX);
        full_limbs.saturating_mul(64) + (63 - last.leading_zeros())
    }

    /// The parent slots leading from the root person to this ancestor, the
    /// root person's own parent first.
    pub fn path(&self) -> impl Iterator<Item = ParentSlot> + '_ {
        let generation = self.generation();
        let limbs = self.limbs();
        (0..generation).rev().map(move |bit| {
            let limb = limbs[(bit / 64) as usize];
            match (limb >> (bit % 64)) & 1 {
                0 => ParentSlot::First,
                _ => ParentSlot::Second,
            }
        })
    }

    /// The person this number designates, following parent links from the
    /// root person. `None` when a link along the path is missing.
    pub fn resolve(&self, tree: &FamilyTree) -> Option<PersonId> {
        self.path()
            .try_fold(tree.root(), |person, slot| tree.parents(person).get(slot))
    }

    /// Divides the number by `divisor` in place, returning the remainder.
    fn div_rem_small(limbs: &mut [u64], divisor: u64) -> u64 {
        let mut remainder: u128 = 0;
        for limb in limbs.iter_mut().rev() {
            let current = remainder << 64 | u128::from(*limb);
            // Both fit: the quotient is below 2^64 because remainder < divisor.
            *limb = u64::try_from(current / u128::from(divisor)).unwrap_or(u64::MAX);
            remainder = current % u128::from(divisor);
        }
        u64::try_from(remainder).unwrap_or_default()
    }
}

impl Ord for Sosa {
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (self.limbs(), other.limbs());
        a.len()
            .cmp(&b.len())
            .then_with(|| a.iter().rev().cmp(b.iter().rev()))
    }
}

impl PartialOrd for Sosa {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Sosa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Small(value) => write!(f, "{value}"),
            Repr::Large(limbs) => {
                // Base 10^19 chunks, the largest power of ten below 2^64.
                const CHUNK: u64 = 10_000_000_000_000_000_000;
                let mut limbs = limbs.to_vec();
                let mut chunks = Vec::new();
                while limbs.iter().any(|limb| *limb != 0) {
                    chunks.push(Sosa::div_rem_small(&mut limbs, CHUNK));
                    while limbs.len() > 1 && limbs.last() == Some(&0) {
                        limbs.pop();
                    }
                }
                let mut chunks = chunks.iter().rev();
                if let Some(first) = chunks.next() {
                    write!(f, "{first}")?;
                }
                for chunk in chunks {
                    write!(f, "{chunk:019}")?;
                }
                Ok(())
            }
        }
    }
}

impl fmt::Debug for Sosa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sosa({self})")
    }
}

/// The smallest Sosa number of every person reachable from the root person.
///
/// The smallest number follows the shortest path from the root person, and
/// the first slot at each step when several paths have the same length.
pub fn smallest_numbers(tree: &FamilyTree) -> HashMap<PersonId, Sosa> {
    let mut numbers = HashMap::with_capacity(tree.person_count());
    breadth_first(tree, |person, sosa| {
        numbers.insert(person, sosa.clone());
        false
    });
    numbers
}

/// The smallest Sosa number of `person`, `None` when they are not an
/// ancestor of the root person (nor the root person).
pub fn smallest_number(tree: &FamilyTree, person: PersonId) -> Option<Sosa> {
    let mut found = None;
    breadth_first(tree, |current, sosa| {
        if current == person {
            found = Some(sosa.clone());
            return true;
        }
        false
    });
    found
}

/// Visits every person reachable from the root person once, with their
/// smallest Sosa number, in increasing order of numbers. Stops when `visit`
/// returns `true`.
fn breadth_first(tree: &FamilyTree, mut visit: impl FnMut(PersonId, &Sosa) -> bool) {
    let mut seen = HashSet::with_capacity(tree.person_count());
    let mut queue = VecDeque::from([(tree.root(), Sosa::ROOT)]);
    seen.insert(tree.root());
    // Numbers enter the queue in increasing order: the parents of a smaller
    // number are smaller than the parents of a larger one, and a level is
    // fully queued before the next. The first visit is therefore the smallest.
    while let Some((person, sosa)) = queue.pop_front() {
        if visit(person, &sosa) {
            return;
        }
        for (slot, parent) in tree.parents(person).iter() {
            if seen.insert(parent) {
                queue.push_back((parent, sosa.parent(slot)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::Operation;
    use crate::person::Person;

    fn sosa(value: u64) -> Sosa {
        Sosa::new(value).unwrap()
    }

    /// The number reached by `generations` steps through the first slot,
    /// that is 2^generations.
    fn power_of_two(generations: u32) -> Sosa {
        (0..generations).fold(Sosa::ROOT, |sosa, _| sosa.parent(ParentSlot::First))
    }

    #[test]
    fn parents_are_2n_and_2n_plus_1() {
        assert_eq!(Sosa::ROOT.parent(ParentSlot::First), sosa(2));
        assert_eq!(Sosa::ROOT.parent(ParentSlot::Second), sosa(3));
        assert_eq!(sosa(6).parent(ParentSlot::Second), sosa(13));
        assert_eq!(sosa(13).child(), Some(sosa(6)));
        assert_eq!(sosa(13).slot(), Some(ParentSlot::Second));
        assert_eq!(sosa(12).slot(), Some(ParentSlot::First));
        assert_eq!(Sosa::ROOT.child(), None);
        assert_eq!(Sosa::ROOT.slot(), None);
        assert_eq!(Sosa::new(0), None);
    }

    #[test]
    fn generations_and_paths() {
        assert_eq!(Sosa::ROOT.generation(), 0);
        assert_eq!(sosa(3).generation(), 1);
        assert_eq!(sosa(13).generation(), 3);
        // 13 = 0b1101: second, first, second.
        assert_eq!(
            sosa(13).path().collect::<Vec<_>>(),
            [ParentSlot::Second, ParentSlot::First, ParentSlot::Second]
        );
        assert_eq!(Sosa::ROOT.path().count(), 0);
    }

    #[test]
    fn numbers_grow_beyond_64_bits() {
        let big = power_of_two(64);
        assert_eq!(big.generation(), 64);
        assert_eq!(big.to_string(), "18446744073709551616");
        let bigger = big.parent(ParentSlot::Second);
        assert_eq!(bigger.to_string(), "36893488147419103233");
        assert_eq!(bigger.child(), Some(big.clone()));
        assert_eq!(bigger.slot(), Some(ParentSlot::Second));
        assert_eq!(big.child(), Some(power_of_two(63)));
        assert!(matches!(power_of_two(63).0, Repr::Small(_)));

        let huge = power_of_two(200);
        assert_eq!(huge.generation(), 200);
        assert_eq!(
            huge.to_string(),
            "1606938044258990275541962092341162602522202993782792835301376"
        );
        assert_eq!(huge.path().count(), 200);
        assert!(huge.path().all(|slot| slot == ParentSlot::First));
    }

    #[test]
    fn ordering_is_numeric() {
        let mut numbers = vec![power_of_two(70), sosa(3), power_of_two(64), sosa(2)];
        numbers.sort();
        assert_eq!(
            numbers,
            [sosa(2), sosa(3), power_of_two(64), power_of_two(70)]
        );
        assert!(power_of_two(64).parent(ParentSlot::Second) > power_of_two(65));
        assert!(power_of_two(65) > power_of_two(64).parent(ParentSlot::Second).child().unwrap());
    }

    /// Root 1 with parents 2 and 3; 3's first parent is 2 (pedigree collapse:
    /// person 2 has Sosa numbers 2 and 6).
    fn collapsed_tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(0)));
        let root = tree.root();
        let a = tree.new_person_id();
        let b = tree.new_person_id();
        let link = |child, slot, parent| Operation::SetParent {
            child,
            slot,
            old: None,
            new: Some(parent),
        };
        tree.apply_all(&[
            Operation::InsertPerson(Person::new(a)),
            Operation::InsertPerson(Person::new(b)),
            link(root, ParentSlot::First, a),
            link(root, ParentSlot::Second, b),
            link(b, ParentSlot::First, a),
        ])
        .unwrap();
        tree
    }

    #[test]
    fn numbers_resolve_to_persons() {
        let tree = collapsed_tree();
        let id = PersonId::from_raw;
        assert_eq!(Sosa::ROOT.resolve(&tree), Some(id(1)));
        assert_eq!(sosa(2).resolve(&tree), Some(id(2)));
        assert_eq!(sosa(3).resolve(&tree), Some(id(3)));
        assert_eq!(sosa(6).resolve(&tree), Some(id(2)));
        assert_eq!(sosa(7).resolve(&tree), None);
        assert_eq!(sosa(4).resolve(&tree), None);
    }

    #[test]
    fn smallest_numbers_follow_the_shortest_path() {
        let tree = collapsed_tree();
        let id = PersonId::from_raw;
        let numbers = smallest_numbers(&tree);
        assert_eq!(numbers.len(), 3);
        assert_eq!(numbers[&id(1)], Sosa::ROOT);
        assert_eq!(numbers[&id(2)], sosa(2));
        assert_eq!(numbers[&id(3)], sosa(3));
        assert_eq!(smallest_number(&tree, id(2)), Some(sosa(2)));
        assert_eq!(smallest_number(&tree, id(99)), None);
    }

    #[test]
    fn smallest_numbers_prefer_the_first_slot_at_equal_depth() {
        // Root 1, parents 2 and 3, and person 4 is a parent of both: first
        // slot of 3 (number 6) and second slot of 2 (number 5).
        let mut tree = collapsed_tree();
        let root = tree.root();
        let shared = tree.new_person_id();
        let father = tree.parents(root).first.unwrap();
        let mother = tree.parents(root).second.unwrap();
        // Replace the collapse of the fixture by a shared grandparent.
        tree.apply_all(&[
            Operation::SetParent {
                child: mother,
                slot: ParentSlot::First,
                old: Some(father),
                new: None,
            },
            Operation::InsertPerson(Person::new(shared)),
            Operation::SetParent {
                child: mother,
                slot: ParentSlot::First,
                old: None,
                new: Some(shared),
            },
            Operation::SetParent {
                child: father,
                slot: ParentSlot::Second,
                old: None,
                new: Some(shared),
            },
        ])
        .unwrap();
        assert_eq!(smallest_number(&tree, shared), Some(sosa(5)));
    }
}
