//! Figures about a whole tree, shown on the statistics page: an overview,
//! data quality, the incomplete cards, ancestors by generation, ages, and
//! the most frequent names, places and professions.
//!
//! **Ages** are counted in whole years, from dates known at least to the
//! year: exact dates, months, years, "about" dates and ranges within one
//! year. "Before" and "after" dates and wider ranges are left out, and so are
//! ages below zero or above [`MAX_AGE`], which are data errors. The age at
//! the first child is the age at the birth of the earliest-born child
//! present in the tree: a tree holds the ancestors of its root person, so
//! other children are usually missing.
//!
//! **Incomplete cards** miss first names, a last name, a sex, a birth or
//! death date, or the date of one of their marriages. A person who may
//! still be alive (born less than [`POSSIBLY_ALIVE_YEARS`] years ago, with
//! no death recorded) is not missing a death date. Vague dates count as
//! known.
//!
//! **Generations** are counted from the root person: generation 1 holds
//! their parents, generation n the 2^n places of Sosa numbers 2^n to
//! 2^(n+1) - 1. A repeated ancestor holds several places.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::date::{Date, PartialDate, Qualifier, add_years, compare_chronologically};
use crate::duplicates::DuplicateIndex;
use crate::event::{EventKind, EventPlace};
use crate::id::PersonId;
use crate::membership::Membership;
use crate::person::Sex;
use crate::relationship::ParentSlot;
use crate::search::fold;
use crate::sosa::Sosa;
use crate::tree::FamilyTree;
use crate::warnings::{ParentAges, WarningIndex};

/// Entries of each ranking.
pub const TOP_ENTRIES: usize = 10;
/// Longest lives listed.
pub const LONGEST_LIVES: usize = 10;
/// Ages above this are treated as data errors.
pub const MAX_AGE: u32 = 125;
/// A person born less than this many years ago, with no death recorded, may
/// still be alive.
pub const POSSIBLY_ALIVE_YEARS: u32 = 100;
/// Generations detailed in the table of ancestors. Their counts fit in a
/// `u128`, and no real pedigree is that deep.
pub const GENERATION_ROWS: u32 = 127;

#[derive(Debug, Clone, PartialEq)]
pub struct Statistics {
    pub overview: Overview,
    pub quality: Quality,
    pub incomplete: Incomplete,
    pub generations: Generations,
    pub life: LifeFigures,
    pub rankings: Rankings,
}

impl Statistics {
    /// The figures of the persons of the family tree; outside persons are
    /// only counted ([`Overview::outside`]). Data warnings check parents
    /// against `ages`; `today` (a day number) tells who may still be alive.
    pub fn of(tree: &FamilyTree, ages: ParentAges, today: i64) -> Self {
        let membership = Membership::new(tree);
        let outside = membership.outside_count();
        let mut statistics = match outside {
            0 => Self::compute(tree, ages, today),
            _ => Self::compute(&family_part(tree, &membership), ages, today),
        };
        statistics.overview.outside = outside;
        statistics
    }

    fn compute(tree: &FamilyTree, ages: ParentAges, today: i64) -> Self {
        Self {
            overview: Overview::of(tree),
            quality: Quality::of(tree, ages),
            incomplete: Incomplete::of(tree, today),
            generations: Generations::of(tree),
            life: LifeFigures::of(tree),
            rankings: Rankings::of(tree),
        }
    }
}

