//! Which persons belong to the family tree and which are outside persons.
//!
//! A person is in the family tree when parent and child links, through
//! families, connect them to the root person, whatever the number of steps
//! up and down: ancestors, their other children, descendants, the other
//! parents of children... The other persons are outside persons: known to be
//! related to the family, but not yet how. Giving an outside person a parent
//! or a child who is in the tree makes them join it.

use std::collections::{HashSet, VecDeque};

use crate::families::is_useful;
use crate::id::{FamilyId, PersonId};
use crate::tree::FamilyTree;

/// The persons connected to `start` through families, as parents or
/// children, without `skipped`. Includes `start`, unless it is `skipped`.
///
/// A family links its members only while it would be kept without
/// `skipped`: a child with a known parent, or several children. The two
/// parents of a family left without children are not linked by it.
pub fn connected(
    tree: &FamilyTree,
    start: PersonId,
    skipped: Option<PersonId>,
) -> HashSet<PersonId> {
    let mut persons: HashSet<PersonId> = HashSet::new();
    let mut families: HashSet<FamilyId> = HashSet::new();
    if Some(start) == skipped || tree.person(start).is_none() {
        return persons;
    }
    let mut queue = VecDeque::from([start]);
    persons.insert(start);
    while let Some(person) = queue.pop_front() {
        let own = tree.family_of(person);
        for family in own.iter().chain(tree.families_as_parent(person)) {
            if !families.insert(*family) {
                continue;
            }
            let kept = |member: &PersonId| Some(*member) != skipped;
            let parents: Vec<PersonId> = tree
                .family(*family)
                .map(|family| family.parents)
                .unwrap_or_default()
                .iter()
                .map(|(_, parent)| parent)
                .filter(kept)
                .collect();
            let children: Vec<PersonId> = tree
                .family_children(*family)
                .iter()
                .copied()
                .filter(kept)
                .collect();
            if !is_useful(parents.len(), children.len()) {
                continue;
            }
            for member in parents.into_iter().chain(children) {
                if persons.insert(member) {
                    queue.push_back(member);
                }
            }
        }
    }
    persons
}

/// The persons of the family tree, computed once for a state of the tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Membership {
    in_tree: HashSet<PersonId>,
    outside: usize,
}

impl Membership {
    pub fn new(tree: &FamilyTree) -> Self {
        Self::with_root(tree, tree.root())
    }

    /// The persons of the family tree if `root` were its root person, as
    /// when the root person changes.
    pub fn with_root(tree: &FamilyTree, root: PersonId) -> Self {
        let in_tree = connected(tree, root, None);
        let outside = tree.person_count() - in_tree.len();
        Self { in_tree, outside }
    }

    /// Whether `person` is in the family tree (not an outside person).
    pub fn in_tree(&self, person: PersonId) -> bool {
        self.in_tree.contains(&person)
    }

    /// Number of persons in the family tree.
    pub fn tree_count(&self) -> usize {
        self.in_tree.len()
    }

    /// Number of outside persons.
    pub fn outside_count(&self) -> usize {
        self.outside
    }

    /// The outside persons of `tree`, by identifier.
    pub fn outside_persons(&self, tree: &FamilyTree) -> Vec<PersonId> {
        let mut outside: Vec<PersonId> = tree
            .persons()
            .map(|person| person.id)
            .filter(|id| !self.in_tree(*id))
            .collect();
        outside.sort();
        outside
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::Operation;
    use crate::person::Person;
    use crate::relationship::ParentSlot;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    /// Root 1 with father 2; 3 is a child of 2 (the root's sibling); 4 and 5
    /// are outside persons, 5 a child of 4.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        for raw in 2..=5 {
            tree.apply(&Operation::InsertPerson(Person::new(id(raw))))
                .unwrap();
        }
        tree.link_parent(id(1), ParentSlot::First, id(2)).unwrap();
        tree.link_parent(id(5), ParentSlot::First, id(4)).unwrap();
        let family = tree.family_of(id(1));
        tree.apply(&Operation::SetChildFamily {
            child: id(3),
            old: None,
            new: family,
        })
        .unwrap();
        tree
    }

    #[test]
    fn siblings_belong_to_the_tree_and_unlinked_persons_do_not() {
        let tree = tree();
        let membership = Membership::new(&tree);
        for raw in 1..=3 {
            assert!(membership.in_tree(id(raw)), "{raw}");
        }
        assert!(!membership.in_tree(id(4)));
        assert!(!membership.in_tree(id(5)));
        assert_eq!(membership.tree_count(), 3);
        assert_eq!(membership.outside_count(), 2);
        assert_eq!(membership.outside_persons(&tree), [id(4), id(5)]);
    }

    #[test]
    fn an_outside_person_joins_through_a_parent_or_child_link() {
        let mut tree = tree();
        // Person 4 becomes the second parent of the root's family.
        let family = tree.family_of(id(1)).unwrap();
        tree.apply(&Operation::SetFamilyParent {
            family,
            slot: ParentSlot::Second,
            old: None,
            new: Some(id(4)),
        })
        .unwrap();
        let membership = Membership::new(&tree);
        assert!(membership.in_tree(id(4)));
        // And their child 5 with them.
        assert!(membership.in_tree(id(5)));
        assert_eq!(membership.outside_count(), 0);
    }

    #[test]
    fn spouses_without_a_common_child_stay_outside() {
        use crate::event::{Event, EventKind, Participants};
        let mut tree = tree();
        // The root marries 4, then 6.
        tree.apply(&Operation::InsertPerson(Person::new(id(6))))
            .unwrap();
        for spouse in [4, 6] {
            let event = Event::new(
                tree.new_event_id(),
                EventKind::Marriage,
                Participants::couple(id(1), id(spouse)),
            );
            tree.apply(&Operation::InsertEvent(event)).unwrap();
        }
        let membership = Membership::new(&tree);
        assert!(!membership.in_tree(id(4)));
        assert!(!membership.in_tree(id(6)));
        assert_eq!(membership.outside_persons(&tree), [id(4), id(5), id(6)]);
    }

    #[test]
    fn connections_can_skip_a_person() {
        let tree = tree();
        // Without the father, siblings stay connected through their family.
        let without_father = connected(&tree, id(1), Some(id(2)));
        assert!(without_father.contains(&id(1)));
        assert!(without_father.contains(&id(3)));
        assert_eq!(without_father.len(), 2);
        assert!(connected(&tree, id(1), Some(id(1))).is_empty());
    }
}
