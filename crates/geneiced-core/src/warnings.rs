//! Data warnings: impossible or suspicious data, flagged but never blocked.
//!
//! The checks are:
//! - death before birth;
//! - a person marked as alive but older than [`OLDEST_ALIVE`];
//! - an event dated before birth, or more than a month after death (a
//!   burial or a will may follow the death closely);
//! - a parent born after their child;
//! - a parent younger or older than [`ParentAges`] at the birth of their
//!   child;
//! - a parent who died more than a year before the birth of their child;
//! - an event entered more than once: each copy is flagged (see
//!   [`Event::is_duplicate_of`]).
//!
//! The checks between a parent and a child flag both of them. Each kind of
//! check can be turned off in the settings ([`WarningChecks`]); the import
//! warnings, about values an import changed, cannot.
//!
//! Vague dates are compared through the period they cover: a date is before
//! another when the whole of its period ends before the other one starts.
//! "About" dates are compared as their own period, "before" and "after"
//! dates as open-ended periods, so only data that cannot be right (or is very
//! likely wrong) is flagged.

use std::collections::HashSet;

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
    /// The person is marked as alive but older than [`OLDEST_ALIVE`].
    AliveTooOld,
    /// The event is dated before the person's birth.
    EventBeforeBirth(EventId),
    /// The event is dated more than [`MONTHS_AFTER_DEATH`] months after the
    /// person's death.
    EventAfterDeath(EventId),
    /// The event is one of several copies of the same event.
    DuplicateEvent(EventId),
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

/// A kind of data warning, which the settings can turn off. Import warnings
/// are not one: each is about one imported value and is dismissed on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WarningKind {
    DeathBeforeBirth,
    EventBeforeBirth,
    /// An event more than [`MONTHS_AFTER_DEATH`] months after the death.
    EventAfterDeath,
    ParentBornAfterChild,
    /// A parent younger than [`ParentAges::youngest`] at a birth.
    ParentTooYoung,
    /// A parent older than [`ParentAges::oldest`] at a birth.
    ParentTooOld,
    /// A parent dead more than a year before a birth.
    ParentDiedBeforeBirth,
    /// An event entered more than once.
    DuplicateEvent,
    /// A person marked as alive but older than [`OLDEST_ALIVE`].
    AliveTooOld,
}

impl WarningKind {
    /// Every kind, in the order of the settings page.
    pub const ALL: [WarningKind; 9] = [
        WarningKind::DeathBeforeBirth,
        WarningKind::AliveTooOld,
        WarningKind::EventBeforeBirth,
        WarningKind::EventAfterDeath,
        WarningKind::ParentBornAfterChild,
        WarningKind::ParentTooYoung,
        WarningKind::ParentTooOld,
        WarningKind::ParentDiedBeforeBirth,
        WarningKind::DuplicateEvent,
    ];

