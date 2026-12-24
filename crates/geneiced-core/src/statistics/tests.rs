use super::*;
use crate::event::{CustomEventType, Event, Participants, Place};
use crate::generator::{GeneratorConfig, generate};
use crate::id::{EventId, EventTypeId, PlaceId};
use crate::operation::Operation;
use crate::person::Person;
use crate::tree::TreeParts;

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

fn partial(text: &str) -> PartialDate {
    match date(text) {
        Date::On(date) => date,
        other => panic!("{other:?} is not a plain date"),
    }
}

fn person(raw: i64, first: &[&str], last: &str, sex: Sex, profession: &str) -> Person {
    Person {
        first_names: first.iter().map(|name| (*name).to_owned()).collect(),
        last_name: last.to_owned(),
        sex,
        professions: profession.split(',').map(str::to_owned).collect(),
        ..Person::new(id(raw))
    }
}

fn alive(person: Person) -> Person {
    Person {
        alive: true,
        ..person
    }
}

/// A fictional family. 1 (root) is the daughter of 2 and 3, who are
/// half-siblings through 4 (pedigree collapse); 5 is 2's mother. 6 has the
/// same names and birth as 1 (a suspected duplicate) and is in no line. 1, 3
/// and 6 are alive.
fn family() -> FamilyTree {
    let mut next_event = 0;
    let mut event = |kind: EventKind, who: Participants, when: &str| {
        next_event += 1;
        Event {
            date: date(when),
            ..Event::new(EventId::from_raw(next_event), kind, who)
        }
    };
    let single = |raw| Participants::single(id(raw));
    let at = |event: Event, place: EventPlace| Event {
        place: Some(place),
        ..event
    };
    let valcourt = PlaceId::from_raw(1);
    let bramefont = PlaceId::from_raw(2);
    let census = EventTypeId::from_raw(1);
    let events = vec![
        at(
            event(EventKind::Birth, single(1), "1990-05-02"),
            EventPlace::Record(bramefont),
        ),
        at(
            event(EventKind::Birth, single(2), "1960-03-10"),
            EventPlace::Record(valcourt),
        ),
        Event {
            source: "Fictional register".into(),
            ..at(
                event(EventKind::Death, single(2), "2020-03-09"),
                EventPlace::FreeText("Pierrefage".into()),
            )
        },
        at(
            event(EventKind::Birth, single(3), "ABT 1962"),
            EventPlace::FreeText(" valcourt".into()),
        ),
        event(
            EventKind::Marriage,
            Participants::couple(id(2), id(3)),
            "1985-06-15",
        ),
        event(EventKind::Birth, single(4), "1899"),
        event(EventKind::Death, single(4), "1984"),
        event(EventKind::Birth, single(5), "BEF 1935"),
        event(EventKind::Death, single(5), "2001"),
        // After her death: a data warning.
        event(EventKind::Custom(census), single(5), "2005"),
        event(EventKind::Birth, single(6), "1990-05-02"),
    ];
    let mut parts = TreeParts {
        name: "Fictional".into(),
        root: Some(id(1)),
        persons: vec![
            alive(person(1, &["Aube"], "Valbrume", Sex::Female, "")),
            person(
                2,
                &["Odon", "Jorel"],
                "Valbrume",
                Sex::Male,
                "Boulanger, Meunier, boulanger",
            ),
            alive(person(3, &["Léa"], "Corbel", Sex::Female, "boulanger")),
            person(4, &["Jorel"], "Valbrume", Sex::Male, " Boulanger "),
            person(5, &["Rosalie"], "", Sex::Female, ""),
            alive(person(6, &["Aube"], "Valbrume", Sex::Unknown, "")),
        ],
        events,
        places: vec![
            Place {
                id: valcourt,
                name: "Valcourt".into(),
            },
            Place {
                id: bramefont,
                name: "Bramefont".into(),
            },
        ],
        event_types: vec![CustomEventType {
            id: census,
            name: "Census".into(),
        }],
        distinct_pairs: Vec::new(),
        ..TreeParts::default()
    };
    parts.set_parent_links([
        (id(1), ParentSlot::First, id(2)),
        (id(1), ParentSlot::Second, id(3)),
        (id(2), ParentSlot::First, id(4)),
        (id(2), ParentSlot::Second, id(5)),
        (id(3), ParentSlot::First, id(4)),
        // Another Aube Valbrume, sister of the root person.
        (id(6), ParentSlot::First, id(2)),
        (id(6), ParentSlot::Second, id(3)),
    ]);
    FamilyTree::from_parts(parts).unwrap()
}

