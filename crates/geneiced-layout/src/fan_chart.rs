//! Layout of the fan chart: the selected person in a disc at the centre and
//! their ancestors around it, one ring per generation.
//!
//! Generation g is divided in 2^g slots of equal angle. An ancestor's slot
//! follows from the line leading to them: the parents of the person in slot
//! p are in slots 2p (first parent) and 2p + 1 (second parent) of the next
//! generation. Slots go clockwise from the bottom of the circle, so that the
//! first parent's side is the left half and the second parent's the right
//! half, as in the tree view. An ancestor reachable through several lines is
//! drawn in each of their slots, as a repeated node.
//!
//! A missing parent leaves an empty cell, up to the generation limit, so that
//! the gaps of the research show.
//!
//! Angles are measured in turns (1 turn = 360°), clockwise from the bottom,
//! as `f64` so that the slots of deep generations stay distinct.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::ops::Range;

use geneiced_core::{FamilyTree, ParentSlot, PersonId, Sosa};

use crate::geometry::{Point, Rect};
use crate::tree_view::{NodeId, TreeViewRequest};

/// Share of a ring's width given to texts running along the ring: the rest
/// leaves room for their length, since the ring curves away from them.
const TANGENTIAL_FILL: f32 = 0.6;

/// Dimensions of the fan chart, in layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FanChartConfig {
    /// Radius of the selected person's disc.
    pub center_radius: f32,
    /// Width of the rings before `first_radial_generation`.
    pub inner_ring: f32,
    /// Width of the rings from `first_radial_generation` on.
    pub outer_ring: f32,
    /// First generation whose cells are too narrow for texts along the ring:
    /// their texts run along the radius.
    pub first_radial_generation: u32,
    /// Space kept between texts and the edges of their cell.
    pub padding: f32,
}

impl Default for FanChartConfig {
    fn default() -> Self {
        Self {
            center_radius: 110.0,
            inner_ring: 110.0,
            outer_ring: 170.0,
            first_radial_generation: 4,
            padding: 8.0,
        }
    }
}

impl FanChartConfig {
    /// Inner and outer radius of the ring of `generation`; generation 0 is
    /// the centre disc.
    pub fn ring(&self, generation: u32) -> (f32, f32) {
        if generation == 0 {
            return (0.0, self.center_radius);
        }
        let inner_rings = self.first_radial_generation.saturating_sub(1);
        let before = generation - 1;
        let inner = self.center_radius
            + self.inner_ring * before.min(inner_rings) as f32
            + self.outer_ring * before.saturating_sub(inner_rings) as f32;
        (inner, inner + self.ring_width(generation))
    }

    fn ring_width(&self, generation: u32) -> f32 {
        if generation < self.first_radial_generation {
            self.inner_ring
        } else {
            self.outer_ring
        }
    }

    /// The generation whose ring contains `radius`.
    fn generation_at(&self, radius: f32) -> u32 {
        if radius <= self.center_radius {
            return 0;
        }
        let inner_rings = self.first_radial_generation.saturating_sub(1);
        let inner_span = self.inner_ring * inner_rings as f32;
        let distance = radius - self.center_radius;
        let generation = if distance < inner_span {
            (distance / self.inner_ring) as u32 + 1
        } else {
            inner_rings + ((distance - inner_span) / self.outer_ring) as u32 + 1
        };
        // Float rounding at a boundary: the rings decide.
        let (inner, _) = self.ring(generation);
        if radius < inner {
            generation - 1
        } else {
            generation
        }
    }
}

/// How the texts of a cell run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Along the ring, across the radius: the cells of the first generations.
    Tangential,
    /// Along the radius: the narrow cells of the outer generations.
    Radial,
}

/// A cell of the fan: the centre disc (generation 0) or a sector of a ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub generation: u32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    /// Start and end angles, in turns clockwise from the bottom.
    pub start: f64,
    pub end: f64,
}

impl Cell {
    fn disc(radius: f32) -> Self {
        Self {
            generation: 0,
            inner_radius: 0.0,
            outer_radius: radius,
            start: 0.0,
            end: 1.0,
        }
    }

    /// A sector of the ring of `generation`.
    pub fn sector(config: &FanChartConfig, generation: u32, start: f64, end: f64) -> Self {
        let (inner_radius, outer_radius) = config.ring(generation);
        Self {
            generation,
            inner_radius,
            outer_radius,
            start,
            end,
        }
    }

    /// Whether the cell is the whole centre disc.
    pub fn is_disc(&self) -> bool {
        self.generation == 0
    }

