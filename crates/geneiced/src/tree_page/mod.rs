//! The family tree page: the tree view or the fan chart, with their toolbar,
//! search, full cards and editing (context menu, the form adding a parent, a
//! child or a spouse, deletion, merges).
//!
//! The page keeps the selected person (with the Sosa number of the line used
//! to reach them), the layout of their view in the active mode, and the
//! camera looking at it.
//! Camera moves are animated: the camera is advanced on every frame while a
//! transition runs.
//!
//! Edits are executed on the [`Document`] where they are made; the applied
//! operations are handed back to the application, which saves them.

mod canvas;
mod card;
mod editor;
mod fan;
mod gallery;
pub(crate) mod labels;
mod outside;
mod view;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use geneiced_core::delete::{persons_to_delete, plan_delete};
use geneiced_core::edit::{
    plan_add_associate, plan_add_child, plan_add_outside_person, plan_add_parent, plan_add_spouse,
    plan_link_child, plan_link_parent, suggested_parent_sex,
};
use geneiced_core::import_warning::plan_dismiss;
use geneiced_core::merge::{plan_mark_distinct, plan_merge};
use geneiced_core::parent_change::{plan_remove_parent, plan_replace_parent};
use geneiced_core::sosa::smallest_number;
use geneiced_core::warnings::too_old_to_be_alive;
use geneiced_core::{
    Applied, CardDisplay, Change, Command, CompletenessChecks, CompletenessIndex, Document,
    DuplicateIndex, EditError, EventId, EventRef, FamilyTree, ImportWarningId, Membership,
    NameIndex, Operation, ParentSlot, PersonDraft, PersonId, PersonRecord, PictureFile, Sex, Sosa,
    TreeViewSettings, WarningChecks, WarningIndex,
};
use geneiced_i18n::{Localizer, msg};
use geneiced_layout::{
    Camera, FanChartConfig, FanLayout, Insets, NodeId, Point, Rect, Transition, TreeLayout,
    TreeViewConfig, TreeViewRequest,
};
use geneiced_storage::{StorageError, pictures};
use iced::{Size, Subscription, Task, Vector, time, window};

pub use editor::{EditorMessage, Field, TypingStep, date_error};
pub use outside::SEARCH_INPUT as OUTSIDE_SEARCH_INPUT;
pub use view::{SEARCH_INPUT, view};

use editor::{Editor, EditorOutput, Lookup, ParentChange};
use fan::FanCache;
use labels::Labels;

use crate::background;
use crate::errors;
use crate::person_search::PersonSearch;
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
    /// The distance between two lines of first names, on a card growing
    /// taller to show every first name.
    pub const FIRST_NAMES_LINE: f32 = 18.0;
    pub const DATE_SIZE: f32 = 12.0;
    pub const BIRTH_Y: f32 = 60.0;
    pub const DEATH_Y: f32 = 78.0;
    /// The title of nobility, a small muted line between the first name and
    /// the birth date.
    pub const TITLE_SIZE: f32 = 11.0;
    /// The lines of a card with a title of nobility, closer together so
    /// that the title fits.
    pub const TITLED_NAME_Y: f32 = 9.0;
    pub const TITLED_FIRST_NAMES_Y: f32 = 28.0;
    pub const TITLE_Y: f32 = 47.0;
    pub const TITLED_BIRTH_Y: f32 = 63.0;
    pub const TITLED_DEATH_Y: f32 = 79.0;
    pub const PILL_HEIGHT: f32 = 18.0;
    pub const PILL_TEXT: f32 = 11.0;
    pub const MARKER_WIDTH: f32 = 44.0;
    /// Warning and duplicate badges across the top edge, on the left.
    pub const BADGE: f32 = 20.0;
    /// The check of a complete card.
    pub const CHECK: f32 = 14.0;
}

/// Delay before the full card of the hovered person opens.
const HOVER_DELAY: Duration = Duration::from_millis(450);
/// Delay before the full card closes once the pointer left it and its
/// summary card, so that moving from one to the other keeps it open.
const CLOSE_DELAY: Duration = Duration::from_millis(300);
/// How many previously selected persons the Previous person button goes
/// back through.
const HISTORY_SIZE: usize = 100;
const MOVE_DURATION: Duration = Duration::from_millis(450);
const ZOOM_DURATION: Duration = Duration::from_millis(180);
const STEP_DURATION: Duration = Duration::from_millis(150);
/// Distance moved by an arrow key, in pixels.
const ARROW_STEP: f32 = 120.0;
/// Margin around the tree when it is fitted to the screen, in pixels.
const FIT_PADDING: f32 = 32.0;
/// Space kept free when the chart is fitted to the screen: the margin,
/// below the floating search bar at the top. The controls at the bottom
/// float in the corners, which the bottom of a tree or a fan rarely
/// reaches.
const FIT_INSETS: Insets = Insets {
    top: view::SEARCH_REACH + FIT_PADDING,
    right: FIT_PADDING,
    bottom: FIT_PADDING,
    left: FIT_PADDING,
};
/// Generations of the fan shown when switching to it.
const FAN_OPENING_GENERATIONS: u32 = 5;
/// Side of the square, around a fan cell's centre, that its full card is
/// placed beside, in layout units.
const FAN_CARD_ANCHOR: f32 = 48.0;

pub fn layout_config() -> TreeViewConfig {
    TreeViewConfig {
        card: geneiced_layout::Size::new(metrics::CARD_WIDTH, metrics::CARD_HEIGHT),
        ..TreeViewConfig::default()
    }
}

/// The part of the page shown: the family tree, or the outside persons
/// (a page of its own in the navigation bar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Tree,
    Outside,
}

/// How the selected person and their ancestors are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Tree,
    Fan,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Shows the tree view or the fan chart.
    ShowView(ViewMode),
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
    /// Click on a card: its full card opens without the hover delay and
    /// stays open until a click outside it.
    OpenCard(NodeId),
    /// Double-click on a card: the person becomes the selected person, along
    /// the line of that card.
    SelectNode(NodeId),
    /// A link or a search result: the person becomes the selected person.
    Select(PersonId),
    ShowRoot,
    /// Selects again the person selected before the current one.
    ShowPrevious,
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
    /// Whether the tree view shows the selected person's close relatives
    /// (siblings, uncles and aunts).
    CloseRelativesShown(bool),
    /// Right-click on a card, at this position of the tree view.
    ContextMenu {
        node: NodeId,
        position: iced::Point,
    },
    /// Right-click on an empty cell of the fan chart: an index in
    /// [`FanLayout::empty_slots`].
    EmptySlotMenu {
        slot: usize,
        position: iced::Point,
    },
    /// Right-click on the background of the tree, at this position.
    BackgroundMenu {
        position: iced::Point,
    },
    CloseMenu,
    /// Opens the outside persons section with the form adding one.
    NewOutsidePerson,
    /// The search of the outside persons section.
    OutsideQuery(String),
    /// The card of the outside persons gallery under the pointer.
    HoverOutside(Option<PersonId>),
    /// Click on the card of an outside person: their full card opens
    /// without the hover delay and stays open until a click outside it.
    OpenOutside(PersonId),
    /// A link to an outside person: their full card opens and stays, their
    /// card scrolled into view.
    ShowOutside(PersonId),
    /// Right-click on the card of an outside person, at this position of
    /// the gallery's canvas.
    OutsideMenu {
        person: PersonId,
        position: iced::Point,
    },
    /// The gallery of the outside persons scrolled to this offset.
    OutsideScrolled(f32),
    /// The size of the part of the gallery of the outside persons in view.
    OutsideResized(Size),
    /// Opens the add-parent form of a person.
    AddParent(PersonId),
    /// Opens the add-parent form for a missing parent, its sex chosen from
    /// the slot.
    AddParentAt {
        child: PersonId,
        slot: ParentSlot,
    },
    /// Opens the form adding a child to a person.
    AddChild(PersonId),
    /// The other parent of the child of the form, `None` when unknown.
    OtherParent(Option<PersonId>),
    /// Asks to delete a person with the persons hanging only from them.
    Delete(PersonId),
    ConfirmDelete,
    /// Closes the person form or the deletion dialog.
    CloseDialog,
    /// A change in the open editor: the person form if it is open, else the
    /// full card.
    Editor(EditorMessage),
    /// Saves the person form.
    SaveForm,
    /// The search of an existing person to link instead of a new one.
    CopySearch(String),
    /// The existing person becomes the new parent (a repeated node) or the
    /// new child.
    CopyPerson(PersonId),
    Merge {
        kept: PersonId,
        other: PersonId,
    },
    Distinct(PersonId, PersonId),
    /// The Dismiss button of an import warning in the full card.
    DismissImportWarning(ImportWarningId),
    /// Whether the field being typed still has the focus.
    FocusChecked {
        field: Field,
        focused: bool,
    },
    PictureChosen(Option<PathBuf>),
    PictureImported(Result<PictureFile, Arc<StorageError>>),
}

/// A notification for the application to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Error(String),
}

