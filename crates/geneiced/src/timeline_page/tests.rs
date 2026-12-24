use geneiced_core::generator::{GeneratorConfig, generate};
use geneiced_core::{
    Command, CommandKind, CustomEventType, Date, Event, EventPlace, EventTypeId, Family, History,
    Language, Operation, Parents, Participants, Person, Sex,
};
use iced_test::simulator;

use super::*;

const CENSUS: EventTypeId = EventTypeId::from_raw(1);
const VIEWPORT: Size = Size::new(1000.0, 600.0);

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

/// Root person 1 (Aube Valbrume) and her parents 2 (Odon Valbrume) and 3
/// (Ilda Corbel). Exact dates: the parents' marriage (1845), Odon's birth
/// (1820), Aube's birth (1850) and a census (1861); Aube's baptism (a month
/// only) and Odon's death (about 1880) are vague.
fn tree() -> FamilyTree {
    let person = |raw, first: &str, last: &str, sex| Person {
        first_names: vec![first.to_owned()],
        last_name: last.to_owned(),
        sex,
        ..Person::new(id(raw))
    };
    let mut tree = FamilyTree::new("Valbrume", person(1, "Aube", "Valbrume", Sex::Female));
    let (father, mother) = (tree.new_person_id(), tree.new_person_id());
    let mut operations = vec![
        Operation::InsertPerson(Person {
            id: father,
            ..person(0, "Odon", "Valbrume", Sex::Male)
        }),
        Operation::InsertPerson(Person {
            id: mother,
            ..person(0, "Ilda", "Corbel", Sex::Female)
        }),
        Operation::InsertFamily(Family {
            id: tree.new_family_id(),
            parents: Parents {
                first: Some(father),
                second: Some(mother),
            },
        }),
        Operation::InsertEventType(CustomEventType {
            id: CENSUS,
            name: "Census".into(),
        }),
    ];
    let family = match &operations[2] {
        Operation::InsertFamily(family) => family.id,
        _ => unreachable!("the third operation adds the family"),
    };
    operations.push(Operation::SetChildFamily {
        child: id(1),
        old: None,
        new: Some(family),
    });
    let events = [
        (
            EventKind::Marriage,
            Participants::couple(father, mother),
            "1845-06-10",
        ),
        (EventKind::Birth, Participants::single(father), "1820-03-02"),
        (EventKind::Birth, Participants::single(id(1)), "1850-11-14"),
        (
            EventKind::Custom(CENSUS),
            Participants::single(id(1)),
            "1861-04-07",
        ),
        (EventKind::Baptism, Participants::single(id(1)), "1850-11"),
        (EventKind::Death, Participants::single(father), "ABT 1880"),
    ];
    for (kind, participants, date) in events {
        let mut event = Event::new(tree.new_event_id(), kind, participants);
        event.date = date.parse().unwrap();
        if kind == EventKind::Marriage {
            event.place = Some(EventPlace::FreeText("Port-Lune".into()));
            event.source = "Parish register".into();
            event.ceremony = Some(geneiced_core::Ceremony::Religious);
        }
        operations.push(Operation::InsertEvent(event));
    }
    tree.apply_all(&operations).unwrap();
    tree
}

struct Fixture {
    document: Document,
    localizer: Localizer,
    view: TimelineView,
    index: NameIndex,
}

impl Fixture {
    fn with_tree(tree: FamilyTree) -> Self {
        let document = Document::new(tree, History::DEFAULT_CAPACITY);
        let localizer = Localizer::new(Language::English);
        let mut view = TimelineView::new(TimelineSettings::default());
        view.refresh(&document, &localizer);
        let index = NameIndex::new(document.tree());
        let mut fixture = Self {
            document,
            localizer,
            view,
            index,
        };
        fixture.send(Message::Viewport(VIEWPORT));
        fixture
    }

    fn new() -> Self {
        Self::with_tree(tree())
    }

    fn send(&mut self, message: Message) {
        let _ = self
            .view
            .update(message, &self.document, &self.index, &self.localizer);
    }

    /// Ends the running animation.
    fn finish_animation(&mut self) {
        if let Some(animation) = self.view.animation {
            self.send(Message::Frame(animation.start + animation.duration));
        }
        assert!(self.view.animation.is_none());
    }

