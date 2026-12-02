//! The timeline page: the events of the tree that have an exact date, on a
//! horizontal time axis, filtered by type and, on request, by person.
//!
//! Events are drawn as labelled chips stacked in rows above the axis, or as
//! dots when the chips would pile up too high. The stacking only depends on
//! the time scale: it is computed once per zoom level, at the level's
//! smallest scale, so that it stays valid until the next level. The layout
//! is rebuilt lazily, when the page is shown after the tree changed.
//!
//! Hovering an event opens its card; a name in the card shows that person
//! on the family tree page.

mod canvas;
mod view;

use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::time::{Duration, Instant};

use geneiced_core::{
    Document, Event, EventId, EventKind, FamilyTree, Membership, NameIndex, PersonId,
    TimelineSettings,
};
use geneiced_i18n::{Localizer, msg};
use geneiced_layout::{Stacking, TimeCamera, TimeTransition, TimelineLayout};
use iced::{Font, Rectangle, Size, Subscription, Task, Vector, time, window};

pub use view::view;

use crate::person_search::PersonSearch;
use crate::shortcuts::Direction;
use crate::tree_page::labels::fit;

/// Dimensions of the timeline, in pixels.
pub mod metrics {
    pub const CHIP_WIDTH: f32 = 200.0;
    pub const CHIP_HEIGHT: f32 = 26.0;
    /// Space between two chips of a row.
    pub const CHIP_GAP: f32 = 8.0;
    pub const CHIP_PITCH: f32 = 32.0;
    pub const CHIP_RADIUS: f32 = 6.0;
    /// Bar in the sex colour on the left of a chip.
    pub const ACCENT_WIDTH: f32 = 5.0;
    pub const CHIP_TEXT: f32 = 13.0;
    pub const CHIP_TEXT_X: f32 = 13.0;
    pub const CHIP_TEXT_WIDTH: f32 = CHIP_WIDTH - CHIP_TEXT_X - 8.0;
    pub const DOT_SIZE: f32 = 10.0;
    pub const DOT_GAP: f32 = 3.0;
    pub const DOT_PITCH: f32 = 13.0;
    /// Height of the axis band at the bottom of the timeline.
    pub const AXIS_HEIGHT: f32 = 44.0;
    /// Space between the axis and the first row.
    pub const ROWS_MARGIN: f32 = 12.0;
    /// Space kept above the last row.
    pub const TOP_MARGIN: f32 = 12.0;
    pub const TICK_LENGTH: f32 = 6.0;
    pub const TICK_TEXT: f32 = 12.0;
}

/// Delay before the card of the hovered event opens.
const HOVER_DELAY: Duration = Duration::from_millis(450);
/// Delay before the card closes once the pointer left it and its event.
const CLOSE_DELAY: Duration = Duration::from_millis(300);
const MOVE_DURATION: Duration = Duration::from_millis(450);
const ZOOM_DURATION: Duration = Duration::from_millis(180);
const STEP_DURATION: Duration = Duration::from_millis(150);
/// Distance moved by an arrow key, in pixels.
const ARROW_STEP: f32 = 120.0;
/// Margin on each side when the timeline is fitted to the screen.
const FIT_PADDING: f32 = 32.0;
/// Stacking levels per doubling of the scale.
const LEVELS_PER_DOUBLING: f64 = 8.0;
/// From this scale (one day takes a pixel), events are always chips: they
/// are apart enough to be read, even if some days have many events.
const CHIP_MIN_SCALE: f64 = 1.0;
/// Below [`CHIP_MIN_SCALE`], chips are used while they fit in this many
/// rows; dots otherwise.
const CHIP_ROWS_LIMIT: u32 = 40;