#[test]
fn the_overview_counts_persons_events_and_places() {
    let overview = statistics(&family()).overview;
    assert_eq!(overview.persons, 6);
    assert_eq!(
        (overview.men, overview.women, overview.unknown_sex),
        (2, 3, 1)
    );
    assert_eq!(overview.events, 11);
    assert_eq!(
        overview.events_by_kind,
        [
            (EventKind::Birth, 6),
            (EventKind::Baptism, 0),
            (EventKind::Marriage, 1),
            (EventKind::Death, 3),
            (EventKind::Custom(EventTypeId::from_raw(1)), 1),
        ]
    );
    assert_eq!(overview.places, 2);
    assert_eq!(overview.custom_types, 1);
    assert_eq!(overview.earliest, Some(date("1899")));
    assert_eq!(overview.latest, Some(date("2020-03-09")));
}

#[test]
fn data_quality_counts_persons() {
    let quality = statistics(&family()).quality;
    assert_eq!(
        quality,
        Quality {
            with_birth_date: 6,
            with_death_date: 3,
            alive: 3,
            with_place: 3,
            with_source: 1,
            with_warnings: 1,
            suspected_duplicates: 2,
        }
    );
}

#[test]
fn deaths_dated_and_persons_alive_make_up_a_finished_tree() {
    let shares = |tree: &FamilyTree| {
        let Statistics {
            overview, quality, ..
        } = statistics(tree);
        (quality.with_death_date + quality.alive, overview.persons)
    };
    let mut tree = family();
    assert_eq!(shares(&tree), (6, 6));

    // Neither alive nor dead, then dead without a date: still to complete.
    let old = tree.person(id(1)).unwrap().clone();
    let new = Person {
        alive: false,
        ..old.clone()
    };
    tree.apply(&Operation::UpdatePerson { old, new }).unwrap();
    assert_eq!(shares(&tree), (5, 6));
    let death = Event::new(
        tree.new_event_id(),
        EventKind::Death,
        Participants::single(id(1)),
    );
    tree.apply(&Operation::InsertEvent(death)).unwrap();
    assert_eq!(shares(&tree), (5, 6));
}

#[test]
fn incomplete_cards_say_what_they_miss_closest_first() {
    let incomplete = statistics(&family()).incomplete;
    // 5 has no last name, 6 no sex.
    assert_eq!(
        incomplete.cards,
        [
            IncompleteCard {
                person: id(5),
                missing: vec![Missing::LastName],
                distance: 2,
            },
            IncompleteCard {
                person: id(6),
                missing: vec![Missing::Sex],
                distance: 2,
            },
        ]
    );
    let count = |item| {
        incomplete
            .by_missing
            .iter()
            .find(|(missing, _)| *missing == item)
            .map(|(_, count)| *count)
    };
    assert_eq!(incomplete.by_missing.len(), Missing::ALL.len());
    assert_eq!(count(Missing::LastName), Some(1));
    assert_eq!(count(Missing::BirthDate), Some(0));
}

/// The figures of `tree` with the default checks.
fn statistics(tree: &FamilyTree) -> Statistics {
    Statistics::of(tree, WarningChecks::on(0), CompletenessChecks::default())
}

#[test]
fn strict_incomplete_cards_need_exact_dates() {
    let strict = CompletenessChecks { exact_dates: true };
    let incomplete = Statistics::of(&family(), WarningChecks::on(0), strict).incomplete;
    // 3 is born about 1962.
    let card = incomplete.cards.iter().find(|card| card.person == id(3));
    assert!(card.is_some_and(|card| card.missing.contains(&Missing::BirthDate)));
}