    fn detail(&self) -> Detail {
        self.view.stack.as_ref().unwrap().detail
    }

    /// Index in the layout of the event of `kind` about `person`.
    fn index_of(&self, kind: EventKind, person: PersonId) -> usize {
        let tree = self.document.tree();
        self.view
            .layout
            .entries()
            .iter()
            .position(|entry| {
                let event = tree.event(entry.event).unwrap();
                event.kind == kind && event.participants.contains(person)
            })
            .unwrap()
    }

    /// Opens the card of the entry at `index` by hovering it.
    fn open_card(&mut self, index: usize) {
        self.send(Message::Hover(Some(index)));
        let since = self.view.hovered_since.unwrap();
        self.send(Message::HoverTick(since + HOVER_DELAY));
        assert_eq!(self.view.card.as_ref().map(|card| card.index), Some(index));
    }

    fn shows(&self, label: &str) -> bool {
        simulator(view(
            &self.view,
            self.document.tree(),
            &self.localizer,
            None,
            std::convert::identity,
        ))
        .find(label)
        .is_ok()
    }

    /// Clicks the element of `id`, `None` if it is not shown.
    fn click_id(&self, id: &'static str) -> Option<Vec<Message>> {
        let mut ui = simulator(view(
            &self.view,
            self.document.tree(),
            &self.localizer,
            None,
            std::convert::identity,
        ));
        ui.click(iced_test::selector::id(id)).ok()?;
        Some(ui.into_messages().collect())
    }

    /// Clicks the widget showing `label` and returns the produced messages.
    fn click(&self, label: &str) -> Vec<Message> {
        let mut ui = simulator(view(
            &self.view,
            self.document.tree(),
            &self.localizer,
            None,
            std::convert::identity,
        ));
        if let Err(error) = ui.click(label) {
            panic!("cannot click {label:?}: {error}");
        }
        ui.into_messages().collect()
    }
}

#[test]
fn only_exact_dates_are_placed_and_the_whole_range_is_shown() {
    let fixture = Fixture::new();
    let layout = &fixture.view.layout;
    assert_eq!(layout.len(), 4);
    assert!(fixture.shows("Only events with an exact date (day, month and year) are shown."));

    // Fitted to the viewport: the first event on the left, the chip of the
    // last one within the view.
    let camera = fixture.view.camera;
    let (first, last) = layout.span().unwrap();
    assert!((camera.x_of(first as f64, VIEWPORT.width) - FIT_PADDING).abs() < 0.5);
    let end = camera.x_of(last as f64, VIEWPORT.width) + metrics::CHIP_WIDTH;
    assert!((end - (VIEWPORT.width - FIT_PADDING)).abs() < 0.5);
    assert_eq!(fixture.detail(), Detail::Chips);
}

#[test]
fn chips_are_labelled_with_the_type_and_the_persons() {
    let fixture = Fixture::new();
    let label = |kind, person| {
        let index = fixture.index_of(kind, person);
        let event = fixture.view.layout.entry(index).unwrap().event;
        fixture.view.labels.get(&event).cloned().unwrap()
    };
    assert_eq!(label(EventKind::Birth, id(1)), "Birth · Aube Valbrume");
    assert_eq!(
        label(EventKind::Custom(CENSUS), id(1)),
        "Census · Aube Valbrume"
    );
    // A marriage is named after its ceremony.
    let marriage = label(EventKind::Marriage, id(2));
    assert!(
        marriage.starts_with("Religious marriage · Odon"),
        "{marriage}"
    );
    assert!(marriage.ends_with('…'), "shortened to fit: {marriage}");
}

#[test]
fn an_event_shared_by_several_persons_is_one_chip_naming_them() {
    let mut tree = tree();
    let census = tree
        .events()
        .find(|event| event.kind == EventKind::Custom(CENSUS))
        .unwrap()
        .clone();
    let shared = Event {
        participants: Participants::new(vec![id(1), id(2), id(3)]).unwrap(),
        ..census.clone()
    };
    tree.apply(&Operation::UpdateEvent {
        old: census,
        new: shared,
    })
    .unwrap();
    let mut fixture = Fixture::with_tree(tree);
    assert_eq!(fixture.view.layout.len(), 4);
    let index = fixture.index_of(EventKind::Custom(CENSUS), id(3));
    let event = fixture.view.layout.entry(index).unwrap().event;
    let label = fixture.view.labels.get(&event).cloned().unwrap();
    assert!(label.starts_with("Census · Aube Valbrume and"), "{label}");
    fixture.open_card(index);
    for name in ["Aube Valbrume", "Odon Valbrume", "Ilda Corbel"] {
        assert!(fixture.shows(name), "{name}");
    }
}

