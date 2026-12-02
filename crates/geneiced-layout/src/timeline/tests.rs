use geneiced_core::date::days_from_civil;
use geneiced_core::generator::{GeneratorConfig, generate};
use geneiced_core::{
    CustomEventType, Date, Event, EventTypeId, Operation, PartialDate, Participants, Person,
    PersonId,
};

use super::axis::{Step, Tick, TickSpacing, ticks};
use super::camera::{TimeCamera, TimeTransition};
use super::*;

const CUSTOM: EventTypeId = EventTypeId::from_raw(1);

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// A tree whose root person has events with exact, vague and unknown dates.
fn tree(events: &[(EventKind, &str)]) -> FamilyTree {
    let mut tree = FamilyTree::new("Timeline", Person::new(PersonId::from_raw(1)));
    let root = tree.root();
    tree.apply(&Operation::InsertEventType(CustomEventType {
        id: CUSTOM,
        name: "Census".into(),
    }))
    .unwrap();
    for (kind, text) in events {
        let id = tree.new_event_id();
        let mut event = Event::new(id, *kind, Participants::single(root));
        event.date = date(text);
        tree.apply(&Operation::InsertEvent(event)).unwrap();
    }
    tree
}

fn day(year: i32, month: u8, day: u8) -> i64 {
    days_from_civil(year, month, day)
}

fn days(layout: &TimelineLayout) -> Vec<i64> {
    layout.entries().iter().map(|entry| entry.day).collect()
}

#[test]
fn only_exact_dates_of_shown_types_are_placed_in_order() {
    let tree = tree(&[
        (EventKind::Death, "1901-02-03"),
        (EventKind::Birth, "1850-11-14"),
        (EventKind::Baptism, "1850-11"),
        (EventKind::Marriage, "ABT 1875-05-01"),
        (EventKind::Custom(CUSTOM), "1876-04-02"),
        (EventKind::Custom(CUSTOM), ""),
        (EventKind::Marriage, "BET 1870 AND 1872"),
    ]);
    let all = TimelineLayout::build(&tree, |_| true);
    assert_eq!(
        days(&all),
        [day(1850, 11, 14), day(1876, 4, 2), day(1901, 2, 3)]
    );
    assert_eq!(all.span(), Some((day(1850, 11, 14), day(1901, 2, 3))));

    let without_custom =
        TimelineLayout::build(&tree, |event| !matches!(event.kind, EventKind::Custom(_)));
    assert_eq!(without_custom.len(), 2);
    let nothing = TimelineLayout::build(&tree, |_| false);
    assert!(nothing.is_empty());
    assert_eq!(nothing.span(), None);
}

#[test]
fn events_of_the_same_day_follow_the_type_order() {
    let tree = tree(&[
        (EventKind::Death, "1900-01-01"),
        (EventKind::Custom(CUSTOM), "1900-01-01"),
        (EventKind::Birth, "1900-01-01"),
    ]);
    let layout = TimelineLayout::build(&tree, |_| true);
    let kinds: Vec<EventKind> = layout
        .entries()
        .iter()
        .map(|entry| tree.event(entry.event).unwrap().kind)
        .collect();
    assert_eq!(
        kinds,
        [
            EventKind::Birth,
            EventKind::Death,
            EventKind::Custom(CUSTOM)
        ]
    );
}

#[test]
fn entries_are_found_by_date_range() {
    let tree = tree(&[
        (EventKind::Birth, "1850-01-01"),
        (EventKind::Baptism, "1850-01-05"),
        (EventKind::Marriage, "1875-06-01"),
        (EventKind::Death, "1900-01-01"),
    ]);
    let layout = TimelineLayout::build(&tree, |_| true);
    let start = day(1850, 1, 1) as f64;
    assert_eq!(layout.between(start, start + 4.0), 0..2);
    assert_eq!(layout.between(start + 0.5, start + 4.5), 1..2);
    assert_eq!(layout.between(start - 10.0, start - 1.0), 0..0);
    assert_eq!(layout.between(f64::MIN, f64::MAX), 0..4);
    assert!(layout.between(start + 10.0, start).is_empty());
}

/// Checks that no two entries of a row are closer than `footprint` pixels.
fn assert_no_overlap(layout: &TimelineLayout, stacking: &Stacking, scale: f64, footprint: f32) {
    let mut last_in_row: Vec<Option<i64>> = vec![None; stacking.row_count() as usize];
    for (index, entry) in layout.entries().iter().enumerate() {
        let row = stacking.row(index).unwrap() as usize;
        if let Some(previous) = last_in_row[row] {
            let distance = (entry.day - previous) as f64 * scale;
            assert!(
                distance >= f64::from(footprint) - 1e-6,
                "row {row}: entries {distance} px apart"
            );
        }
        last_in_row[row] = Some(entry.day);
    }
}