/// The part of `tree` made of the persons of the family tree: their
/// families, the events they take part in (with them only), and the places
/// and event types those events use.
fn family_part(tree: &FamilyTree, membership: &Membership) -> FamilyTree {
    let kept = |person: PersonId| membership.in_tree(person);
    let mut parts = tree.to_parts();
    parts.persons.retain(|person| kept(person.id));
    parts
        .families
        .retain(|family| family.parents.iter().all(|(_, parent)| kept(parent)));
    let families: HashSet<_> = parts.families.iter().map(|family| family.id).collect();
    parts
        .family_children
        .retain(|(child, family)| kept(*child) && families.contains(family));
    parts.events = parts
        .events
        .into_iter()
        .filter_map(|mut event| {
            event.participants = event.participants.without(|person| !kept(person))?;
            event.associates.retain(|person| kept(*person));
            Some(event)
        })
        .collect();
    parts.places.retain(|place| {
        parts
            .events
            .iter()
            .any(|event| event.place == Some(EventPlace::Record(place.id)))
    });
    parts.event_types.retain(|event_type| {
        parts
            .events
            .iter()
            .any(|event| event.kind == EventKind::Custom(event_type.id))
    });
    parts
        .distinct_pairs
        .retain(|pair| kept(pair.first()) && kept(pair.second()));
    match FamilyTree::from_parts(parts) {
        Ok(part) => part,
        Err(error) => {
            // A part of a valid tree is valid: this is a bug.
            tracing::error!(%error, "the family part of the tree is invalid");
            tree.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub persons: usize,
    pub men: usize,
    pub women: usize,
    pub unknown_sex: usize,
    pub events: usize,
    /// Events by type: the built-in types in their order, then the custom
    /// types, most used first.
    pub events_by_kind: Vec<(EventKind, usize)>,
    pub places: usize,
    pub custom_types: usize,
    /// The earliest and latest event dates, vague ones included.
    pub earliest: Option<Date>,
    pub latest: Option<Date>,
    /// Outside persons, left out of every other figure.
    pub outside: usize,
}

impl Overview {
    fn of(tree: &FamilyTree) -> Self {
        let count_sex = |sex: Sex| tree.persons().filter(|person| person.sex == sex).count();
        let mut by_kind: HashMap<EventKind, usize> = HashMap::new();
        let mut earliest: Option<Date> = None;
        let mut latest: Option<Date> = None;
        for event in tree.events() {
            *by_kind.entry(event.kind).or_default() += 1;
            if event.date.is_unknown() {
                continue;
            }
            if earliest.is_none_or(|known| compare_chronologically(&event.date, &known).is_lt()) {
                earliest = Some(event.date);
            }
            if latest.is_none_or(|known| compare_chronologically(&event.date, &known).is_gt()) {
                latest = Some(event.date);
            }
        }
        let mut events_by_kind: Vec<(EventKind, usize)> = EventKind::BUILT_IN
            .iter()
            .map(|kind| (*kind, by_kind.get(kind).copied().unwrap_or(0)))
            .collect();
        let mut custom: Vec<(EventKind, usize, String)> = tree
            .event_types()
            .map(|event_type| {
                let kind = EventKind::Custom(event_type.id);
                let count = by_kind.get(&kind).copied().unwrap_or(0);
                (kind, count, fold(&event_type.name))
            })
            .collect();
        custom.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.2.cmp(&b.2))
                .then(a.0.cmp(&b.0))
        });
        events_by_kind.extend(custom.into_iter().map(|(kind, count, _)| (kind, count)));
        Self {
            persons: tree.person_count(),
            men: count_sex(Sex::Male),
            women: count_sex(Sex::Female),
            unknown_sex: count_sex(Sex::Unknown),
            events: tree.events().count(),
            events_by_kind,
            places: tree.places().count(),
            custom_types: tree.event_types().count(),
            earliest,
            latest,
            outside: 0,
        }
    }
}

/// How complete the data is: numbers of persons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quality {
    pub with_birth_date: usize,
    pub with_death_date: usize,
    /// Persons with a place on at least one of their events.
    pub with_place: usize,
    /// Persons with a source on at least one of their events.
    pub with_source: usize,
    pub with_warnings: usize,
    pub suspected_duplicates: usize,
}