    /// The centre of the cell's texts.
    pub fn center(&self) -> Point {
        if self.is_disc() {
            return Point::ORIGIN;
        }
        polar(
            (self.inner_radius + self.outer_radius) / 2.0,
            (self.start + self.end) / 2.0,
        )
    }

    /// Edges included.
    pub fn contains(&self, point: Point) -> bool {
        let radius = point.x.hypot(point.y);
        if radius > self.outer_radius || radius < self.inner_radius {
            return false;
        }
        if self.is_disc() {
            return true;
        }
        let turn = turn_of(point);
        turn >= self.start && turn <= self.end
    }

    /// The smallest rectangle containing the cell.
    pub fn bounds(&self) -> Rect {
        let radius = self.outer_radius;
        if self.end - self.start >= 1.0 {
            return Rect::new(-radius, -radius, 2.0 * radius, 2.0 * radius);
        }
        let mut points = vec![
            polar(self.inner_radius, self.start),
            polar(self.inner_radius, self.end),
            polar(self.outer_radius, self.start),
            polar(self.outer_radius, self.end),
        ];
        // The outer arc reaches further at the bottom, left, top and right
        // when it passes them.
        for quarter in ((self.start * 4.0).ceil() as i64)..=((self.end * 4.0).floor() as i64) {
            points.push(polar(self.outer_radius, quarter as f64 / 4.0));
        }
        let (mut low, mut high) = (points[0], points[0]);
        for point in &points[1..] {
            low = Point::new(low.x.min(point.x), low.y.min(point.y));
            high = Point::new(high.x.max(point.x), high.y.max(point.y));
        }
        Rect::spanning(low, high)
    }

    /// Where the texts of the cell go.
    pub fn label(&self, config: &FanChartConfig) -> LabelBox {
        self.label_at_least(config, 0.0)
    }

    /// Where the texts of the cell go, at least `thickness` thick when the
    /// ring is wide enough, for a line more than usual: texts running along
    /// the ring then get a shorter box, which stays inside the cell. The
    /// centre disc and texts across the ring keep their usual box.
    pub fn label_at_least(&self, config: &FanChartConfig, thickness: f32) -> LabelBox {
        let padding = config.padding;
        if self.is_disc() {
            let radius = self.outer_radius;
            return LabelBox {
                center: Point::ORIGIN,
                rotation: 0.0,
                length: (1.6 * radius - 2.0 * padding).max(0.0),
                thickness: radius,
                orientation: Orientation::Tangential,
            };
        }
        let middle = (self.start + self.end) / 2.0;
        let half_angle = ((self.end - self.start) * std::f64::consts::PI) as f32;
        let mid_radius = (self.inner_radius + self.outer_radius) / 2.0;
        let width = self.outer_radius - self.inner_radius;
        let angle = (middle * TAU) as f32;
        let center = polar(mid_radius, middle);
        if self.generation < config.first_radial_generation {
            let room = (width - 2.0 * padding).max(0.0);
            let thickness = (room * TANGENTIAL_FILL).max(thickness.min(room));
            // Half the length that stays inside the outer circle, then
            // inside the sides of the sector.
            let top = mid_radius + thickness / 2.0;
            let mut half = (self.outer_radius.powi(2) - top.powi(2)).max(0.0).sqrt() - padding;
            if half_angle < std::f32::consts::FRAC_PI_2 {
                half = half.min((mid_radius - thickness / 2.0) * half_angle.tan() - padding);
            }
            LabelBox {
                center,
                rotation: upright(angle),
                length: (2.0 * half).max(0.0),
                thickness,
                orientation: Orientation::Tangential,
            }
        } else {
            let near = self.inner_radius + padding;
            let thickness =
                (2.0 * near * half_angle.min(std::f32::consts::FRAC_PI_2).sin() - padding).max(0.0);
            LabelBox {
                center,
                rotation: upright(angle.cos().atan2(-angle.sin())),
                length: (width - 2.0 * padding).max(0.0),
                thickness,
                orientation: Orientation::Radial,
            }
        }
    }
}

/// Where the texts of a cell go: a rectangle of `length` by `thickness`,
/// centred on `center` and rotated by `rotation` radians (clockwise on
/// screen). Texts run along its length, never upside down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelBox {
    pub center: Point,
    pub rotation: f32,
    pub length: f32,
    pub thickness: f32,
    pub orientation: Orientation,
}

