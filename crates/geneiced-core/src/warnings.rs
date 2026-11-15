//! Data warnings: impossible or suspicious data, flagged but never blocked.
//!
//! The checks are:
//! - death before birth;
//! - an event dated before birth or after death;
//! - a parent born after their child.
//!
//! Vague dates are compared through the period they cover: a date is before
//! another when the whole of its period ends before the other one starts.
//! "About" dates are compared as their own period, "before" and "after"
//! dates as open-ended periods, so only data that cannot be right (or is very
//! likely wrong) is flagged.

use std::collections::HashSet;

use crate::date::{Date, Qualifier};
use crate::event::{Event, EventKind};
use crate::id::{EventId, PersonId};
use crate::operation::Operation;
use crate::tree::FamilyTree;

/// A data warning about a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Warning {
    DeathBeforeBirth,
    /// The event is dated before the person's birth.
    EventBeforeBirth(EventId),
    /// The event is dated after the person's death.
    EventAfterDeath(EventId),
    /// The person was born after their child.
    BornAfterChild(PersonId),
    /// The person's parent was born after them.
    ParentBornAfter(PersonId),
}

/// The period a date may denote, as inclusive day numbers. Open ends are
/// `None`.
fn period(date: &Date) -> Option<(Option<i64>, Option<i64>)> {
    match date {
        Date::Unknown => None,
        // "About" is compared as the period it is about.
        Date::Qualified(Qualifier::About, date) => Some(Date::On(*date).bounds()),
        date => Some(date.bounds()),
    }
}

/// Whether `a` certainly ends before `b` starts.
fn before(a: &Date, b: &Date) -> bool {
    match (period(a), period(b)) {
        (Some((_, Some(a_end))), Some((Some(b_start), _))) => a_end < b_start,
        _ => false,
    }
}

fn unique_date(tree: &FamilyTree, person: PersonId, kind: EventKind) -> Option<&Date> {
    tree.unique_event(person, kind).map(|event| &event.date)
}

/// The warnings of a person, in a stable order.
pub fn warnings_of(tree: &FamilyTree, person: PersonId) -> Vec<Warning> {
    let mut warnings = Vec::new();
    if tree.person(person).is_none() {
        return warnings;
    }
    let birth = tree.unique_event(person, EventKind::Birth);
    let death = tree.unique_event(person, EventKind::Death);
    if let (Some(birth), Some(death)) = (birth, death)
        && before(&death.date, &birth.date)
    {
        warnings.push(Warning::DeathBeforeBirth);
    }
    let own = |event: &Event| {
        Some(event.id) == birth.map(|e| e.id) || Some(event.id) == death.map(|e| e.id)
    };
    for event in tree.events_of(person) {
        if own(event) {
            continue;
        }
        if let Some(birth) = birth
            && before(&event.date, &birth.date)
        {
            warnings.push(Warning::EventBeforeBirth(event.id));
        }
        if let Some(death) = death
            && before(&death.date, &event.date)
        {
            warnings.push(Warning::EventAfterDeath(event.id));
        }
    }
    if let Some(birth) = birth {
        let mut children = tree.children(person).to_vec();
        children.sort();
        for child in children {
            if unique_date(tree, child, EventKind::Birth)
                .is_some_and(|child_birth| before(child_birth, &birth.date))
            {
                warnings.push(Warning::BornAfterChild(child));
            }
        }
        for (_, parent) in tree.parents(person).iter() {
            if unique_date(tree, parent, EventKind::Birth)
                .is_some_and(|parent_birth| before(&birth.date, parent_birth))
            {
                warnings.push(Warning::ParentBornAfter(parent));
            }
        }
    }
    warnings
}

/// The persons of a tree that have warnings, kept up to date as the tree
/// changes.
#[derive(Debug, Clone, Default)]
pub struct WarningIndex {
    flagged: HashSet<PersonId>,
}

impl WarningIndex {
    pub fn new(tree: &FamilyTree) -> Self {
        let flagged = tree
            .persons()
            .map(|person| person.id)
            .filter(|id| !warnings_of(tree, *id).is_empty())
            .collect();
        Self { flagged }
    }

    pub fn has_warnings(&self, person: PersonId) -> bool {
        self.flagged.contains(&person)
    }

    pub fn len(&self) -> usize {
        self.flagged.len()
    }

    pub fn is_empty(&self) -> bool {
        self.flagged.is_empty()
    }