impl Quality {
    fn of(tree: &FamilyTree, ages: ParentAges) -> Self {
        let dated = |person: PersonId, kind: EventKind| {
            tree.unique_event(person, kind)
                .is_some_and(|event| !event.date.is_unknown())
        };
        let mut quality = Self {
            with_birth_date: 0,
            with_death_date: 0,
            with_place: 0,
            with_source: 0,
            with_warnings: WarningIndex::new(tree, ages).len(),
            suspected_duplicates: 0,
        };
        let duplicates = DuplicateIndex::new(tree);
        for person in tree.persons() {
            let id = person.id;
            let events = tree.events_of(id);
            quality.with_birth_date += usize::from(dated(id, EventKind::Birth));
            quality.with_death_date += usize::from(dated(id, EventKind::Death));
            quality.with_place += usize::from(events.iter().any(|event| event.place.is_some()));
            quality.with_source +=
                usize::from(events.iter().any(|event| !event.source.trim().is_empty()));
            quality.suspected_duplicates += usize::from(duplicates.is_suspected(tree, id));
        }
        quality
    }
}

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

/// A person whose card misses something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompleteCard {
    pub person: PersonId,
    /// What the card misses, in [`Missing::ALL`] order.
    pub missing: Vec<Missing>,
    /// Number of parent or child links from the root person.
    pub distance: u32,
}

/// The incomplete cards of a tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Incomplete {
    /// Closest to the root person first, then by last name and first names.
    pub cards: Vec<IncompleteCard>,
    /// The number of cards missing each item, in [`Missing::ALL`] order.
    pub by_missing: Vec<(Missing, usize)>,
}

impl Incomplete {
    fn of(tree: &FamilyTree, today: i64) -> Self {
        let distances = distances_from_root(tree);
        let mut cards: Vec<(IncompleteCard, String, String)> = tree
            .persons()
            .filter_map(|person| {
                let missing = missing_of(tree, person.id, today);
                (!missing.is_empty()).then(|| {
                    let card = IncompleteCard {
                        person: person.id,
                        missing,
                        distance: distances.get(&person.id).copied().unwrap_or(u32::MAX),
                    };
                    (
                        card,
                        fold(&person.last_name),
                        fold(&person.first_names.join(" ")),
                    )
                })
            })
            .collect();
        cards.sort_by(|a, b| {
            (a.0.distance, &a.1, &a.2, a.0.person).cmp(&(b.0.distance, &b.1, &b.2, b.0.person))
        });
        let cards: Vec<IncompleteCard> = cards.into_iter().map(|(card, _, _)| card).collect();
        let by_missing = Missing::ALL
            .into_iter()
            .map(|item| {
                let count = cards
                    .iter()
                    .filter(|card| card.missing.contains(&item))
                    .count();
                (item, count)
            })
            .collect();
        Self { cards, by_missing }
    }
}

/// What the card of `person` misses.
fn missing_of(tree: &FamilyTree, person: PersonId, today: i64) -> Vec<Missing> {
    let Some(record) = tree.person(person) else {
        return Vec::new();
    };
    let dated =
        |event: Option<&crate::event::Event>| event.is_some_and(|event| !event.date.is_unknown());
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

/// The number of parent or child links from the root person to every
/// person connected to them.
fn distances_from_root(tree: &FamilyTree) -> HashMap<PersonId, u32> {
    let root = tree.root();
    let mut distances = HashMap::from([(root, 0)]);
    let mut queue = VecDeque::from([root]);
    while let Some(person) = queue.pop_front() {
        let next = distances.get(&person).map_or(0, |distance| distance + 1);
        let mut relatives: Vec<PersonId> = tree.parents(person).iter().map(|(_, id)| id).collect();
        relatives.extend(tree.children(person).iter().copied());
        for relative in relatives {
            if let std::collections::hash_map::Entry::Vacant(entry) = distances.entry(relative) {
                entry.insert(next);
                queue.push_back(relative);
            }
        }
    }
    distances
}

/// One generation of the root person's ancestors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationRow {
    /// 1 for the parents of the root person.
    pub generation: u32,
    /// Places of the generation held by a person; a repeated ancestor
    /// counts at each of their places.
    pub known: u128,
    /// Persons holding these places, each once.
    pub distinct: usize,
}

