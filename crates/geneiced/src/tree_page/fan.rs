//! Drawing of the fan chart, and the pointer interactions on it.
//!
//! The texts of the fan are rotated, and iced draws rotated canvas text by
//! turning its glyphs into paths, which is far too slow to do on every frame
//! for hundreds of cells. So cells and texts are drawn once, in layout
//! units, into caches, which [`FanPainter`] draws through a transformation
//! following the camera: panning and zooming only change the
//! transformation. Rings are cached by sectors, texts by cell, as they come
//! into view; texts are prepared within a time budget per frame, the others
//! on the next frames. Rings whose cells are thinner than a pixel on screen,
//! and texts too small to be read, are not drawn.
//!
//! [`FanCanvas`], stacked over the painter, handles the pointer and draws the
//! outline of the cell under it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;
use std::time::{Duration, Instant};

use geneiced_core::{
    CompletenessIndex, DuplicateIndex, EventKind, FamilyTree, PersonId, Sex, WarningIndex,
};
use geneiced_i18n::{Localizer, msg};
use geneiced_layout::fan_chart::polar;
use geneiced_layout::{Camera, Cell, FanHit, FanLayout, FanNode, LabelBox, NodeId, Rect};
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::Click;
use iced::advanced::mouse::click::Kind;
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::{Tree, Widget};
use iced::widget::canvas::{Action, Cache, Event, Frame, Geometry, Path, Program, Stroke, Text};
use iced::{
    Color, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Transformation,
    Vector, alignment, mouse, window,
};

use super::canvas::{
    draw_complete_check, draw_duplicate_badge, draw_pill, draw_warning_badge, zoom_message,
};
use super::labels::{BOLD, fit};
use super::{Message, layout_size};
use crate::click::PendingClick;
use crate::theme::{self, TreeColors};

/// Sizes of the fan chart texts and marks, in layout units.
mod metrics {
    pub const NAME_SIZE: f32 = 15.0;
    pub const FIRST_NAMES_SIZE: f32 = 14.0;
    pub const YEARS_SIZE: f32 = 12.0;
    /// The title of nobility, between the first names and the years.
    pub const TITLE_SIZE: f32 = 11.0;
    /// Thickness of the texts of a person with a title of nobility.
    pub const TITLED_THICKNESS: f32 =
        (NAME_SIZE + FIRST_NAMES_SIZE + TITLE_SIZE + YEARS_SIZE) * LINE_HEIGHT;
    /// The last name alone, in narrow cells: at most this size.
    pub const SMALL_NAME_MAX: f32 = 12.0;
    /// Below this size, a narrow cell gets no text.
    pub const SMALL_NAME_MIN: f32 = 4.0;
    /// Height of a text line, relative to its size (iced's default).
    pub const LINE_HEIGHT: f32 = 1.3;
    /// Lines between cells, in the canvas colour.
    pub const SEPARATOR: f32 = 2.0;
    pub const EMPTY_OUTLINE: f32 = 1.5;
    pub const SELECTED_RING: f32 = 4.0;
    pub const BADGE: f32 = 18.0;
    /// The check of a complete card.
    pub const CHECK: f32 = 13.0;
    pub const MARKER_WIDTH: f32 = 40.0;
    pub const MARKER_HEIGHT: f32 = 16.0;
    pub const MARKER_TEXT: f32 = 10.0;
    /// Space between the marks, and between them and the texts.
    pub const GAP: f32 = 4.0;
    /// Length of the straight segments drawing arcs.
    pub const ARC_STEP: f32 = 6.0;
}

/// Texts smaller than this on screen, in pixels, are not drawn.
const MIN_TEXT_PIXELS: f32 = 6.0;
/// Rings whose cells are narrower than this on screen, in pixels, are not
/// drawn.
const MIN_CELL_PIXELS: f32 = 0.75;
/// Rings are cached in at most this many sectors.
const SECTORS_PER_RING: u32 = 32;
/// Time spent preparing texts in one frame; the others wait for the next
/// frames.
const LABEL_BUDGET: Duration = Duration::from_millis(6);
/// Width of the outline of the cell under the pointer, in pixels.
const HOVER_OUTLINE: f32 = 3.0;

/// What the painter and the canvas both need.
#[derive(Debug, Clone, Copy)]
pub struct FanScene<'a> {
    pub layout: &'a FanLayout,
    pub tree: &'a FamilyTree,
    pub camera: Camera,
    pub localizer: &'a Localizer,
    pub warnings: &'a WarningIndex,
    pub duplicates: &'a DuplicateIndex,
    pub completeness: &'a CompletenessIndex,
    pub cache: &'a FanCache,
}

