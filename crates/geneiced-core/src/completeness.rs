//! Whether a person's card is complete: it has first names, a last name, a
//! sex, a birth date, a death date and the date of each of their marriages.
//! A person who may still be alive (born less than [`POSSIBLY_ALIVE_YEARS`]
//! years ago, with no death recorded) is not missing a death date. Vague
//! dates count as known.

use std::collections::HashSet;

use crate::date::{Date, Qualifier, add_years};
use crate::event::{Event, EventKind};
use crate::id::PersonId;
use crate::operation::Operation;
use crate::person::Sex;
use crate::tree::FamilyTree;

/// A person born less than this many years ago, with no death recorded, may
/// still be alive.
pub const POSSIBLY_ALIVE_YEARS: u32 = 100;
/// An item an incomplete card misses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Missing {
    FirstNames,
    LastName,
    Sex,
    BirthDate,
    DeathDate,
    /// The date of one of the person's marriages.
    MarriageDate,
}

impl Missing {
    pub const ALL: [Missing; 6] = [
        Missing::FirstNames,
        Missing::LastName,
        Missing::Sex,
        Missing::BirthDate,
        Missing::DeathDate,
        Missing::MarriageDate,
    ];
}

/// What the card of `person` misses.
pub fn missing_of(tree: &FamilyTree, person: PersonId, today: i64) -> Vec<Missing> {
    let Some(record) = tree.person(person) else {
        return Vec::new();
    };
    let dated = |event: Option<&Event>| event.is_some_and(|event| !event.date.is_unknown());
    let birth = tree.unique_event(person, EventKind::Birth);
    let death = tree.unique_event(person, EventKind::Death);
    // Without a death recorded, a person born less than a century ago may
    // still be alive.
    let possibly_alive = death.is_none()
        && birth
            .and_then(|birth| latest_birth_day(&birth.date))
            .is_some_and(|born| add_years(born, POSSIBLY_ALIVE_YEARS) > today);
    let mut missing = Vec::new();
    if record.first_names.is_empty() {
        missing.push(Missing::FirstNames);
    }
    if record.last_name.trim().is_empty() {
        missing.push(Missing::LastName);
    }
    if record.sex == Sex::Unknown {
        missing.push(Missing::Sex);
    }
    if !dated(birth) {
        missing.push(Missing::BirthDate);
    }
    if !dated(death) && !possibly_alive {
        missing.push(Missing::DeathDate);
    }
    if tree
        .events_of(person)
        .iter()
        .any(|event| event.kind == EventKind::Marriage && event.date.is_unknown())
    {
        missing.push(Missing::MarriageDate);
    }
    missing
}

/// The latest day a birth date points at, to tell whether the person may
/// still be alive: an "about" date as the period it is about, an "after"
/// date by its start (it says nothing about how much later).
fn latest_birth_day(date: &Date) -> Option<i64> {
    match date {
        Date::Qualified(Qualifier::About, date) => Date::On(*date).bounds().1,
        Date::Qualified(Qualifier::After, _) => date.bounds().0,
        date => date.bounds().1,
    }
}

/// The persons whose card misses nothing, kept up to date as the tree
/// changes. Who may still be alive is decided on the day given when the
/// index was built.
#[derive(Debug, Clone, Default)]
pub struct CompletenessIndex {
    complete: HashSet<PersonId>,
    today: i64,
}

impl CompletenessIndex {
    /// The index of `tree` on `today`, a day number.
    pub fn new(tree: &FamilyTree, today: i64) -> Self {
        let complete = tree
            .persons()
            .map(|person| person.id)
            .filter(|id| missing_of(tree, *id, today).is_empty())
            .collect();
        Self { complete, today }
    }

    pub fn is_complete(&self, person: PersonId) -> bool {
        self.complete.contains(&person)
    }

    /// Updates the index after `operations` were applied to `tree`: a card
    /// only depends on the person and the events they take part in.
    pub fn apply(&mut self, tree: &FamilyTree, operations: &[Operation]) {
        let mut touched: HashSet<PersonId> = HashSet::new();
        for operation in operations {
            match operation {
                Operation::InsertPerson(person) | Operation::RemovePerson(person) => {
                    touched.insert(person.id);
                }
                Operation::UpdatePerson { new, .. } => {
                    touched.insert(new.id);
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
        for person in touched {
            if tree.person(person).is_some() && missing_of(tree, person, self.today).is_empty() {
                self.complete.insert(person);
            } else {
                self.complete.remove(&person);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Participants;
    use crate::id::EventId;
    use crate::person::Person;

    /// 28 November 2026.
    const TODAY: i64 = 20_785;

    #[test]
    fn the_index_follows_the_changes_of_cards() {
        let root = Person {
            first_names: vec!["Aube".into()],
            last_name: "Valbrume".into(),
            sex: Sex::Female,
            ..Person::new(PersonId::from_raw(1))
        };
        let mut tree = FamilyTree::new("Cards", root.clone());
        let mut index = CompletenessIndex::new(&tree, TODAY);
        assert!(!index.is_complete(root.id), "no birth date");

        // Born in 1990: may still be alive, so complete.
        let birth = Event {
            date: "1990-05-02".parse().unwrap(),
            ..Event::new(
                EventId::from_raw(1),
                EventKind::Birth,
                Participants::single(root.id),
            )
        };
        let operations = vec![Operation::InsertEvent(birth)];
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);
        assert!(index.is_complete(root.id));

        // A marriage without a date makes the card incomplete again.
        let marriage = Event::new(
            EventId::from_raw(2),
            EventKind::Marriage,
            Participants::single(root.id),
        );
        let operations = vec![Operation::InsertEvent(marriage)];
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);
        assert!(!index.is_complete(root.id));
        assert_eq!(missing_of(&tree, root.id, TODAY), [Missing::MarriageDate]);

        // So does an unknown sex.
        let operations = vec![
            Operation::RemoveEvent(tree.event(EventId::from_raw(2)).unwrap().clone()),
            Operation::UpdatePerson {
                old: root.clone(),
                new: Person {
                    sex: Sex::Unknown,
                    ..root.clone()
                },
            },
        ];
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);
        assert!(!index.is_complete(root.id));
        assert_eq!(
            CompletenessIndex::new(&tree, TODAY).complete,
            index.complete
        );
    }
}