    /// The name of the kind in the saved settings.
    pub fn code(self) -> &'static str {
        match self {
            WarningKind::DeathBeforeBirth => "death_before_birth",
            WarningKind::EventBeforeBirth => "event_before_birth",
            WarningKind::EventAfterDeath => "event_after_death",
            WarningKind::ParentBornAfterChild => "parent_born_after_child",
            WarningKind::ParentTooYoung => "parent_too_young",
            WarningKind::ParentTooOld => "parent_too_old",
            WarningKind::ParentDiedBeforeBirth => "parent_died_before_birth",
            WarningKind::DuplicateEvent => "duplicate_event",
            WarningKind::AliveTooOld => "alive_too_old",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

impl Warning {
    /// The kind of the warning; `None` for an import warning, which cannot
    /// be turned off.
    pub fn kind(self) -> Option<WarningKind> {
        Some(match self {
            Warning::DeathBeforeBirth => WarningKind::DeathBeforeBirth,
            Warning::AliveTooOld => WarningKind::AliveTooOld,
            Warning::EventBeforeBirth(_) => WarningKind::EventBeforeBirth,
            Warning::EventAfterDeath(_) => WarningKind::EventAfterDeath,
            Warning::DuplicateEvent(_) => WarningKind::DuplicateEvent,
            Warning::BornAfterChild(_) | Warning::ParentBornAfter(_) => {
                WarningKind::ParentBornAfterChild
            }
            Warning::TooYoungAtBirthOf { .. } | Warning::ParentTooYoung { .. } => {
                WarningKind::ParentTooYoung
            }
            Warning::TooOldAtBirthOf { .. } | Warning::ParentTooOld { .. } => {
                WarningKind::ParentTooOld
            }
            Warning::DiedBeforeBirthOf(_) | Warning::ParentDiedBefore(_) => {
                WarningKind::ParentDiedBeforeBirth
            }
            Warning::Import(_) => return None,
        })
    }
}

/// The kinds of data warnings turned on: all of them by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarningKinds(u16);

impl WarningKinds {
    pub const ALL: Self = Self((1 << WarningKind::ALL.len()) - 1);
    pub const NONE: Self = Self(0);

    pub fn contains(self, kind: WarningKind) -> bool {
        self.0 & kind.bit() != 0
    }

    /// Turns `kind` on or off.
    pub fn set(&mut self, kind: WarningKind, on: bool) {
        if on {
            self.0 |= kind.bit();
        } else {
            self.0 &= !kind.bit();
        }
    }

    /// The kinds turned off, in [`WarningKind::ALL`] order.
    pub fn disabled(self) -> impl Iterator<Item = WarningKind> {
        WarningKind::ALL
            .into_iter()
            .filter(move |kind| !self.contains(*kind))
    }
}

impl Default for WarningKinds {
    fn default() -> Self {
        Self::ALL
    }
}

/// What the data warnings check: the kinds turned on, the ages a parent is
/// expected to have at a birth, and the day it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarningChecks {
    pub kinds: WarningKinds,
    pub ages: ParentAges,
    /// The day number that gives the age of the persons alive.
    pub today: i64,
}

impl WarningChecks {
    /// Every kind, with the default ages, on `today`.
    pub fn on(today: i64) -> Self {
        Self {
            kinds: WarningKinds::default(),
            ages: ParentAges::default(),
            today,
        }
    }
}

/// How long after a death the person's events are expected (a burial, a
/// will...) and not flagged, in months.
pub const MONTHS_AFTER_DEATH: u32 = 1;

/// The oldest age a person is expected to be alive at, in years.
pub const OLDEST_ALIVE: u32 = 120;

/// The ages a parent is expected to have at the birth of their child: a
/// parent certainly younger than [`youngest`](Self::youngest) or older than
/// [`oldest`](Self::oldest) gets a data warning, and so does the child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParentAges {
    youngest: u32,
    oldest: u32,
}

