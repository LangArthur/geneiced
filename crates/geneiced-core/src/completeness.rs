//! Whether a person's card is complete: it has first names, a last name, a
//! sex, a birth date, a death date and the date of each of their marriages.
//! A person who may still be alive (born less than [`POSSIBLY_ALIVE_YEARS`]
//! years ago, with no death recorded) is not missing a death date. Vague
//! dates count as known, unless [`CompletenessChecks::exact_dates`] asks for
//! exact ones.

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

/// What a card needs to be complete, beyond its names and sex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CompletenessChecks {
    /// Whether the birth, death and marriage dates must be exact (a day, a
    /// month and a year, with no qualifier); otherwise vague dates count.
    pub exact_dates: bool,
}

impl CompletenessChecks {
    /// Whether `date` counts as known.
    fn is_known(self, date: &Date) -> bool {
        if self.exact_dates {
            date.as_exact().is_some()
        } else {
            !date.is_unknown()
        }
    }
}

/// What the card of `person` misses.
pub fn missing_of(
    tree: &FamilyTree,
    person: PersonId,
    today: i64,
    checks: CompletenessChecks,
) -> Vec<Missing> {
    let Some(record) = tree.person(person) else {
        return Vec::new();
    };
    let dated = |event: Option<&Event>| event.is_some_and(|event| checks.is_known(&event.date));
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
        .any(|event| event.kind == EventKind::Marriage && !checks.is_known(&event.date))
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
    checks: CompletenessChecks,
}

impl CompletenessIndex {
    /// The index of `tree` on `today`, a day number, as `checks` asks.
    pub fn new(tree: &FamilyTree, today: i64, checks: CompletenessChecks) -> Self {
        let complete = tree
            .persons()
            .map(|person| person.id)
            .filter(|id| missing_of(tree, *id, today, checks).is_empty())
            .collect();
        Self {
            complete,
            today,
            checks,
        }
    }

    pub fn checks(&self) -> CompletenessChecks {
        self.checks
    }

    /// Checks every card again with other `checks`.
    pub fn set_checks(&mut self, tree: &FamilyTree, checks: CompletenessChecks) {
        if checks != self.checks {
            *self = Self::new(tree, self.today, checks);
        }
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
            if tree.person(person).is_some()
                && missing_of(tree, person, self.today, self.checks).is_empty()
            {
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
        let mut index = CompletenessIndex::new(&tree, TODAY, CompletenessChecks::default());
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
        assert_eq!(
            missing_of(&tree, root.id, TODAY, CompletenessChecks::default()),
            [Missing::MarriageDate]
        );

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
            CompletenessIndex::new(&tree, TODAY, CompletenessChecks::default()).complete,
            index.complete
        );
    }

    #[test]
    fn exact_dates_are_only_asked_when_strict() {
        let root = Person {
            first_names: vec!["Odon".into()],
            last_name: "Valbrume".into(),
            sex: Sex::Male,
            ..Person::new(PersonId::from_raw(1))
        };
        let mut tree = FamilyTree::new("Cards", root.clone());
        let dated = |id: i64, kind: EventKind, date: &str| Event {
            date: date.parse().unwrap(),
            ..Event::new(EventId::from_raw(id), kind, Participants::single(root.id))
        };
        let operations = vec![
            Operation::InsertEvent(dated(1, EventKind::Birth, "ABT 1850")),
            Operation::InsertEvent(dated(2, EventKind::Death, "1920-03")),
            Operation::InsertEvent(dated(3, EventKind::Marriage, "BET 1875 AND 1880")),
        ];
        tree.apply_all(&operations).unwrap();
        let strict = CompletenessChecks { exact_dates: true };
        assert!(missing_of(&tree, root.id, TODAY, CompletenessChecks::default()).is_empty());
        assert_eq!(
            missing_of(&tree, root.id, TODAY, strict),
            [
                Missing::BirthDate,
                Missing::DeathDate,
                Missing::MarriageDate
            ]
        );

        let mut index = CompletenessIndex::new(&tree, TODAY, CompletenessChecks::default());
        assert!(index.is_complete(root.id));
        index.set_checks(&tree, strict);
        assert_eq!(index.checks(), strict);
        assert!(!index.is_complete(root.id));

        let operations: Vec<Operation> = [
            (1, EventKind::Birth, "1850-01-04"),
            (2, EventKind::Death, "1920-03-12"),
            (3, EventKind::Marriage, "1877-06-30"),
        ]
        .into_iter()
        .map(|(id, kind, date)| Operation::UpdateEvent {
            old: tree.event(EventId::from_raw(id)).unwrap().clone(),
            new: dated(id, kind, date),
        })
        .collect();
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);
        assert!(index.is_complete(root.id));

        index.set_checks(&tree, CompletenessChecks::default());
        assert!(index.is_complete(root.id));
    }

    #[test]
    fn a_vague_birth_still_tells_who_may_be_alive_when_strict() {
        let root = Person {
            first_names: vec!["Aube".into()],
            last_name: "Valbrume".into(),
            sex: Sex::Female,
            ..Person::new(PersonId::from_raw(1))
        };
        let mut tree = FamilyTree::new("Cards", root.clone());
        let birth = Event {
            date: "ABT 1990".parse().unwrap(),
            ..Event::new(
                EventId::from_raw(1),
                EventKind::Birth,
                Participants::single(root.id),
            )
        };
        tree.apply_all(&[Operation::InsertEvent(birth)]).unwrap();
        let strict = CompletenessChecks { exact_dates: true };
        assert_eq!(
            missing_of(&tree, root.id, TODAY, strict),
            [Missing::BirthDate]
        );
    }
}