impl FanScene<'_> {
    fn sex(&self, person: PersonId) -> Sex {
        self.tree
            .person(person)
            .map_or(Sex::Unknown, |person| person.sex)
    }

    /// How the texts of a node are laid out, when they can be read at the
    /// current zoom.
    fn readable_plan(&self, node: &FanNode) -> Option<LabelPlan> {
        let config = self.layout.config();
        let mut label = node.cell.label(config);
        let tier = Tier::for_thickness(label.thickness)?;
        if tier.main_size() * self.camera.zoom() < MIN_TEXT_PIXELS {
            return None;
        }
        // A title of nobility is a line more: a taller box where the ring
        // allows it.
        let titled = self
            .tree
            .person(node.person)
            .is_some_and(|person| person.title().is_some());
        if tier == Tier::Full && titled {
            label = node.cell.label_at_least(config, metrics::TITLED_THICKNESS);
        }
        let marks = Marks::place(
            &label,
            tier,
            MarkFlags {
                warning: self.warnings.has_warnings(node.person),
                duplicate: self.duplicates.is_suspected(self.tree, node.person),
                complete: self.completeness.is_complete(node.person),
                repeated: !self.layout.occurrences(node.person).is_empty(),
            },
        );
        Some(LabelPlan { label, tier, marks })
    }

    /// Visible nodes of the rings whose texts can be read at the current
    /// zoom. All the cells of a ring have the same size, so rings are
    /// checked once.
    fn readable_nodes(&self, visible: Rect) -> impl Iterator<Item = (NodeId, &FanNode)> + '_ {
        let zoom = self.camera.zoom();
        let readable: Vec<bool> = (0..=self.layout.rings())
            .map(|generation| ring_readable(self.layout, generation, zoom))
            .collect();
        self.layout
            .nodes_in(visible)
            .filter_map(|id| Some((id, self.layout.node(id)?)))
            .filter(move |(_, node)| {
                readable
                    .get(node.generation as usize)
                    .copied()
                    .unwrap_or(false)
            })
    }
}

/// Whether the texts of a ring's cells can be read at `zoom`.
fn ring_readable(layout: &FanLayout, generation: u32, zoom: f32) -> bool {
    if !ring_drawn(layout, generation, zoom) {
        return false;
    }
    let config = layout.config();
    let share = 0.5_f64.powi(i32::try_from(generation).unwrap_or(i32::MAX));
    let label = Cell::sector(config, generation, 0.0, share).label(config);
    Tier::for_thickness(label.thickness)
        .is_some_and(|tier| tier.main_size() * zoom >= MIN_TEXT_PIXELS)
}

/// Whether the cells of a ring are wide enough on screen to be drawn.
fn ring_drawn(layout: &FanLayout, generation: u32, zoom: f32) -> bool {
    if generation == 0 {
        return true;
    }
    let (_, outer) = layout.config().ring(generation);
    let share = 0.5_f64.powi(i32::try_from(generation).unwrap_or(i32::MAX));
    let width = std::f64::consts::TAU * f64::from(outer) * share * f64::from(zoom);
    width >= f64::from(MIN_CELL_PIXELS)
}

/// How much text a cell can hold.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tier {
    /// Last name, first names and years, with the title of nobility
    /// when the cell is thick enough.
    Full,
    /// Last name and first names.
    Names,
    /// The last name alone, at this size.
    Name(f32),
}

impl Tier {
    fn for_thickness(thickness: f32) -> Option<Tier> {
        use metrics::{FIRST_NAMES_SIZE, LINE_HEIGHT, NAME_SIZE, YEARS_SIZE};
        if thickness >= (NAME_SIZE + FIRST_NAMES_SIZE + YEARS_SIZE) * LINE_HEIGHT {
            Some(Tier::Full)
        } else if thickness >= (NAME_SIZE + FIRST_NAMES_SIZE) * LINE_HEIGHT {
            Some(Tier::Names)
        } else {
            let size = (thickness / LINE_HEIGHT).min(metrics::SMALL_NAME_MAX);
            (size >= metrics::SMALL_NAME_MIN).then_some(Tier::Name(size))
        }
    }