#[derive(Debug, Clone)]
pub enum Message {
    /// The size of the timeline changed.
    Viewport(Size),
    /// The pointer was pressed on the timeline.
    Pressed,
    /// The timeline was dragged by this many pixels.
    Pan(Vector),
    /// Zoom by `factor`, keeping the day at `anchor` pixels from the centre
    /// of the view in place.
    Zoom {
        factor: f32,
        anchor: f32,
    },
    /// The entry under the pointer, by index in the layout.
    Hover(Option<usize>),
    /// Click on an entry: its card opens without the hover delay.
    OpenCard(usize),
    /// The pointer entered or left the event card.
    CardPointer(bool),
    Frame(Instant),
    HoverTick(Instant),
    Fit,
    /// The button of the list of event types.
    ToggleFilter,
    /// The button of the person filter.
    TogglePersons,
    /// Closes the open list.
    CloseFilter,
    /// An event type was shown (`true`) or hidden.
    TypeToggled(EventKind, bool),
    /// The events of outside persons only were shown (`true`) or hidden.
    OutsideToggled(bool),
    /// Every event type was shown (`true`) or hidden.
    AllTypes(bool),
    /// The link opening the search of a person to add to the filter.
    OpenPersonSearch,
    PersonQuery(String),
    /// Enter in the search: adds the highlighted person.
    PersonSubmit,
    /// A person found by the search was chosen.
    AddPerson(PersonId),
    RemovePerson(PersonId),
    /// The events where the chosen persons are other persons were shown
    /// (`true`) or hidden.
    RelatedToggled(bool),
    /// Removes every person from the filter.
    ShowEveryone,
    /// A name in an event card: the application shows the person on the
    /// family tree page.
    ShowPerson(PersonId),
}

/// A list opened from the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Types,
    Persons,
}

/// Identifier of the search adding a person to the filter.
pub const PERSON_SEARCH_INPUT: &str = "timeline-person-search";

/// How events are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// Labelled chips.
    Chips,
    /// Small dots, when chips would pile up too high.
    Dots,
}

impl Detail {
    pub fn width(self) -> f32 {
        match self {
            Detail::Chips => metrics::CHIP_WIDTH,
            Detail::Dots => metrics::DOT_SIZE,
        }
    }

    fn height(self) -> f32 {
        match self {
            Detail::Chips => metrics::CHIP_HEIGHT,
            Detail::Dots => metrics::DOT_SIZE,
        }
    }

    /// Width of an item and the gap after it.
    fn footprint(self) -> f32 {
        match self {
            Detail::Chips => metrics::CHIP_WIDTH + metrics::CHIP_GAP,
            Detail::Dots => metrics::DOT_SIZE + metrics::DOT_GAP,
        }
    }

    fn pitch(self) -> f32 {
        match self {
            Detail::Chips => metrics::CHIP_PITCH,
            Detail::Dots => metrics::DOT_PITCH,
        }
    }
}

/// The stacking of the entries at one zoom level.
#[derive(Debug, Clone)]
struct Stack {
    level: i32,
    detail: Detail,
    stacking: Stacking,
}

/// Where the items are on screen, for one camera and viewport.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
    pub camera: TimeCamera,
    pub viewport: Size,
    pub detail: Detail,
}

impl Placement {
    /// Top of the axis band.
    pub fn axis_y(&self) -> f32 {
        (self.viewport.height - metrics::AXIS_HEIGHT).max(0.0)
    }

    /// Screen rectangle of an item dated `day` in `row`.
    pub fn item(&self, day: i64, row: u32) -> Rectangle {
        let x = self.camera.x_of(day as f64, self.viewport.width);
        let bottom = self.axis_y() - metrics::ROWS_MARGIN - row as f32 * self.detail.pitch()
            + self.camera.scroll;
        let height = self.detail.height();
        Rectangle::new(
            iced::Point::new(x, bottom - height),
            Size::new(self.detail.width(), height),
        )
    }

    /// Entries that may be visible horizontally: an item starts at its date
    /// and extends to the right.
    pub fn columns(&self, layout: &TimelineLayout) -> Range<usize> {
        let width = self.viewport.width;
        let first = self.camera.day_at(-self.detail.width(), width);
        let last = self.camera.day_at(width, width);
        layout.between(first, last)
    }