#[test]
fn hidden_types_are_left_out_and_saved_in_the_settings() {
    let mut fixture = Fixture::new();
    fixture.send(Message::ToggleFilter);
    assert_eq!(fixture.view.panel, Some(Panel::Types));
    assert!(fixture.shows("Show all"));

    fixture.send(Message::TypeToggled(EventKind::Custom(CENSUS), false));
    assert_eq!(fixture.view.layout.len(), 3);
    assert!(!fixture.view.settings().is_shown(EventKind::Custom(CENSUS)));
    assert!(fixture.shows("1 hidden"));

    fixture.send(Message::AllTypes(false));
    assert!(fixture.view.layout.is_empty());
    assert_eq!(fixture.view.settings().hidden().count(), 5);
    assert!(fixture.shows("No event of the chosen types has an exact date."));

    fixture.send(Message::AllTypes(true));
    assert_eq!(fixture.view.layout.len(), 4);
    assert_eq!(fixture.view.settings().hidden().count(), 0);
}

#[test]
fn a_tree_without_exact_dates_says_so() {
    let fixture = Fixture::with_tree(FamilyTree::new("Empty", Person::new(id(1))));
    assert!(fixture.view.layout.is_empty());
    assert!(fixture.shows("No event has an exact date yet."));
    assert!(fixture.shows("Filters"));
    assert!(fixture.click_id(view::FIT_BUTTON).is_none());
}