/// What an update did: the edits to save, the notifications to show, the
/// section to show and the task to run.
#[derive(Default)]
pub struct Outcome {
    pub applied: Vec<Applied>,
    pub notices: Vec<Notice>,
    /// The section the application must now show.
    pub section: Option<Section>,
    pub task: Task<Message>,
}

impl fmt::Debug for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outcome")
            .field("applied", &self.applied)
            .field("notices", &self.notices)
            .field("section", &self.section)
            .finish_non_exhaustive()
    }
}

impl Outcome {
    fn then(&mut self, task: Task<Message>) {
        let previous = std::mem::take(&mut self.task);
        self.task = Task::batch([previous, task]);
    }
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

/// What a full card belongs to: a card of the tree view or a cell of the
/// fan chart, or the card of an outside person in their gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Node(NodeId),
    Outside(PersonId),
}

impl Anchor {
    fn node(self) -> Option<NodeId> {
        match self {
            Anchor::Node(node) => Some(node),
            Anchor::Outside(_) => None,
        }
    }
}

/// The full card shown beside a card of the tree view, of the fan chart or
/// of the outside persons gallery, where the person is edited.
#[derive(Debug)]
struct FullCard {
    anchor: Anchor,
    person: PersonId,
    /// The person and their events, as shown.
    record: PersonRecord,
    editor: Editor,
    pointer_inside: bool,
    /// When the pointer left both the full card and its summary card.
    left_at: Option<Instant>,
    /// The card was opened by a click, or the user started editing: it
    /// stays open until Escape or a click outside it.
    pinned: bool,
}

/// The menu opened by a right-click on a card, or on an empty cell of the
/// fan chart.
#[derive(Debug, Clone, PartialEq)]
struct ContextMenu {
    person: PersonId,
    position: iced::Point,
    /// For an empty cell: the missing parent's slot of `person`.
    slot: Option<ParentSlot>,
}

/// Who the person form adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormPurpose {
    /// A parent of this person (and of their full siblings).
    Parent(PersonId),
    /// A child of this person.
    Child(PersonId),
    /// An outside person, linked to nobody.
    Outside,
    /// The partner of `person` in their marriage `marriage`.
    Spouse { person: PersonId, marriage: EventId },
    /// One of the other persons of `person`'s event `event`.
    Associate { person: PersonId, event: EventRef },
}

impl FormPurpose {
    /// The person the form adds a relative to.
    fn person(self) -> Option<PersonId> {
        match self {
            FormPurpose::Parent(person)
            | FormPurpose::Child(person)
            | FormPurpose::Spouse { person, .. }
            | FormPurpose::Associate { person, .. } => Some(person),
            FormPurpose::Outside => None,
        }
    }

    /// The persons of `tree` the new person will be a partner of, the
    /// latest first: for a parent, the child's other parent; for a spouse,
    /// the person they marry.
    fn partners(self, tree: &FamilyTree) -> Vec<PersonId> {
        match self {
            FormPurpose::Parent(child) => tree.parents(child).iter().map(|(_, id)| id).collect(),
            FormPurpose::Spouse { person, .. } => vec![person],
            FormPurpose::Child(_) | FormPurpose::Outside | FormPurpose::Associate { .. } => {
                Vec::new()
            }
        }
    }
}

/// The last name a new parent of `child` of sex `sex` takes by default: the
/// child's for a father, none for a mother or a parent of unknown sex.
fn parent_last_name(tree: &FamilyTree, child: PersonId, sex: Sex) -> &str {
    match (sex, tree.person(child)) {
        (Sex::Male, Some(child)) => &child.last_name,
        _ => "",
    }
}

/// Keeps the last name of a new parent of `child` in step with their sex:
/// the child's name goes when they become a woman, unless it was typed
/// over, and comes back to an empty field when they become a man.
fn follow_parent_sex(draft: &mut PersonDraft, tree: &FamilyTree, child: PersonId, sex: Sex) {
    let Some(child_name) = tree.person(child).map(|child| &child.last_name) else {
        return;
    };
    let current = &draft.record().person.last_name;
    match sex {
        Sex::Female if current == child_name => draft.set_last_name(String::new()),
        Sex::Male if current.trim().is_empty() => draft.set_last_name(child_name.clone()),
        _ => {}
    }
}

/// The last name a new child of `parent` and `other` takes by default: their
/// father's (the one of the two who is a man), empty when there is none.
fn father_last_name(tree: &FamilyTree, parent: PersonId, other: Option<PersonId>) -> &str {
    std::iter::once(parent)
        .chain(other)
        .filter_map(|id| tree.person(id))
        .find(|person| person.sex == Sex::Male)
        .map_or("", |person| person.last_name.as_str())
}

/// The form adding a parent, a child, an outside person or a spouse,
/// floating over the page.
#[derive(Debug)]
struct PersonForm {
    purpose: FormPurpose,
    /// For a child: their other parent, `None` when unknown.
    other_parent: Option<PersonId>,
    draft: PersonDraft,
    editor: Editor,
    copy: PersonSearch,
    error: Option<String>,
}

/// The confirmation shown before a deletion.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DeleteDialog {
    person: PersonId,
    count: usize,
}

/// Who receives the picture being chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PictureTarget {
    Person(PersonId),
    Form,
}

/// The layout of the active view.
#[derive(Debug, Clone, Copy)]
enum Chart<'a> {
    Tree(&'a TreeLayout),
    Fan(&'a FanLayout),
}

impl<'a> Chart<'a> {
    fn person(self, node: NodeId) -> Option<PersonId> {
        match self {
            Chart::Tree(layout) => layout.node(node).map(|node| node.person),
            Chart::Fan(layout) => layout.node(node).map(|node| node.person),
        }
    }

    fn sosa(self, node: NodeId) -> Option<&'a Sosa> {
        match self {
            Chart::Tree(layout) => layout.node(node)?.sosa.as_ref(),
            Chart::Fan(layout) => layout.node(node)?.sosa.as_ref(),
        }
    }

    fn center(self, node: NodeId) -> Option<Point> {
        match self {
            Chart::Tree(layout) => layout.node(node).map(|node| node.rect.center()),
            Chart::Fan(layout) => layout.node(node).map(|node| node.cell.center()),
        }
    }

    /// The rectangle a node's full card is placed beside: its summary card,
    /// or a small square around the centre of its fan cell.
    fn anchor(self, node: NodeId) -> Option<Rect> {
        match self {
            Chart::Tree(layout) => layout.node(node).map(|node| node.rect),
            Chart::Fan(layout) => {
                let center = layout.node(node)?.cell.center();
                let half = FAN_CARD_ANCHOR / 2.0;
                Some(Rect::new(
                    center.x - half,
                    center.y - half,
                    FAN_CARD_ANCHOR,
                    FAN_CARD_ANCHOR,
                ))
            }
        }
    }

    fn find(self, person: PersonId) -> Option<NodeId> {
        match self {
            Chart::Tree(layout) => layout.find(person),
            Chart::Fan(layout) => layout.find(person),
        }
    }

    fn occurrences(self, person: PersonId) -> &'a [NodeId] {
        match self {
            Chart::Tree(layout) => layout.occurrences(person),
            Chart::Fan(layout) => layout.occurrences(person),
        }
    }

    fn next_occurrence(self, node: NodeId) -> Option<NodeId> {
        match self {
            Chart::Tree(layout) => layout.next_occurrence(node),
            Chart::Fan(layout) => layout.next_occurrence(node),
        }
    }

    /// The node of `person` reached through `sosa`, else their first one.
    fn node_on_line(self, person: PersonId, sosa: Option<&Sosa>) -> Option<NodeId> {
        sosa.and_then(|sosa| {
            self.occurrences(person)
                .iter()
                .copied()
                .find(|node| self.sosa(*node) == Some(sosa))
        })
        .or_else(|| self.find(person))
    }

    fn selected(self) -> NodeId {
        match self {
            Chart::Tree(layout) => layout.selected(),
            Chart::Fan(layout) => layout.selected(),
        }
    }

    fn bounds(self) -> Rect {
        match self {
            Chart::Tree(layout) => layout.bounds(),
            Chart::Fan(layout) => layout.bounds(),
        }
    }

    fn generations(self) -> u32 {
        match self {
            Chart::Tree(layout) => layout.generations(),
            Chart::Fan(layout) => layout.generations(),
        }
    }

    fn truncated(self) -> bool {
        match self {
            Chart::Tree(layout) => layout.truncated(),
            Chart::Fan(layout) => layout.truncated(),
        }
    }
}