    /// Rows that may be visible, above the axis.
    pub fn rows(&self) -> RangeInclusive<u32> {
        let pitch = self.detail.pitch();
        let scroll = self.camera.scroll;
        // Row r covers [bottom - height, bottom], with bottom = axis_y -
        // ROWS_MARGIN - r * pitch + scroll: it is visible while its top is
        // above the axis and its bottom below the top of the view.
        let lowest = ((scroll - metrics::ROWS_MARGIN - self.detail.height()) / pitch)
            .ceil()
            .max(0.0);
        let highest = ((self.axis_y() - metrics::ROWS_MARGIN + scroll) / pitch)
            .floor()
            .max(0.0);
        (lowest as u32)..=(highest as u32)
    }
}

#[derive(Debug, Clone, Copy)]
struct Animation {
    transition: TimeTransition,
    start: Instant,
    duration: Duration,
}

impl Animation {
    fn progress(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        (elapsed / self.duration.as_secs_f32().max(f32::EPSILON)).min(1.0)
    }
}

/// The card of an event, shown over the timeline.
#[derive(Debug, Clone, PartialEq)]
struct EventCard {
    /// Index of the event in the layout.
    index: usize,
    event: EventId,
    pointer_inside: bool,
    /// When the pointer left both the card and its event.
    left_at: Option<Instant>,
}

#[derive(Debug)]
pub struct TimelineView {
    settings: TimelineSettings,
    layout: TimelineLayout,
    /// Revision of the document the layout was built from.
    built_from: Option<u64>,
    /// Incremented whenever the layout is rebuilt.
    revision: u64,
    /// Whether some event of the tree has an exact date, whatever its type.
    has_dated_events: bool,
    stack: Option<Stack>,
    camera: TimeCamera,
    animation: Option<Animation>,
    viewport: Option<Size>,
    /// The whole timeline is shown once the viewport size is known.
    needs_fit: bool,
    hovered: Option<usize>,
    hovered_since: Option<Instant>,
    /// Escape closed the card of this entry: it does not reopen until the
    /// pointer leaves it.
    dismissed: Option<usize>,
    card: Option<EventCard>,
    /// The list open under the toolbar.
    panel: Option<Panel>,
    /// The persons whose events are shown; empty, everybody's. Not saved.
    persons: Vec<PersonId>,
    /// Whether the events where the chosen persons are other persons are
    /// shown too.
    related_events: bool,
    /// The search adding a person to the filter, while it is open.
    person_search: Option<PersonSearch>,
    /// Chip labels, shortened to fit, by event.
    labels: HashMap<EventId, String>,
}

impl TimelineView {
    /// The timeline of a tree that was just opened. It is laid out when
    /// first shown (see [`Self::refresh`]).
    pub fn new(settings: TimelineSettings) -> Self {
        Self {
            settings,
            layout: TimelineLayout::default(),
            built_from: None,
            revision: 0,
            has_dated_events: false,
            stack: None,
            camera: TimeCamera::new(0.0, 1.0, 0.0),
            animation: None,
            viewport: None,
            needs_fit: true,
            hovered: None,
            hovered_since: None,
            dismissed: None,
            card: None,
            panel: None,
            persons: Vec::new(),
            related_events: false,
            person_search: None,
            labels: HashMap::new(),
        }
    }

    pub fn settings(&self) -> &TimelineSettings {
        &self.settings
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = Vec::new();
        if self.animation.is_some() {
            subscriptions.push(window::frames().map(Message::Frame));
        }
        let hover_pending = self.hovered.is_some()
            && self.card.as_ref().map(|card| card.index) != self.hovered
            && self.dismissed != self.hovered;
        let closing = self
            .card
            .as_ref()
            .is_some_and(|card| card.left_at.is_some());
        if (hover_pending || closing) && self.panel.is_none() {
            subscriptions.push(time::every(Duration::from_millis(50)).map(Message::HoverTick));
        }
        Subscription::batch(subscriptions)
    }

    /// Lays the timeline out again if the tree changed since it was built.
    pub fn refresh(&mut self, document: &Document, localizer: &Localizer) {
        if self.built_from != Some(document.revision()) {
            self.rebuild(document);
            self.prepare_labels(document.tree(), localizer);
        }
    }

