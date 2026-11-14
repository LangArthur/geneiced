//! The family tree page: the tree view with its toolbar, search and full
//! cards.
//!
//! The page keeps the selected person (with the Sosa number of the line used
//! to reach them), the layout of their view, and the camera looking at it.
//! Camera moves are animated: the camera is advanced on every frame while a
//! transition runs.

mod canvas;
mod card;
mod labels;
mod view;

use std::time::{Duration, Instant};

use geneiced_core::sosa::smallest_number;
use geneiced_core::{FamilyTree, NameIndex, Operation, PersonId, Sosa, TreeSettings};
use geneiced_i18n::Localizer;
use geneiced_layout::Point;
use geneiced_layout::{Camera, NodeId, Transition, TreeLayout, TreeViewConfig, TreeViewRequest};
use iced::{Size, Subscription, Vector, time, window};

pub use view::view;

use labels::Labels;

use crate::pictures::Pictures;
use crate::shortcuts::Direction;

/// Dimensions of the summary cards, in layout units (pixels at zoom 1).
pub mod metrics {
    pub const CARD_WIDTH: f32 = 248.0;
    pub const CARD_HEIGHT: f32 = 104.0;
    pub const RADIUS: f32 = 10.0;
    pub const BORDER: f32 = 2.0;
    pub const BORDER_HOVERED: f32 = 3.0;
    pub const LINE: f32 = 2.0;
    pub const PADDING: f32 = 12.0;
    pub const PICTURE: f32 = 64.0;
    pub const TEXT_X: f32 = PADDING + PICTURE + 12.0;
    pub const TEXT_WIDTH: f32 = CARD_WIDTH - TEXT_X - PADDING;
    pub const NAME_SIZE: f32 = 15.0;
    /// The last name alone, when zoomed out.
    pub const OVERVIEW_NAME_SIZE: f32 = 28.0;
    pub const NAME_Y: f32 = 14.0;
    pub const FIRST_NAMES_SIZE: f32 = 14.0;
    pub const FIRST_NAMES_Y: f32 = 35.0;
    pub const DATE_SIZE: f32 = 12.0;
    pub const BIRTH_Y: f32 = 60.0;
    pub const DEATH_Y: f32 = 78.0;
    pub const PILL_HEIGHT: f32 = 18.0;
    pub const PILL_TEXT: f32 = 11.0;
    pub const MARKER_WIDTH: f32 = 44.0;
}

/// Delay before the full card of the hovered person opens.
const HOVER_DELAY: Duration = Duration::from_millis(450);
/// Delay before the full card closes once the pointer left it and its
/// summary card, so that moving from one to the other keeps it open.
const CLOSE_DELAY: Duration = Duration::from_millis(300);
const MOVE_DURATION: Duration = Duration::from_millis(450);
const ZOOM_DURATION: Duration = Duration::from_millis(180);
const STEP_DURATION: Duration = Duration::from_millis(150);
/// Distance moved by an arrow key, in pixels.
const ARROW_STEP: f32 = 120.0;
/// Margin around the tree when it is fitted to the screen, in pixels.
const FIT_PADDING: f32 = 32.0;
/// Results listed by the search.
const SEARCH_LIMIT: usize = 20;

pub fn layout_config() -> TreeViewConfig {
    TreeViewConfig {
        card: geneiced_layout::Size::new(metrics::CARD_WIDTH, metrics::CARD_HEIGHT),
        ..TreeViewConfig::default()
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The size of the tree view changed.
    Viewport(Size),
    /// The pointer was pressed on the tree view.
    Pressed,
    /// The tree was dragged by this many pixels.
    Pan(Vector),
    /// Zoom by `factor`, keeping the point at `anchor` (relative to the
    /// centre of the view) in place.
    Zoom {
        factor: f32,
        anchor: Vector,
    },
    Hover(Option<NodeId>),
    /// Double-click on a card: the person becomes the selected person, along
    /// the line of that card.
    SelectNode(NodeId),
    /// A link or a search result: the person becomes the selected person.
    Select(PersonId),
    ShowRoot,
    /// Moves to the next occurrence of a repeated person.
    NextOccurrence(NodeId),
    Fit,
    /// The pointer entered or left the full card.
    CardPointer(bool),
    Frame(Instant),
    HoverTick(Instant),
    SearchChanged(String),
    SearchSubmitted,
    GenerationsSelected(Option<u32>),
}

/// The selected person, with the Sosa number of the line used to reach them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Selection {
    person: PersonId,
    sosa: Option<Sosa>,
}

#[derive(Debug, Clone, Copy)]
struct Animation {
    transition: Transition,
    start: Instant,
    duration: Duration,
}

impl Animation {
    fn progress(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        (elapsed / self.duration.as_secs_f32().max(f32::EPSILON)).min(1.0)
    }
}