    /// Size of the largest text.
    fn main_size(self) -> f32 {
        match self {
            Tier::Full | Tier::Names => metrics::NAME_SIZE,
            Tier::Name(size) => size,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MarkFlags {
    warning: bool,
    duplicate: bool,
    /// The person's card is complete.
    complete: bool,
    repeated: bool,
}

/// The warning and duplicate badges, the check of a complete card and the
/// repeated-node marker, stacked at the end of the texts, in the label box's
/// own coordinates.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Marks {
    /// Length kept for the marks at the end of the label box.
    strip: f32,
    warning: Option<Rect>,
    duplicate: Option<Rect>,
    complete: Option<Rect>,
    marker: Option<Rect>,
}

impl Marks {
    fn place(label: &LabelBox, tier: Tier, flags: MarkFlags) -> Marks {
        // Each mark present, as its width and height.
        let sizes = [
            flags.warning.then_some((metrics::BADGE, metrics::BADGE)),
            flags.duplicate.then_some((metrics::BADGE, metrics::BADGE)),
            flags.complete.then_some((metrics::CHECK, metrics::CHECK)),
            flags
                .repeated
                .then_some((metrics::MARKER_WIDTH, metrics::MARKER_HEIGHT)),
        ];
        let present = || sizes.iter().flatten();
        if matches!(tier, Tier::Name(_)) || present().next().is_none() {
            return Marks::default();
        }
        let width = present().map(|(width, _)| *width).fold(0.0, f32::max);
        let count = present().count() as f32;
        let height =
            present().map(|(_, height)| *height).sum::<f32>() + (count - 1.0) * metrics::GAP;
        if height > label.thickness || 2.0 * width > label.length {
            return Marks::default();
        }
        // Centred in the strip, from top to bottom.
        let left = label.length / 2.0 - width;
        let mut y = -height / 2.0;
        let mut next = |item_width: f32, item_height: f32| {
            let rect = Rect::new(
                left + (width - item_width) / 2.0,
                y,
                item_width,
                item_height,
            );
            y += item_height + metrics::GAP;
            rect
        };
        let warning = flags.warning.then(|| next(metrics::BADGE, metrics::BADGE));
        let duplicate = flags
            .duplicate
            .then(|| next(metrics::BADGE, metrics::BADGE));
        let complete = flags.complete.then(|| next(metrics::CHECK, metrics::CHECK));
        let marker = flags
            .repeated
            .then(|| next(metrics::MARKER_WIDTH, metrics::MARKER_HEIGHT));
        Marks {
            strip: width + metrics::GAP,
            warning,
            duplicate,
            complete,
            marker,
        }
    }
}

/// Where the texts and marks of a cell go.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LabelPlan {
    label: LabelBox,
    tier: Tier,
    marks: Marks,
}

/// Cached drawings of the fan, in layout units.
#[derive(Default)]
pub struct FanCache {
    inner: RefCell<Caches>,
}

#[derive(Default)]
struct Caches {
    /// Colours the drawings were made with.
    colors: Option<(Color, Color)>,
    /// Cells, by generation and sector.
    sectors: HashMap<(u32, u32), Cache>,
    /// Texts and marks, by node; `None` for cells without any.
    labels: HashMap<NodeId, Option<Cache>>,
}

impl fmt::Debug for FanCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let caches = self.inner.borrow();
        f.debug_struct("FanCache")
            .field("sectors", &caches.sectors.len())
            .field("labels", &caches.labels.len())
            .finish_non_exhaustive()
    }
}

impl FanCache {
    /// Forgets every drawing, for example when the layout, the tree or the
    /// language changed.
    pub fn clear(&mut self) {
        let caches = self.inner.get_mut();
        caches.sectors.clear();
        caches.labels.clear();
    }

    /// Whether some readable texts in view are not prepared yet.
    fn has_missing_labels(&self, scene: &FanScene<'_>, visible: Rect) -> bool {
        let caches = self.inner.borrow();
        scene.readable_nodes(visible).any(|(id, node)| {
            !caches.labels.contains_key(&id) && scene.readable_plan(node).is_some()
        })
    }

    /// The drawings of the cells and texts in view, preparing those missing.
    fn geometries(
        &self,
        scene: &FanScene<'_>,
        renderer: &Renderer,
        visible: Rect,
        colors: &TreeColors,
    ) -> Vec<Geometry> {
        let mut caches = self.inner.borrow_mut();
        let key = Some((colors.canvas, colors.text));
        if caches.colors != key {
            caches.sectors.clear();
            caches.labels.clear();
            caches.colors = key;
        }
        let layout = scene.layout;
        let zoom = scene.camera.zoom();
        let mut geometries = Vec::new();
        for generation in 0..=layout.rings() {
            if !ring_drawn(layout, generation, zoom) {
                // Further rings are even narrower.
                break;
            }
            let count = sectors_of(generation);
            for sector in 0..count {
                let turns =
                    f64::from(sector) / f64::from(count)..f64::from(sector + 1) / f64::from(count);
                let bounds = Cell::sector(layout.config(), generation, turns.start, turns.end)
                    .bounds()
                    .expanded(metrics::SELECTED_RING);
                if !bounds.intersects(&visible) {
                    continue;
                }
                let cache = caches.sectors.entry((generation, sector)).or_default();
                geometries.push(
                    cache.draw_with_bounds(renderer, rectangle(bounds), |frame| {
                        draw_sector(frame, scene, generation, turns, colors);
                    }),
                );
            }
        }

        let start = Instant::now();
        for (id, node) in scene.readable_nodes(visible) {
            let Some(plan) = scene.readable_plan(node) else {
                continue;
            };
            let cache = match caches.labels.entry(id) {
                Entry::Occupied(entry) => entry.into_mut(),
                // Left for the next frames once the budget is spent.
                Entry::Vacant(_) if start.elapsed() >= LABEL_BUDGET => continue,
                Entry::Vacant(entry) => {
                    let cache = Cache::new();
                    let drawn = draw_label_into(&cache, renderer, scene, id, &plan, colors);
                    entry.insert(drawn.then_some(cache))
                }
            };
            if let Some(cache) = cache {
                geometries.push(cache.draw_with_bounds(
                    renderer,
                    rectangle(label_bounds(&plan.label)),
                    |_| {},
                ));
            }
        }
        geometries
    }
}