impl LabelBox {
    /// A layout point in the box's own coordinates: x along the texts, y
    /// across them, from the box's centre.
    pub fn to_local(&self, point: Point) -> Point {
        let (sin, cos) = self.rotation.sin_cos();
        let (dx, dy) = (point.x - self.center.x, point.y - self.center.y);
        Point::new(dx * cos + dy * sin, -dx * sin + dy * cos)
    }

    /// A point of the box's own coordinates, in layout units.
    pub fn to_layout(&self, local: Point) -> Point {
        let (sin, cos) = self.rotation.sin_cos();
        Point::new(
            self.center.x + local.x * cos - local.y * sin,
            self.center.y + local.x * sin + local.y * cos,
        )
    }
}

/// The layout point at `radius` and `turn`.
pub fn polar(radius: f32, turn: f64) -> Point {
    let (sin, cos) = (turn * TAU).sin_cos();
    Point::new(-radius * sin as f32, radius * cos as f32)
}

/// The angle of a layout point, in turns clockwise from the bottom, from 0
/// (included) to 1 (excluded).
pub fn turn_of(point: Point) -> f64 {
    let turn = f64::from(-point.x).atan2(f64::from(point.y)) / TAU;
    if turn < 0.0 { turn + 1.0 } else { turn }
}

/// `angle` (radians) turned by half a turn when needed so that texts drawn
/// at that angle are not upside down: the result is in (-π/2, π/2].
fn upright(angle: f32) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let mut angle = angle.rem_euclid(TAU);
    if angle > PI {
        angle -= TAU;
    }
    if angle > FRAC_PI_2 {
        angle - PI
    } else if angle <= -FRAC_PI_2 {
        angle + PI
    } else {
        angle
    }
}

/// What a parent slot of a node holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    /// Beyond the generations shown.
    None,
    Node(u32),
    Empty(u32),
}

/// A person's cell.
#[derive(Debug, Clone, PartialEq)]
pub struct FanNode {
    pub person: PersonId,
    /// Generations above the selected person: 0 for the selected person.
    pub generation: u32,
    /// Sosa number of this occurrence, `None` when unknown.
    pub sosa: Option<Sosa>,
    pub cell: Cell,
    pub bounds: Rect,
    parents: [Link; 2],
}

/// The cell of a missing parent.
#[derive(Debug, Clone, PartialEq)]
pub struct EmptySlot {
    /// The node whose parent is missing.
    pub child: NodeId,
    pub slot: ParentSlot,
    pub cell: Cell,
    pub bounds: Rect,
}

/// What is under a point of the fan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanHit {
    Node(NodeId),
    /// An index in [`FanLayout::empty_slots`].
    Empty(usize),
}

/// The laid out fan chart, centred on the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct FanLayout {
    config: FanChartConfig,
    nodes: Vec<FanNode>,
    /// Nodes of each generation, by angle.
    levels: Vec<Range<usize>>,
    empty: Vec<EmptySlot>,
    /// Empty cells of each generation, by angle.
    empty_levels: Vec<Range<usize>>,
    bounds: Rect,
    first_occurrence: HashMap<PersonId, NodeId>,
    /// Occurrences of the persons drawn more than once, in reading order.
    repeated: HashMap<PersonId, Vec<NodeId>>,
    generations: u32,
    truncated: bool,
}