/// The full card shown over the tree view.
#[derive(Debug, Clone, PartialEq)]
struct FullCard {
    node: NodeId,
    person: PersonId,
    pointer_inside: bool,
    /// When the pointer left both the full card and its summary card.
    left_at: Option<Instant>,
}

#[derive(Debug, Default)]
struct Search {
    query: String,
    results: Vec<PersonId>,
    truncated: bool,
    highlighted: usize,
    open: bool,
}

#[derive(Debug)]
pub struct TreeView {
    settings: TreeSettings,
    selection: Selection,
    layout: Option<TreeLayout>,
    /// Incremented whenever the layout is rebuilt.
    revision: u64,
    camera: Camera,
    animation: Option<Animation>,
    viewport: Option<Size>,
    hovered: Option<NodeId>,
    hovered_since: Option<Instant>,
    /// Escape closed the card of this node: it does not reopen until the
    /// pointer leaves it.
    dismissed: Option<NodeId>,
    card: Option<FullCard>,
    search: Search,
    index: NameIndex,
    labels: Labels,
    pictures: Pictures,
}

impl TreeView {
    /// The view of a tree that was just opened, showing its root person.
    pub fn new(tree: &FamilyTree, settings: TreeSettings) -> Self {
        let mut view = Self {
            settings,
            selection: Selection {
                person: tree.root(),
                sosa: Some(Sosa::ROOT),
            },
            layout: None,
            revision: 0,
            camera: Camera::default(),
            animation: None,
            viewport: None,
            hovered: None,
            hovered_since: None,
            dismissed: None,
            card: None,
            search: Search::default(),
            index: NameIndex::new(tree),
            labels: Labels::default(),
            pictures: Pictures::new(),
        };
        view.rebuild(tree);
        view.camera = Camera::new(view.selected_center(), 1.0);
        view
    }

    pub fn settings(&self) -> TreeSettings {
        self.settings
    }

    #[cfg(test)]
    pub fn selected_person(&self) -> PersonId {
        self.selection.person
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = Vec::new();
        if self.animation.is_some() {
            subscriptions.push(window::frames().map(Message::Frame));
        }
        let hover_pending = self.hovered.is_some()
            && self.card.as_ref().map(|card| card.node) != self.hovered
            && self.dismissed != self.hovered;
        let closing = self
            .card
            .as_ref()
            .is_some_and(|card| card.left_at.is_some());
        if hover_pending || closing {
            subscriptions.push(time::every(Duration::from_millis(50)).map(Message::HoverTick));
        }
        Subscription::batch(subscriptions)
    }

    pub fn update(&mut self, message: Message, tree: &FamilyTree, localizer: &Localizer) {
        let now = Instant::now();
        match message {
            Message::Viewport(size) => self.viewport = Some(size),
            Message::Pressed => {
                self.search.open = false;
                self.close_card();
            }
            Message::Pan(delta) => {
                self.settle(now);
                self.camera = self
                    .camera
                    .panned(geneiced_layout::Vector::new(delta.x, delta.y));
                self.close_card();
            }
            Message::Zoom { factor, anchor } => {
                let target = self.target_camera().zoom() * factor;
                self.settle(now);
                let transition = Transition::zoom(
                    self.camera,
                    target,
                    geneiced_layout::Vector::new(anchor.x, anchor.y),
                );
                self.animate(transition, ZOOM_DURATION, now);
                self.close_card();
            }
            Message::Hover(node) => self.hover(node, now),
            Message::SelectNode(node) => {
                if let Some(node) = self.layout.as_ref().and_then(|layout| layout.node(node)) {
                    let selection = Selection {
                        person: node.person,
                        sosa: node.sosa.clone(),
                    };
                    self.select(selection, tree, now);
                }
            }
            Message::Select(person) => {
                let selection = Selection {
                    person,
                    sosa: smallest_number(tree, person),
                };
                self.search.open = false;
                self.select(selection, tree, now);
            }
            Message::ShowRoot => {
                let selection = Selection {
                    person: tree.root(),
                    sosa: Some(Sosa::ROOT),
                };
                self.select(selection, tree, now);
            }
            Message::NextOccurrence(node) => {
                let target = self.layout.as_ref().and_then(|layout| {
                    let next = layout.next_occurrence(node)?;
                    Some(layout.node(next)?.rect.center())
                });
                if let Some(center) = target {
                    self.close_card();
                    self.move_to(center, MOVE_DURATION, now);
                }
            }
            Message::Fit => {
                if let (Some(layout), Some(viewport)) = (&self.layout, self.viewport) {
                    let target = Camera::fit(layout.bounds(), layout_size(viewport), FIT_PADDING);
                    self.settle(now);
                    self.animate(Transition::new(self.camera, target), MOVE_DURATION, now);
                    self.close_card();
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
                    self.camera = animation.transition.at(progress);
                    if progress >= 1.0 {
                        self.animation = None;
                    }
                }
            }
            Message::HoverTick(now) => self.hover_tick(now),
            Message::SearchChanged(query) => {
                let results = self.index.search(&query, SEARCH_LIMIT);
                self.search = Search {
                    open: !query.trim().is_empty(),
                    query,
                    results: results.persons,
                    truncated: results.truncated,
                    highlighted: 0,
                };
            }
            Message::SearchSubmitted => {
                if self.search.open
                    && let Some(person) = self.search.results.get(self.search.highlighted).copied()
                {
                    self.update(Message::Select(person), tree, localizer);
                    return;
                }
            }
            Message::GenerationsSelected(limit) => {
                self.settings.set_max_generations(limit);
                self.rebuild(tree);
            }
        }
        self.prepare_labels(tree, localizer);
    }