    /// Handles a message; the task focuses the search of a person when it
    /// opens. `index` holds the names searched to add a person.
    pub fn update(
        &mut self,
        message: Message,
        document: &Document,
        index: &NameIndex,
        localizer: &Localizer,
    ) -> Task<Message> {
        let now = Instant::now();
        let mut task = Task::none();
        match message {
            Message::Viewport(size) => {
                self.viewport = Some(size);
                if self.needs_fit {
                    self.fit(None, now);
                }
                self.clamp_scroll();
            }
            Message::Pressed => {
                self.close_panel();
                self.card = None;
            }
            Message::Pan(delta) => {
                self.settle(now);
                self.set_camera(self.camera.panned(delta.x, delta.y));
                self.card = None;
            }
            Message::Zoom { factor, anchor } => {
                let target = self.target_camera().pixels_per_day() * f64::from(factor);
                self.settle(now);
                let transition = TimeTransition::zoom(self.camera, target, anchor);
                self.animate(transition, ZOOM_DURATION, now);
                self.card = None;
            }
            Message::Hover(index) => self.hover(index, now),
            Message::OpenCard(index) => {
                if self.panel.is_none() {
                    self.dismissed = None;
                    self.show_card(index, document.tree(), now);
                }
            }
            Message::CardPointer(inside) => {
                if let Some(card) = &mut self.card {
                    card.pointer_inside = inside;
                }
                self.refresh_card_timer(now);
            }
            Message::Frame(now) => {
                if let Some(animation) = self.animation {
                    let progress = animation.progress(now);
                    if progress >= 1.0 {
                        self.animation = None;
                    }
                    self.set_camera(animation.transition.at(progress));
                }
            }
            Message::HoverTick(now) => self.hover_tick(document.tree(), now),
            Message::Fit => {
                self.fit(Some(MOVE_DURATION), now);
                self.card = None;
            }
            Message::ToggleFilter => self.toggle_panel(Panel::Types),
            Message::TogglePersons => self.toggle_panel(Panel::Persons),
            Message::CloseFilter => self.close_panel(),
            Message::OutsideToggled(included) => {
                self.settings.set_include_outside(included);
                self.rebuild(document);
            }
            Message::TypeToggled(kind, shown) => {
                self.settings.set_shown(kind, shown);
                self.rebuild(document);
            }
            Message::AllTypes(shown) => {
                for kind in event_types(document.tree()) {
                    self.settings.set_shown(kind, shown);
                }
                self.rebuild(document);
            }
            Message::OpenPersonSearch => {
                self.person_search = Some(PersonSearch::default());
                task = iced::widget::operation::focus(PERSON_SEARCH_INPUT);
            }
            Message::PersonQuery(query) => {
                let chosen = &self.persons;
                self.person_search
                    .get_or_insert_with(PersonSearch::default)
                    .search_where(query, index, |person| !chosen.contains(&person));
            }
            Message::PersonSubmit => {
                // Enter adds the highlighted person; on an empty search, it
                // closes the search.
                if let Some(search) = self.person_search.as_ref() {
                    match search.highlighted() {
                        Some(person) => self.add_person(person, document),
                        None if search.query.trim().is_empty() => self.person_search = None,
                        None => {}
                    }
                }
            }
            Message::AddPerson(person) => self.add_person(person, document),
            Message::RemovePerson(person) => {
                self.persons.retain(|chosen| *chosen != person);
                self.rebuild(document);
            }
            Message::RelatedToggled(related) => {
                self.related_events = related;
                if !self.persons.is_empty() {
                    self.rebuild(document);
                }
            }
            Message::ShowEveryone => {
                self.persons.clear();
                self.person_search = None;
                self.rebuild(document);
            }
            // Handled by the application.
            Message::ShowPerson(_) => {}
        }
        self.prepare_labels(document.tree(), localizer);
        task
    }

    /// Adds `person` to the filter and closes the search.
    fn add_person(&mut self, person: PersonId, document: &Document) {
        self.person_search = None;
        if document.tree().person(person).is_some() && !self.persons.contains(&person) {
            self.persons.push(person);
            self.rebuild(document);
        }
    }