/// Number of cached sectors of a ring: one per cell for the first rings.
fn sectors_of(generation: u32) -> u32 {
    if generation >= SECTORS_PER_RING.trailing_zeros() {
        SECTORS_PER_RING
    } else {
        1 << generation
    }
}

fn rectangle(rect: Rect) -> Rectangle {
    Rectangle::new(
        Point::new(rect.x, rect.y),
        Size::new(rect.width, rect.height),
    )
}

fn point(point: geneiced_layout::Point) -> Point {
    Point::new(point.x, point.y)
}

/// Bounding rectangle of a label box, with a margin for the marks.
fn label_bounds(label: &LabelBox) -> Rect {
    let (half_length, half_thickness) = (label.length / 2.0, label.thickness / 2.0);
    let corners = [
        (-half_length, -half_thickness),
        (half_length, -half_thickness),
        (-half_length, half_thickness),
        (half_length, half_thickness),
    ]
    .map(|(x, y)| label.to_layout(geneiced_layout::Point::new(x, y)));
    let mut bounds = Rect::spanning(corners[0], corners[3]);
    for corner in &corners[1..] {
        bounds = bounds.union(&Rect::new(corner.x, corner.y, 0.0, 0.0));
    }
    bounds.expanded(metrics::GAP)
}

/// The outline of a cell, with arcs drawn as short straight segments;
/// `map` turns layout points into frame positions.
fn cell_path(cell: &Cell, map: impl Fn(geneiced_layout::Point) -> Point) -> Path {
    Path::new(|builder| {
        let arc =
            |builder: &mut iced::widget::canvas::path::Builder, radius: f32, from: f64, to: f64| {
                let length = std::f64::consts::TAU * f64::from(radius) * (to - from).abs();
                let steps = (length / f64::from(metrics::ARC_STEP))
                    .ceil()
                    .clamp(1.0, 512.0) as u32;
                for step in 1..=steps {
                    let turn = from + (to - from) * f64::from(step) / f64::from(steps);
                    builder.line_to(map(polar(radius, turn)));
                }
            };
        if cell.inner_radius <= 0.0 {
            builder.move_to(map(polar(cell.outer_radius, cell.start)));
            arc(builder, cell.outer_radius, cell.start, cell.end);
        } else {
            builder.move_to(map(polar(cell.inner_radius, cell.start)));
            builder.line_to(map(polar(cell.outer_radius, cell.start)));
            arc(builder, cell.outer_radius, cell.start, cell.end);
            builder.line_to(map(polar(cell.inner_radius, cell.end)));
            arc(builder, cell.inner_radius, cell.end, cell.start);
        }
        builder.close();
    })
}

/// The cells of a ring sector: persons in their sex colour, empty cells as
/// faint outlines, the selected person ringed.
fn draw_sector(
    frame: &mut Frame,
    scene: &FanScene<'_>,
    generation: u32,
    turns: std::ops::Range<f64>,
    colors: &TreeColors,
) {
    let layout = scene.layout;
    let separator = Stroke::default()
        .with_color(colors.canvas)
        .with_width(metrics::SEPARATOR);
    for id in layout.nodes_in_sector(generation, turns.clone()) {
        let Some(node) = layout.node(id) else {
            continue;
        };
        let path = cell_path(&node.cell, point);
        frame.fill(&path, theme::fan_cell(colors, scene.sex(node.person)));
        frame.stroke(&path, separator);
        if id == layout.selected() {
            let ring = Path::circle(
                Point::ORIGIN,
                node.cell.outer_radius - metrics::SELECTED_RING,
            );
            frame.stroke(
                &ring,
                Stroke::default()
                    .with_color(colors.selected)
                    .with_width(metrics::SELECTED_RING),
            );
        }
    }
    let outline = Stroke::default()
        .with_color(Color {
            a: 0.6,
            ..colors.line
        })
        .with_width(metrics::EMPTY_OUTLINE);
    for index in layout.empty_in_sector(generation, turns) {
        if let Some(slot) = layout.empty_slots().get(index) {
            // Inset, so that the outlines of neighbours do not merge.
            let inset = Cell {
                inner_radius: slot.cell.inner_radius + metrics::SEPARATOR,
                outer_radius: slot.cell.outer_radius - metrics::SEPARATOR,
                ..slot.cell
            };
            frame.stroke(&cell_path(&inset, point), outline);
        }
    }
}

