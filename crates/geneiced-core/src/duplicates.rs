//! Suspected duplicates: persons that may describe the same real person.
//!
//! Two persons are suspected duplicates when they have the same first names,
//! the same last name, the same birth date and the same death date. Names are
//! compared ignoring case and accents, like the search; an unknown date
//! matches an unknown date. Persons whose names are all unknown are never
//! suspected, and pairs the user marked as distinct are left out.

use std::collections::{HashMap, HashSet};

use crate::event::EventKind;
use crate::id::PersonId;
use crate::operation::Operation;
use crate::search::fold;
use crate::tree::FamilyTree;

/// What two duplicates have in common.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    first_names: String,
    last_name: String,
    birth: String,
    death: String,
}

fn key_of(tree: &FamilyTree, person: PersonId) -> Option<Key> {
    let record = tree.person(person)?;
    if record.first_names.is_empty() && record.last_name.is_empty() {
        return None;
    }
    let date = |kind| {
        tree.unique_event(person, kind)
            .map(|event| event.date.encode())
            .unwrap_or_default()
    };
    let first_names: Vec<String> = record.first_names.iter().map(|name| fold(name)).collect();
    Some(Key {
        first_names: first_names.join(" "),
        last_name: fold(&record.last_name),
        birth: date(EventKind::Birth),
        death: date(EventKind::Death),
    })
}

/// The suspected duplicates of a tree, kept up to date as the tree changes.
#[derive(Debug, Clone, Default)]
pub struct DuplicateIndex {
    keys: HashMap<PersonId, Key>,
    groups: HashMap<Key, Vec<PersonId>>,
}

impl DuplicateIndex {
    pub fn new(tree: &FamilyTree) -> Self {
        let mut index = Self::default();
        for person in tree.persons() {
            index.refresh(tree, person.id);
        }
        index
    }

    /// The suspected duplicates of `person`, sorted by identifier.
    pub fn suspects(&self, tree: &FamilyTree, person: PersonId) -> Vec<PersonId> {
        let Some(group) = self.keys.get(&person).and_then(|key| self.groups.get(key)) else {
            return Vec::new();
        };
        let mut suspects: Vec<PersonId> = group
            .iter()
            .copied()
            .filter(|other| *other != person && !tree.is_distinct(person, *other))
            .collect();
        suspects.sort();
        suspects
    }

    pub fn is_suspected(&self, tree: &FamilyTree, person: PersonId) -> bool {
        let Some(group) = self.keys.get(&person).and_then(|key| self.groups.get(key)) else {
            return false;
        };
        group.len() > 1
            && group
                .iter()
                .any(|other| *other != person && !tree.is_distinct(person, *other))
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
                Operation::InsertEvent(event) | Operation::RemoveEvent(event) => {
                    touched.extend(event.participants.iter());
                }
                Operation::UpdateEvent { old, new } => {
                    touched.extend(old.participants.iter().chain(new.participants.iter()));
                }
                // Distinct marks are read from the tree when asked.
                _ => {}
            }
        }
        for person in touched {
            self.refresh(tree, person);
        }
    }

    fn refresh(&mut self, tree: &FamilyTree, person: PersonId) {
        let key = key_of(tree, person);
        if self.keys.get(&person) == key.as_ref() {
            return;
        }
        if let Some(old) = self.keys.remove(&person)
            && let Some(group) = self.groups.get_mut(&old)
        {
            group.retain(|other| *other != person);
            if group.is_empty() {
                self.groups.remove(&old);
            }
        }
        if let Some(key) = key {
            self.groups.entry(key.clone()).or_default().push(person);
            self.keys.insert(person, key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::event::{Event, Participants};
    use crate::operation::DistinctPair;
    use crate::person::Person;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    fn person(raw: i64, first: &str, last: &str) -> Person {
        Person {
            first_names: first.split_whitespace().map(str::to_owned).collect(),
            last_name: last.to_owned(),
            ..Person::new(id(raw))
        }
    }

    /// Root 1 "Jean Pierre Martin", 2 "jean pierre MARTIN", 3 "Jean Martin",
    /// 4 and 5 without names.
    fn tree() -> FamilyTree {
        let mut tree = FamilyTree::new("Test", person(0, "Jean Pierre", "Martin"));
        let operations = [
            person(2, "jean pierre", "MARTIN"),
            person(3, "Jean", "Martin"),
            person(4, "", ""),
            person(5, "", ""),
        ]
        .map(Operation::InsertPerson);
        tree.apply_all(&operations).unwrap();
        tree
    }

    #[test]
    fn same_names_and_dates_are_suspected_ignoring_case_and_accents() {
        let tree = tree();
        let index = DuplicateIndex::new(&tree);
        assert_eq!(index.suspects(&tree, id(1)), [id(2)]);
        assert_eq!(index.suspects(&tree, id(2)), [id(1)]);
        assert!(index.suspects(&tree, id(3)).is_empty());
        // Persons without any known name are never suspected.
        assert!(!index.is_suspected(&tree, id(4)));
        assert!(index.is_suspected(&tree, id(1)));
    }

    #[test]
    fn different_dates_and_distinct_marks_clear_the_suspicion() {
        let mut tree = tree();
        let mut index = DuplicateIndex::new(&tree);
        let birth = Event {
            date: Date::exact(1850, 3, 2).unwrap(),
            ..Event::new(
                tree.new_event_id(),
                EventKind::Birth,
                Participants::single(id(2)),
            )
        };
        let insert = vec![Operation::InsertEvent(birth.clone())];
        tree.apply_all(&insert).unwrap();
        index.apply(&tree, &insert);
        assert!(!index.is_suspected(&tree, id(1)));

        let remove = vec![Operation::RemoveEvent(birth)];
        tree.apply_all(&remove).unwrap();
        index.apply(&tree, &remove);
        assert!(index.is_suspected(&tree, id(1)));

        let mark = vec![Operation::MarkDistinct(
            DistinctPair::new(id(1), id(2)).unwrap(),
        )];
        tree.apply_all(&mark).unwrap();
        index.apply(&tree, &mark);
        assert!(!index.is_suspected(&tree, id(1)));
        assert!(index.suspects(&tree, id(2)).is_empty());
    }

    #[test]
    fn renaming_moves_a_person_between_groups() {
        let mut tree = tree();
        let mut index = DuplicateIndex::new(&tree);
        let old = tree.person(id(3)).unwrap().clone();
        let new = person(3, "Jéan Pierre", "Martin");
        let update = vec![Operation::UpdatePerson { old, new }];
        tree.apply_all(&update).unwrap();
        index.apply(&tree, &update);
        assert_eq!(index.suspects(&tree, id(1)), [id(2), id(3)]);
    }
}
