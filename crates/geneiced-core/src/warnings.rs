//! Data warnings: impossible or suspicious data, flagged but never blocked.
//!
//! The checks are:
//! - death before birth;
//! - an event dated before birth, or more than a month after death (a
//!   burial or a will may follow the death closely);
//! - a parent born after their child;
//! - a parent younger or older than [`ParentAges`] at the birth of their
//!   child;
//! - a parent who died more than a year before the birth of their child.
//!
//! The checks between a parent and a child flag both of them.
//!
//! Vague dates are compared through the period they cover: a date is before
//! another when the whole of its period ends before the other one starts.
//! "About" dates are compared as their own period, "before" and "after"
//! dates as open-ended periods, so only data that cannot be right (or is very
//! likely wrong) is flagged.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use crate::date::{Date, Qualifier, add_months, add_years};
use crate::event::{Event, EventKind};
use crate::families::touched_persons;
use crate::id::{EventId, ImportWarningId, PersonId};
use crate::operation::Operation;
use crate::tree::FamilyTree;

/// A data warning about a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Warning {
    DeathBeforeBirth,
    /// The event is dated before the person's birth.
    EventBeforeBirth(EventId),
    /// The event is dated more than [`MONTHS_AFTER_DEATH`] months after the
    /// person's death.
    EventAfterDeath(EventId),
    /// The person was born after their child.
    BornAfterChild(PersonId),
    /// The person's parent was born after them.
    ParentBornAfter(PersonId),
    /// The person was younger than `youngest` at the birth of their child.
    TooYoungAtBirthOf {
        child: PersonId,
        youngest: u32,
    },
    /// The person was older than `oldest` at the birth of their child.
    TooOldAtBirthOf {
        child: PersonId,
        oldest: u32,
    },
    /// The person's parent was younger than `youngest` at their birth.
    ParentTooYoung {
        parent: PersonId,
        youngest: u32,
    },
    /// The person's parent was older than `oldest` at their birth.
    ParentTooOld {
        parent: PersonId,
        oldest: u32,
    },
    /// The person died more than a year before the birth of their child.
    DiedBeforeBirthOf(PersonId),
    /// The person's parent died more than a year before their birth.
    ParentDiedBefore(PersonId),
    /// A value an import could not read or had to change, about the
    /// person's picture or one of their events.
    Import(ImportWarningId),
}

/// How long after a death the person's events are expected (a burial, a
/// will...) and not flagged, in months.
pub const MONTHS_AFTER_DEATH: u32 = 1;

/// The ages a parent is expected to have at the birth of their child: a
/// parent certainly younger than [`youngest`](Self::youngest) or older than
/// [`oldest`](Self::oldest) gets a data warning, and so does the child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParentAges {
    youngest: u32,
    oldest: u32,
}

impl ParentAges {
    pub const YOUNGEST_RANGE: RangeInclusive<u32> = 1..=40;
    pub const OLDEST_RANGE: RangeInclusive<u32> = 20..=120;

    /// The ages, or `None` when one of them is outside its range or when the
    /// youngest is not below the oldest.
    pub fn new(youngest: u32, oldest: u32) -> Option<Self> {
        (Self::YOUNGEST_RANGE.contains(&youngest)
            && Self::OLDEST_RANGE.contains(&oldest)
            && youngest < oldest)
            .then_some(Self { youngest, oldest })
    }

    pub fn youngest(self) -> u32 {
        self.youngest
    }

    pub fn oldest(self) -> u32 {
        self.oldest
    }
}

impl Default for ParentAges {
    fn default() -> Self {
        Self {
            youngest: 10,
            oldest: 80,
        }
    }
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

/// Whether a person born on `birth` was certainly younger than `age` on
/// `later`: `later` ends before their `age`th birthday can be.
fn younger_than(birth: &Date, later: &Date, age: u32) -> bool {
    match (period(birth), period(later)) {
        (Some((Some(born), _)), Some((_, Some(end)))) => end < add_years(born, age),
        _ => false,
    }
}

/// Whether a person born on `birth` was certainly older than `age` on
/// `later`: `later` starts after their `age + 1`th birthday is past.
fn older_than(birth: &Date, later: &Date, age: u32) -> bool {
    match (period(birth), period(later)) {
        (Some((_, Some(born))), Some((Some(start), _))) => {
            start >= add_years(born, age.saturating_add(1))
        }
        _ => false,
    }
}

/// Whether `event` certainly happened more than [`MONTHS_AFTER_DEATH`]
/// months after `death`: it starts after that time past the last day the
/// death may be.
fn long_after_death(death: &Date, event: &Date) -> bool {
    match (period(death), period(event)) {
        (Some((_, Some(died))), Some((Some(start), _))) => {
            start > add_months(died, MONTHS_AFTER_DEATH)
        }
        _ => false,
    }
}

/// Whether `death` was certainly more than a year before `birth`.
fn more_than_a_year_before(death: &Date, birth: &Date) -> bool {
    match (period(death), period(birth)) {
        (Some((_, Some(died))), Some((Some(born), _))) => born > add_years(died, 1),
        _ => false,
    }
}

/// What the dates of a parent and their child cannot both be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParentProblem {
    BornAfterChild,
    TooYoung,
    TooOld,
    DiedBefore,
}