/// Draws the texts and marks of a node into `cache`. Returns `false` when
/// there is nothing to draw.
fn draw_label_into(
    cache: &Cache,
    renderer: &Renderer,
    scene: &FanScene<'_>,
    id: NodeId,
    plan: &LabelPlan,
    colors: &TreeColors,
) -> bool {
    let Some(node) = scene.layout.node(id) else {
        return false;
    };
    let Some(lines) = label_lines(scene, node, plan) else {
        return false;
    };
    let label = plan.label;
    let occurrence = marker_label(scene.layout, id);
    let _ = cache.draw_with_bounds(renderer, rectangle(label_bounds(&label)), |frame| {
        frame.with_save(|frame| {
            frame.translate(Vector::new(label.center.x, label.center.y));
            frame.rotate(label.rotation);
            // The texts are centred in the length left by the marks.
            let x = -plan.marks.strip / 2.0;
            for line in &lines {
                frame.fill_text(Text {
                    content: line.content.clone(),
                    position: Point::new(x, line.y),
                    max_width: f32::INFINITY,
                    color: colors.text,
                    size: Pixels(line.size),
                    font: line.font,
                    align_x: iced::advanced::text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    ..Text::default()
                });
            }
            let marks = &plan.marks;
            if let Some(rect) = marks.warning {
                draw_warning_badge(frame, Point::new(rect.x, rect.y), rect.width, colors);
            }
            if let Some(rect) = marks.duplicate {
                draw_duplicate_badge(frame, Point::new(rect.x, rect.y), rect.width, colors);
            }
            if let Some(rect) = marks.complete {
                draw_complete_check(frame, Point::new(rect.x, rect.y), rect.width, colors);
            }
            if let (Some(rect), Some(occurrence)) = (marks.marker, &occurrence) {
                draw_pill(
                    frame,
                    rectangle(rect),
                    occurrence,
                    colors.repeated,
                    colors.on_repeated,
                    metrics::MARKER_TEXT,
                );
            }
        });
    });
    true
}

/// "n/total" for a repeated node.
fn marker_label(layout: &FanLayout, id: NodeId) -> Option<String> {
    let occurrences = layout.occurrences(layout.node(id)?.person);
    let position = occurrences.iter().position(|other| *other == id)?;
    Some(format!("{}/{}", position + 1, occurrences.len()))
}

/// One line of a cell's texts.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    content: String,
    size: f32,
    font: Font,
    /// Centre of the line across the label box.
    y: f32,
}

/// The lines of a cell, shortened to fit.
fn label_lines(scene: &FanScene<'_>, node: &FanNode, plan: &LabelPlan) -> Option<Vec<Line>> {
    let person = scene.tree.person(node.person)?;
    let l = scene.localizer;
    let unknown = || l.text(msg::UNKNOWN);
    let last_name = person.surname().map_or_else(unknown, str::to_owned);
    let mut texts: Vec<(String, f32, Font)> = Vec::with_capacity(4);
    match plan.tier {
        Tier::Name(size) => texts.push((last_name, size, BOLD)),
        Tier::Full | Tier::Names => {
            texts.push((last_name, metrics::NAME_SIZE, BOLD));
            // Like the summary cards, the first of the first names only.
            texts.push((
                person.first_name().map_or_else(unknown, str::to_owned),
                metrics::FIRST_NAMES_SIZE,
                Font::DEFAULT,
            ));
            if plan.tier == Tier::Full {
                let years = years(scene.tree, l, node.person);
                // Like the summary cards, the title of nobility between the
                // first name and the years, smaller, in cells thick enough
                // for it. Not muted: that colour lacks contrast on some
                // cell tints.
                let needed = if years.is_some() {
                    metrics::TITLED_THICKNESS
                } else {
                    (metrics::NAME_SIZE + metrics::FIRST_NAMES_SIZE + metrics::TITLE_SIZE)
                        * metrics::LINE_HEIGHT
                };
                if let Some(title) = person.title()
                    && plan.label.thickness >= needed
                {
                    texts.push((title.to_owned(), metrics::TITLE_SIZE, Font::DEFAULT));
                }
                if let Some(years) = years {
                    texts.push((years, metrics::YEARS_SIZE, Font::DEFAULT));
                }
            }
        }
    }
    let width = plan.label.length - plan.marks.strip;
    if width <= 0.0 {
        return None;
    }
    let height: f32 = texts
        .iter()
        .map(|(_, size, _)| size * metrics::LINE_HEIGHT)
        .sum();
    let mut top = -height / 2.0;
    Some(
        texts
            .into_iter()
            .map(|(content, size, font)| {
                let line_height = size * metrics::LINE_HEIGHT;
                let line = Line {
                    content: fit(content, width, size, font),
                    size,
                    font,
                    y: top + line_height / 2.0,
                };
                top += line_height;
                line
            })
            .collect(),
    )
}