impl GenerationRow {
    /// Number of places of the generation, 2^n: also the Sosa number of its
    /// first place.
    pub fn possible(&self) -> Sosa {
        (0..self.generation).fold(Sosa::ROOT, |sosa, _| sosa.parent(ParentSlot::First))
    }

    /// Share of the places held, from 0 to 1.
    pub fn completeness(&self) -> f64 {
        // Exact enough: the share only shows a few digits.
        self.known as f64 / 2_f64.powi(i32::try_from(self.generation).unwrap_or(i32::MAX))
    }

    /// Share of the places held by a person already counted in the
    /// generation (pedigree collapse), from 0 to 1.
    pub fn collapse(&self) -> f64 {
        if self.known == 0 {
            return 0.0;
        }
        self.known.saturating_sub(self.distinct as u128) as f64 / self.known as f64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generations {
    /// The generations with known ancestors, at most [`GENERATION_ROWS`].
    pub rows: Vec<GenerationRow>,
    /// The deepest generation of an ancestor (the longest line); 0 when the
    /// root person has no known parent.
    pub deepest: u32,
    /// Ancestors of the root person, each once.
    pub distinct_ancestors: usize,
    /// Places held in the listed generations.
    pub places_held: u128,
    /// Persons holding them, each once.
    pub persons_in_rows: usize,
}

impl Generations {
    fn of(tree: &FamilyTree) -> Self {
        let mut rows = Vec::new();
        let mut in_rows: HashSet<PersonId> = HashSet::new();
        let mut places_held: u128 = 0;
        // Number of places each person holds in the current generation.
        let mut level: HashMap<PersonId, u128> = HashMap::from([(tree.root(), 1)]);
        for generation in 1..=GENERATION_ROWS {
            let mut next: HashMap<PersonId, u128> = HashMap::new();
            for (person, places) in &level {
                for (_, parent) in tree.parents(*person).iter() {
                    let held = next.entry(parent).or_default();
                    *held = held.saturating_add(*places);
                }
            }
            if next.is_empty() {
                break;
            }
            let known = next
                .values()
                .fold(0_u128, |sum, places| sum.saturating_add(*places));
            places_held = places_held.saturating_add(known);
            in_rows.extend(next.keys().copied());
            rows.push(GenerationRow {
                generation,
                known,
                distinct: next.len(),
            });
            level = next;
        }
        Self {
            rows,
            deepest: deepest_generation(tree),
            distinct_ancestors: tree.ancestors_and_self(tree.root()).len() - 1,
            places_held,
            persons_in_rows: in_rows.len(),
        }
    }

    /// Share of the places of the listed generations held by a person
    /// already counted (pedigree collapse), from 0 to 1.
    pub fn collapse(&self) -> f64 {
        if self.places_held == 0 {
            return 0.0;
        }
        self.places_held
            .saturating_sub(self.persons_in_rows as u128) as f64
            / self.places_held as f64
    }
}

/// The length of the longest line of ancestors of the root person
/// (iterative depth-first search, so that deep trees cannot overflow the
/// stack).
fn deepest_generation(tree: &FamilyTree) -> u32 {
    let mut depth: HashMap<PersonId, u32> = HashMap::new();
    let mut stack = vec![(tree.root(), false)];
    while let Some((person, parents_done)) = stack.pop() {
        if depth.contains_key(&person) {
            continue;
        }
        let parents = tree.parents(person);
        if parents_done {
            let deepest = parents
                .iter()
                .filter_map(|(_, parent)| depth.get(&parent))
                .map(|parent_depth| parent_depth + 1)
                .max()
                .unwrap_or(0);
            depth.insert(person, deepest);
        } else {
            stack.push((person, true));
            for (_, parent) in parents.iter() {
                if !depth.contains_key(&parent) {
                    stack.push((parent, false));
                }
            }
        }
    }
    depth.get(&tree.root()).copied().unwrap_or(0)
}

/// An average of ages in whole years.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Average {
    pub total: u64,
    pub count: usize,
}

impl Average {
    fn add(&mut self, age: u32) {
        self.total += u64::from(age);
        self.count += 1;
    }