impl FanLayout {
    /// Lays out the fan of `request.selected`. Returns `None` when that
    /// person is not in the tree. The request's generation limit and node
    /// budget apply as in the tree view.
    pub fn build(
        tree: &FamilyTree,
        request: &TreeViewRequest,
        config: FanChartConfig,
    ) -> Option<FanLayout> {
        tree.person(request.selected)?;
        // A line that no longer leads to the selected person (the tree
        // changed) gives no number rather than wrong ones.
        let sosa = request
            .sosa
            .clone()
            .filter(|sosa| sosa.resolve(tree) == Some(request.selected));
        let center = Cell::disc(config.center_radius);
        let mut nodes = vec![FanNode {
            person: request.selected,
            generation: 0,
            sosa,
            cell: center,
            bounds: center.bounds(),
            parents: [Link::None; 2],
        }];
        let selected_level: Range<usize> = 0..1;
        let mut levels = vec![selected_level];
        let mut empty: Vec<EmptySlot> = Vec::new();
        let no_empty_cell: Range<usize> = 0..0;
        let mut empty_levels = vec![no_empty_cell];
        let max_generations = request.max_generations.unwrap_or(u32::MAX);
        let budget = request.node_budget.max(1);
        let mut truncated = false;
        let mut generation = 0;
        while generation < max_generations {
            let current = levels[generation as usize].clone();
            let count: usize = current
                .clone()
                .map(|index| tree.parents(nodes[index].person).iter().count())
                .sum();
            if nodes.len() + count > budget {
                truncated = true;
                break;
            }
            generation += 1;
            let (start, empty_start) = (nodes.len(), empty.len());
            for index in current {
                let parents = tree.parents(nodes[index].person);
                let (low, high) = (nodes[index].cell.start, nodes[index].cell.end);
                let middle = (low + high) / 2.0;
                for (slot_index, slot) in [ParentSlot::First, ParentSlot::Second]
                    .into_iter()
                    .enumerate()
                {
                    let (from, to) = if slot_index == 0 {
                        (low, middle)
                    } else {
                        (middle, high)
                    };
                    let cell = Cell::sector(&config, generation, from, to);
                    match parents.get(slot) {
                        Some(parent) => {
                            let sosa = nodes[index].sosa.as_ref().map(|sosa| sosa.parent(slot));
                            nodes[index].parents[slot_index] = Link::Node(index_u32(nodes.len()));
                            nodes.push(FanNode {
                                person: parent,
                                generation,
                                sosa,
                                cell,
                                bounds: cell.bounds(),
                                parents: [Link::None; 2],
                            });
                        }
                        None => {
                            nodes[index].parents[slot_index] = Link::Empty(index_u32(empty.len()));
                            empty.push(EmptySlot {
                                child: NodeId::from_index(index),
                                slot,
                                cell,
                                bounds: cell.bounds(),
                            });
                        }
                    }
                }
            }
            levels.push(start..nodes.len());
            empty_levels.push(empty_start..empty.len());
            if count == 0 {
                // Only empty cells in this ring.
                break;
            }
        }
        let generations = levels
            .iter()
            .rposition(|level| !level.is_empty())
            .and_then(|generation| u32::try_from(generation).ok())
            .unwrap_or(0);
        let bounds = nodes
            .iter()
            .map(|node| node.bounds)
            .chain(empty.iter().map(|slot| slot.bounds))
            .reduce(|a, b| a.union(&b))
            .unwrap_or_default();

        let mut first_occurrence = HashMap::with_capacity(nodes.len());
        let mut repeated: HashMap<PersonId, Vec<NodeId>> = HashMap::new();
        for (index, node) in nodes.iter().enumerate() {
            let id = NodeId::from_index(index);
            if let Some(first) = first_occurrence.get(&node.person) {
                repeated
                    .entry(node.person)
                    .or_insert_with(|| vec![*first])
                    .push(id);
            } else {
                first_occurrence.insert(node.person, id);
            }
        }
        Some(FanLayout {
            config,
            nodes,
            levels,
            empty,
            empty_levels,
            bounds,
            first_occurrence,
            repeated,
            generations,
            truncated,
        })
    }

    pub fn config(&self) -> &FanChartConfig {
        &self.config
    }