#[cfg(test)]
impl FanScene<'_> {
    /// The lines of the cell of `id` at the current zoom.
    pub(super) fn label_texts(&self, id: NodeId) -> Option<Vec<String>> {
        let node = self.layout.node(id)?;
        let plan = self.readable_plan(node)?;
        let lines = label_lines(self, node, &plan)?;
        Some(lines.into_iter().map(|line| line.content).collect())
    }
}

/// Birth and death years, `None` when both are unknown.
fn years(tree: &FamilyTree, l: &Localizer, person: PersonId) -> Option<String> {
    let date = |kind| tree.unique_event(person, kind).map(|event| event.date);
    let (birth, death) = (date(EventKind::Birth), date(EventKind::Death));
    let known = |date: &Option<geneiced_core::Date>| date.is_some_and(|date| !date.is_unknown());
    if !known(&birth) && !known(&death) {
        return None;
    }
    let short = |date: Option<geneiced_core::Date>| l.short_date(&date.unwrap_or_default());
    Some(l.format(
        msg::FAN_YEARS,
        &[
            ("birth", short(birth).into()),
            ("death", short(death).into()),
        ],
    ))
}

/// Draws the cached cells and texts of the fan, under [`FanCanvas`].
#[derive(Debug)]
pub struct FanPainter<'a> {
    scene: FanScene<'a>,
}

impl<'a> FanPainter<'a> {
    pub fn new(scene: FanScene<'a>) -> Self {
        Self { scene }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for FanPainter<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let colors = theme::tree_colors(theme);
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                ..renderer::Quad::default()
            },
            colors.canvas,
        );
        let camera = self.scene.camera;
        let visible = camera.visible(layout_size(bounds.size()));
        let geometries = self
            .scene
            .cache
            .geometries(&self.scene, renderer, visible, &colors);
        // Layout units to screen pixels, as the camera sees them.
        let transformation = Transformation::translate(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ) * Transformation::scale(camera.zoom())
            * Transformation::translate(-camera.center.x, -camera.center.y);
        renderer.with_layer(bounds, |renderer| {
            renderer.with_transformation(transformation, |renderer| {
                for geometry in geometries {
                    renderer.draw_geometry(geometry);
                }
            });
        });
    }
}

impl<'a, Message: 'a> From<FanPainter<'a>> for Element<'a, Message> {
    fn from(painter: FanPainter<'a>) -> Self {
        Element::new(painter)
    }
}

/// The pointer interactions on the fan chart, over [`FanPainter`].
#[derive(Debug)]
pub struct FanCanvas<'a> {
    pub scene: FanScene<'a>,
    /// Changes whenever the layout is rebuilt, so that node identifiers kept
    /// by the canvas are forgotten.
    pub revision: u64,
    /// The size of the view the page knows; another one is reported to it.
    pub viewport: Option<Size>,
}

#[derive(Debug, Default)]
pub struct FanCanvasState {
    revision: u64,
    /// The cell under the pointer.
    hovered: Option<FanHit>,
    /// Last pointer position while the fan is dragged.
    drag: Option<Point>,
    last_click: Option<Click>,
    /// A press on a cell that opens its full card if it is a click.
    click: Option<PendingClick<NodeId>>,
}

impl FanCanvas<'_> {
    fn to_layout(&self, position: Point, bounds: Rectangle) -> geneiced_layout::Point {
        self.scene.camera.to_layout(
            geneiced_layout::Point::new(position.x, position.y),
            layout_size(bounds.size()),
        )
    }

    fn hit_at(&self, position: Point, bounds: Rectangle) -> Option<FanHit> {
        let hit = self.scene.layout.hit(self.to_layout(position, bounds))?;
        // Cells too thin to be drawn cannot be pointed at.
        let generation = match hit {
            FanHit::Node(id) => self.scene.layout.node(id)?.generation,
            FanHit::Empty(index) => self.scene.layout.empty_slots().get(index)?.cell.generation,
        };
        ring_drawn(self.scene.layout, generation, self.scene.camera.zoom()).then_some(hit)
    }

    /// The repeated-node marker under a position of the view.
    fn marker_at(&self, position: Point, bounds: Rectangle) -> Option<NodeId> {
        let FanHit::Node(id) = self.hit_at(position, bounds)? else {
            return None;
        };
        let node = self.scene.layout.node(id)?;
        let plan = self.scene.readable_plan(node)?;
        let local = plan.label.to_local(self.to_layout(position, bounds));
        plan.marks.marker?.contains(local).then_some(id)
    }

    fn publish_hover(
        &self,
        state: &mut FanCanvasState,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Option<Action<Message>> {
        let hovered = cursor
            .position_in(bounds)
            .and_then(|position| self.hit_at(position, bounds));
        if hovered == state.hovered {
            return None;
        }
        let node = |hit: Option<FanHit>| match hit {
            Some(FanHit::Node(id)) => Some(id),
            _ => None,
        };
        let changed = node(hovered) != node(state.hovered);
        state.hovered = hovered;
        Some(if changed {
            Action::publish(Message::Hover(node(hovered)))
        } else {
            // Only the outline changes.
            Action::request_redraw()
        })
    }
}