#[test]
fn the_filters_float_at_the_top_right_with_their_values() {
    let mut fixture = Fixture::new();
    assert!(fixture.shows("Filters"));
    // The button fitting the timeline is on the left of the box, at the top
    // right of the page.
    let mut ui = simulator(view(
        &fixture.view,
        fixture.document.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    let fit = ui
        .find(iced_test::selector::id(view::FIT_BUTTON))
        .unwrap()
        .bounds();
    let heading = ui.find("Filters").unwrap().bounds();
    assert!(fit.x + fit.width < heading.x);
    assert!(fit.x > VIEWPORT.width / 2.0);
    assert!(fit.y < heading.y);
    drop(ui);
    // It stays beside the box when the wider list of persons opens.
    fixture.send(Message::TogglePersons);
    let mut ui = simulator(view(
        &fixture.view,
        fixture.document.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    let moved = ui
        .find(iced_test::selector::id(view::FIT_BUTTON))
        .unwrap()
        .bounds();
    assert_eq!(moved, fit);
    drop(ui);
    fixture.send(Message::CloseFilter);
    // Each value opens its list.
    assert!(matches!(
        fixture.click("All").as_slice(),
        [Message::ToggleFilter]
    ));
    assert!(matches!(
        fixture.click("Everyone").as_slice(),
        [Message::TogglePersons]
    ));
    // The button of the family tree fits the timeline to the screen.
    assert!(matches!(
        fixture.click_id(view::FIT_BUTTON).as_deref(),
        Some([Message::Fit])
    ));
    // Its list opens under the box; a click outside closes it.
    fixture.send(Message::ToggleFilter);
    assert!(fixture.shows("Show all"));
    assert!(fixture.shows("Filters"));
    fixture.send(Message::CloseFilter);
    assert_eq!(fixture.view.panel, None);
}

#[test]
fn hovering_an_event_opens_its_card_with_links_to_the_tree() {
    let mut fixture = Fixture::new();
    let marriage = fixture.index_of(EventKind::Marriage, id(2));
    fixture.send(Message::Hover(Some(marriage)));
    assert!(fixture.view.card.is_none(), "the card waits for the delay");
    fixture.open_card(marriage);

    assert!(fixture.shows("Religious marriage"));
    assert!(fixture.shows("10 June 1845"));
    assert!(fixture.shows("Port-Lune"));
    assert!(fixture.shows("Parish register"));
    assert!(fixture.shows("Ilda Corbel"));
    let messages = fixture.click("Odon Valbrume");
    assert!(matches!(
        messages.as_slice(),
        [Message::ShowPerson(person)] if *person == id(2)
    ));
}

#[test]
fn the_card_stays_while_the_pointer_is_over_it() {
    let mut fixture = Fixture::new();
    let birth = fixture.index_of(EventKind::Birth, id(1));
    fixture.open_card(birth);

    // The pointer moves from the event to its card.
    fixture.send(Message::Hover(None));
    fixture.send(Message::CardPointer(true));
    fixture.send(Message::HoverTick(Instant::now() + CLOSE_DELAY * 2));
    assert!(fixture.view.card.is_some());

    // Then leaves both.
    fixture.send(Message::CardPointer(false));
    let left_at = fixture.view.card.as_ref().unwrap().left_at.unwrap();
    fixture.send(Message::HoverTick(left_at + CLOSE_DELAY / 2));
    assert!(fixture.view.card.is_some());
    fixture.send(Message::HoverTick(left_at + CLOSE_DELAY));
    assert!(fixture.view.card.is_none());
}

#[test]
fn the_person_filter_keeps_the_events_of_the_chosen_persons() {
    let mut tree = tree();
    // Odon was present at Aube's census.
    let census = tree
        .events()
        .find(|event| event.kind == EventKind::Custom(CENSUS))
        .unwrap()
        .clone();
    tree.apply(&Operation::UpdateEvent {
        old: census.clone(),
        new: Event {
            associates: vec![id(2)],
            ..census
        },
    })
    .unwrap();
    let mut fixture = Fixture::with_tree(tree);
    assert_eq!(fixture.view.layout.len(), 4);
    fixture.send(Message::TogglePersons);
    assert_eq!(fixture.view.panel, Some(Panel::Persons));
    assert!(fixture.shows("Show only the events of some persons."));

    // Enter adds the highlighted match and closes the search.
    fixture.send(Message::OpenPersonSearch);
    fixture.send(Message::PersonQuery("odon".into()));
    assert!(fixture.shows("Odon Valbrume"));
    fixture.send(Message::PersonSubmit);
    assert_eq!(fixture.view.persons, [id(2)]);
    assert!(fixture.view.person_search.is_none());
    // His birth and his marriage.
    assert_eq!(fixture.view.layout.len(), 2);
    assert!(fixture.shows("1 person"));
    assert!(fixture.shows("Only the events of these persons are shown."));
    // All related events: also the census where he was present.
    fixture.send(Message::RelatedToggled(true));
    assert_eq!(fixture.view.layout.len(), 3);

    // A click adds a match; the chosen persons are not listed again.
    fixture.send(Message::OpenPersonSearch);
    fixture.send(Message::PersonQuery("valbrume".into()));
    assert_eq!(
        fixture.view.person_search.as_ref().unwrap().results,
        [id(1)]
    );
    fixture.send(Message::AddPerson(id(1)));
    assert_eq!(fixture.view.persons, [id(2), id(1)]);
    assert_eq!(fixture.view.layout.len(), 4);

    // Escape closes the search, then the list; the filter stays.
    fixture.send(Message::OpenPersonSearch);
    assert!(fixture.view.escape());
    assert!(fixture.view.person_search.is_none());
    assert!(fixture.view.escape());
    assert!(fixture.view.panel.is_none());
    assert_eq!(fixture.view.persons.len(), 2);

    fixture.send(Message::RemovePerson(id(1)));
    assert_eq!(fixture.view.layout.len(), 3);
    fixture.send(Message::AllTypes(false));
    assert!(fixture.shows("No event of the chosen persons and types has an exact date."));
    fixture.send(Message::AllTypes(true));
    fixture.send(Message::ShowEveryone);
    assert!(fixture.view.persons.is_empty());
    assert_eq!(fixture.view.layout.len(), 4);
}

#[test]
fn a_chosen_outside_person_shows_their_events() {
    let mut tree = tree();
    let outside = tree.new_person_id();
    let birth = Event {
        date: "1870-01-02".parse().unwrap(),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(outside),
        )
    };
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(outside)),
        Operation::InsertEvent(birth),
    ])
    .unwrap();
    let mut fixture = Fixture::with_tree(tree);
    assert!(!fixture.view.settings().include_outside());
    assert_eq!(fixture.view.layout.len(), 4);
    fixture.send(Message::AddPerson(outside));
    assert_eq!(fixture.view.layout.len(), 1);
}