#[derive(Debug)]
pub struct TreeView {
    settings: TreeViewSettings,
    selection: Selection,
    /// The persons selected before, the latest last (at most
    /// [`HISTORY_SIZE`]), for the Previous person button.
    history: Vec<Selection>,
    mode: ViewMode,
    /// Layout of the tree view, when it is the active view.
    layout: Option<TreeLayout>,
    /// Layout of the fan chart, when it is the active view.
    fan: Option<FanLayout>,
    fan_cache: FanCache,
    /// Incremented whenever the layout is rebuilt.
    revision: u64,
    camera: Camera,
    animation: Option<Animation>,
    viewport: Option<Size>,
    /// The card under the pointer: on the chart, or in the outside persons
    /// gallery.
    hovered: Option<Anchor>,
    hovered_since: Option<Instant>,
    /// Escape closed the card of this anchor: it does not reopen until the
    /// pointer leaves it.
    dismissed: Option<Anchor>,
    card: Option<FullCard>,
    search: PersonSearch,
    menu: Option<ContextMenu>,
    /// The menu of a right-click on the background of the tree.
    background_menu: Option<iced::Point>,
    section: Section,
    /// The search of the outside persons section.
    outside_query: String,
    /// How far the gallery of the outside persons is scrolled.
    outside_offset: f32,
    /// The size of the part of the gallery in view, once drawn.
    outside_view: Option<Size>,
    /// The outside person whose card is scrolled into view once the
    /// gallery is drawn.
    reveal: Option<PersonId>,
    form: Option<PersonForm>,
    delete: Option<DeleteDialog>,
    picture_target: Option<PictureTarget>,
    index: NameIndex,
    /// The persons of the family tree, as opposed to outside persons.
    membership: Membership,
    warnings: WarningIndex,
    duplicates: DuplicateIndex,
    /// The persons whose card is complete, marked on their summary card.
    completeness: CompletenessIndex,
    labels: Labels,
    /// What the cards show.
    display: CardDisplay,
    pictures: Pictures,
    pictures_dir: PathBuf,
}

impl TreeView {
    /// The view of a tree that was just opened, showing its root person.
    /// Data warnings are those of `checks`, complete cards those of
    /// `completeness`; the cards show what `display` asks.
    pub fn new(
        tree: &FamilyTree,
        settings: TreeViewSettings,
        pictures_dir: PathBuf,
        checks: WarningChecks,
        completeness: CompletenessChecks,
        display: CardDisplay,
    ) -> Self {
        let mut view = Self {
            settings,
            selection: Selection {
                person: tree.root(),
                sosa: Some(Sosa::ROOT),
            },
            history: Vec::new(),
            mode: ViewMode::Tree,
            layout: None,
            fan: None,
            fan_cache: FanCache::default(),
            revision: 0,
            camera: Camera::default(),
            animation: None,
            viewport: None,
            hovered: None,
            hovered_since: None,
            dismissed: None,
            card: None,
            search: PersonSearch::default(),
            menu: None,
            background_menu: None,
            section: Section::Tree,
            outside_query: String::new(),
            outside_offset: 0.0,
            outside_view: None,
            reveal: None,
            form: None,
            delete: None,
            picture_target: None,
            index: NameIndex::new(tree),
            membership: Membership::new(tree),
            warnings: WarningIndex::new(tree, checks),
            duplicates: DuplicateIndex::new(tree),
            completeness: CompletenessIndex::new(tree, completeness),
            labels: Labels::new(display),
            display,
            pictures: Pictures::new(),
            pictures_dir,
        };
        view.rebuild(tree);
        view.camera = Camera::new(view.selected_center(), 1.0);
        view
    }

    pub fn settings(&self) -> TreeViewSettings {
        self.settings
    }

    /// What the cards show.
    #[cfg(test)]
    pub fn card_display(&self) -> CardDisplay {
        self.display
    }

    /// Whether `person`'s card is marked complete.
    #[cfg(test)]
    pub fn is_complete(&self, person: PersonId) -> bool {
        self.completeness.is_complete(person)
    }

    /// Whether `person` has data warnings, as their card's badge shows.
    #[cfg(test)]
    pub fn has_warnings(&self, person: PersonId) -> bool {
        self.warnings.has_warnings(person)
    }

    /// Whether the texts of `person`'s summary card are ready to be drawn.
    #[cfg(test)]
    pub fn has_card_texts(&self, person: PersonId) -> bool {
        self.labels.get(person).is_some()
    }

    pub fn selected_person(&self) -> PersonId {
        self.selection.person
    }

    /// Whether the Previous person button has a person to select again.
    pub fn has_previous(&self) -> bool {
        !self.history.is_empty()
    }

    /// Shows a section; the full card and menus of the other one close.
    pub fn set_section(
        &mut self,
        section: Section,
        document: &mut Document,
        localizer: &Localizer,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        if section != self.section {
            self.close_card(document, localizer, &mut outcome);
            self.menu = None;
            self.background_menu = None;
            self.search.open = false;
            // The pointer is no longer over the tree.
            self.hovered = None;
            self.hovered_since = None;
            self.section = section;
            self.prepare_labels(document.tree(), localizer);
        }
        outcome
    }

    /// Whether `person` is an outside person (not in the family tree).
    pub fn is_outside(&self, person: PersonId) -> bool {
        !self.membership.in_tree(person)
    }

    /// The outside persons listed by the section: those matching its
    /// search, or all of them by name.
    fn outside_persons(&self, tree: &FamilyTree) -> Vec<PersonId> {
        let membership = &self.membership;
        if self.outside_query.trim().is_empty() {
            let mut persons = membership.outside_persons(tree);
            persons.sort_by_cached_key(|id| {
                tree.person(*id).map(|person| {
                    (
                        geneiced_core::search::fold(&person.last_name),
                        geneiced_core::search::fold(&person.first_names.join(" ")),
                    )
                })
            });
            persons
        } else {
            self.index
                .search_where(&self.outside_query, usize::MAX, |person| {
                    !membership.in_tree(person)
                })
                .persons
        }
    }

    /// The names of the tree, kept up to date as it changes, for the
    /// searches of other pages.
    pub fn name_index(&self) -> &NameIndex {
        &self.index
    }