#[test]
fn stacking_never_overlaps_and_uses_the_lowest_free_row() {
    let tree = tree(&[
        (EventKind::Birth, "1850-01-01"),
        (EventKind::Baptism, "1850-01-02"),
        (EventKind::Custom(CUSTOM), "1850-01-03"),
        (EventKind::Marriage, "1850-01-11"),
        (EventKind::Death, "1850-01-30"),
    ]);
    let layout = TimelineLayout::build(&tree, |_| true);
    // 10 pixels a day, items of 100 pixels: a row is busy for 10 days.
    let stacking = layout.stack(10.0, 100.0);
    let rows: Vec<u32> = (0..layout.len())
        .map(|index| stacking.row(index).unwrap())
        .collect();
    assert_eq!(rows, [0, 1, 2, 0, 0]);
    assert_eq!(stacking.row_count(), 3);
    assert_no_overlap(&layout, &stacking, 10.0, 100.0);
    assert_eq!(stacking.row(5), None);
}

#[test]
fn stacking_a_large_tree_never_overlaps_and_shrinks_when_zooming_in() {
    let config = GeneratorConfig {
        generations: 12,
        ..GeneratorConfig::default()
    };
    let tree = generate(config).unwrap();
    let layout = TimelineLayout::build(&tree, |_| true);
    assert!(layout.len() > 1000);
    let mut previous_rows = u32::MAX;
    for scale in [0.001, 0.01, 0.1, 1.0, 10.0] {
        let stacking = layout.stack(scale, 208.0);
        assert_no_overlap(&layout, &stacking, scale, 208.0);
        assert!(stacking.row_count() <= previous_rows);
        previous_rows = stacking.row_count();
        // A stacking at a smaller scale stays valid when zooming in.
        assert_no_overlap(&layout, &stacking, scale * 1.5, 208.0);
    }
}

#[test]
fn stacking_handles_degenerate_scales() {
    let tree = tree(&[
        (EventKind::Birth, "1850-01-01"),
        (EventKind::Death, "1950-01-01"),
    ]);
    let layout = TimelineLayout::build(&tree, |_| true);
    assert_eq!(layout.stack(0.0, 10.0).row_count(), 2);
    assert_eq!(layout.stack(1e-30, 10.0).row_count(), 2);
    assert_eq!(layout.stack(1.0, 0.0).row_count(), 1);
    assert_eq!(TimelineLayout::default().stack(1.0, 10.0).row_count(), 0);
}

const SPACING: TickSpacing = TickSpacing {
    day: 150.0,
    month: 120.0,
    year: 60.0,
};

fn tick_dates(ticks: &[Tick]) -> Vec<String> {
    ticks
        .iter()
        .map(|tick| Date::On(tick.date).encode())
        .collect()
}

#[test]
fn the_tick_step_follows_the_scale() {
    let year = 365.25;
    assert_eq!(Step::choose(200.0, SPACING), Step::Days(1));
    assert_eq!(Step::choose(40.0, SPACING), Step::Days(5));
    assert_eq!(Step::choose(5.0, SPACING), Step::Months(1));
    assert_eq!(Step::choose(100.0 / year, SPACING), Step::Years(1));
    assert_eq!(Step::choose(10.0 / year, SPACING), Step::Years(10));
    assert_eq!(Step::choose(1e-9, SPACING), Step::Years(5000));
}

#[test]
fn ticks_are_aligned_on_the_calendar() {
    let year = 365.25;
    let from = day(1850, 7, 1) as f64;
    let to = day(1853, 1, 1) as f64;
    assert_eq!(
        tick_dates(&ticks(from, to, 100.0 / year, SPACING)),
        ["1851", "1852", "1853"]
    );
    assert_eq!(
        tick_dates(&ticks(from, to, 35.0 / year, SPACING)),
        ["1852"],
        "every 2 years: 1852 is the only one in the range"
    );
    let months = ticks(from, day(1850, 12, 31) as f64, 5.0, SPACING);
    assert_eq!(
        tick_dates(&months),
        [
            "1850-07", "1850-08", "1850-09", "1850-10", "1850-11", "1850-12"
        ]
    );
    assert!(months.windows(2).all(|pair| pair[0].day < pair[1].day));
    assert_eq!(months[0].day, day(1850, 7, 1));
}

#[test]
fn day_ticks_keep_their_step_across_months() {
    // Every 10 days: the 21st of February is skipped, too close to March.
    let february = ticks(
        day(1851, 2, 1) as f64,
        day(1851, 3, 11) as f64,
        16.0,
        SPACING,
    );
    assert_eq!(
        tick_dates(&february),
        ["1851-02-01", "1851-02-11", "1851-03-01", "1851-03-11"]
    );
    let every_day = ticks(
        day(1851, 1, 30) as f64,
        day(1851, 2, 2) as f64,
        200.0,
        SPACING,
    );
    assert_eq!(
        tick_dates(&every_day),
        ["1851-01-30", "1851-01-31", "1851-02-01", "1851-02-02"]
    );
}