#[test]
fn every_missing_item_is_found() {
    let mut tree = FamilyTree::new("Gaps", person(1, &[], "", Sex::Unknown, ""));
    let (father, spouse) = (tree.new_person_id(), tree.new_person_id());
    tree.apply_all(&[
        Operation::InsertPerson(person(2, &["Odon"], "Valbrume", Sex::Male, "")),
        Operation::InsertPerson(person(3, &["Ilda"], "Corbel", Sex::Female, "")),
    ])
    .unwrap();
    tree.link_parent(id(1), ParentSlot::First, father).unwrap();
    tree.link_parent(id(1), ParentSlot::Second, spouse).unwrap();
    let born = |raw, person, when: &str| Event {
        date: date(when),
        ..Event::new(
            EventId::from_raw(raw),
            EventKind::Birth,
            Participants::single(person),
        )
    };
    let operations = vec![
        // Born more than a century ago, without a death: dead, date unknown.
        Operation::InsertEvent(born(1, father, "1900")),
        // Born less than a century ago, but dead without a date.
        Operation::InsertEvent(born(2, spouse, "1950")),
        Operation::InsertEvent(Event::new(
            EventId::from_raw(3),
            EventKind::Death,
            Participants::single(spouse),
        )),
        // A marriage without a date, for both partners.
        Operation::InsertEvent(Event::new(
            EventId::from_raw(4),
            EventKind::Marriage,
            Participants::couple(father, spouse),
        )),
    ];
    tree.apply_all(&operations).unwrap();
    let incomplete = statistics(&tree).incomplete;
    let missing = |person| {
        incomplete
            .cards
            .iter()
            .find(|card| card.person == person)
            .map(|card| card.missing.clone())
    };
    assert_eq!(
        missing(id(1)),
        Some(vec![
            Missing::FirstNames,
            Missing::LastName,
            Missing::Sex,
            Missing::BirthDate,
            Missing::DeathDate,
        ])
    );
    assert_eq!(
        missing(father),
        Some(vec![Missing::DeathDate, Missing::MarriageDate])
    );
    assert_eq!(
        missing(spouse),
        Some(vec![Missing::DeathDate, Missing::MarriageDate])
    );
    // The root first, then her parents by name.
    let order: Vec<PersonId> = incomplete.cards.iter().map(|card| card.person).collect();
    assert_eq!(order, [id(1), spouse, father]);
}

#[test]
fn only_a_person_marked_as_alive_may_have_no_death() {
    let missing = |person: Person| {
        let mut tree = FamilyTree::new("Alive", person);
        let birth = Event {
            date: date("1990-05-02"),
            ..Event::new(
                EventId::from_raw(1),
                EventKind::Birth,
                Participants::single(id(1)),
            )
        };
        tree.apply(&Operation::InsertEvent(birth)).unwrap();
        let cards = statistics(&tree).incomplete.cards;
        cards.into_iter().flat_map(|card| card.missing).collect()
    };
    let aube = person(1, &["Aube"], "Valbrume", Sex::Female, "");
    let of_aube: Vec<Missing> = missing(aube.clone());
    assert_eq!(of_aube, [Missing::DeathDate]);
    assert!(missing(alive(aube)).is_empty());
}