impl Program<Message> for FanCanvas<'_> {
    type State = FanCanvasState;

    fn update(
        &self,
        state: &mut FanCanvasState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        if state.revision != self.revision {
            state.revision = self.revision;
            state.hovered = None;
            state.last_click = None;
            state.click = None;
        }
        // Checked on window events only, so that no pointer event is lost.
        if matches!(event, Event::Window(_)) && self.viewport != Some(bounds.size()) {
            return Some(Action::publish(Message::Viewport(bounds.size())));
        }
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(last) = state.drag {
                    let position = cursor.position()?;
                    state.drag = Some(position);
                    state.click = state.click.and_then(|click| click.moved(position));
                    return Some(Action::publish(Message::Pan(position - last)).and_capture());
                }
                self.publish_hover(state, cursor, bounds)
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                // The camera may have moved under a still pointer.
                let hover = if state.drag.is_none() {
                    self.publish_hover(state, cursor, bounds)
                } else {
                    None
                };
                hover.or_else(|| {
                    let visible = self.scene.camera.visible(layout_size(bounds.size()));
                    // Texts left for the next frames.
                    self.scene
                        .cache
                        .has_missing_labels(&self.scene, visible)
                        .then(Action::request_redraw)
                })
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hovered.take()?;
                Some(Action::publish(Message::Hover(None)))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                if let Some(node) = self.marker_at(position, bounds) {
                    return Some(Action::publish(Message::NextOccurrence(node)).and_capture());
                }
                let click = Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                let node = match self.hit_at(position, bounds) {
                    Some(FanHit::Node(node)) => Some(node),
                    _ => None,
                };
                if click.kind() == Kind::Double
                    && let Some(node) = node
                {
                    state.drag = None;
                    state.click = None;
                    return Some(Action::publish(Message::SelectNode(node)).and_capture());
                }
                state.drag = cursor.position();
                state.click = state
                    .drag
                    .zip(node)
                    .map(|(origin, node)| PendingClick::new(origin, node));
                Some(Action::publish(Message::Pressed).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                let message = match self.hit_at(position, bounds) {
                    Some(FanHit::Node(node)) => Message::ContextMenu { node, position },
                    Some(FanHit::Empty(slot)) => Message::EmptySlotMenu { slot, position },
                    None => Message::BackgroundMenu { position },
                };
                state.drag = None;
                state.click = None;
                Some(Action::publish(message).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag.take()?;
                Some(match state.click.take() {
                    Some(click) => Action::publish(Message::OpenCard(click.target())).and_capture(),
                    None => Action::capture(),
                })
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let position = cursor.position_in(bounds)?;
                zoom_message(delta, position, bounds)
                    .map(|message| Action::publish(message).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &FanCanvasState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let layout = self.scene.layout;
        let cell = match state.hovered {
            Some(FanHit::Node(id)) => layout.node(id).map(|node| node.cell),
            Some(FanHit::Empty(index)) => layout.empty_slots().get(index).map(|slot| slot.cell),
            None => None,
        };
        let Some(cell) = cell else {
            return Vec::new();
        };
        let colors = theme::tree_colors(theme);
        let viewport = layout_size(bounds.size());
        let camera = self.scene.camera;
        let mut frame = Frame::new(renderer, bounds.size());
        let path = cell_path(&cell, |layout_point| {
            point(camera.to_screen(layout_point, viewport))
        });
        frame.stroke(
            &path,
            Stroke::default()
                .with_color(colors.hovered)
                .with_width(HOVER_OUTLINE),
        );
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &FanCanvasState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.drag.is_some() {
            return mouse::Interaction::Grabbing;
        }
        match cursor.position_in(bounds) {
            Some(position) if self.marker_at(position, bounds).is_some() => {
                mouse::Interaction::Pointer
            }
            Some(_) => mouse::Interaction::Grab,
            None => mouse::Interaction::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use geneiced_layout::{FanChartConfig, Point as LayoutPoint};

    use super::*;

    #[test]
    fn thinner_cells_hold_less_text() {
        assert_eq!(Tier::for_thickness(200.0), Some(Tier::Full));
        assert_eq!(Tier::for_thickness(40.0), Some(Tier::Names));
        assert_eq!(
            Tier::for_thickness(20.0),
            Some(Tier::Name(metrics::SMALL_NAME_MAX))
        );
        let Some(Tier::Name(size)) = Tier::for_thickness(9.0) else {
            panic!("a narrow cell keeps a small name");
        };
        assert!((metrics::SMALL_NAME_MIN..metrics::SMALL_NAME_MAX).contains(&size));
        assert_eq!(Tier::for_thickness(3.0), None);
    }

    #[test]
    fn marks_are_stacked_at_the_end_of_the_texts() {
        let config = FanChartConfig::default();
        let label = Cell::sector(&config, 4, 0.0, 1.0 / 16.0).label(&config);
        let all = MarkFlags {
            warning: true,
            duplicate: true,
            complete: true,
            repeated: true,
        };
        let marks = Marks::place(&label, Tier::Full, all);
        let (warning, duplicate, complete, marker) = (
            marks.warning.unwrap(),
            marks.duplicate.unwrap(),
            marks.complete.unwrap(),
            marks.marker.unwrap(),
        );
        assert!(warning.bottom() <= duplicate.y && duplicate.bottom() <= complete.y);
        assert!(complete.bottom() <= marker.y);
        assert_eq!(complete.width, metrics::CHECK);
        for rect in [warning, duplicate, complete, marker] {
            assert!(rect.right() <= label.length / 2.0 + 1e-3);
            assert!(rect.x >= label.length / 2.0 - marks.strip);
            assert!(rect.y >= -label.thickness / 2.0 && rect.bottom() <= label.thickness / 2.0);
        }
        assert_eq!(marker.width, metrics::MARKER_WIDTH);
        assert!(marker.contains(LayoutPoint::new(marker.x + 1.0, marker.y + 1.0)));

        // A badge alone takes less room; no marks, no room taken.
        let badge = Marks::place(
            &label,
            Tier::Full,
            MarkFlags {
                warning: true,
                ..MarkFlags::default()
            },
        );
        assert_eq!(badge.strip, metrics::BADGE + metrics::GAP);
        assert!(badge.duplicate.is_none() && badge.marker.is_none());
        // The check alone takes its own width.
        let check = Marks::place(
            &label,
            Tier::Full,
            MarkFlags {
                complete: true,
                ..MarkFlags::default()
            },
        );
        assert_eq!(check.strip, metrics::CHECK + metrics::GAP);
        assert!(check.complete.is_some() && check.warning.is_none());
        assert_eq!(
            Marks::place(&label, Tier::Full, MarkFlags::default()),
            Marks::default()
        );
        // Cells holding only a name have no marks.
        assert_eq!(
            Marks::place(&label, Tier::Name(10.0), all),
            Marks::default()
        );
    }

    #[test]
    fn rings_thinner_than_a_pixel_are_not_drawn() {
        let tree = FamilyTree::new("Test", geneiced_core::Person::new(PersonId::from_raw(0)));
        let request = geneiced_layout::TreeViewRequest::new(tree.root(), None);
        let layout = FanLayout::build(&tree, &request, FanChartConfig::default()).unwrap();
        assert!(ring_drawn(&layout, 0, 0.01));
        assert!(ring_drawn(&layout, 8, 1.0));
        assert!(!ring_drawn(&layout, 16, 0.05));
        assert!(!ring_drawn(&layout, 2_000, 2.5));
        assert_eq!(sectors_of(0), 1);
        assert_eq!(sectors_of(3), 8);
        assert_eq!(sectors_of(5), SECTORS_PER_RING);
        assert_eq!(sectors_of(40), SECTORS_PER_RING);
        // Texts need a larger zoom in narrower rings.
        assert!(ring_readable(&layout, 0, 0.5));
        assert!(ring_readable(&layout, 2, 0.5));
        assert!(!ring_readable(&layout, 2, 0.3));
        assert!(!ring_readable(&layout, 9, 0.5));
        assert!(ring_readable(&layout, 9, 1.0));
        assert!(!ring_readable(&layout, 12, 2.5));
    }

    #[test]
    fn label_bounds_contain_the_label_box() {
        let config = FanChartConfig::default();
        let label = Cell::sector(&config, 6, 0.3, 0.3 + 1.0 / 64.0).label(&config);
        let bounds = label_bounds(&label);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = label.to_layout(LayoutPoint::new(
                x * label.length / 2.0,
                y * label.thickness / 2.0,
            ));
            assert!(bounds.contains(corner));
        }
    }
}