    /// Moves the highlighted search result. Returns `false` when no result
    /// list is open.
    pub fn move_search_highlight(&mut self, direction: Direction) -> bool {
        if !self.search.open || self.search.results.is_empty() {
            return false;
        }
        let last = self.search.results.len() - 1;
        self.search.highlighted = match direction {
            Direction::Up => self.search.highlighted.saturating_sub(1),
            Direction::Down => (self.search.highlighted + 1).min(last),
            Direction::Left | Direction::Right => self.search.highlighted,
        };
        true
    }

    /// Moves the tree with the arrow keys.
    pub fn step(&mut self, direction: Direction, tree: &FamilyTree, localizer: &Localizer) {
        let now = Instant::now();
        let delta = match direction {
            Direction::Up => Vector::new(0.0, ARROW_STEP),
            Direction::Down => Vector::new(0.0, -ARROW_STEP),
            Direction::Left => Vector::new(ARROW_STEP, 0.0),
            Direction::Right => Vector::new(-ARROW_STEP, 0.0),
        };
        let target = self
            .target_camera()
            .panned(geneiced_layout::Vector::new(delta.x, delta.y));
        self.settle(now);
        self.animate(Transition::new(self.camera, target), STEP_DURATION, now);
        self.close_card();
        self.prepare_labels(tree, localizer);
    }

    /// Closes the open search results, else the open full card. Returns
    /// whether something was closed.
    pub fn escape(&mut self) -> bool {
        if self.search.open {
            self.search.open = false;
            return true;
        }
        if let Some(card) = self.card.take() {
            self.dismissed = Some(card.node);
            return true;
        }
        false
    }

    /// Follows changes of the tree (edits, undo and redo).
    pub fn tree_changed(
        &mut self,
        tree: &FamilyTree,
        operations: &[Operation],
        localizer: &Localizer,
    ) {
        self.index.apply(operations);
        self.labels.invalidate(operations);
        let structure_changed = operations.iter().any(|operation| {
            matches!(
                operation,
                Operation::InsertPerson(_)
                    | Operation::RemovePerson(_)
                    | Operation::SetParent { .. }
            )
        });
        if structure_changed {
            let person = self.selection.person;
            let removed = tree.person(person).is_none();
            if removed {
                self.selection = Selection {
                    person: tree.root(),
                    sosa: Some(Sosa::ROOT),
                };
            } else if self
                .selection
                .sosa
                .as_ref()
                .is_none_or(|sosa| sosa.resolve(tree) != Some(person))
            {
                // The line used to reach the person changed.
                self.selection.sosa = smallest_number(tree, person);
            }
            self.rebuild(tree);
            if removed {
                self.animation = None;
                self.camera = Camera::new(self.selected_center(), self.camera.zoom());
            }
        }
        if let Some(card) = &self.card
            && tree.person(card.person).is_none()
        {
            self.card = None;
        }
        self.prepare_labels(tree, localizer);
    }

    /// Texts depend on the language.
    pub fn language_changed(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        self.labels.clear();
        self.prepare_labels(tree, localizer);
    }

    fn select(&mut self, selection: Selection, tree: &FamilyTree, now: Instant) {
        self.close_card();
        self.settle(now);
        // Where the person is drawn now, to continue from there.
        let shown_at = self.layout.as_ref().and_then(|layout| {
            let node = match &selection.sosa {
                Some(sosa) => layout.nodes().iter().find(|node| {
                    node.person == selection.person && node.sosa.as_ref() == Some(sosa)
                }),
                None => None,
            }
            .or_else(|| layout.node(layout.find(selection.person)?))?;
            Some(node.rect.center())
        });
        self.selection = selection;
        self.rebuild(tree);
        let target = self.selected_center();
        match shown_at {
            Some(before) => {
                // The new layout replaces the old one where the person was
                // drawn, then the camera moves to them.
                let shift = target - before;
                self.camera = Camera::new(self.camera.center + shift, self.camera.zoom());
                self.move_to(target, MOVE_DURATION, now);
            }
            None => {
                self.animation = None;
                self.camera = Camera::new(target, self.camera.zoom());
            }
        }
    }