    fn toggle_panel(&mut self, panel: Panel) {
        if self.panel == Some(panel) {
            self.close_panel();
        } else {
            self.panel = Some(panel);
            self.person_search = None;
            self.card = None;
        }
    }

    fn close_panel(&mut self) {
        self.panel = None;
        self.person_search = None;
    }

    /// Moves the highlighted result of the search of a person. Returns
    /// `false` when no result is listed.
    pub fn move_highlight(&mut self, direction: Direction) -> bool {
        let down = match direction {
            Direction::Up => false,
            Direction::Down => true,
            Direction::Left | Direction::Right => return false,
        };
        self.person_search
            .as_mut()
            .is_some_and(|search| search.move_highlight(down))
    }

    /// Moves the timeline with the arrow keys.
    pub fn step(&mut self, direction: Direction, tree: &FamilyTree, localizer: &Localizer) {
        let now = Instant::now();
        let (dx, dy) = match direction {
            Direction::Up => (0.0, ARROW_STEP),
            Direction::Down => (0.0, -ARROW_STEP),
            Direction::Left => (ARROW_STEP, 0.0),
            Direction::Right => (-ARROW_STEP, 0.0),
        };
        let target = self.target_camera().panned(dx, dy);
        let target = target.with_scroll(target.scroll.clamp(0.0, self.max_scroll()));
        self.settle(now);
        self.animate(TimeTransition::new(self.camera, target), STEP_DURATION, now);
        self.card = None;
        self.prepare_labels(tree, localizer);
    }

    /// Closes the search of a person, else the open list, else the event
    /// card. Returns whether something was closed.
    pub fn escape(&mut self) -> bool {
        if self.person_search.take().is_some() {
            return true;
        }
        if self.panel.take().is_some() {
            return true;
        }
        if let Some(card) = self.card.take() {
            self.dismissed = Some(card.index);
            return true;
        }
        false
    }

    /// Texts depend on the language.
    pub fn language_changed(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        self.labels.clear();
        self.prepare_labels(tree, localizer);
    }

    fn rebuild(&mut self, document: &Document) {
        let tree = document.tree();
        self.persons.retain(|person| tree.person(*person).is_some());
        // Events of outside persons only are shown on request, unless
        // persons are chosen: their events are shown, whoever they are.
        let membership = (self.persons.is_empty() && !self.settings.include_outside())
            .then(|| Membership::new(tree));
        let persons = &self.persons;
        let related = self.related_events;
        self.layout = TimelineLayout::build(tree, |event| {
            let chosen = persons.is_empty()
                || event
                    .participants
                    .iter()
                    .any(|person| persons.contains(&person))
                || (related
                    && event
                        .associates
                        .iter()
                        .any(|person| persons.contains(person)));
            chosen
                && self.settings.is_shown(event.kind)
                && membership.as_ref().is_none_or(|membership| {
                    event
                        .participants
                        .iter()
                        .any(|person| membership.in_tree(person))
                })
        });
        self.has_dated_events = tree.events().any(|event| event.date.as_exact().is_some());
        self.built_from = Some(document.revision());
        self.revision += 1;
        self.stack = None;
        self.hovered = None;
        self.hovered_since = None;
        self.dismissed = None;
        self.card = None;
        self.labels.clear();
        if self.needs_fit && self.viewport.is_some() {
            self.fit(None, Instant::now());
        }
        self.restack();
        self.clamp_scroll();
    }

    /// Shows the whole timeline, animated over `duration` if given.
    fn fit(&mut self, duration: Option<Duration>, now: Instant) {
        let (Some((first, last)), Some(viewport)) = (self.layout.span(), self.viewport) else {
            return;
        };
        self.needs_fit = false;
        let target = TimeCamera::fit(
            first as f64,
            last as f64,
            viewport.width,
            FIT_PADDING,
            metrics::CHIP_WIDTH,
        );
        self.settle(now);
        match duration {
            Some(duration) => self.animate(TimeTransition::new(self.camera, target), duration, now),
            None => {
                self.animation = None;
                self.set_camera(target);
            }
        }
    }