impl ParentAges {
    /// The ages, or `None` when the youngest is not below the oldest.
    pub fn new(youngest: u32, oldest: u32) -> Option<Self> {
        (youngest < oldest).then_some(Self { youngest, oldest })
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
            youngest: 14,
            oldest: 75,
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

/// Whether a person born on `birth` is certainly older than [`OLDEST_ALIVE`]
/// on `today`, a day number.
pub fn too_old_to_be_alive(birth: &Date, today: i64) -> bool {
    match period(birth) {
        Some((_, Some(born))) => today >= add_years(born, OLDEST_ALIVE + 1),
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

/// How many times the event `id` is entered, itself included: 1 for an
/// event without copies or missing from `tree`.
pub fn copies_of(tree: &FamilyTree, id: EventId) -> usize {
    tree.event(id).map_or(1, |event| {
        let others = tree
            .events_of(event.participants.first())
            .into_iter()
            .filter(|other| other.is_duplicate_of(event))
            .count();
        others + 1
    })
}

/// The warnings of a person, in a stable order: those of the kinds `checks`
/// turns on, then the import warnings.
pub fn warnings_of(tree: &FamilyTree, person: PersonId, checks: WarningChecks) -> Vec<Warning> {
    let ages = checks.ages;
    let mut warnings = Vec::new();
    let Some(record) = tree.person(person) else {
        return warnings;
    };
    let birth = tree.unique_event(person, EventKind::Birth);
    let death = tree.unique_event(person, EventKind::Death);
    if let (Some(birth), Some(death)) = (birth, death)
        && before(&death.date, &birth.date)
    {
        warnings.push(Warning::DeathBeforeBirth);
    }
    if record.alive && birth.is_some_and(|birth| too_old_to_be_alive(&birth.date, checks.today)) {
        warnings.push(Warning::AliveTooOld);
    }
    let own = |event: &Event| {
        Some(event.id) == birth.map(|e| e.id) || Some(event.id) == death.map(|e| e.id)
    };
    let events = tree.events_of(person);
    for event in &events {
        if events.iter().any(|other| other.is_duplicate_of(event)) {
            warnings.push(Warning::DuplicateEvent(event.id));
        }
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
    // Checked whatever is turned off, so that a parent born after their
    // child is never said to be too young instead.
    warnings.retain(|warning| {
        warning
            .kind()
            .is_none_or(|kind| checks.kinds.contains(kind))
    });
    warnings.extend(
        tree.import_warnings_of(person)
            .into_iter()
            .map(|warning| Warning::Import(warning.id)),
    );
    warnings
}

/// The persons of a tree that have warnings, kept up to date as the tree
/// changes.
#[derive(Debug, Clone)]
pub struct WarningIndex {
    flagged: HashSet<PersonId>,
    checks: WarningChecks,
}

impl WarningIndex {
    pub fn new(tree: &FamilyTree, checks: WarningChecks) -> Self {
        let flagged = tree
            .persons()
            .map(|person| person.id)
            .filter(|id| !warnings_of(tree, *id, checks).is_empty())
            .collect();
        Self { flagged, checks }
    }

    /// What the index checks.
    pub fn checks(&self) -> WarningChecks {
        self.checks
    }

    /// Checks every person again with other kinds turned on, other parent
    /// ages or on another day.
    pub fn set_checks(&mut self, tree: &FamilyTree, checks: WarningChecks) {
        if checks != self.checks {
            *self = Self::new(tree, checks);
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
            if !warnings_of(tree, person, self.checks).is_empty() {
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

    const TODAY: i64 = 20_810;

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
        let mut index = WarningIndex::new(&tree, WarningChecks::on(TODAY));
        assert!(index.is_empty());
        tree.apply_all(&operations).unwrap();
        index.apply(&tree, &operations);

        assert_eq!(
            warnings_of(&tree, id(1), WarningChecks::on(TODAY)),
            [
                Warning::DeathBeforeBirth,
                Warning::EventBeforeBirth(baptism.id),
                Warning::ParentBornAfter(id(2)),
            ]
        );
        assert_eq!(
            warnings_of(&tree, id(2), WarningChecks::on(TODAY)),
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
        let mut index = WarningIndex::new(&tree, WarningChecks::on(TODAY));
        assert_eq!(
            warnings_of(&tree, id(2), WarningChecks::on(TODAY)),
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
    fn each_copy_of_an_event_is_flagged_until_one_goes() {
        let mut tree = tree();
        let first = event(&mut tree, EventKind::Baptism, 2, "1850-03-14");
        let copy = event(&mut tree, EventKind::Baptism, 2, "1850-03-14");
        let other_date = event(&mut tree, EventKind::Baptism, 2, "1851");
        let insert = vec![
            Operation::InsertEvent(first.clone()),
            Operation::InsertEvent(copy.clone()),
            Operation::InsertEvent(other_date),
        ];
        tree.apply_all(&insert).unwrap();
        let mut index = WarningIndex::new(&tree, WarningChecks::on(TODAY));
        assert_eq!(
            warnings_of(&tree, id(2), WarningChecks::on(TODAY)),
            [
                Warning::DuplicateEvent(first.id),
                Warning::DuplicateEvent(copy.id)
            ]
        );
        assert!(index.has_warnings(id(2)));
        assert_eq!(copies_of(&tree, first.id), 2);
        assert_eq!(copies_of(&tree, EventId::from_raw(99)), 1);
        let mut off = WarningChecks::on(TODAY);
        off.kinds.set(WarningKind::DuplicateEvent, false);
        assert!(warnings_of(&tree, id(2), off).is_empty());

        let remove = vec![Operation::RemoveEvent(copy)];
        tree.apply_all(&remove).unwrap();
        index.apply(&tree, &remove);
        assert!(!index.has_warnings(id(2)));
        assert_eq!(copies_of(&tree, first.id), 1);
    }

    /// Whether an event of 2 on `when` is flagged as after their death on
    /// `death`.
    fn after_death(death: &str, when: &str) -> bool {
        let mut tree = tree();
        let death = event(&mut tree, EventKind::Death, 2, death);
        let later = event(&mut tree, EventKind::Baptism, 2, when);
        let operations = [death, later.clone()].map(Operation::InsertEvent).to_vec();
        tree.apply_all(&operations).unwrap();
        let warnings = warnings_of(&tree, id(2), WarningChecks::on(TODAY));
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
        let checks = WarningChecks {
            ages,
            ..WarningChecks::on(TODAY)
        };
        (
            warnings_of(&tree, id(1), checks),
            warnings_of(&tree, id(2), checks),
        )
    }

    #[test]
    fn parents_too_young_or_too_old_are_flagged_with_their_child() {
        let ages = ParentAges::default();
        let young = Warning::ParentTooYoung {
            parent: id(2),
            youngest: 14,
        };
        let young_parent = Warning::TooYoungAtBirthOf {
            child: id(1),
            youngest: 14,
        };
        // A day short of fourteen, then exactly fourteen.
        assert_eq!(
            parent_and_child("1800-03-10", "", "1814-03-09", ages),
            (vec![young], vec![young_parent])
        );
        assert_eq!(
            parent_and_child("1800-03-10", "", "1814-03-10", ages),
            (vec![], vec![])
        );
        // Vague dates: flagged only when certain.
        assert_eq!(
            parent_and_child("1800", "", "1812", ages),
            (vec![young], vec![young_parent])
        );
        assert!(parent_and_child("1800", "", "1814", ages).0.is_empty());
        assert!(parent_and_child("BEF 1800", "", "1805", ages).0.is_empty());
        // Born after the child: that warning only.
        assert_eq!(
            parent_and_child("1820", "", "1810", ages).0,
            [Warning::ParentBornAfter(id(2))]
        );

        let old = Warning::ParentTooOld {
            parent: id(2),
            oldest: 75,
        };
        let old_parent = Warning::TooOldAtBirthOf {
            child: id(1),
            oldest: 75,
        };
        // A day short of seventy-six, then exactly seventy-six.
        assert!(
            parent_and_child("1800-03-10", "", "1876-03-09", ages)
                .0
                .is_empty()
        );
        assert_eq!(
            parent_and_child("1800-03-10", "", "1876-03-10", ages),
            (vec![old], vec![old_parent])
        );
        assert_eq!(parent_and_child("BEF 1800", "", "1890", ages).0, [old]);
        assert!(parent_and_child("1800", "", "1876", ages).0.is_empty());
        // Born on 29 February, their birthday is on 28 February in 1900, which
        // is not a leap year.
        assert_eq!(
            parent_and_child("1824-02-29", "", "1900-02-28", ages).0,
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
    fn a_person_alive_past_the_oldest_age_is_flagged() {
        let day = |text: &str| date(text).bounds().0.unwrap();
        let old = |birth: &str, today: &str| too_old_to_be_alive(&date(birth), day(today));
        // A day short of a hundred and twenty-one, then exactly.
        assert!(!old("1900-05-10", "2021-05-09"));
        assert!(old("1900-05-10", "2021-05-10"));
        // Vague dates: only when certain.
        assert!(!old("1900", "2021-12-30"));
        assert!(old("1900", "2021-12-31"));
        assert!(old("ABT 1900", "2021-12-31"));
        assert!(old("BEF 1900", "2021-12-31"));
        assert!(!old("AFT 1900", "2021-12-31"));
        assert!(!too_old_to_be_alive(&Date::Unknown, TODAY));

        let mut tree = tree();
        let birth = event(&mut tree, EventKind::Birth, 1, "1900");
        let insert = vec![Operation::InsertEvent(birth)];
        tree.apply_all(&insert).unwrap();
        let checks = WarningChecks::on(TODAY);
        let mut index = WarningIndex::new(&tree, checks);
        assert!(!index.has_warnings(id(1)), "not marked as alive");

        let person = tree.person(id(1)).unwrap().clone();
        let update = vec![Operation::UpdatePerson {
            new: Person {
                alive: true,
                ..person.clone()
            },
            old: person,
        }];
        tree.apply_all(&update).unwrap();
        index.apply(&tree, &update);
        assert_eq!(warnings_of(&tree, id(1), checks), [Warning::AliveTooOld]);
        assert!(index.has_warnings(id(1)));
        assert_eq!(index.len(), 1);

        // Checked again on another day, or without this kind.
        index.set_checks(&tree, WarningChecks::on(day("2021-12-30")));
        assert!(index.is_empty());
        index.set_checks(&tree, checks);
        assert_eq!(index.len(), 1);
        let mut off = checks;
        off.kinds.set(WarningKind::AliveTooOld, false);
        index.set_checks(&tree, off);
        assert!(index.is_empty());
    }

    #[test]
    fn the_youngest_parent_age_is_below_the_oldest() {
        assert_eq!(ParentAges::default(), ParentAges::new(14, 75).unwrap());
        assert!(ParentAges::new(30, 30).is_none());
        assert!(ParentAges::new(31, 30).is_none());
        for (youngest, oldest) in [(0, 1), (45, 150), (0, u32::MAX)] {
            let ages = ParentAges::new(youngest, oldest).unwrap();
            assert_eq!((ages.youngest(), ages.oldest()), (youngest, oldest));
        }
    }

    #[test]
    fn extreme_parent_ages_are_compared() {
        let widest = ParentAges::new(0, u32::MAX).unwrap();
        for child in ["1800-03-10", "1800-03-11", "9999"] {
            assert_eq!(
                parent_and_child("1800-03-10", "", child, widest),
                (Vec::new(), Vec::new())
            );
        }
        let highest = ParentAges::new(u32::MAX - 1, u32::MAX).unwrap();
        assert_eq!(
            parent_and_child("1800", "", "9999", highest).0,
            [Warning::ParentTooYoung {
                parent: id(2),
                youngest: u32::MAX - 1
            }]
        );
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
        let mut index = WarningIndex::new(&tree, WarningChecks::on(TODAY));
        assert!(index.is_empty());
        let strict = WarningChecks {
            ages: ParentAges::new(16, 60).unwrap(),
            ..WarningChecks::on(TODAY)
        };
        index.set_checks(&tree, strict);
        assert_eq!(index.checks(), strict);
        assert!(index.has_warnings(id(1)) && index.has_warnings(id(2)));
    }

    #[test]
    fn kinds_turned_off_are_not_flagged() {
        let mut tree = tree();
        let operations = [
            event(&mut tree, EventKind::Birth, 2, "1820"),
            // Less than a year before the birth of the child.
            event(&mut tree, EventKind::Death, 2, "1814-06"),
            event(&mut tree, EventKind::Birth, 1, "1815"),
        ]
        .map(Operation::InsertEvent)
        .to_vec();
        tree.apply_all(&operations).unwrap();
        let picture = crate::import_warning::ImportWarning {
            id: ImportWarningId::from_raw(1),
            subject: crate::import_warning::ImportSubject::Picture(id(2)),
            issue: crate::import_warning::ImportIssue::PictureNotImported,
            original: "father.jpg".into(),
        };
        tree.apply(&Operation::InsertImportWarning(picture))
            .unwrap();
        let all = WarningChecks::on(TODAY);
        assert_eq!(
            warnings_of(&tree, id(2), all),
            [
                Warning::DeathBeforeBirth,
                Warning::BornAfterChild(id(1)),
                Warning::Import(ImportWarningId::from_raw(1)),
            ]
        );
        let mut index = WarningIndex::new(&tree, all);
        assert_eq!(index.len(), 2);

        // Turned off, a parent born after their child is not said to be too
        // young either; import warnings stay.
        let mut checks = all;
        checks.kinds.set(WarningKind::ParentBornAfterChild, false);
        checks.kinds.set(WarningKind::DeathBeforeBirth, false);
        assert_eq!(
            warnings_of(&tree, id(2), checks),
            [Warning::Import(ImportWarningId::from_raw(1))]
        );
        assert!(warnings_of(&tree, id(1), checks).is_empty());
        index.set_checks(&tree, checks);
        assert!(index.has_warnings(id(2)) && !index.has_warnings(id(1)));
    }

    #[test]
    fn warning_kinds_are_turned_on_and_off() {
        let mut kinds = WarningKinds::default();
        assert_eq!(kinds, WarningKinds::ALL);
        assert!(
            WarningKind::ALL
                .into_iter()
                .all(|kind| kinds.contains(kind))
        );
        assert_eq!(kinds.disabled().count(), 0);
        kinds.set(WarningKind::ParentTooOld, false);
        kinds.set(WarningKind::EventAfterDeath, false);
        kinds.set(WarningKind::EventAfterDeath, false);
        assert!(!kinds.contains(WarningKind::ParentTooOld));
        assert!(kinds.contains(WarningKind::ParentTooYoung));
        assert_eq!(
            kinds.disabled().collect::<Vec<_>>(),
            [WarningKind::EventAfterDeath, WarningKind::ParentTooOld]
        );
        kinds.set(WarningKind::ParentTooOld, true);
        assert_eq!(
            kinds.disabled().collect::<Vec<_>>(),
            [WarningKind::EventAfterDeath]
        );
        assert!(
            WarningKind::ALL
                .into_iter()
                .all(|kind| !WarningKinds::NONE.contains(kind))
        );
        assert!(
            WarningKinds::NONE
                .disabled()
                .eq(WarningKind::ALL.into_iter())
        );
    }

    #[test]
    fn warning_kind_codes_round_trip() {
        for kind in WarningKind::ALL {
            assert_eq!(WarningKind::from_code(kind.code()), Some(kind));
        }
        assert_eq!(WarningKind::from_code("unknown"), None);
        assert_eq!(Warning::Import(ImportWarningId::from_raw(1)).kind(), None);
        assert_eq!(
            Warning::ParentDiedBefore(id(2)).kind(),
            Some(WarningKind::ParentDiedBeforeBirth)
        );
    }

    #[test]
    fn a_new_child_birth_updates_the_parent() {
        let mut tree = tree();
        let father_birth = event(&mut tree, EventKind::Birth, 2, "1900");
        tree.apply(&Operation::InsertEvent(father_birth)).unwrap();
        let mut index = WarningIndex::new(&tree, WarningChecks::on(TODAY));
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