    /// The layout of the active view.
    fn chart(&self) -> Option<Chart<'_>> {
        match self.mode {
            ViewMode::Tree => self.layout.as_ref().map(Chart::Tree),
            ViewMode::Fan => self.fan.as_ref().map(Chart::Fan),
        }
    }

    /// A dialog (the person form or the deletion confirmation) is open over
    /// the tree.
    pub fn has_dialog(&self) -> bool {
        self.form.is_some() || self.delete.is_some()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = Vec::new();
        if self.animation.is_some() {
            subscriptions.push(window::frames().map(Message::Frame));
        }
        let hover_pending = self.hovered.is_some()
            && self.card.as_ref().map(|card| card.anchor) != self.hovered
            && self.dismissed != self.hovered
            && !self.card.as_ref().is_some_and(|card| card.pinned);
        let closing = self
            .card
            .as_ref()
            .is_some_and(|card| card.left_at.is_some());
        if (hover_pending || closing) && !self.has_dialog() {
            subscriptions.push(time::every(Duration::from_millis(50)).map(Message::HoverTick));
        }
        Subscription::batch(subscriptions)
    }

    pub fn update(
        &mut self,
        message: Message,
        document: &mut Document,
        localizer: &Localizer,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        let now = Instant::now();
        match message {
            Message::ShowView(mode) => {
                if mode != self.mode {
                    self.close_card(document, localizer, &mut outcome);
                    self.menu = None;
                    self.search.open = false;
                    self.mode = mode;
                    self.rebuild(document.tree());
                    self.animation = None;
                    self.camera = self.opening_camera();
                }
            }
            Message::Viewport(size) => self.viewport = Some(size),
            Message::Pressed => {
                self.search.open = false;
                self.menu = None;
                self.close_card(document, localizer, &mut outcome);
            }
            Message::Pan(delta) => {
                self.settle(now);
                self.camera = self
                    .camera
                    .panned(geneiced_layout::Vector::new(delta.x, delta.y));
                self.close_card(document, localizer, &mut outcome);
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
                self.menu = None;
                self.close_unpinned_card();
            }
            Message::Hover(node) => self.hover(node.map(Anchor::Node), now),
            Message::OpenCard(node) => {
                self.open_card(Anchor::Node(node), document, localizer, &mut outcome, now);
            }
            Message::SelectNode(node) => {
                let selection = self.chart().and_then(|chart| {
                    Some(Selection {
                        person: chart.person(node)?,
                        sosa: chart.sosa(node).cloned(),
                    })
                });
                if let Some(selection) = selection {
                    self.select(selection, document, localizer, &mut outcome, now);
                }
            }
            Message::Select(person) if self.section == Section::Outside => {
                if self.membership.in_tree(person) {
                    // A link to a person of the tree shows them there.
                    let mut shown = self.set_section(Section::Tree, document, localizer);
                    shown.section = Some(Section::Tree);
                    let selected = self.update(Message::Select(person), document, localizer);
                    shown.applied.extend(selected.applied);
                    shown.notices.extend(selected.notices);
                    shown.then(selected.task);
                    return shown;
                }
                self.show_outside(person, document, localizer, &mut outcome);
            }
            Message::Select(person)
                if self.is_outside(person) && document.tree().person(person).is_some() =>
            {
                // An outside person is never drawn on the tree: their card
                // opens in their section.
                let mut shown = self.set_section(Section::Outside, document, localizer);
                outcome.applied.append(&mut shown.applied);
                outcome.notices.append(&mut shown.notices);
                outcome.then(shown.task);
                outcome.section = Some(Section::Outside);
                self.show_outside(person, document, localizer, &mut outcome);
            }
            Message::Select(person) => {
                let selection = Selection {
                    person,
                    sosa: smallest_number(document.tree(), person),
                };
                self.search.open = false;
                self.select(selection, document, localizer, &mut outcome, now);
            }
            Message::ShowRoot => {
                let selection = Selection {
                    person: document.tree().root(),
                    sosa: Some(Sosa::ROOT),
                };
                self.select(selection, document, localizer, &mut outcome, now);
            }
            Message::ShowPrevious => {
                if let Some(selection) = self.history.pop() {
                    self.search.open = false;
                    self.show(selection, document, localizer, &mut outcome, now);
                }
            }
            Message::NextOccurrence(node) => {
                let target = self
                    .chart()
                    .and_then(|chart| chart.center(chart.next_occurrence(node)?));
                if let Some(center) = target {
                    self.close_card(document, localizer, &mut outcome);
                    self.move_to(center, MOVE_DURATION, now);
                }
            }
            Message::Fit => {
                if let (Some(chart), Some(viewport)) = (self.chart(), self.viewport) {
                    let target = Camera::fit(chart.bounds(), layout_size(viewport), FIT_INSETS);
                    self.settle(now);
                    self.animate(Transition::new(self.camera, target), MOVE_DURATION, now);
                    self.close_unpinned_card();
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
            Message::HoverTick(now) => self.hover_tick(document.tree(), now),
            Message::SearchChanged(query) => {
                let membership = &self.membership;
                self.search
                    .search_where(query, &self.index, |person| membership.in_tree(person));
            }
            Message::SearchSubmitted => {
                if let Some(person) = self.search.highlighted() {
                    return self.update(Message::Select(person), document, localizer);
                }
            }
            Message::GenerationsSelected(limit) => {
                self.close_card(document, localizer, &mut outcome);
                self.settings.set_max_generations(limit);
                self.rebuild(document.tree());
            }
            Message::CloseRelativesShown(shown) => {
                self.close_card(document, localizer, &mut outcome);
                self.settings.set_show_close_relatives(shown);
                self.rebuild(document.tree());
                self.prepare_labels(document.tree(), localizer);
            }
            Message::ContextMenu { node, position } => {
                if let Some(person) = self.chart().and_then(|chart| chart.person(node)) {
                    self.menu = Some(ContextMenu {
                        person,
                        position,
                        slot: None,
                    });
                    self.search.open = false;
                    self.close_unpinned_card();
                }
            }
            Message::EmptySlotMenu { slot, position } => {
                let missing = self.fan.as_ref().and_then(|fan| {
                    let slot = fan.empty_slots().get(slot)?;
                    Some((fan.node(slot.child)?.person, slot.slot))
                });
                if let Some((child, slot)) = missing {
                    self.menu = Some(ContextMenu {
                        person: child,
                        position,
                        slot: Some(slot),
                    });
                    self.search.open = false;
                    self.close_unpinned_card();
                }
            }
            Message::BackgroundMenu { position } => {
                self.menu = None;
                self.background_menu = Some(position);
            }
            Message::NewOutsidePerson => {
                self.background_menu = None;
                self.menu = None;
                let mut shown = self.set_section(Section::Outside, document, localizer);
                outcome.applied.append(&mut shown.applied);
                outcome.notices.append(&mut shown.notices);
                outcome.section = Some(Section::Outside);
                self.close_card(document, localizer, &mut outcome);
                self.open_form(
                    FormPurpose::Outside,
                    None,
                    Sex::Unknown,
                    document,
                    &mut outcome,
                );
            }
            Message::OutsideQuery(query) => {
                self.outside_query = query;
                self.prepare_labels(document.tree(), localizer);
                // The full card of a person no longer listed closes.
                let listed = self.outside_persons(document.tree());
                if self
                    .card
                    .as_ref()
                    .is_some_and(|card| !listed.contains(&card.person))
                {
                    self.close_card(document, localizer, &mut outcome);
                }
                self.menu = None;
                self.outside_offset = 0.0;
                outcome.then(iced::widget::operation::scroll_to(
                    outside::GALLERY,
                    iced::widget::operation::AbsoluteOffset { x: 0.0, y: 0.0 },
                ));
            }
            Message::HoverOutside(person) => self.hover(person.map(Anchor::Outside), now),
            Message::OpenOutside(person) => {
                self.open_card(
                    Anchor::Outside(person),
                    document,
                    localizer,
                    &mut outcome,
                    now,
                );
            }
            Message::ShowOutside(person) => {
                self.show_outside(person, document, localizer, &mut outcome)
            }
            Message::OutsideMenu { person, position } => {
                self.background_menu = None;
                self.menu = Some(ContextMenu {
                    person,
                    position,
                    slot: None,
                });
                self.search.open = false;
                self.close_unpinned_card();
            }
            Message::OutsideScrolled(offset) => self.outside_offset = offset,
            Message::OutsideResized(size) => {
                self.outside_view = Some(size);
                if let Some(person) = self.reveal.take() {
                    outcome.then(self.reveal_outside(person, document.tree()));
                }
            }
            Message::CloseMenu => {
                self.menu = None;
                self.background_menu = None;
            }
            Message::AddParent(child) => {
                self.open_parent_form(child, None, document, localizer, &mut outcome)
            }
            Message::AddParentAt { child, slot } => {
                // The sex that takes this slot.
                let sex = match slot {
                    ParentSlot::First => Sex::Male,
                    ParentSlot::Second => Sex::Female,
                };
                self.open_parent_form(child, Some(sex), document, localizer, &mut outcome)
            }
            Message::AddChild(parent) => {
                self.open_child_form(parent, document, localizer, &mut outcome)
            }
            Message::OtherParent(other) => {
                if let Some(form) = &mut self.form
                    && let FormPurpose::Child(parent) = form.purpose
                {
                    let tree = document.tree();
                    let before = father_last_name(tree, parent, form.other_parent);
                    // The last name follows the father while it is the one
                    // given by default, not one typed by the user.
                    if form.editor.editing() != Some(Field::LastName)
                        && form.draft.record().person.last_name == before
                    {
                        let after = father_last_name(tree, parent, other);
                        form.draft.set_last_name(after.to_owned());
                    }
                    form.other_parent = other;
                    form.error = None;
                }
            }
            Message::Delete(person) => {
                self.menu = None;
                self.close_card(document, localizer, &mut outcome);
                match persons_to_delete(document.tree(), person) {
                    Ok(persons) => {
                        self.delete = Some(DeleteDialog {
                            person,
                            count: persons.len(),
                        });
                    }
                    Err(error) => outcome
                        .notices
                        .push(Notice::Error(errors::edit(localizer, &error))),
                }
            }
            Message::ConfirmDelete => {
                if let Some(dialog) = self.delete.take() {
                    let planned = plan_delete(document.tree(), dialog.person);
                    if self.execute(planned, document, localizer, &mut outcome) {
                        // Counted on what was done: the tree may have changed
                        // since the dialog opened.
                        let count = outcome.applied.last().map_or(0, |applied| {
                            applied
                                .operations
                                .iter()
                                .filter(|operation| matches!(operation, Operation::RemovePerson(_)))
                                .count()
                        });
                        outcome.notices.push(Notice::Info(
                            localizer
                                .format(msg::NOTIFY_PERSONS_DELETED, &[("count", count.into())]),
                        ));
                    }
                }
            }
            Message::CloseDialog => {
                self.form = None;
                self.delete = None;
                self.picture_target = self.picture_target.filter(|t| *t != PictureTarget::Form);
            }
            Message::Editor(EditorMessage::ShowPerson(person)) => {
                // Names are links in the full card only, never in a form.
                if self.form.is_none() {
                    return self.update(Message::Select(person), document, localizer);
                }
            }
            Message::Editor(message) => {
                self.editor_message(message, document, localizer, &mut outcome)
            }
            Message::SaveForm => self.save_form(document, localizer, &mut outcome),
            Message::CopySearch(query) => {
                if let Some(form) = &mut self.form {
                    form.copy.search(query, &self.index);
                }
            }
            Message::CopyPerson(person) => {
                if let Some(form) = &self.form {
                    let (purpose, other) = (form.purpose, form.other_parent);
                    let planned = document.with_ids(|tree, ids| match purpose {
                        FormPurpose::Parent(child) => plan_link_parent(tree, ids, child, person),
                        FormPurpose::Child(parent) => {
                            plan_link_child(tree, ids, parent, other, person)
                        }
                        // These forms offer no copy: an outside person is
                        // linked to nobody, an existing spouse is chosen in
                        // the search of the marriage.
                        FormPurpose::Outside
                        | FormPurpose::Spouse { .. }
                        | FormPurpose::Associate { .. } => Err(EditError::SamePerson),
                    });
                    let notice = match purpose {
                        FormPurpose::Parent(_) => msg::NOTIFY_PARENT_COPIED,
                        FormPurpose::Child(_)
                        | FormPurpose::Outside
                        | FormPurpose::Spouse { .. }
                        | FormPurpose::Associate { .. } => msg::NOTIFY_CHILD_COPIED,
                    };
                    match planned {
                        Ok(command) => {
                            if self.execute(Ok(command), document, localizer, &mut outcome) {
                                self.form = None;
                                outcome.notices.push(Notice::Info(localizer.text(notice)));
                            }
                        }
                        Err(error) => {
                            if let Some(form) = &mut self.form {
                                form.error = Some(errors::edit(localizer, &error));
                            }
                        }
                    }
                }
            }
            Message::Merge { kept, other } => {
                self.commit_editor(document, localizer, &mut outcome);
                let planned = plan_merge(document.tree(), kept, other);
                if self.execute(planned, document, localizer, &mut outcome) {
                    outcome
                        .notices
                        .push(Notice::Info(localizer.text(msg::NOTIFY_MERGED)));
                }
            }
            Message::Distinct(a, b) => {
                self.commit_editor(document, localizer, &mut outcome);
                match plan_mark_distinct(document.tree(), a, b) {
                    Ok(Some(command)) => {
                        self.execute(Ok(command), document, localizer, &mut outcome);
                    }
                    Ok(None) => {}
                    Err(error) => outcome
                        .notices
                        .push(Notice::Error(errors::edit(localizer, &error))),
                }
            }
            Message::DismissImportWarning(id) => {
                self.commit_editor(document, localizer, &mut outcome);
                if let Some(command) = plan_dismiss(document.tree(), id) {
                    self.execute(Ok(command), document, localizer, &mut outcome);
                }
            }
            Message::FocusChecked { field, focused } => {
                if !focused && self.active_editor_field() == Some(field) {
                    self.commit_editor(document, localizer, &mut outcome);
                }
            }
            Message::PictureChosen(path) => {
                let Some(path) = path else {
                    self.picture_target = None;
                    return outcome;
                };
                let dir = self.pictures_dir.clone();
                outcome.then(Task::perform(
                    background::run(move || pictures::import_picture(&dir, &path)),
                    |result| Message::PictureImported(result.map_err(Arc::new)),
                ));
            }
            Message::PictureImported(result) => {
                let target = self.picture_target.take();
                match result {
                    Ok(picture) => {
                        let change = Change::Picture(Some(picture));
                        match target {
                            Some(PictureTarget::Person(person)) => {
                                self.edit_person(
                                    person,
                                    vec![change],
                                    document,
                                    localizer,
                                    &mut outcome,
                                );
                            }
                            Some(PictureTarget::Form) => {
                                let output = EditorOutput {
                                    changes: vec![change],
                                    ..EditorOutput::default()
                                };
                                self.apply_form_output(output, document, localizer, &mut outcome);
                            }
                            None => {}
                        }
                    }
                    Err(error) => {
                        let error = errors::describe(localizer, &error);
                        outcome.notices.push(Notice::Error(
                            localizer
                                .format(msg::NOTIFY_PICTURE_FAILED, &[("error", error.into())]),
                        ));
                    }
                }
            }
        }
        self.prepare_labels(document.tree(), localizer);
        outcome
    }

    /// Moves the highlighted entry of the open list: copy search results,
    /// place suggestions, then search results. Returns `false` when no list
    /// is open.
    pub fn move_highlight(&mut self, direction: Direction, tree: &FamilyTree) -> bool {
        let down = match direction {
            Direction::Up => false,
            Direction::Down => true,
            Direction::Left | Direction::Right => return false,
        };
        if let Some(form) = &mut self.form {
            let lookup = Lookup {
                tree,
                draft: Some(&form.draft),
                names: &self.index,
            };
            if form
                .editor
                .move_highlight(down, form.draft.record(), lookup)
            {
                return true;
            }
            return form.copy.move_highlight(down);
        }
        if let Some(card) = &mut self.card {
            let lookup = Lookup {
                tree,
                draft: None,
                names: &self.index,
            };
            if card.editor.move_highlight(down, &card.record, lookup) {
                return true;
            }
        }
        self.search.move_highlight(down)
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
        self.close_unpinned_card();
        self.prepare_labels(tree, localizer);
    }

    /// Closes the innermost open element: the context menu, a dialog, the
    /// search results, then the full card. `closed` tells whether something
    /// was closed.
    pub fn escape(&mut self, document: &mut Document, localizer: &Localizer) -> (bool, Outcome) {
        let mut outcome = Outcome::default();
        if self.menu.take().is_some() || self.background_menu.take().is_some() {
            return (true, outcome);
        }
        if self.delete.take().is_some() {
            return (true, outcome);
        }
        // The search of a person to add to an event closes first.
        if let Some(form) = &mut self.form
            && form.editor.close_person_search()
        {
            return (true, outcome);
        }
        if self.form.take().is_some() {
            self.picture_target = self.picture_target.filter(|t| *t != PictureTarget::Form);
            return (true, outcome);
        }
        if self.search.open {
            self.search.open = false;
            return (true, outcome);
        }
        if let Some(card) = &mut self.card
            && card.editor.close_person_search()
        {
            return (true, outcome);
        }
        if let Some(anchor) = self.card.as_ref().map(|card| card.anchor) {
            self.close_card(document, localizer, &mut outcome);
            self.dismissed = Some(anchor);
            return (true, outcome);
        }
        (false, outcome)
    }

    /// Checks, after a pointer press anywhere, whether the field being typed
    /// lost the focus; a press inside the full card keeps it open.
    pub fn pointer_pressed(&mut self) -> Task<Message> {
        if let Some(card) = &mut self.card
            && card.pointer_inside
        {
            card.pinned = true;
        }
        let on_result = |field, focused| Message::FocusChecked { field, focused };
        match (&self.form, &self.card) {
            (Some(form), _) => form.editor.focus_check(on_result),
            (None, Some(card)) => card.editor.focus_check(on_result),
            (None, None) => Task::none(),
        }
    }

    /// Whether [`step_typing`](Self::step_typing) would find a step; `None`
    /// when the undo or redo is for the tree.
    pub fn can_step_typing(&self, redo: bool) -> Option<bool> {
        match (&self.form, &self.card) {
            (Some(form), _) => form.editor.can_step_typing(redo),
            (None, Some(card)) => card.editor.can_step_typing(redo),
            (None, None) => None,
        }
    }

    /// Undoes a step of the typing in the field being typed in the open
    /// person form or full card, or redoes one with `redo`. The task puts the
    /// cursor back where the step was.
    pub fn step_typing(&mut self, redo: bool, document: &Document) -> (TypingStep, Task<Message>) {
        let step = match (&mut self.form, &mut self.card) {
            (Some(form), _) => {
                let lookup = Lookup {
                    tree: document.tree(),
                    draft: Some(&form.draft),
                    names: &self.index,
                };
                form.editor.step_typing(redo, form.draft.record(), lookup)
            }
            (None, Some(card)) => {
                let lookup = Lookup {
                    tree: document.tree(),
                    draft: None,
                    names: &self.index,
                };
                card.editor.step_typing(redo, &card.record, lookup)
            }
            (None, None) => TypingStep::Tree,
        };
        let task = match &step {
            TypingStep::Done(Some((input, index))) => {
                // Focusing an input puts its cursor at the end.
                iced::widget::operation::focus(input.clone()).chain(
                    iced::widget::operation::move_cursor_to(input.clone(), *index),
                )
            }
            _ => Task::none(),
        };
        (step, task)
    }

    /// Saves the field being typed, for example before the focus moves.
    pub fn commit_pending(&mut self, document: &mut Document, localizer: &Localizer) -> Outcome {
        let mut outcome = Outcome::default();
        self.commit_editor(document, localizer, &mut outcome);
        outcome
    }

    /// Follows changes of the tree (edits, undo and redo).
    pub fn tree_changed(
        &mut self,
        tree: &FamilyTree,
        operations: &[Operation],
        localizer: &Localizer,
    ) {
        self.index.apply(operations);
        // Cards growing taller for their first names change the layout.
        let heights_changed = self.labels.heights_changed(operations);
        self.labels.invalidate(operations);
        if !operations.is_empty() {
            // Names, dates, sexes and marks are drawn in the cached cells.
            self.fan_cache.clear();
        }
        self.warnings.apply(tree, operations);
        self.duplicates.apply(tree, operations);
        self.completeness.apply(tree, operations);
        // A new root person changes every Sosa number, and who is in the
        // family tree is decided from them.
        let rerooted = operations
            .iter()
            .any(|operation| matches!(operation, Operation::SetRoot { .. }));
        let structure_changed = rerooted
            || operations.iter().any(|operation| {
                matches!(
                    operation,
                    Operation::InsertPerson(_)
                        | Operation::RemovePerson(_)
                        | Operation::InsertFamily(_)
                        | Operation::RemoveFamily(_)
                        | Operation::SetFamilyParent { .. }
                        | Operation::SetChildFamily { .. }
                )
            });
        if rerooted {
            // Its numbers no longer mean the same: the card closes (fields
            // being typed are saved before the root person changes).
            self.card = None;
            self.delete = None;
        }
        if structure_changed {
            self.membership = Membership::new(tree);
            if let Some(form) = &self.form
                && form
                    .purpose
                    .person()
                    .is_some_and(|person| tree.person(person).is_none())
            {
                self.form = None;
            }
            let person = self.selection.person;
            // A person who left the family tree (an undone link) is no
            // longer shown there either; a new root person is selected.
            let removed =
                rerooted || tree.person(person).is_none() || !self.membership.in_tree(person);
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
            self.update_history(tree);
            self.relayout(tree);
            if removed {
                self.animation = None;
                self.camera = Camera::new(self.selected_center(), self.camera.zoom());
            }
        } else if heights_changed && self.mode == ViewMode::Tree {
            self.relayout(tree);
        }
        if let Some(card) = &mut self.card {
            match PersonRecord::of(tree, card.person) {
                Some(record) => {
                    card.editor.refresh(&record);
                    card.editor.refresh_parents(&tree.parents(card.person));
                    card.record = record;
                }
                None => self.card = None,
            }
        }
        if let Some(menu) = &self.menu
            && tree.person(menu.person).is_none()
        {
            self.menu = None;
        }
        self.prepare_labels(tree, localizer);
    }

    /// Whether the tick "Is alive" is shown for `record`: until a death is
    /// recorded and, unless the settings always show it, while the person is
    /// not too old for it. One already ticked can still be unticked. What is
    /// typed in `editor` counts before it is saved.
    fn offers_alive(&self, record: &PersonRecord, editor: &Editor) -> bool {
        let too_old = || {
            let birth = editor.typed_date(record, EventRef::Birth);
            too_old_to_be_alive(&birth, self.warnings.checks().today)
        };
        !editor.has_death(record)
            && (record.person.alive || !self.display.hide_alive_when_too_old || !too_old())
    }

    /// Checks the data warnings again, with other kinds turned on, other
    /// parent ages or on another day.
    pub fn set_warning_checks(&mut self, tree: &FamilyTree, checks: WarningChecks) {
        if checks != self.warnings.checks() {
            self.warnings.set_checks(tree, checks);
            // The warning badges are drawn in the cached cells.
            self.fan_cache.clear();
        }
    }

    /// Marks complete the cards that meet `checks`.
    pub fn set_completeness_checks(&mut self, tree: &FamilyTree, checks: CompletenessChecks) {
        if checks != self.completeness.checks() {
            self.completeness.set_checks(tree, checks);
            // The check marks of complete cards are drawn in the cached cells.
            self.fan_cache.clear();
        }
    }

    /// Shows on the cards what `display` asks. The texts of the summary
    /// cards are prepared again when their first names change.
    pub fn set_card_display(
        &mut self,
        tree: &FamilyTree,
        localizer: &Localizer,
        display: CardDisplay,
    ) {
        self.display = display;
        if self.labels.set_display(display) && self.mode == ViewMode::Tree {
            self.relayout(tree);
        }
        self.prepare_labels(tree, localizer);
    }

    /// The places of the cards of `persons` in the outside persons gallery,
    /// `width` wide, once their texts are prepared.
    fn gallery_grid(&self, width: f32, persons: &[PersonId]) -> gallery::Grid {
        let heights = persons
            .iter()
            .map(|person| self.labels.prepared_height(*person))
            .collect();
        gallery::Grid::new(width, heights)
    }

    /// Builds the layout again, the full card staying on its person.
    fn relayout(&mut self, tree: &FamilyTree) {
        let card_sosa = self.card.as_ref().and_then(|card| {
            self.chart()
                .and_then(|chart| chart.sosa(card.anchor.node()?))
                .cloned()
        });
        self.rebuild(tree);
        self.reattach_card(card_sosa);
    }

    /// Texts depend on the language.
    pub fn language_changed(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        self.labels.clear();
        self.fan_cache.clear();
        self.prepare_labels(tree, localizer);
    }

    /// Selects a person, remembering the person selected until then for the
    /// Previous person button.
    fn select(
        &mut self,
        selection: Selection,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
        now: Instant,
    ) {
        if selection.person != self.selection.person {
            if self.history.len() == HISTORY_SIZE {
                self.history.remove(0);
            }
            self.history.push(self.selection.clone());
        }
        self.show(selection, document, localizer, outcome, now);
    }

    /// Makes `selection` the selected person, leaving the history as it is.
    fn show(
        &mut self,
        selection: Selection,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
        now: Instant,
    ) {
        self.close_card(document, localizer, outcome);
        self.menu = None;
        self.settle(now);
        // Where the person is drawn now, to continue from there.
        let shown_at = self.chart().and_then(|chart| {
            chart.center(chart.node_on_line(selection.person, selection.sosa.as_ref())?)
        });
        self.selection = selection;
        self.rebuild(document.tree());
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

    /// Keeps in the history the persons still in the family tree, with the
    /// line used to reach them when it still leads to them, never the same
    /// person twice in a row nor the selected person last.
    fn update_history(&mut self, tree: &FamilyTree) {
        let membership = &self.membership;
        self.history
            .retain(|selection| membership.in_tree(selection.person));
        for selection in &mut self.history {
            if selection
                .sosa
                .as_ref()
                .is_none_or(|sosa| sosa.resolve(tree) != Some(selection.person))
            {
                selection.sosa = smallest_number(tree, selection.person);
            }
        }
        self.history.dedup_by_key(|selection| selection.person);
        if self
            .history
            .last()
            .is_some_and(|last| last.person == self.selection.person)
        {
            self.history.pop();
        }
    }

    fn rebuild(&mut self, tree: &FamilyTree) {
        let request = TreeViewRequest {
            max_generations: self.settings.max_generations(),
            show_close_relatives: self.settings.show_close_relatives(),
            ..TreeViewRequest::new(self.selection.person, self.selection.sosa.clone())
        };
        // Only the active view is laid out.
        self.layout = None;
        self.fan = None;
        self.fan_cache.clear();
        match self.mode {
            ViewMode::Tree => {
                self.layout =
                    TreeLayout::build_with_heights(tree, &request, layout_config(), |person| {
                        self.labels.card_height(tree, person)
                    });
            }
            ViewMode::Fan => self.fan = FanLayout::build(tree, &request, FanChartConfig::default()),
        }
        if self.chart().is_none() {
            tracing::error!(person = %self.selection.person, "the selected person cannot be laid out");
        }
        self.revision += 1;
        // The nodes are numbered again; the outside persons gallery keeps
        // its own.
        if self.hovered.is_some_and(|anchor| anchor.node().is_some()) {
            self.hovered = None;
            self.hovered_since = None;
        }
        if self.dismissed.is_some_and(|anchor| anchor.node().is_some()) {
            self.dismissed = None;
        }
    }

    /// Keeps the full card on its person after the layout was rebuilt: at
    /// the occurrence with the same Sosa number if there is one.
    fn reattach_card(&mut self, sosa: Option<Sosa>) {
        let Some(person) = self
            .card
            .as_ref()
            .filter(|card| card.anchor.node().is_some())
            .map(|card| card.person)
        else {
            return;
        };
        let node = self
            .chart()
            .and_then(|chart| chart.node_on_line(person, sosa.as_ref()));
        match (node, &mut self.card) {
            (Some(node), Some(card)) => card.anchor = Anchor::Node(node),
            _ => self.card = None,
        }
    }

    /// Centre of the selected person's card, in layout units.
    fn selected_center(&self) -> Point {
        self.chart()
            .and_then(|chart| chart.center(chart.selected()))
            .unwrap_or(Point::ORIGIN)
    }

    /// The camera when a view is shown: the selected person's card at full
    /// size, or the first generations of the fan.
    fn opening_camera(&self) -> Camera {
        match (&self.fan, self.viewport) {
            (Some(fan), Some(viewport)) if self.mode == ViewMode::Fan => {
                let generations = fan.rings().min(FAN_OPENING_GENERATIONS);
                let (_, radius) = fan.config().ring(generations);
                let disc = Rect::new(-radius, -radius, 2.0 * radius, 2.0 * radius);
                Camera::fit(disc, layout_size(viewport), FIT_INSETS)
            }
            _ => Camera::new(self.selected_center(), 1.0),
        }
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

    fn hover(&mut self, anchor: Option<Anchor>, now: Instant) {
        if self.hovered != anchor {
            self.hovered = anchor;
            self.hovered_since = anchor.map(|_| now);
            if self.dismissed != anchor {
                self.dismissed = None;
            }
        }
        self.refresh_card_timer(now);
    }

    /// Starts or cancels the closing delay of the full card.
    fn refresh_card_timer(&mut self, now: Instant) {
        let hovered = self.hovered;
        if let Some(card) = &mut self.card {
            let kept = card.pinned || card.pointer_inside || hovered == Some(card.anchor);
            card.left_at = match (kept, card.left_at) {
                (true, _) => None,
                (false, Some(since)) => Some(since),
                (false, None) => Some(now),
            };
        }
    }

    fn hover_tick(&mut self, tree: &FamilyTree, now: Instant) {
        if self.has_dialog() || self.menu.is_some() {
            return;
        }
        if let Some(card) = &self.card
            && !card.pinned
            && let Some(left_at) = card.left_at
            && now.saturating_duration_since(left_at) >= CLOSE_DELAY
        {
            self.card = None;
        }
        let Some(anchor) = self.hovered else {
            return;
        };
        let waited = self
            .hovered_since
            .is_some_and(|since| now.saturating_duration_since(since) >= HOVER_DELAY);
        let already_open = self.card.as_ref().is_some_and(|card| card.anchor == anchor);
        if !waited || already_open || self.dismissed == Some(anchor) {
            return;
        }
        // Another card stays open while the pointer is inside it or while it
        // is being edited.
        if self
            .card
            .as_ref()
            .is_some_and(|card| card.pointer_inside || card.pinned)
        {
            return;
        }
        self.show_card(anchor, tree, now);
    }

    /// Opens the full card of `anchor` at once (a click), unless it is open.
    /// Either way it stays open until a click outside it.
    fn open_card(
        &mut self,
        anchor: Anchor,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
        now: Instant,
    ) {
        if self.has_dialog() {
            return;
        }
        if self.card.as_ref().map(|card| card.anchor) != Some(anchor) {
            self.close_card(document, localizer, outcome);
            self.dismissed = None;
            self.show_card(anchor, document.tree(), now);
        }
        if let Some(card) = &mut self.card
            && card.anchor == anchor
        {
            card.pinned = true;
            card.left_at = None;
        }
    }

    /// Opens the full card of `anchor`, replacing the one open, if any.
    fn show_card(&mut self, anchor: Anchor, tree: &FamilyTree, now: Instant) {
        let person = match anchor {
            Anchor::Node(node) => self.chart().and_then(|chart| chart.person(node)),
            Anchor::Outside(person) => Some(person),
        };
        let Some(person) = person else {
            return;
        };
        let Some(record) = PersonRecord::of(tree, person) else {
            return;
        };
        self.card = Some(FullCard {
            anchor,
            person,
            editor: Editor::new(&record),
            record,
            pointer_inside: false,
            left_at: None,
            pinned: false,
        });
        self.refresh_card_timer(now);
    }

    /// Opens the full card of an outside person from a link or a form: it
    /// stays open, beside their card scrolled into view (listed again if
    /// the search left them out).
    fn show_outside(
        &mut self,
        person: PersonId,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        if let Some(card) = &mut self.card
            && card.anchor == Anchor::Outside(person)
        {
            card.pinned = true;
            return;
        }
        self.close_card(document, localizer, outcome);
        let tree = document.tree();
        let Some(record) = PersonRecord::of(tree, person) else {
            return;
        };
        if !self.outside_persons(tree).contains(&person) {
            self.outside_query.clear();
            self.prepare_labels(tree, localizer);
        }
        self.card = Some(FullCard {
            anchor: Anchor::Outside(person),
            person,
            editor: Editor::new(&record),
            record,
            pointer_inside: false,
            left_at: None,
            pinned: true,
        });
        if self.outside_view.is_some() {
            outcome.then(self.reveal_outside(person, tree));
        } else {
            // The gallery was never drawn: its size is not known yet.
            self.reveal = Some(person);
        }
    }

    /// Scrolls the outside persons gallery so that the card of `person` is
    /// in view.
    fn reveal_outside(&mut self, person: PersonId, tree: &FamilyTree) -> Task<Message> {
        let listed = self.outside_persons(tree);
        let (Some(index), Some(view)) = (
            listed.iter().position(|other| *other == person),
            self.outside_view,
        ) else {
            return Task::none();
        };
        let card = self.gallery_grid(view.width, &listed).card(index);
        // In view: under the floating search field, above the bottom.
        if card.y >= self.outside_offset + view::SEARCH_REACH
            && card.y + card.height <= self.outside_offset + view.height
        {
            return Task::none();
        }
        // Its row where the first row is when the gallery is not scrolled.
        self.outside_offset = card.y - gallery::TOP;
        iced::widget::operation::scroll_to(
            outside::GALLERY,
            iced::widget::operation::AbsoluteOffset {
                x: 0.0,
                y: self.outside_offset,
            },
        )
    }

    /// Closes the full card, saving the field being typed. Its delay starts
    /// again for the card under the pointer, which the canvas does not report
    /// again while it stays there.
    fn close_card(
        &mut self,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        if let Some(mut card) = self.card.take() {
            let lookup = Lookup {
                tree: document.tree(),
                draft: None,
                names: &self.index,
            };
            let (change, errors) = card.editor.finish(&card.record, lookup);
            for error in errors {
                outcome.notices.push(Notice::Error(localizer.format(
                    msg::NOTIFY_DATE_NOT_SAVED,
                    &[("error", date_error(localizer, error).into())],
                )));
            }
            if let Some(change) = change {
                self.edit_person(card.person, vec![change], document, localizer, outcome);
            }
        }
        self.hovered_since = self.hovered.map(|_| Instant::now());
    }

    /// Closes the full card unless it is being edited.
    fn close_unpinned_card(&mut self) {
        if self.card.as_ref().is_some_and(|card| !card.pinned) {
            self.card = None;
            self.hovered_since = self.hovered.map(|_| Instant::now());
        }
    }

    /// Opens the form adding a parent to `child`, with `sex` chosen, else
    /// the opposite of the other parent's.
    fn open_parent_form(
        &mut self,
        child: PersonId,
        sex: Option<Sex>,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        self.menu = None;
        self.search.open = false;
        self.close_card(document, localizer, outcome);
        let tree = document.tree();
        if tree.person(child).is_none() {
            return;
        }
        if tree.parents(child).is_full() {
            outcome
                .notices
                .push(Notice::Info(localizer.text(msg::NOTIFY_BOTH_PARENTS)));
            return;
        }
        let sex = sex.unwrap_or_else(|| suggested_parent_sex(tree, child));
        self.open_form(FormPurpose::Parent(child), None, sex, document, outcome);
    }

    /// Opens the form adding a child to `parent`; their other parent is the
    /// parent's only partner, if they have one.
    fn open_child_form(
        &mut self,
        parent: PersonId,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        self.menu = None;
        self.search.open = false;
        self.close_card(document, localizer, outcome);
        let tree = document.tree();
        if tree.person(parent).is_none() {
            return;
        }
        let partners = tree.partners(parent);
        let other = match partners.as_slice() {
            [only] => Some(*only),
            _ => None,
        };
        self.open_form(
            FormPurpose::Child(parent),
            other,
            Sex::Unknown,
            document,
            outcome,
        );
    }

    /// Opens the form of a new spouse of `person`, the partner of their
    /// marriage `marriage`. The full card stays open under the form, so
    /// that the user is back on it once the form is saved or cancelled.
    fn open_spouse_form(
        &mut self,
        person: PersonId,
        marriage: EventId,
        document: &mut Document,
        outcome: &mut Outcome,
    ) {
        self.menu = None;
        self.search.open = false;
        let Some(sex) = document.tree().person(person).map(|person| person.sex) else {
            return;
        };
        self.open_form(
            FormPurpose::Spouse { person, marriage },
            None,
            sex.opposite(),
            document,
            outcome,
        );
    }

    fn open_form(
        &mut self,
        purpose: FormPurpose,
        other_parent: Option<PersonId>,
        sex: Sex,
        document: &mut Document,
        outcome: &mut Outcome,
    ) {
        let partners = purpose.partners(document.tree());
        let mut draft = PersonDraft::new(document.new_person_id(), sex).with_partners(partners);
        match purpose {
            FormPurpose::Child(parent) => draft
                .set_last_name(father_last_name(document.tree(), parent, other_parent).to_owned()),
            FormPurpose::Parent(child) => {
                draft.set_last_name(parent_last_name(document.tree(), child, sex).to_owned());
            }
            _ => {}
        }
        self.form = Some(PersonForm {
            purpose,
            other_parent,
            editor: Editor::new(draft.record()),
            draft,
            copy: PersonSearch::default(),
            error: None,
        });
        outcome.then(iced::widget::operation::focus(Field::LastName.id()));
    }

    fn save_form(&mut self, document: &mut Document, localizer: &Localizer, outcome: &mut Outcome) {
        if let Some(form) = &mut self.form {
            form.error = None;
        }
        self.commit_editor(document, localizer, outcome);
        let Some(form) = &mut self.form else {
            return;
        };
        if form.error.is_some() {
            // The field typed last could not be applied: the form says why.
            return;
        }
        if form.editor.has_rejected_dates() {
            // An invalid date is still in its field.
            form.error = Some(localizer.text(msg::PARENT_FORM_FIX_ERRORS));
            return;
        }
        let (purpose, other, draft) = (form.purpose, form.other_parent, &form.draft);
        let added = draft.record().person.id;
        let planned = document.with_ids(|tree, ids| match purpose {
            FormPurpose::Parent(child) => plan_add_parent(tree, ids, child, draft),
            FormPurpose::Child(parent) => plan_add_child(tree, ids, parent, other, draft),
            FormPurpose::Outside => plan_add_outside_person(tree, draft),
            FormPurpose::Spouse { person, marriage } => {
                plan_add_spouse(tree, person, marriage, draft)
            }
            FormPurpose::Associate { person, event } => {
                plan_add_associate(tree, ids, person, event, draft)
            }
        });
        let notice = match purpose {
            FormPurpose::Parent(_) => msg::NOTIFY_PARENT_ADDED,
            FormPurpose::Child(_) => msg::NOTIFY_CHILD_ADDED,
            FormPurpose::Outside | FormPurpose::Associate { .. } => msg::NOTIFY_OUTSIDE_ADDED,
            FormPurpose::Spouse { .. } => msg::NOTIFY_SPOUSE_ADDED,
        };
        match planned {
            Ok(command) => {
                if self.execute(Ok(command), document, localizer, outcome) {
                    self.form = None;
                    outcome.notices.push(Notice::Info(localizer.text(notice)));
                    if purpose == FormPurpose::Outside {
                        self.show_outside(added, document, localizer, outcome);
                    }
                }
            }
            Err(error) => form.error = Some(errors::edit(localizer, &error)),
        }
    }

    /// The field being typed in the open editor.
    fn active_editor_field(&self) -> Option<Field> {
        match (&self.form, &self.card) {
            (Some(form), _) => form.editor.editing(),
            (None, Some(card)) => card.editor.editing(),
            (None, None) => None,
        }
    }

    fn editor_message(
        &mut self,
        message: EditorMessage,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        if let Some(form) = &mut self.form {
            let lookup = Lookup {
                tree: document.tree(),
                draft: Some(&form.draft),
                names: &self.index,
            };
            let output = form.editor.update(message, form.draft.record(), lookup);
            self.apply_form_output(output, document, localizer, outcome);
        } else if let Some(card) = &mut self.card {
            card.pinned = true;
            card.left_at = None;
            let lookup = Lookup {
                tree: document.tree(),
                draft: None,
                names: &self.index,
            };
            let output = card.editor.update(message, &card.record, lookup);
            let person = card.person;
            if output.choose_picture {
                self.picture_target = Some(PictureTarget::Person(person));
                outcome.then(choose_picture(localizer));
            }
            outcome.then(output.task());
            self.edit_person(person, output.changes, document, localizer, outcome);
            if let Some(marriage) = output.new_partner {
                self.open_spouse_form(person, marriage, document, outcome);
            }
            if let Some(event) = output.new_associate {
                self.menu = None;
                self.search.open = false;
                self.open_form(
                    FormPurpose::Associate { person, event },
                    None,
                    Sex::Unknown,
                    document,
                    outcome,
                );
            }
            if let Some(change) = output.parent_change {
                let planned = document.with_ids(|tree, ids| match change {
                    ParentChange::Remove(parent) => plan_remove_parent(tree, ids, person, parent),
                    ParentChange::Replace { old, new } => {
                        plan_replace_parent(tree, ids, person, old, new)
                    }
                });
                self.execute(planned, document, localizer, outcome);
            }
        }
    }

    /// Saves the field being typed in the open editor.
    fn commit_editor(
        &mut self,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        if let Some(form) = &mut self.form {
            let lookup = Lookup {
                tree: document.tree(),
                draft: Some(&form.draft),
                names: &self.index,
            };
            let changes: Vec<Change> = form
                .editor
                .commit(form.draft.record(), lookup)
                .into_iter()
                .collect();
            let output = EditorOutput {
                changes,
                ..EditorOutput::default()
            };
            self.apply_form_output(output, document, localizer, outcome);
        } else if let Some(card) = &mut self.card {
            let lookup = Lookup {
                tree: document.tree(),
                draft: None,
                names: &self.index,
            };
            let changes: Vec<Change> = card
                .editor
                .commit(&card.record, lookup)
                .into_iter()
                .collect();
            let person = card.person;
            self.edit_person(person, changes, document, localizer, outcome);
        }
    }

    fn apply_form_output(
        &mut self,
        output: EditorOutput,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        let Some(form) = &mut self.form else {
            return;
        };
        if output.choose_picture {
            self.picture_target = Some(PictureTarget::Form);
            outcome.then(choose_picture(localizer));
        }
        outcome.then(output.task());
        for change in output.changes {
            let sex = match change {
                Change::Sex(sex) => Some(sex),
                _ => None,
            };
            let result = document.with_ids(|tree, ids| form.draft.apply(tree, ids, change));
            match result {
                Ok(effect) => {
                    form.error = None;
                    if let (Some(sex), FormPurpose::Parent(child)) = (sex, form.purpose) {
                        follow_parent_sex(&mut form.draft, document.tree(), child, sex);
                    }
                    if let Some(event) = effect.added_event {
                        outcome.then(iced::widget::operation::focus(
                            Field::Date(EventRef::Event(event)).id(),
                        ));
                    }
                }
                Err(error) => form.error = Some(errors::edit(localizer, &error)),
            }
        }
        form.editor.refresh(form.draft.record());
    }

    /// Applies changes to a person of the tree, each as one undoable action.
    fn edit_person(
        &mut self,
        person: PersonId,
        changes: Vec<Change>,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) {
        for change in changes {
            match document.edit(person, change) {
                Ok(Some((applied, effect))) => {
                    self.tree_changed(document.tree(), &applied.operations, localizer);
                    outcome.applied.push(applied);
                    if let Some(event) = effect.added_event {
                        outcome.then(iced::widget::operation::focus(
                            Field::Date(EventRef::Event(event)).id(),
                        ));
                    }
                }
                Ok(None) => {}
                Err(error) => outcome
                    .notices
                    .push(Notice::Error(errors::edit(localizer, &error))),
            }
        }
    }

    /// Executes a planned command. Returns whether it was applied.
    fn execute(
        &mut self,
        planned: Result<Command, EditError>,
        document: &mut Document,
        localizer: &Localizer,
        outcome: &mut Outcome,
    ) -> bool {
        // Outside persons given a parent or a child of the tree join it, and
        // leave the outside persons section.
        let outside_before = match self.section {
            Section::Outside => self.membership.outside_persons(document.tree()),
            Section::Tree => Vec::new(),
        };
        match planned.and_then(|command| document.execute(command).map_err(EditError::from)) {
            Ok(applied) => {
                self.tree_changed(document.tree(), &applied.operations, localizer);
                outcome.applied.push(applied);
                let joined: Vec<PersonId> = outside_before
                    .into_iter()
                    .filter(|person| self.membership.in_tree(*person))
                    .collect();
                if self
                    .card
                    .as_ref()
                    .is_some_and(|card| joined.contains(&card.person))
                {
                    self.close_card(document, localizer, outcome);
                }
                let notice = match joined.as_slice() {
                    [] => None,
                    [person] => {
                        let name = document.tree().person(*person).map_or_else(
                            || localizer.text(msg::UNKNOWN),
                            |person| localizer.person_name(person),
                        );
                        Some(localizer.format(msg::NOTIFY_JOINED_TREE, &[("name", name.into())]))
                    }
                    persons => Some(localizer.format(
                        msg::NOTIFY_JOINED_TREE_COUNT,
                        &[("count", persons.len().into())],
                    )),
                };
                outcome.notices.extend(notice.map(Notice::Info));
                true
            }
            Err(error) => {
                outcome
                    .notices
                    .push(Notice::Error(errors::edit(localizer, &error)));
                false
            }
        }
    }

    /// Prepares the texts of the cards in view: the summary cards of the
    /// tree view, or the cards of the outside persons listed by their
    /// section.
    fn prepare_labels(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        if self.section == Section::Outside {
            let persons = self.outside_persons(tree);
            self.labels
                .prepare(persons, tree, localizer, &self.pictures_dir);
            return;
        }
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
        self.labels
            .prepare(persons, tree, localizer, &self.pictures_dir);
    }
}

/// Opens the system's file dialog to choose a profile picture.
fn choose_picture(localizer: &Localizer) -> Task<Message> {
    let title = localizer.text(msg::PICTURE_DIALOG_TITLE);
    let filter = localizer.text(msg::PICTURE_DIALOG_FILTER);
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(&title)
                .add_filter(&filter, &["png", "jpg", "jpeg"])
                .pick_file()
                .await
                .map(|file| file.path().to_path_buf())
        },
        Message::PictureChosen,
    )
}

pub(super) fn layout_size(size: Size) -> geneiced_layout::Size {
    geneiced_layout::Size::new(size.width, size.height)
}

#[cfg(test)]
mod tests;
