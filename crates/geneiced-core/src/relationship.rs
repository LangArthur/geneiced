//! Families, parent slots and the slot rules that drive the tree layout and
//! Sosa numbers.

use crate::id::{FamilyId, PersonId};
use crate::person::Sex;

/// One of the two parent positions of a person.
///
/// For a child with Sosa number n, the parent in the first slot is drawn on
/// the father's side with number 2n, and the parent in the second slot on the
/// mother's side with number 2n + 1, whatever their sex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ParentSlot {
    First,
    Second,
}

impl ParentSlot {
    pub const ALL: [ParentSlot; 2] = [ParentSlot::First, ParentSlot::Second];

    pub fn other(self) -> ParentSlot {
        match self {
            ParentSlot::First => ParentSlot::Second,
            ParentSlot::Second => ParentSlot::First,
        }
    }

    /// The slot a parent of this sex takes when it is free.
    pub fn preferred_for(sex: Sex) -> Option<ParentSlot> {
        match sex {
            Sex::Male => Some(ParentSlot::First),
            Sex::Female => Some(ParentSlot::Second),
            Sex::Unknown => None,
        }
    }
}

/// The (at most two) parents of a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Parents {
    pub first: Option<PersonId>,
    pub second: Option<PersonId>,
}

impl Parents {
    pub fn get(&self, slot: ParentSlot) -> Option<PersonId> {
        match slot {
            ParentSlot::First => self.first,
            ParentSlot::Second => self.second,
        }
    }

    pub fn set(&mut self, slot: ParentSlot, parent: Option<PersonId>) {
        match slot {
            ParentSlot::First => self.first = parent,
            ParentSlot::Second => self.second = parent,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.first.is_none() && self.second.is_none()
    }

    pub fn is_full(&self) -> bool {
        self.first.is_some() && self.second.is_some()
    }

    /// Number of known parents.
    pub fn count(&self) -> usize {
        usize::from(self.first.is_some()) + usize::from(self.second.is_some())
    }

    pub fn contains(&self, person: PersonId) -> bool {
        self.first == Some(person) || self.second == Some(person)
    }

    /// Whether both hold the same known parents, whatever their slots.
    pub fn same_couple(&self, other: &Parents) -> bool {
        self.count() == other.count() && self.iter().all(|(_, parent)| other.contains(parent))
    }

    pub fn slot_of(&self, parent: PersonId) -> Option<ParentSlot> {
        ParentSlot::ALL
            .into_iter()
            .find(|slot| self.get(*slot) == Some(parent))
    }

    /// Present parents, first slot first.
    pub fn iter(&self) -> impl Iterator<Item = (ParentSlot, PersonId)> + '_ {
        ParentSlot::ALL
            .into_iter()
            .filter_map(|slot| self.get(slot).map(|id| (slot, id)))
    }

    /// The parent that is not `parent`, if any. Two parents form a couple.
    pub fn partner_of(&self, parent: PersonId) -> Option<PersonId> {
        let slot = self.slot_of(parent)?;
        self.get(slot.other())
    }

    /// The slot a new parent of the given sex takes, or `None` when both slots
    /// are taken.
    ///
    /// A male parent takes the first slot and a female parent the second, when
    /// that slot is free. Otherwise the parent takes the slot still available,
    /// the first one if both are free.
    pub fn slot_for_new_parent(&self, sex: Sex) -> Option<ParentSlot> {
        if let Some(preferred) = ParentSlot::preferred_for(sex)
            && self.get(preferred).is_none()
        {
            return Some(preferred);
        }
        ParentSlot::ALL
            .into_iter()
            .find(|slot| self.get(*slot).is_none())
    }

    /// The slot `parent` should move to after their sex changed to `new_sex`:
    /// the slot matching the new sex, if it is free.
    pub fn slot_after_sex_change(&self, parent: PersonId, new_sex: Sex) -> Option<ParentSlot> {
        let current = self.slot_of(parent)?;
        let preferred = ParentSlot::preferred_for(new_sex)?;
        (preferred != current && self.get(preferred).is_none()).then_some(preferred)
    }
}