    fn rebuild(&mut self, tree: &FamilyTree) {
        let request = TreeViewRequest {
            max_generations: self.settings.max_generations(),
            ..TreeViewRequest::new(self.selection.person, self.selection.sosa.clone())
        };
        self.layout = TreeLayout::build(tree, &request, layout_config());
        if self.layout.is_none() {
            tracing::error!(person = %self.selection.person, "the selected person cannot be laid out");
        }
        self.revision += 1;
        self.hovered = None;
        self.hovered_since = None;
        self.dismissed = None;
        self.card = None;
    }

    /// Centre of the selected person's card, in layout units.
    fn selected_center(&self) -> Point {
        self.layout
            .as_ref()
            .and_then(|layout| layout.node(layout.selected()))
            .map_or(Point::ORIGIN, |node| node.rect.center())
    }

    /// The camera at the end of the running animation, if any.
    fn target_camera(&self) -> Camera {
        self.animation
            .map_or(self.camera, |animation| animation.transition.target())
    }

    /// Stops the running animation where it is.
    fn settle(&mut self, now: Instant) {
        if let Some(animation) = self.animation.take() {
            self.camera = animation.transition.at(animation.progress(now));
        }
    }

    fn animate(&mut self, transition: Transition, duration: Duration, now: Instant) {
        self.animation = Some(Animation {
            transition,
            start: now,
            duration,
        });
    }

    fn move_to(&mut self, center: Point, duration: Duration, now: Instant) {
        self.settle(now);
        let target = Camera::new(center, self.camera.zoom());
        self.animate(Transition::new(self.camera, target), duration, now);
    }

    fn hover(&mut self, node: Option<NodeId>, now: Instant) {
        if self.hovered != node {
            self.hovered = node;
            self.hovered_since = node.map(|_| now);
            if self.dismissed != node {
                self.dismissed = None;
            }
        }
        self.refresh_card_timer(now);
    }

    /// Starts or cancels the closing delay of the full card.
    fn refresh_card_timer(&mut self, now: Instant) {
        let hovered = self.hovered;
        if let Some(card) = &mut self.card {
            let kept = card.pointer_inside || hovered == Some(card.node);
            card.left_at = match (kept, card.left_at) {
                (true, _) => None,
                (false, Some(since)) => Some(since),
                (false, None) => Some(now),
            };
        }
    }

    fn hover_tick(&mut self, now: Instant) {
        if let Some(card) = &self.card
            && let Some(left_at) = card.left_at
            && now.saturating_duration_since(left_at) >= CLOSE_DELAY
        {
            self.card = None;
        }
        let Some(node) = self.hovered else {
            return;
        };
        let waited = self
            .hovered_since
            .is_some_and(|since| now.saturating_duration_since(since) >= HOVER_DELAY);
        let already_open = self.card.as_ref().is_some_and(|card| card.node == node);
        if !waited || already_open || self.dismissed == Some(node) {
            return;
        }
        // Another card stays open while the pointer is inside it.
        if self.card.as_ref().is_some_and(|card| card.pointer_inside) {
            return;
        }
        let Some(person) = self
            .layout
            .as_ref()
            .and_then(|layout| layout.node(node))
            .map(|node| node.person)
        else {
            return;
        };
        self.card = Some(FullCard {
            node,
            person,
            pointer_inside: false,
            left_at: None,
        });
    }

    /// Closes the full card. Its delay starts again for the card under the
    /// pointer, which the canvas does not report again while it stays there.
    fn close_card(&mut self) {
        self.card = None;
        self.hovered_since = self.hovered.map(|_| Instant::now());
    }

    /// Prepares the texts of the cards in view.
    fn prepare_labels(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        let (Some(layout), Some(viewport)) = (&self.layout, self.viewport) else {
            return;
        };
        if self.camera.zoom() < canvas::NAME_MIN_ZOOM {
            return;
        }
        // The camera may still move: prepare a margin around the view.
        let visible = self
            .camera
            .visible(layout_size(viewport))
            .expanded(metrics::CARD_WIDTH);
        let persons = layout
            .nodes_in(visible)
            .filter_map(|id| layout.node(id))
            .map(|node| node.person);
        self.labels.prepare(persons, tree, localizer);
    }
}

pub(super) fn layout_size(size: Size) -> geneiced_layout::Size {
    geneiced_layout::Size::new(size.width, size.height)
}

#[cfg(test)]
mod tests;