#[test]
fn generations_count_the_places_of_repeated_ancestors() {
    let generations = statistics(&family()).generations;
    assert_eq!(
        generations.rows,
        [
            GenerationRow {
                generation: 1,
                known: 2,
                distinct: 2
            },
            GenerationRow {
                generation: 2,
                known: 3,
                distinct: 2
            },
        ]
    );
    assert_eq!(generations.deepest, 2);
    assert_eq!(generations.distinct_ancestors, 4);
    assert_eq!(generations.places_held, 5);
    assert_eq!(generations.persons_in_rows, 4);
    assert!((generations.collapse() - 0.2).abs() < 1e-9);
    let second = &generations.rows[1];
    assert_eq!(second.possible().to_string(), "4");
    assert!((second.completeness() - 0.75).abs() < 1e-9);
    assert!((second.collapse() - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn deep_lines_are_listed_up_to_the_limit() {
    let depth = 200;
    let mut parts = TreeParts {
        name: "Deep".into(),
        root: Some(id(1)),
        persons: (1..=depth).map(|raw| Person::new(id(raw))).collect(),
        ..TreeParts::default()
    };
    parts.set_parent_links((2..=depth).map(|raw| (id(raw - 1), ParentSlot::First, id(raw))));
    let tree = FamilyTree::from_parts(parts).unwrap();
    let generations = Generations::of(&tree);
    assert_eq!(generations.rows.len(), GENERATION_ROWS as usize);
    assert_eq!(generations.deepest, 199);
    assert_eq!(generations.distinct_ancestors, 199);
    let last = generations.rows.last().unwrap();
    assert_eq!(last.known, 1);
    assert_eq!(
        last.possible().to_string(),
        "170141183460469231731687303715884105728"
    );
    assert!(last.completeness() > 0.0);
}

#[test]
fn a_root_without_parents_has_no_generation() {
    let tree = FamilyTree::new("Alone", Person::new(id(1)));
    let statistics = statistics(&tree);
    assert!(statistics.generations.rows.is_empty());
    assert_eq!(statistics.generations.deepest, 0);
    assert_eq!(statistics.generations.collapse(), 0.0);
    assert_eq!(statistics.life, LifeFigures::default());
    assert_eq!(statistics.rankings, Rankings::default());
}

#[test]
fn ages_use_the_precision_of_both_dates() {
    let cases = [
        ("1960-03-10", "2020-03-09", Some(59)),
        ("1960-03-10", "2020-03-10", Some(60)),
        ("1960-03", "2020-02-28", Some(59)),
        ("1960-03", "2020-03-01", Some(60)),
        ("1960", "2020-01-01", Some(60)),
        ("2000", "1990", None),
        ("1800", "1990", None),
        ("1890", "2015", Some(125)),
    ];
    for (birth, later, expected) in cases {
        assert_eq!(
            age(partial(birth), partial(later)),
            expected,
            "{birth} to {later}"
        );
    }
}

#[test]
fn only_dates_known_to_the_year_give_ages() {
    assert_eq!(age_date(&date("1850-03")), Some(partial("1850-03")));
    assert_eq!(age_date(&date("ABT 1850")), Some(partial("1850")));
    assert_eq!(
        age_date(&date("BET 1850-02 AND 1850-05")),
        Some(partial("1850"))
    );
    for vague in ["", "BEF 1850", "AFT 1850", "BET 1850 AND 1852"] {
        assert_eq!(age_date(&date(vague)), None, "{vague:?}");
    }
}

#[test]
fn life_figures_by_sex_and_century() {
    let life = statistics(&family()).life;
    let average = |total, count| Average { total, count };
    // Lifespans: 2 lived 59 years, 4 lived 85 years; 5's birth is too
    // vague. First children: 2 at 30, 3 at 28, 4 at 61 (2 is born before
    // 3). Marriages: 2 at 25, 3 at 23.
    assert_eq!(
        life.everyone,
        AgeFigures {
            lifespan: average(144, 2),
            first_child: average(119, 3),
            first_marriage: average(48, 2),
        }
    );
    assert_eq!(
        life.men,
        AgeFigures {
            lifespan: average(144, 2),
            first_child: average(91, 2),
            first_marriage: average(25, 1),
        }
    );
    assert_eq!(
        life.women,
        AgeFigures {
            lifespan: Average::default(),
            first_child: average(28, 1),
            first_marriage: average(23, 1),
        }
    );
    assert_eq!(life.everyone.lifespan.mean(), Some(72.0));
    assert_eq!(Average::default().mean(), None);
    let centuries: Vec<i32> = life
        .by_century
        .iter()
        .map(|(century, _)| *century)
        .collect();
    assert_eq!(centuries, [1800, 1900]);
    assert_eq!(life.by_century[0].1.lifespan, average(85, 1));
    assert_eq!(life.longest_lives, [(id(4), 85), (id(2), 59)]);
}

#[test]
fn rankings_group_spellings_and_count_persons() {
    let rankings = statistics(&family()).rankings;
    let owned = |entries: &[(&str, usize)]| -> Vec<(String, usize)> {
        entries
            .iter()
            .map(|(text, count)| ((*text).to_owned(), *count))
            .collect()
    };
    assert_eq!(
        rankings.last_names,
        owned(&[("Valbrume", 4), ("Corbel", 1)])
    );
    assert_eq!(
        rankings.first_names,
        owned(&[
            ("Aube", 2),
            ("Jorel", 2),
            ("Léa", 1),
            ("Odon", 1),
            ("Rosalie", 1)
        ])
    );
    // A place record and a free-text place with the same name.
    assert_eq!(
        rankings.birth_places,
        owned(&[("Valcourt", 2), ("Bramefont", 1)])
    );
    assert_eq!(rankings.death_places, owned(&[("Pierrefage", 1)]));
    assert_eq!(
        rankings.professions,
        owned(&[("Boulanger", 3), ("Meunier", 1)])
    );
}

#[test]
fn rankings_keep_the_most_frequent_entries() {
    let mut counter = Counter::default();
    for (name, times) in [
        ("Belcourt", 3),
        ("belcourt", 1),
        ("Dravelle", 2),
        ("Ivernel", 2),
    ] {
        for _ in 0..times {
            counter.add(name);
        }
    }
    counter.add("   ");
    assert_eq!(
        counter.top(2),
        [("Belcourt".to_owned(), 4), ("Dravelle".to_owned(), 2)]
    );
}

/// The statistics take a time about proportional to the size of the tree:
/// twice the persons take about twice the time, where an accidental
/// quadratic computation would take four times as long. Comparing two sizes
/// on the same machine keeps the test independent of its speed, unlike a
/// time limit (CI runners are several times slower than a development
/// computer, and debug builds than release builds).
///
/// The sizes are timed in turn, and more often when the ratio is too high:
/// other programs starting or stopping would otherwise slow only one of them.
#[test]
fn statistics_grow_linearly_with_the_tree() {
    const MIN_ROUNDS: usize = 3;
    const MAX_ROUNDS: usize = 12;
    const MAX_RATIO: f64 = 3.0;

    fn complete_tree(generations: u32) -> FamilyTree {
        generate(GeneratorConfig {
            generations,
            parent_probability: 100,
            ..GeneratorConfig::default()
        })
        .unwrap()
    }

    fn time(tree: &FamilyTree, generations: u32) -> std::time::Duration {
        let persons = (1 << generations) - 1;
        let start = std::time::Instant::now();
        let statistics = statistics(tree);
        let elapsed = start.elapsed();
        assert_eq!(statistics.overview.persons, persons);
        assert_eq!(statistics.quality.with_birth_date, persons);
        assert_eq!(statistics.generations.rows.len(), generations as usize - 1);
        assert!(
            statistics
                .generations
                .rows
                .iter()
                .all(|row| row.completeness() == 1.0 && row.collapse() == 0.0)
        );
        elapsed
    }

    let (small_tree, large_tree) = (complete_tree(13), complete_tree(14));
    let mut small = std::time::Duration::MAX;
    let mut large = std::time::Duration::MAX;
    let mut ratio = f64::INFINITY;
    for round in 1..=MAX_ROUNDS {
        small = small.min(time(&small_tree, 13));
        large = large.min(time(&large_tree, 14));
        ratio = large.as_secs_f64() / small.as_secs_f64();
        if round >= MIN_ROUNDS && ratio < MAX_RATIO {
            break;
        }
    }
    assert!(
        ratio < MAX_RATIO,
        "{small:?} for 8,191 persons, {large:?} for 16,383 persons ({ratio:.2} times)"
    );
}

#[test]
fn outside_persons_are_only_counted() {
    let mut tree = family();
    let before = statistics(&tree);
    assert_eq!(before.overview.outside, 0);
    // An outside man born in a new place, present at the root person's
    // census; the root person is present at his.
    let outside = tree.new_person_id();
    let place = Place {
        id: tree.new_place_id(),
        name: "Brumeval".into(),
    };
    let birth = Event {
        place: Some(EventPlace::Record(place.id)),
        date: date("1801"),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(outside),
        )
    };
    let census_type = tree.event_types().next().unwrap().id;
    let census = Event {
        date: date("1990"),
        associates: vec![outside],
        ..Event::new(
            tree.new_event_id(),
            EventKind::Custom(census_type),
            Participants::single(id(1)),
        )
    };
    let his_census = Event {
        date: date("1800"),
        associates: vec![id(1)],
        ..Event::new(
            tree.new_event_id(),
            EventKind::Custom(census_type),
            Participants::single(outside),
        )
    };
    tree.apply_all(&[
        Operation::InsertPerson(Person {
            sex: Sex::Male,
            last_name: "Ardal".into(),
            ..Person::new(outside)
        }),
        Operation::InsertPlace(place),
        Operation::InsertEvent(birth),
        Operation::InsertEvent(census),
        Operation::InsertEvent(his_census),
    ])
    .unwrap();
    let after = statistics(&tree);
    assert_eq!(after.overview.outside, 1);
    assert_eq!(after.overview.persons, before.overview.persons);
    assert_eq!(after.overview.men, before.overview.men);
    assert_eq!(after.overview.places, before.overview.places);
    // The census counts, for the root person.
    assert_eq!(after.overview.events, before.overview.events + 1);
    assert_eq!(after.overview.earliest, before.overview.earliest);
}