    /// Updates the index after `operations` were applied to `tree`.
    pub fn apply(&mut self, tree: &FamilyTree, operations: &[Operation]) {
        let mut touched: HashSet<PersonId> = HashSet::new();
        for operation in operations {
            match operation {
                Operation::InsertPerson(person)
                | Operation::RemovePerson(person)
                | Operation::UpdatePerson { new: person, .. } => {
                    touched.insert(person.id);
                }
                Operation::SetParent {
                    child, old, new, ..
                } => {
                    touched.insert(*child);
                    touched.extend(old.iter().chain(new.iter()).copied());
                }
                Operation::InsertEvent(event) | Operation::RemoveEvent(event) => {
                    touched.extend(event.participants.iter());
                }
                Operation::UpdateEvent { old, new } => {
                    touched.extend(old.participants.iter().chain(new.participants.iter()));
                }
                _ => {}
            }
        }
        // A birth also matters to the person's parents and children.
        let mut affected = touched.clone();
        for person in &touched {
            affected.extend(tree.parents(*person).iter().map(|(_, parent)| parent));
            affected.extend(tree.children(*person).iter().copied());
        }
        for person in affected {
            if !warnings_of(tree, person).is_empty() {
                self.flagged.insert(person);
            } else {
                self.flagged.remove(&person);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Participants;
    use crate::person::Person;
    use crate::relationship::ParentSlot;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    /// Root 1 with father 2.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", Person::new(id(0)));
        let father = tree.new_person_id();
        tree.apply_all(&[
            Operation::InsertPerson(Person::new(father)),
            Operation::SetParent {
                child: id(1),
                slot: ParentSlot::First,
                old: None,
                new: Some(father),
            },
        ])
        .unwrap();
        tree
    }

    fn event(tree: &mut FamilyTree, kind: EventKind, person: i64, when: &str) -> Event {
        Event {
            date: date(when),
            ..Event::new(tree.new_event_id(), kind, Participants::Single(id(person)))
        }
    }

    #[test]
    fn vague_dates_are_compared_by_their_periods() {
        assert!(before(&date("1850"), &date("1851-01-01")));
        assert!(!before(&date("1850"), &date("1850-12-31")));
        assert!(before(&date("ABT 1849"), &date("1850")));
        assert!(before(&date("BEF 1850"), &date("1850")));
        assert!(!before(&date("AFT 1850"), &date("1900")));
        assert!(before(&date("1850"), &date("AFT 1850")));
        assert!(before(&date("BET 1840 AND 1845"), &date("1846")));
        assert!(!before(&Date::Unknown, &date("1850")));
    }

    #[test]
    fn impossible_dates_are_flagged() {
        let mut tree = tree();
        let birth = event(&mut tree, EventKind::Birth, 1, "1900-05-01");
        let death = event(&mut tree, EventKind::Death, 1, "1899");
        let baptism = event(&mut tree, EventKind::Baptism, 1, "1890");
        let father_birth = event(&mut tree, EventKind::Birth, 2, "1901");
        let operations = [birth, death, baptism.clone(), father_birth]
            .map(Operation::InsertEvent)
            .to_vec();
        let mut index = WarningIndex::new(&tree);
        assert!(index.is_empty());
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);

        assert_eq!(
            warnings_of(&tree, id(1)),
            [
                Warning::DeathBeforeBirth,
                Warning::EventBeforeBirth(baptism.id),
                Warning::ParentBornAfter(id(2)),
            ]
        );
        assert_eq!(warnings_of(&tree, id(2)), [Warning::BornAfterChild(id(1))]);
        assert!(index.has_warnings(id(1)));
        assert!(index.has_warnings(id(2)));
        assert_eq!(index.len(), 2);
    }

    #[test]
    fn events_after_death_are_flagged_and_fixes_clear_the_index() {
        let mut tree = tree();
        let death = event(&mut tree, EventKind::Death, 2, "1950");
        let marriage = event(&mut tree, EventKind::Marriage, 2, "1960");
        let insert = vec![
            Operation::InsertEvent(death),
            Operation::InsertEvent(marriage.clone()),
        ];
        tree.apply_all(&insert).unwrap();
        let mut index = WarningIndex::new(&tree);
        assert_eq!(
            warnings_of(&tree, id(2)),
            [Warning::EventAfterDeath(marriage.id)]
        );
        assert!(index.has_warnings(id(2)));

        let fixed = Event {
            date: date("1940"),
            ..marriage.clone()
        };
        let update = vec![Operation::UpdateEvent {
            old: marriage,
            new: fixed,
        }];
        tree.apply_all(&update).unwrap();
        index.apply(&tree, &update);
        assert!(!index.has_warnings(id(2)));
    }

    #[test]
    fn a_new_child_birth_updates_the_parent() {
        let mut tree = tree();
        let father_birth = event(&mut tree, EventKind::Birth, 2, "1900");
        tree.apply(&Operation::InsertEvent(father_birth)).unwrap();
        let mut index = WarningIndex::new(&tree);
        let child_birth = vec![Operation::InsertEvent(event(
            &mut tree,
            EventKind::Birth,
            1,
            "1890",
        ))];
        tree.apply_all(&child_birth).unwrap();
        index.apply(&tree, &child_birth);
        assert!(index.has_warnings(id(2)));
        assert!(index.has_warnings(id(1)));
    }
}