    /// Moves the camera, keeping the rows within their height.
    fn set_camera(&mut self, camera: TimeCamera) {
        self.camera = camera;
        self.restack();
        self.clamp_scroll();
    }

    /// Computes the stacking of the current zoom level, if not done yet.
    fn restack(&mut self) {
        let level = scale_level(self.camera.pixels_per_day());
        if self
            .stack
            .as_ref()
            .is_some_and(|stack| stack.level == level)
        {
            return;
        }
        let scale = level_scale(level);
        let chips = self.layout.stack(scale, Detail::Chips.footprint());
        let (detail, stacking) = if scale >= CHIP_MIN_SCALE || chips.row_count() <= CHIP_ROWS_LIMIT
        {
            (Detail::Chips, chips)
        } else {
            (
                Detail::Dots,
                self.layout.stack(scale, Detail::Dots.footprint()),
            )
        };
        self.stack = Some(Stack {
            level,
            detail,
            stacking,
        });
        self.clamp_scroll();
    }

    /// Largest scroll that still shows the top row.
    fn max_scroll(&self) -> f32 {
        let (Some(stack), Some(viewport)) = (&self.stack, self.viewport) else {
            return 0.0;
        };
        let content = stack.stacking.row_count() as f32 * stack.detail.pitch()
            + metrics::ROWS_MARGIN
            + metrics::TOP_MARGIN;
        let available = (viewport.height - metrics::AXIS_HEIGHT).max(0.0);
        (content - available).max(0.0)
    }

    fn clamp_scroll(&mut self) {
        let scroll = self.camera.scroll.clamp(0.0, self.max_scroll());
        self.camera = self.camera.with_scroll(scroll);
    }

    /// The camera at the end of the running animation, if any.
    fn target_camera(&self) -> TimeCamera {
        self.animation
            .map_or(self.camera, |animation| animation.transition.target())
    }

    /// Stops the running animation where it is.
    fn settle(&mut self, now: Instant) {
        if let Some(animation) = self.animation.take() {
            self.set_camera(animation.transition.at(animation.progress(now)));
        }
    }

    fn animate(&mut self, transition: TimeTransition, duration: Duration, now: Instant) {
        self.animation = Some(Animation {
            transition,
            start: now,
            duration,
        });
    }

    fn placement(&self) -> Option<Placement> {
        Some(Placement {
            camera: self.camera,
            viewport: self.viewport?,
            detail: self.stack.as_ref()?.detail,
        })
    }

    fn hover(&mut self, index: Option<usize>, now: Instant) {
        if self.hovered != index {
            self.hovered = index;
            self.hovered_since = index.map(|_| now);
            if self.dismissed != index {
                self.dismissed = None;
            }
        }
        self.refresh_card_timer(now);
    }

    /// Starts or cancels the closing delay of the card.
    fn refresh_card_timer(&mut self, now: Instant) {
        let hovered = self.hovered;
        if let Some(card) = &mut self.card {
            let kept = card.pointer_inside || hovered == Some(card.index);
            card.left_at = match (kept, card.left_at) {
                (true, _) => None,
                (false, Some(since)) => Some(since),
                (false, None) => Some(now),
            };
        }
    }

    fn hover_tick(&mut self, tree: &FamilyTree, now: Instant) {
        if self.panel.is_some() {
            return;
        }
        if let Some(card) = &self.card
            && let Some(left_at) = card.left_at
            && now.saturating_duration_since(left_at) >= CLOSE_DELAY
        {
            self.card = None;
        }
        let Some(index) = self.hovered else {
            return;
        };
        let waited = self
            .hovered_since
            .is_some_and(|since| now.saturating_duration_since(since) >= HOVER_DELAY);
        let already_open = self.card.as_ref().is_some_and(|card| card.index == index);
        let pointer_in_card = self.card.as_ref().is_some_and(|card| card.pointer_inside);
        if !waited || already_open || pointer_in_card || self.dismissed == Some(index) {
            return;
        }
        self.show_card(index, tree, now);
    }