/// A family: a couple of parents, each of them possibly unknown, and their
/// children, who are full siblings. Each person is a child of at most one
/// family; half-siblings are children of two families sharing a parent.
///
/// The children are not stored in the record: see
/// [`FamilyTree::family_children`](crate::tree::FamilyTree::family_children).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Family {
    pub id: FamilyId,
    pub parents: Parents,
}

impl Family {
    /// A family with no known parent.
    pub fn new(id: FamilyId) -> Self {
        Self {
            id,
            parents: Parents::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    #[test]
    fn first_parent_follows_their_sex() {
        let none = Parents::default();
        assert_eq!(none.slot_for_new_parent(Sex::Male), Some(ParentSlot::First));
        assert_eq!(
            none.slot_for_new_parent(Sex::Female),
            Some(ParentSlot::Second)
        );
        assert_eq!(
            none.slot_for_new_parent(Sex::Unknown),
            Some(ParentSlot::First)
        );
    }

    #[test]
    fn second_parent_takes_the_remaining_slot() {
        let father = Parents {
            first: Some(id(1)),
            second: None,
        };
        assert_eq!(
            father.slot_for_new_parent(Sex::Female),
            Some(ParentSlot::Second)
        );
        assert_eq!(
            father.slot_for_new_parent(Sex::Male),
            Some(ParentSlot::Second)
        );
        assert_eq!(
            father.slot_for_new_parent(Sex::Unknown),
            Some(ParentSlot::Second)
        );

        let mother = Parents {
            first: None,
            second: Some(id(2)),
        };
        assert_eq!(
            mother.slot_for_new_parent(Sex::Female),
            Some(ParentSlot::First)
        );

        let both = Parents {
            first: Some(id(1)),
            second: Some(id(2)),
        };
        assert_eq!(both.slot_for_new_parent(Sex::Male), None);
    }

    #[test]
    fn sex_change_moves_the_parent_only_to_a_free_matching_slot() {
        let alone = Parents {
            first: Some(id(1)),
            second: None,
        };
        assert_eq!(
            alone.slot_after_sex_change(id(1), Sex::Female),
            Some(ParentSlot::Second)
        );
        assert_eq!(alone.slot_after_sex_change(id(1), Sex::Male), None);
        assert_eq!(alone.slot_after_sex_change(id(1), Sex::Unknown), None);
        assert_eq!(alone.slot_after_sex_change(id(9), Sex::Female), None);

        let both = Parents {
            first: Some(id(1)),
            second: Some(id(2)),
        };
        assert_eq!(both.slot_after_sex_change(id(1), Sex::Female), None);
    }

    #[test]
    fn couples_are_compared_whatever_the_slots() {
        let a = Parents {
            first: Some(id(1)),
            second: Some(id(2)),
        };
        let swapped = Parents {
            first: Some(id(2)),
            second: Some(id(1)),
        };
        let alone = Parents {
            first: None,
            second: Some(id(1)),
        };
        assert!(a.same_couple(&swapped));
        assert!(!a.same_couple(&alone));
        assert!(alone.same_couple(&Parents {
            first: Some(id(1)),
            second: None
        }));
        assert_eq!(a.count(), 2);
        assert_eq!(Parents::default().count(), 0);
        assert!(alone.contains(id(1)));
        assert!(!alone.contains(id(2)));
    }

    #[test]
    fn parents_form_a_couple() {
        let parents = Parents {
            first: Some(id(1)),
            second: Some(id(2)),
        };
        assert_eq!(parents.partner_of(id(1)), Some(id(2)));
        assert_eq!(parents.partner_of(id(2)), Some(id(1)));
        assert_eq!(parents.partner_of(id(3)), None);
        assert_eq!(
            parents.iter().collect::<Vec<_>>(),
            [(ParentSlot::First, id(1)), (ParentSlot::Second, id(2))]
        );
    }
}