fn parent_problems(
    tree: &FamilyTree,
    parent: PersonId,
    child: PersonId,
    ages: ParentAges,
) -> Vec<ParentProblem> {
    let mut problems = Vec::new();
    let Some(child_birth) = unique_date(tree, child, EventKind::Birth) else {
        return problems;
    };
    if let Some(parent_birth) = unique_date(tree, parent, EventKind::Birth) {
        // A parent born after their child is not also said to be too young.
        if before(child_birth, parent_birth) {
            problems.push(ParentProblem::BornAfterChild);
        } else if younger_than(parent_birth, child_birth, ages.youngest) {
            problems.push(ParentProblem::TooYoung);
        } else if older_than(parent_birth, child_birth, ages.oldest) {
            problems.push(ParentProblem::TooOld);
        }
    }
    if unique_date(tree, parent, EventKind::Death)
        .is_some_and(|death| more_than_a_year_before(death, child_birth))
    {
        problems.push(ParentProblem::DiedBefore);
    }
    problems
}

/// The warnings of a person, in a stable order.
pub fn warnings_of(tree: &FamilyTree, person: PersonId, ages: ParentAges) -> Vec<Warning> {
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
            && long_after_death(&death.date, &event.date)
        {
            warnings.push(Warning::EventAfterDeath(event.id));
        }
    }
    let mut children = tree.children(person).to_vec();
    children.sort();
    for child in children {
        warnings.extend(
            parent_problems(tree, person, child, ages)
                .into_iter()
                .map(|problem| match problem {
                    ParentProblem::BornAfterChild => Warning::BornAfterChild(child),
                    ParentProblem::TooYoung => Warning::TooYoungAtBirthOf {
                        child,
                        youngest: ages.youngest,
                    },
                    ParentProblem::TooOld => Warning::TooOldAtBirthOf {
                        child,
                        oldest: ages.oldest,
                    },
                    ParentProblem::DiedBefore => Warning::DiedBeforeBirthOf(child),
                }),
        );
    }
    for (_, parent) in tree.parents(person).iter() {
        warnings.extend(
            parent_problems(tree, parent, person, ages)
                .into_iter()
                .map(|problem| match problem {
                    ParentProblem::BornAfterChild => Warning::ParentBornAfter(parent),
                    ParentProblem::TooYoung => Warning::ParentTooYoung {
                        parent,
                        youngest: ages.youngest,
                    },
                    ParentProblem::TooOld => Warning::ParentTooOld {
                        parent,
                        oldest: ages.oldest,
                    },
                    ParentProblem::DiedBefore => Warning::ParentDiedBefore(parent),
                }),
        );
    }
    warnings.extend(
        tree.import_warnings_of(person)
            .into_iter()
            .map(|warning| Warning::Import(warning.id)),
    );
    warnings
}

/// The persons of a tree that have warnings, kept up to date as the tree
/// changes.
#[derive(Debug, Clone, Default)]
pub struct WarningIndex {
    flagged: HashSet<PersonId>,
    ages: ParentAges,
}

impl WarningIndex {
    pub fn new(tree: &FamilyTree, ages: ParentAges) -> Self {
        let flagged = tree
            .persons()
            .map(|person| person.id)
            .filter(|id| !warnings_of(tree, *id, ages).is_empty())
            .collect();
        Self { flagged, ages }
    }

    /// The ages the index checks parents against.
    pub fn ages(&self) -> ParentAges {
        self.ages
    }