    /// `None` when there is nothing to average.
    pub fn mean(&self) -> Option<f64> {
        (self.count > 0).then(|| self.total as f64 / self.count as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AgeFigures {
    pub lifespan: Average,
    pub first_child: Average,
    pub first_marriage: Average,
}

impl AgeFigures {
    pub fn is_empty(&self) -> bool {
        self.lifespan.count == 0 && self.first_child.count == 0 && self.first_marriage.count == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LifeFigures {
    pub men: AgeFigures,
    pub women: AgeFigures,
    /// Every person, whatever their sex.
    pub everyone: AgeFigures,
    /// By century of birth (its first year, for example 1800), oldest
    /// first.
    pub by_century: Vec<(i32, AgeFigures)>,
    /// The longest lives, with their length in years, longest first.
    pub longest_lives: Vec<(PersonId, u32)>,
}

impl LifeFigures {
    fn of(tree: &FamilyTree) -> Self {
        let mut figures = Self::default();
        let mut by_century: HashMap<i32, AgeFigures> = HashMap::new();
        let mut lives: Vec<(PersonId, u32)> = Vec::new();
        let date_of = |person: PersonId, kind: EventKind| {
            tree.unique_event(person, kind)
                .and_then(|event| age_date(&event.date))
        };
        for person in tree.persons() {
            let Some(birth) = date_of(person.id, EventKind::Birth) else {
                continue;
            };
            let lifespan = date_of(person.id, EventKind::Death).and_then(|death| age(birth, death));
            // The earliest-born child present in the tree.
            let first_child = tree
                .children(person.id)
                .iter()
                .filter_map(|child| date_of(*child, EventKind::Birth))
                .min_by_key(PartialDate::day_number)
                .and_then(|child_birth| age(birth, child_birth));
            // Events are in chronological order.
            let first_marriage = tree
                .events_of(person.id)
                .into_iter()
                .filter(|event| event.kind == EventKind::Marriage)
                .find_map(|event| age_date(&event.date))
                .and_then(|marriage| age(birth, marriage));

            let century = birth.year().div_euclid(100) * 100;
            let mut groups = vec![&mut figures.everyone];
            match person.sex {
                Sex::Male => groups.push(&mut figures.men),
                Sex::Female => groups.push(&mut figures.women),
                Sex::Unknown => {}
            }
            groups.push(by_century.entry(century).or_default());
            for group in groups {
                if let Some(age) = lifespan {
                    group.lifespan.add(age);
                }
                if let Some(age) = first_child {
                    group.first_child.add(age);
                }
                if let Some(age) = first_marriage {
                    group.first_marriage.add(age);
                }
            }
            if let Some(age) = lifespan {
                lives.push((person.id, age));
            }
        }
        figures.by_century = by_century
            .into_iter()
            .filter(|(_, ages)| !ages.is_empty())
            .collect();
        figures.by_century.sort_by_key(|(century, _)| *century);
        lives.sort_by_key(|(person, age)| (Reverse(*age), *person));
        lives.truncate(LONGEST_LIVES);
        figures.longest_lives = lives;
        figures
    }
}

/// The date used to count ages: known at least to the year, within one
/// year. See the module documentation.
pub fn age_date(date: &Date) -> Option<PartialDate> {
    match date {
        Date::On(date) | Date::Qualified(Qualifier::About, date) => Some(*date),
        Date::Between(start, end) if start.year() == end.year() => {
            PartialDate::year_only(start.year()).ok()
        }
        _ => None,
    }
}

/// Age in whole years at `later` of a person born on `birth`, as precise as
/// both dates allow. `None` below zero or above [`MAX_AGE`].
pub fn age(birth: PartialDate, later: PartialDate) -> Option<u32> {
    let mut years = later.year() - birth.year();
    if let (Some(birth_month), Some(later_month)) = (birth.month(), later.month()) {
        let not_yet = match (birth.day(), later.day()) {
            (Some(birth_day), Some(later_day)) => {
                (later_month, later_day) < (birth_month, birth_day)
            }
            _ => later_month < birth_month,
        };
        if not_yet {
            years -= 1;
        }
    }
    u32::try_from(years).ok().filter(|age| *age <= MAX_AGE)
}

/// The most frequent names, places and professions, each with the number
/// of persons (or events, for places), most frequent first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rankings {
    pub last_names: Vec<(String, usize)>,
    pub first_names: Vec<(String, usize)>,
    pub birth_places: Vec<(String, usize)>,
    pub death_places: Vec<(String, usize)>,
    pub professions: Vec<(String, usize)>,
}

impl Rankings {
    fn of(tree: &FamilyTree) -> Self {
        let mut last_names = Counter::default();
        let mut first_names = Counter::default();
        let mut birth_places = Counter::default();
        let mut death_places = Counter::default();
        let mut professions = Counter::default();
        fn place_name<'a>(tree: &'a FamilyTree, place: &'a EventPlace) -> Option<&'a str> {
            match place {
                EventPlace::Record(id) => tree.place(*id).map(|place| place.name.as_str()),
                EventPlace::FreeText(text) => Some(text.as_str()),
            }
        }
        for person in tree.persons() {
            last_names.add(&person.last_name);
            let mut seen = HashSet::new();
            for name in &person.first_names {
                // A person named twice the same counts once.
                if seen.insert(fold(name)) {
                    first_names.add(name);
                }
            }
            professions.add(&person.profession);
            for (kind, counter) in [
                (EventKind::Birth, &mut birth_places),
                (EventKind::Death, &mut death_places),
            ] {
                if let Some(name) = tree
                    .unique_event(person.id, kind)
                    .and_then(|event| event.place.as_ref())
                    .and_then(|place| place_name(tree, place))
                {
                    counter.add(name);
                }
            }
        }
        Self {
            last_names: last_names.top(TOP_ENTRIES),
            first_names: first_names.top(TOP_ENTRIES),
            birth_places: birth_places.top(TOP_ENTRIES),
            death_places: death_places.top(TOP_ENTRIES),
            professions: professions.top(TOP_ENTRIES),
        }
    }
}

/// Counts texts, ignoring case, accents and surrounding spaces. Each entry
/// is shown with its most frequent spelling.
#[derive(Debug, Default)]
struct Counter {
    entries: HashMap<String, (usize, HashMap<String, usize>)>,
}

impl Counter {
    fn add(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let (count, spellings) = self.entries.entry(fold(text)).or_default();
        *count += 1;
        *spellings.entry(text.to_owned()).or_default() += 1;
    }

    /// The `limit` most frequent entries, then alphabetically.
    fn top(self, limit: usize) -> Vec<(String, usize)> {
        let mut entries: Vec<(String, String, usize)> = self
            .entries
            .into_iter()
            .filter_map(|(key, (count, spellings))| {
                // The most frequent spelling, the first alphabetically on a
                // tie.
                let (spelling, _) = spellings
                    .into_iter()
                    .max_by(|(a, a_count), (b, b_count)| a_count.cmp(b_count).then(b.cmp(a)))?;
                Some((key, spelling, count))
            })
            .collect();
        entries.sort_by(|(a, _, a_count), (b, _, b_count)| {
            b_count.cmp(a_count).then_with(|| a.cmp(b))
        });
        entries.truncate(limit);
        entries
            .into_iter()
            .map(|(_, spelling, count)| (spelling, count))
            .collect()
    }
}

#[cfg(test)]
mod tests;