#[test]
fn escape_closes_the_type_list_then_the_card() {
    let mut fixture = Fixture::new();
    let birth = fixture.index_of(EventKind::Birth, id(1));
    fixture.open_card(birth);
    fixture.view.panel = Some(Panel::Types);
    assert!(fixture.view.escape());
    assert!(fixture.view.panel.is_none());
    assert!(fixture.view.card.is_some());
    assert!(fixture.view.escape());
    assert!(fixture.view.card.is_none());
    assert!(!fixture.view.escape());

    // The card does not reopen while the pointer stays on its event.
    fixture.send(Message::HoverTick(Instant::now() + HOVER_DELAY * 2));
    assert!(fixture.view.card.is_none());
}

#[test]
fn the_timeline_follows_changes_of_the_tree() {
    let mut fixture = Fixture::new();
    let revision = fixture.view.revision;
    fixture.view.refresh(&fixture.document, &fixture.localizer);
    assert_eq!(fixture.view.revision, revision, "nothing changed");

    let mut event = Event::new(
        fixture.document.new_event_id(),
        EventKind::Death,
        Participants::single(id(3)),
    );
    event.date = Date::exact(1890, 1, 9).unwrap();
    fixture
        .document
        .execute(Command::new(
            CommandKind::AddEvent,
            vec![Operation::InsertEvent(event)],
        ))
        .unwrap();
    fixture.view.refresh(&fixture.document, &fixture.localizer);
    assert_eq!(fixture.view.layout.len(), 5);
    fixture.document.undo().unwrap().unwrap();
    fixture.view.refresh(&fixture.document, &fixture.localizer);
    assert_eq!(fixture.view.layout.len(), 4);
}

#[test]
fn panning_scrolls_the_rows_within_their_height() {
    let mut fixture = Fixture::new();
    let center = fixture.view.camera.center;
    fixture.send(Message::Pan(Vector::new(100.0, 5000.0)));
    assert!(fixture.view.camera.center < center);
    // Every row fits in the view: there is nothing to scroll.
    assert_eq!(fixture.view.camera.scroll, 0.0);

    fixture.step(Direction::Right);
    fixture.finish_animation();
    assert!(fixture.view.camera.center > center - 1.0);
}

impl Fixture {
    fn step(&mut self, direction: Direction) {
        self.view
            .step(direction, self.document.tree(), &self.localizer);
    }
}

#[test]
fn crowded_timelines_switch_to_dots_when_zoomed_out() {
    let tree = generate(GeneratorConfig {
        generations: 11,
        ..GeneratorConfig::default()
    })
    .unwrap();
    let mut fixture = Fixture::with_tree(tree);
    assert!(fixture.view.layout.len() > 500);
    assert_eq!(fixture.detail(), Detail::Dots, "the whole range is crowded");
    // Dots pile up above the view: the rows scroll, but not past the top.
    fixture.send(Message::Pan(Vector::new(0.0, 1e7)));
    let scroll = fixture.view.camera.scroll;
    assert!(scroll > 0.0);
    assert_eq!(scroll, fixture.view.max_scroll());

    // Zoomed in to a few days per pixel, events are chips again, and the
    // rows never stay scrolled past the top, even during the animations.
    for _ in 0..30 {
        fixture.send(Message::Zoom {
            factor: 2.0,
            anchor: 0.0,
        });
        let animation = fixture.view.animation.unwrap();
        fixture.send(Message::Frame(animation.start + animation.duration / 2));
        assert!(fixture.view.camera.scroll <= fixture.view.max_scroll());
        fixture.finish_animation();
        assert!(fixture.view.camera.scroll <= fixture.view.max_scroll());
    }
    assert!(fixture.view.camera.pixels_per_day() >= CHIP_MIN_SCALE);
    assert_eq!(fixture.detail(), Detail::Chips);
    assert!(fixture.view.camera.scroll <= fixture.view.max_scroll());
}