#[test]
fn ticks_stay_within_the_supported_years() {
    let everything = ticks(-1e9, 1e9, 1e-4, SPACING);
    assert_eq!(tick_dates(&everything), ["2000", "4000", "6000", "8000"]);
    // Even the longest step is too short: it is used anyway.
    let everything = ticks(-1e9, 1e9, 1e-5, SPACING);
    assert_eq!(tick_dates(&everything), ["5000"]);
    let start = ticks(
        day(1, 1, 1) as f64 - 1000.0,
        day(25, 1, 1) as f64,
        2.0 / 365.0 * 30.0,
        SPACING,
    );
    assert!(start.iter().all(|tick| tick.date.year() >= 1));
    assert_eq!(start.first().map(|tick| tick.date.year()), Some(1));
    assert!(ticks(f64::NAN, 10.0, 1.0, SPACING).is_empty());
    assert!(ticks(10.0, 5.0, 1.0, SPACING).is_empty());
    assert!(PartialDate::year_only(5000).is_ok());
}

#[test]
fn camera_positions_round_trip() {
    let camera = TimeCamera::new(day(1850, 1, 1) as f64, 2.0, 0.0);
    assert_eq!(camera.x_of(camera.center, 800.0), 400.0);
    assert_eq!(camera.x_of(camera.center + 10.0, 800.0), 420.0);
    let x = 123.5;
    assert!((camera.x_of(camera.day_at(x, 800.0), 800.0) - x).abs() < 1e-3);
    let panned = camera.panned(40.0, 15.0);
    assert!((panned.center - (camera.center - 20.0)).abs() < 1e-9);
    assert_eq!(panned.scroll, 15.0);
}

#[test]
fn camera_scale_is_clamped() {
    assert_eq!(
        TimeCamera::new(0.0, 1e9, 0.0).pixels_per_day(),
        TimeCamera::MAX_PIXELS_PER_DAY
    );
    assert_eq!(
        TimeCamera::new(0.0, 0.0, 0.0).pixels_per_day(),
        TimeCamera::MIN_PIXELS_PER_DAY
    );
    assert_eq!(TimeCamera::new(0.0, f64::NAN, 0.0).pixels_per_day(), 1.0);
    assert_eq!(TimeCamera::new(f64::INFINITY, 1.0, 0.0).center, 0.0);
}

#[test]
fn zooming_keeps_the_anchored_day_in_place() {
    let camera = TimeCamera::new(day(1900, 1, 1) as f64, 0.5, 30.0);
    let anchor = -120.0;
    let under_pointer = camera.day_at(400.0 + anchor, 800.0);
    let zoomed = camera.zoomed_to(3.0, anchor);
    assert!((zoomed.day_at(400.0 + anchor, 800.0) - under_pointer).abs() < 1e-6);
    assert_eq!(zoomed.scroll, 30.0);

    let transition = TimeTransition::zoom(camera, 0.01, anchor);
    for progress in [0.0, 0.25, 0.6, 1.0] {
        let camera = transition.at(progress);
        assert!((camera.day_at(400.0 + anchor, 800.0) - under_pointer).abs() < 1e-6);
    }
    assert_eq!(transition.at(1.0), transition.target());
}

#[test]
fn transitions_interpolate_the_whole_camera() {
    let from = TimeCamera::new(0.0, 1.0, 0.0);
    let to = TimeCamera::new(1000.0, 0.01, 200.0);
    let transition = TimeTransition::new(from, to);
    assert_eq!(transition.at(0.0), from);
    assert_eq!(transition.at(2.0), to);
    let middle = transition.at(0.5);
    assert!(middle.center > 500.0 && middle.center < 1000.0);
    assert!(middle.pixels_per_day() < 1.0 && middle.pixels_per_day() > 0.01);
    assert!(middle.scroll > 100.0 && middle.scroll < 200.0);
}

#[test]
fn fitting_shows_every_event_and_its_item() {
    let first = day(1850, 1, 1) as f64;
    let last = day(1950, 1, 1) as f64;
    let camera = TimeCamera::fit(first, last, 1000.0, 20.0, 200.0);
    assert!((camera.x_of(first, 1000.0) - 20.0).abs() < 1e-2);
    assert!((camera.x_of(last, 1000.0) + 200.0 - 980.0).abs() < 1e-2);
    assert_eq!(camera.scroll, 0.0);
    // A single day is shown at the largest scale, centred.
    let single = TimeCamera::fit(first, first, 1000.0, 20.0, 200.0);
    assert_eq!(single.pixels_per_day(), TimeCamera::MAX_PIXELS_PER_DAY);
    let left = single.x_of(first, 1000.0);
    assert!((left + 200.0 / 2.0 - 500.0).abs() < 1e-2);
}