    pub fn nodes(&self) -> &[FanNode] {
        &self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&FanNode> {
        self.nodes.get(id.index())
    }

    /// The selected person's node, in the centre disc.
    pub fn selected(&self) -> NodeId {
        NodeId::from_index(0)
    }

    pub fn empty_slots(&self) -> &[EmptySlot] {
        &self.empty
    }

    /// Bounding rectangle of every cell.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Number of ancestor generations shown around the selected person.
    pub fn generations(&self) -> u32 {
        self.generations
    }

    /// Number of rings, empty cells included.
    pub fn rings(&self) -> u32 {
        u32::try_from(self.levels.len().saturating_sub(1)).unwrap_or(u32::MAX)
    }

    /// Whether some ancestors were left out because the tree is too large
    /// (not because of the generation limit).
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// The first node of a person, in reading order.
    pub fn find(&self, person: PersonId) -> Option<NodeId> {
        self.first_occurrence.get(&person).copied()
    }

    /// Every node of a person drawn more than once, in reading order; empty
    /// for persons drawn once.
    pub fn occurrences(&self, person: PersonId) -> &[NodeId] {
        self.repeated.get(&person).map_or(&[], Vec::as_slice)
    }

    /// The occurrence of the same person after `node`, wrapping around;
    /// `None` when the person is drawn once.
    pub fn next_occurrence(&self, node: NodeId) -> Option<NodeId> {
        let person = self.node(node)?.person;
        let occurrences = self.occurrences(person);
        let position = occurrences.iter().position(|id| *id == node)?;
        occurrences.get((position + 1) % occurrences.len()).copied()
    }

    /// The cell under `point`, found by following the slots from the centre.
    pub fn hit(&self, point: Point) -> Option<FanHit> {
        let generation = self.config.generation_at(point.x.hypot(point.y));
        if generation == 0 {
            return Some(FanHit::Node(self.selected()));
        }
        if generation > self.rings() {
            return None;
        }
        let turn = turn_of(point);
        let mut current = 0;
        for step in 1..=generation {
            let cell = &self.nodes[current].cell;
            let slot = usize::from(turn >= (cell.start + cell.end) / 2.0);
            match self.nodes[current].parents[slot] {
                Link::Node(next) if step == generation => {
                    return Some(FanHit::Node(NodeId::from_index(next as usize)));
                }
                Link::Node(next) => current = next as usize,
                Link::Empty(empty) if step == generation => {
                    return Some(FanHit::Empty(empty as usize));
                }
                Link::Empty(_) | Link::None => return None,
            }
        }
        None
    }

    /// The person's cell under `point`.
    pub fn node_at(&self, point: Point) -> Option<NodeId> {
        match self.hit(point)? {
            FanHit::Node(node) => Some(node),
            FanHit::Empty(_) => None,
        }
    }

    /// Nodes whose cells may intersect `area` (their bounding rectangles do).
    pub fn nodes_in(&self, area: Rect) -> impl Iterator<Item = NodeId> + '_ {
        self.visible_levels(&self.levels, area)
            .flat_map(move |level| {
                level.filter(move |index| self.nodes[*index].bounds.intersects(&area))
            })
            .map(NodeId::from_index)
    }

    /// Empty cells that may intersect `area`, as indices in
    /// [`Self::empty_slots`].
    pub fn empty_in(&self, area: Rect) -> impl Iterator<Item = usize> + '_ {
        self.visible_levels(&self.empty_levels, area)
            .flat_map(move |level| {
                level.filter(move |index| self.empty[*index].bounds.intersects(&area))
            })
    }

    /// Nodes of `generation` whose angles overlap `turns`.
    pub fn nodes_in_sector(
        &self,
        generation: u32,
        turns: Range<f64>,
    ) -> impl Iterator<Item = NodeId> + '_ {
        let level = self
            .levels
            .get(generation as usize)
            .cloned()
            .unwrap_or_default();
        let range = sector_range(&self.nodes[level.clone()], |node| &node.cell, turns);
        (level.start + range.start..level.start + range.end).map(NodeId::from_index)
    }

    /// Empty cells of `generation` whose angles overlap `turns`.
    pub fn empty_in_sector(&self, generation: u32, turns: Range<f64>) -> Range<usize> {
        let level = self
            .empty_levels
            .get(generation as usize)
            .cloned()
            .unwrap_or_default();
        let range = sector_range(&self.empty[level.clone()], |slot| &slot.cell, turns);
        level.start + range.start..level.start + range.end
    }

    /// The levels whose rings intersect `area`.
    fn visible_levels<'a>(
        &'a self,
        levels: &'a [Range<usize>],
        area: Rect,
    ) -> impl Iterator<Item = Range<usize>> + 'a {
        let (near, far) = distances(area);
        levels
            .iter()
            .enumerate()
            .filter(move |(generation, level)| {
                if level.is_empty() {
                    return false;
                }
                let generation = u32::try_from(*generation).unwrap_or(u32::MAX);
                let (inner, outer) = self.config.ring(generation);
                far >= inner && near <= outer
            })
            .map(|(_, level)| level.clone())
    }
}

/// Indices of the cells, sorted by angle and not overlapping, whose angles
/// overlap `turns`.
fn sector_range<T>(items: &[T], cell: impl Fn(&T) -> &Cell, turns: Range<f64>) -> Range<usize> {
    let start = items.partition_point(|item| cell(item).end <= turns.start);
    let end = items.partition_point(|item| cell(item).start < turns.end);
    start..end.max(start)
}

/// Smallest and largest distances from the origin to a point of `area`.
fn distances(area: Rect) -> (f32, f32) {
    let nearest_x = 0.0_f32.clamp(area.x, area.right());
    let nearest_y = 0.0_f32.clamp(area.y, area.bottom());
    let far_x = area.x.abs().max(area.right().abs());
    let far_y = area.y.abs().max(area.bottom().abs());
    (nearest_x.hypot(nearest_y), far_x.hypot(far_y))
}

fn index_u32(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