#[test]
fn stacking_levels_never_exceed_the_scale() {
    for scale in [2e-4, 0.013, 0.5, 1.0, 7.3, 120.0] {
        let level_scale = level_scale(scale_level(scale));
        assert!(level_scale <= scale * (1.0 + 1e-12), "{scale}");
        assert!(level_scale > scale / 2f64.powf(1.0 / LEVELS_PER_DOUBLING) * (1.0 - 1e-12));
    }
}

#[test]
fn visible_rows_match_the_item_positions() {
    let placement = Placement {
        camera: TimeCamera::new(0.0, 1.0, 0.0),
        viewport: VIEWPORT,
        detail: Detail::Chips,
    };
    let rows = placement.rows();
    assert_eq!(*rows.start(), 0);
    let top = placement.item(0, *rows.end());
    assert!(top.y + top.height >= 0.0);
    let above = placement.item(0, *rows.end() + 1);
    assert!(above.y + above.height < 0.0);
    let first = placement.item(0, 0);
    assert!(first.y + first.height <= placement.axis_y());

    // Scrolled up by three rows: the two lowest rows are under the axis, the
    // top of the third one still shows above it.
    let scrolled = Placement {
        camera: placement.camera.with_scroll(3.0 * metrics::CHIP_PITCH),
        ..placement
    };
    let lowest = *scrolled.rows().start();
    assert_eq!(lowest, 2);
    assert!(scrolled.item(0, lowest).y < scrolled.axis_y());
    assert!(scrolled.item(0, lowest - 1).y >= scrolled.axis_y());
}

#[test]
fn event_types_list_the_built_in_ones_then_custom_ones_by_name() {
    let mut tree = tree();
    let other = EventTypeId::from_raw(2);
    tree.apply(&Operation::InsertEventType(CustomEventType {
        id: other,
        name: "apprenticeship".into(),
    }))
    .unwrap();
    assert_eq!(
        event_types(&tree),
        [
            EventKind::Birth,
            EventKind::Baptism,
            EventKind::Marriage,
            EventKind::Death,
            EventKind::Custom(other),
            EventKind::Custom(CENSUS),
        ]
    );
}

#[test]
fn clicking_an_event_opens_its_card_at_once() {
    let mut fixture = Fixture::new();
    let marriage = fixture.index_of(EventKind::Marriage, id(2));
    fixture.send(Message::Hover(Some(marriage)));
    fixture.send(Message::OpenCard(marriage));
    assert_eq!(
        fixture.view.card.as_ref().map(|card| card.index),
        Some(marriage)
    );
    assert!(fixture.shows("10 June 1845"));
}

#[test]
fn events_of_outside_persons_are_shown_on_request() {
    let mut fixture = Fixture::new();
    fixture.view.refresh(&fixture.document, &fixture.localizer);
    let before = fixture.view.layout.len();
    // An outside person with an exact birth date, present at the root
    // person's census; the root person is present at his.
    let outside = fixture.document.new_person_id();
    let birth = Event {
        date: Date::exact(1830, 5, 1).unwrap(),
        ..Event::new(
            fixture.document.new_event_id(),
            EventKind::Birth,
            Participants::single(outside),
        )
    };
    let census = Event {
        date: Date::exact(1866, 4, 2).unwrap(),
        associates: vec![outside],
        ..Event::new(
            fixture.document.new_event_id(),
            EventKind::Custom(CENSUS),
            Participants::single(id(1)),
        )
    };
    let his_census = Event {
        date: Date::exact(1876, 4, 2).unwrap(),
        associates: vec![id(1)],
        ..Event::new(
            fixture.document.new_event_id(),
            EventKind::Custom(CENSUS),
            Participants::single(outside),
        )
    };
    fixture
        .document
        .execute(Command::new(
            CommandKind::AddOutsidePerson,
            vec![
                Operation::InsertPerson(Person::new(outside)),
                Operation::InsertEvent(birth),
                Operation::InsertEvent(census),
                Operation::InsertEvent(his_census),
            ],
        ))
        .unwrap();
    fixture.view.refresh(&fixture.document, &fixture.localizer);
    // The root person's census is shown; an event of an outside person is
    // not, even with a person of the tree present.
    assert_eq!(fixture.view.layout.len(), before + 1);
    assert!(!fixture.view.settings().include_outside());
    fixture.send(Message::OutsideToggled(true));
    assert!(fixture.view.settings().include_outside());
    assert_eq!(fixture.view.layout.len(), before + 3);
}