    /// Opens the card of the entry `index`, replacing the one open, if any.
    fn show_card(&mut self, index: usize, tree: &FamilyTree, now: Instant) {
        if self.card.as_ref().is_some_and(|card| card.index == index) {
            return;
        }
        let Some(entry) = self.layout.entry(index) else {
            return;
        };
        if tree.event(entry.event).is_none() {
            return;
        }
        self.card = Some(EventCard {
            index,
            event: entry.event,
            pointer_inside: false,
            left_at: None,
        });
        self.refresh_card_timer(now);
    }

    /// Prepares the labels of the chips in view.
    fn prepare_labels(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        let (Some(placement), Some(stack)) = (self.placement(), &self.stack) else {
            return;
        };
        if stack.detail != Detail::Chips {
            return;
        }
        let rows = placement.rows();
        for index in placement.columns(&self.layout) {
            let (Some(entry), Some(row)) = (self.layout.entry(index), stack.stacking.row(index))
            else {
                continue;
            };
            if !rows.contains(&row) || self.labels.contains_key(&entry.event) {
                continue;
            }
            if let Some(label) = chip_label(tree, entry.event, localizer) {
                self.labels.insert(entry.event, label);
            }
        }
    }
}

/// The text of an event's chip, shortened to fit: its type and who it is
/// about.
fn chip_label(tree: &FamilyTree, event: EventId, localizer: &Localizer) -> Option<String> {
    let event = tree.event(event)?;
    let name = |person: PersonId| {
        tree.person(person).map_or_else(
            || localizer.text(msg::UNKNOWN),
            |person| localizer.person_name(person),
        )
    };
    let names = match event.participants.as_slice() {
        [first, second] => localizer.format(
            msg::TIMELINE_COUPLE,
            &[
                ("first", name(*first).into()),
                ("second", name(*second).into()),
            ],
        ),
        [first, others @ ..] if !others.is_empty() => localizer.format(
            msg::TIMELINE_GROUP,
            &[
                ("first", name(*first).into()),
                ("count", others.len().into()),
            ],
        ),
        persons => persons
            .first()
            .map(|person| name(*person))
            .unwrap_or_default(),
    };
    let label = localizer.format(
        msg::TIMELINE_CHIP,
        &[
            ("event", event_name(tree, event, localizer).into()),
            ("names", names.into()),
        ],
    );
    Some(fit(
        label,
        metrics::CHIP_TEXT_WIDTH,
        metrics::CHIP_TEXT,
        Font::DEFAULT,
    ))
}

fn custom_name(tree: &FamilyTree, kind: EventKind) -> Option<&str> {
    match kind {
        EventKind::Custom(id) => tree
            .event_type(id)
            .map(|event_type| event_type.name.as_str()),
        _ => None,
    }
}

/// The name of an event type, for the type filter.
fn event_kind_name(tree: &FamilyTree, kind: EventKind, localizer: &Localizer) -> String {
    localizer.event_kind(kind, custom_name(tree, kind))
}

/// The name of an event, "Civil marriage" or "Religious marriage" for a
/// marriage whose ceremony is known.
fn event_name(tree: &FamilyTree, event: &Event, localizer: &Localizer) -> String {
    localizer.event_name(event, custom_name(tree, event.kind))
}

/// Every event type of the tree: the built-in ones, then the custom ones by
/// name.
fn event_types(tree: &FamilyTree) -> Vec<EventKind> {
    let mut custom: Vec<_> = tree.event_types().collect();
    custom.sort_by_cached_key(|event_type| (event_type.name.to_lowercase(), event_type.id));
    EventKind::BUILT_IN
        .into_iter()
        .chain(
            custom
                .into_iter()
                .map(|event_type| EventKind::Custom(event_type.id)),
        )
        .collect()
}

/// The stacking level of a scale.
fn scale_level(pixels_per_day: f64) -> i32 {
    (pixels_per_day.log2() * LEVELS_PER_DOUBLING).floor() as i32
}

/// The smallest scale of a stacking level.
fn level_scale(level: i32) -> f64 {
    (f64::from(level) / LEVELS_PER_DOUBLING).exp2()
}

#[cfg(test)]
mod tests;