    /// Checks every person again against new parent ages.
    pub fn set_ages(&mut self, tree: &FamilyTree, ages: ParentAges) {
        if ages != self.ages {
            *self = Self::new(tree, ages);
        }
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
        let mut touched = touched_persons(tree, operations);
        for operation in operations {
            match operation {
                Operation::InsertEvent(event) | Operation::RemoveEvent(event) => {
                    touched.extend(event.participants.iter());
                }
                Operation::UpdateEvent { old, new } => {
                    touched.extend(old.participants.iter().chain(new.participants.iter()));
                }
                Operation::InsertImportWarning(warning)
                | Operation::RemoveImportWarning(warning) => {
                    touched.extend(warning.persons(tree));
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
            if !warnings_of(tree, person, self.ages).is_empty() {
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
        tree.apply(&Operation::InsertPerson(Person::new(father)))
            .unwrap();
        tree.link_parent(id(1), ParentSlot::First, father).unwrap();
        tree
    }

    fn event(tree: &mut FamilyTree, kind: EventKind, person: i64, when: &str) -> Event {
        Event {
            date: date(when),
            ..Event::new(tree.new_event_id(), kind, Participants::single(id(person)))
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
        let mut index = WarningIndex::new(&tree, ParentAges::default());
        assert!(index.is_empty());
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);

        assert_eq!(
            warnings_of(&tree, id(1), ParentAges::default()),
            [
                Warning::DeathBeforeBirth,
                Warning::EventBeforeBirth(baptism.id),
                Warning::ParentBornAfter(id(2)),
            ]
        );
        assert_eq!(
            warnings_of(&tree, id(2), ParentAges::default()),
            [Warning::BornAfterChild(id(1))]
        );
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
        let mut index = WarningIndex::new(&tree, ParentAges::default());
        assert_eq!(
            warnings_of(&tree, id(2), ParentAges::default()),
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

    /// Whether an event of 2 on `when` is flagged as after their death on
    /// `death`.
    fn after_death(death: &str, when: &str) -> bool {
        let mut tree = tree();
        let death = event(&mut tree, EventKind::Death, 2, death);
        let later = event(&mut tree, EventKind::Baptism, 2, when);
        let operations = [death, later.clone()].map(Operation::InsertEvent).to_vec();
        tree.apply_all(&operations).unwrap();
        let warnings = warnings_of(&tree, id(2), ParentAges::default());
        assert!(warnings.len() <= 1, "{warnings:?}");
        warnings == [Warning::EventAfterDeath(later.id)]
    }

    #[test]
    fn events_within_a_month_of_the_death_are_not_flagged() {
        // A month after the death, then a day more.
        assert!(!after_death("1850-03-15", "1850-03-15"));
        assert!(!after_death("1850-03-15", "1850-04-15"));
        assert!(after_death("1850-03-15", "1850-04-16"));
        // The month after is shorter: up to its last day.
        assert!(!after_death("1850-01-31", "1850-02-28"));
        assert!(after_death("1850-01-31", "1850-03-01"));
        // Vague dates: flagged only when certainly more than a month after
        // the last day the death may be.
        assert!(!after_death("1850", "1851-01-31"));
        assert!(after_death("1850", "1851-02"));
        assert!(!after_death("1850-03", "1850-04"));
        assert!(!after_death("ABT 1850", "1851-01"));
        assert!(after_death("BEF 1850", "1850-02-01"));
        assert!(!after_death("AFT 1850", "1900"));
        assert!(!after_death("1850", "AFT 1850"));
        assert!(after_death("1850", "AFT 1851-01-31"));
    }

    /// The warnings of 1 and of their father 2, born on `father` and dead on
    /// `death`, when 1 is born on `child`.
    fn parent_and_child(
        father: &str,
        death: &str,
        child: &str,
        ages: ParentAges,
    ) -> (Vec<Warning>, Vec<Warning>) {
        let mut tree = tree();
        let mut events = vec![
            event(&mut tree, EventKind::Birth, 2, father),
            event(&mut tree, EventKind::Birth, 1, child),
        ];
        if !death.is_empty() {
            events.push(event(&mut tree, EventKind::Death, 2, death));
        }
        let operations: Vec<Operation> = events.into_iter().map(Operation::InsertEvent).collect();
        tree.apply_all(&operations).unwrap();
        (
            warnings_of(&tree, id(1), ages),
            warnings_of(&tree, id(2), ages),
        )
    }

    #[test]
    fn parents_too_young_or_too_old_are_flagged_with_their_child() {
        let ages = ParentAges::default();
        let young = Warning::ParentTooYoung {
            parent: id(2),
            youngest: 10,
        };
        let young_parent = Warning::TooYoungAtBirthOf {
            child: id(1),
            youngest: 10,
        };
        // Nine years and a day short of ten, then exactly ten.
        assert_eq!(
            parent_and_child("1800-03-10", "", "1810-03-09", ages),
            (vec![young], vec![young_parent])
        );
        assert_eq!(
            parent_and_child("1800-03-10", "", "1810-03-10", ages),
            (vec![], vec![])
        );
        // Vague dates: flagged only when certain.
        assert_eq!(
            parent_and_child("1800", "", "1808", ages),
            (vec![young], vec![young_parent])
        );
        assert!(parent_and_child("1800", "", "1810", ages).0.is_empty());
        assert!(parent_and_child("BEF 1800", "", "1805", ages).0.is_empty());
        // Born after the child: that warning only.
        assert_eq!(
            parent_and_child("1820", "", "1810", ages).0,
            [Warning::ParentBornAfter(id(2))]
        );

        let old = Warning::ParentTooOld {
            parent: id(2),
            oldest: 80,
        };
        let old_parent = Warning::TooOldAtBirthOf {
            child: id(1),
            oldest: 80,
        };
        // Eighty years and a day, then eighty-one.
        assert!(
            parent_and_child("1800-03-10", "", "1881-03-09", ages)
                .0
                .is_empty()
        );
        assert_eq!(
            parent_and_child("1800-03-10", "", "1881-03-10", ages),
            (vec![old], vec![old_parent])
        );
        assert_eq!(parent_and_child("BEF 1800", "", "1890", ages).0, [old]);
        assert!(parent_and_child("1800", "", "1881", ages).0.is_empty());
        // A born on 29 February has their birthday on 28 February.
        assert_eq!(
            parent_and_child("1804-02-29", "", "1885-02-28", ages).0,
            [old]
        );

        // Other ages from the settings.
        let strict = ParentAges::new(16, 60).unwrap();
        assert_eq!(
            parent_and_child("1800", "", "1815", strict).0,
            [Warning::ParentTooYoung {
                parent: id(2),
                youngest: 16
            }]
        );
        assert_eq!(
            parent_and_child("1800", "", "1862", strict).0,
            [Warning::ParentTooOld {
                parent: id(2),
                oldest: 60
            }]
        );
    }

    #[test]
    fn a_parent_dead_more_than_a_year_before_the_birth_is_flagged() {
        let ages = ParentAges::default();
        // A father may die before the birth of his child.
        assert!(
            parent_and_child("1800", "1840-06-01", "1841-03-01", ages)
                .0
                .is_empty()
        );
        assert!(
            parent_and_child("1800", "1840-06-01", "1841-06-01", ages)
                .0
                .is_empty()
        );
        assert_eq!(
            parent_and_child("1800", "1840-06-01", "1841-06-02", ages),
            (
                vec![Warning::ParentDiedBefore(id(2))],
                vec![Warning::DiedBeforeBirthOf(id(1))]
            )
        );
        // Vague dates: flagged only when certain; no birth date is needed
        // for the parent.
        assert!(
            parent_and_child("1800", "1840", "1841-12-31", ages)
                .0
                .is_empty()
        );
        assert_eq!(
            parent_and_child("", "ABT 1840", "1842-01-01", ages).0,
            [Warning::ParentDiedBefore(id(2))]
        );
    }

    #[test]
    fn parent_ages_stay_in_their_ranges() {
        assert_eq!(ParentAges::default(), ParentAges::new(10, 80).unwrap());
        assert!(ParentAges::new(0, 80).is_none());
        assert!(ParentAges::new(10, 121).is_none());
        assert!(ParentAges::new(30, 30).is_none());
        let ages = ParentAges::new(40, 120).unwrap();
        assert_eq!((ages.youngest(), ages.oldest()), (40, 120));
    }

    #[test]
    fn new_parent_ages_check_everybody_again() {
        let mut tree = tree();
        let operations = [
            event(&mut tree, EventKind::Birth, 2, "1800"),
            event(&mut tree, EventKind::Birth, 1, "1815"),
        ]
        .map(Operation::InsertEvent)
        .to_vec();
        tree.apply_all(&operations).unwrap();
        let mut index = WarningIndex::new(&tree, ParentAges::default());
        assert!(index.is_empty());
        let strict = ParentAges::new(16, 60).unwrap();
        index.set_ages(&tree, strict);
        assert_eq!(index.ages(), strict);
        assert!(index.has_warnings(id(1)) && index.has_warnings(id(2)));
    }

    #[test]
    fn a_new_child_birth_updates_the_parent() {
        let mut tree = tree();
        let father_birth = event(&mut tree, EventKind::Birth, 2, "1900");
        tree.apply(&Operation::InsertEvent(father_birth)).unwrap();
        let mut index = WarningIndex::new(&tree, ParentAges::default());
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
