//! Layout of the tree view: the selected person, all their ancestors above
//! them, their partners beside them and their children below them. On
//! request, their close relatives too: their siblings beside them, and their
//! uncles and aunts beside their parents.
//!
//! Ancestors form a binary tree of occurrences: a person reachable through
//! several lines (pedigree collapse) is drawn once per line, as a repeated
//! node. The parent in the first slot is drawn on the left (father's side),
//! the parent in the second slot on the right.
//!
//! Ancestors are placed with a tidy tree layout: each subtree is laid out
//! once, then its two parents' subtrees are pushed apart just enough for
//! their contours (the leftmost and rightmost extent of each generation) not
//! to overlap. A subtree's layout does not depend on the rest of the tree, so
//! the ancestors of a person keep the same relative positions whoever is
//! selected. The cost is proportional to the number of nodes times the
//! number of generations.
//!
//! Cards may be taller than [`TreeViewConfig::card`] (a person with many
//! first names): each generation's row is then as tall as its tallest card,
//! the cards of a row sharing their top.

use std::collections::HashMap;
use std::ops::Range;

use geneiced_core::date::compare_chronologically;
use geneiced_core::sosa::smallest_numbers;
use geneiced_core::{Date, EventKind, FamilyTree, ParentSlot, PersonId, Sibling, Sosa};

use crate::geometry::{Point, Rect, Segment, Size};

/// Dimensions of the tree view, in layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeViewConfig {
    /// Size of a summary card; some cards may be taller (see
    /// [`TreeLayout::build_with_heights`]).
    pub card: Size,
    /// Horizontal space between the two members of a couple, and between
    /// siblings.
    pub couple_gap: f32,
    /// Horizontal space between unrelated neighbours.
    pub branch_gap: f32,
    /// Vertical space between two generations.
    pub generation_gap: f32,
}

impl Default for TreeViewConfig {
    fn default() -> Self {
        Self {
            card: Size::new(248.0, 104.0),
            couple_gap: 24.0,
            branch_gap: 48.0,
            generation_gap: 72.0,
        }
    }
}

/// What to lay out.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeViewRequest {
    pub selected: PersonId,
    /// Sosa number of the selected person along the line used to reach them,
    /// `None` when they are not an ancestor of the root person.
    pub sosa: Option<Sosa>,
    /// Maximum number of ancestor generations above the selected person.
    pub max_generations: Option<u32>,
    /// Maximum number of nodes. When the next generation would exceed it, the
    /// layout stops at the previous one, so that huge trees with much
    /// pedigree collapse stay displayable.
    pub node_budget: usize,
    /// Whether the selected person's close relatives are drawn: their
    /// siblings beside them, their uncles and aunts beside their parents.
    pub show_close_relatives: bool,
}

impl TreeViewRequest {
    pub const DEFAULT_NODE_BUDGET: usize = 200_000;

    pub fn new(selected: PersonId, sosa: Option<Sosa>) -> Self {
        Self {
            selected,
            sosa,
            max_generations: None,
            node_budget: Self::DEFAULT_NODE_BUDGET,
            show_close_relatives: false,
        }
    }
}

/// Identifies a node of a [`TreeLayout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub(crate) fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).unwrap_or(u32::MAX))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Selected,
    Ancestor,
    /// The other parent of a child of the selected person.
    Partner,
    /// A child of the selected person.
    Child,
    /// A sibling of the selected person, full or half.
    Sibling,
    /// An uncle or aunt of the selected person: a sibling, full or half, of
    /// one of their parents.
    ParentSibling,
}

/// One card of the tree view.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub person: PersonId,
    pub role: Role,
    /// Generations above the selected person: 0 for the selected person and
    /// their partners, 1 for their parents, -1 for their children.
    pub generation: i32,
    /// Sosa number of this occurrence, `None` when unknown.
    pub sosa: Option<Sosa>,
    pub rect: Rect,
}

/// A horizontal band of nodes of the same generation, sorted by position.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    top: f32,
    /// The height of its tallest card.
    height: f32,
    nodes: Range<usize>,
}

/// Connector lines between two generations.
#[derive(Debug, Clone, PartialEq)]
struct Band {
    top: f32,
    bottom: f32,
    segments: Range<usize>,
}

/// The laid out tree view, in layout units. The selected person's card is
/// centred on x = 0 with its top at y = 0; ancestors are above it (negative
/// y) and children below it.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeLayout {
    config: TreeViewConfig,
    nodes: Vec<Node>,
    rows: Vec<Row>,
    segments: Vec<Segment>,
    bands: Vec<Band>,
    selected: NodeId,
    bounds: Rect,
    first_occurrence: HashMap<PersonId, NodeId>,
    /// Occurrences of the persons drawn more than once, in reading order.
    repeated: HashMap<PersonId, Vec<NodeId>>,
    generations: u32,
    truncated: bool,
}

/// An ancestor occurrence while the layout is built.
struct Occurrence {
    person: PersonId,
    sosa: Option<Sosa>,
    /// First and second parent occurrences.
    parents: [Option<usize>; 2],
    /// Horizontal position of the card centre relative to the child's.
    offset: f32,
    x: f32,
}

/// Leftmost and rightmost extent of a subtree at each generation, relative
/// to the subtree's root, stored deepest generation first so that the root's
/// own extent is pushed last.
type Contour = Vec<(f32, f32)>;

impl TreeLayout {
    /// Lays out the view of `request.selected`, every card of the size of
    /// `config`. Returns `None` when that person is not in the tree.
    pub fn build(
        tree: &FamilyTree,
        request: &TreeViewRequest,
        config: TreeViewConfig,
    ) -> Option<TreeLayout> {
        let height = config.card.height;
        Self::build_with_heights(tree, request, config, |_| height)
    }

    /// Lays out the view of `request.selected`, the card of a person
    /// `card_height` high (at least the height of `config`'s card). Returns
    /// `None` when that person is not in the tree.
    pub fn build_with_heights(
        tree: &FamilyTree,
        request: &TreeViewRequest,
        config: TreeViewConfig,
        card_height: impl FnMut(PersonId) -> f32,
    ) -> Option<TreeLayout> {
        tree.person(request.selected)?;
        // A line that no longer leads to the selected person (the tree
        // changed) gives no number rather than wrong ones.
        let request = &TreeViewRequest {
            sosa: request
                .sosa
                .clone()
                .filter(|sosa| sosa.resolve(tree) == Some(request.selected)),
            ..request.clone()
        };
        let (mut occurrences, levels, truncated) = collect_ancestors(tree, request);
        place_ancestors(&mut occurrences, &levels, &config);

        let mut builder = Builder::new(config);
        let row_height = config.card.height + config.generation_gap;
        let mut selected_node = None;
        let mut occurrence_nodes = vec![0; occurrences.len()];
        for (generation, level) in levels.iter().enumerate().rev() {
            let generation = i32::try_from(generation).unwrap_or(i32::MAX);
            let top = -(generation as f32) * row_height;
            for index in level.clone() {
                let occurrence = &occurrences[index];
                let role = if index == 0 {
                    Role::Selected
                } else {
                    Role::Ancestor
                };
                let node = builder.push(Node {
                    person: occurrence.person,
                    role,
                    generation,
                    sosa: occurrence.sosa.clone(),
                    rect: Rect::centered_at(occurrence.x, top, config.card),
                });
                occurrence_nodes[index] = node;
                if index == 0 {
                    selected_node = Some(node);
                }
            }
        }
        let selected = selected_node?;
        // Close relatives, each group beside the occurrence they are
        // siblings of: the selected person, or one of their parents.
        let relatives = if request.show_close_relatives {
            place_close_relatives(&mut builder, tree, request, &occurrences, &occurrence_nodes)
        } else {
            Vec::new()
        };
        let siblings = relatives
            .iter()
            .find(|(occurrence, _)| *occurrence == 0)
            .map(|(_, placed)| placed);
        builder.place_descendants(tree, request, selected, siblings);
        builder.set_heights(card_height);
        builder.sort_rows();

        // Connectors of the ancestors, one family per occurrence with
        // parents; the full siblings of an occurrence share its connector.
        // Node indices changed when rows were sorted.
        for (index, occurrence) in occurrences.iter().enumerate() {
            let parents: Vec<usize> = occurrence
                .parents
                .iter()
                .flatten()
                .map(|parent| builder.final_index(occurrence_nodes[*parent]))
                .collect();
            if !parents.is_empty() {
                let mut children = vec![builder.final_index(occurrence_nodes[index])];
                for (_, placed) in relatives.iter().filter(|(of, _)| *of == index) {
                    children.extend(placed.full.iter().map(|node| builder.final_index(*node)));
                }
                builder.connect(&parents, &children, 0);
            }
        }
        // A half-sibling hangs from the parent they share with the
        // occurrence they are drawn beside, on a lane of their own.
        for (occurrence, placed) in &relatives {
            for (node, slot) in &placed.half {
                if let Some(parent) = occurrences[*occurrence].parents[slot_index(*slot)] {
                    let parent = builder.final_index(occurrence_nodes[parent]);
                    let child = builder.final_index(*node);
                    builder.connect(&[parent], &[child], 1);
                }
            }
        }
        let generations = u32::try_from(levels.len().saturating_sub(1)).unwrap_or(u32::MAX);
        let selected = builder.final_index(selected);
        Some(builder.finish(selected, generations, truncated))
    }

    pub fn config(&self) -> &TreeViewConfig {
        &self.config
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.index())
    }

    /// The selected person's node.
    pub fn selected(&self) -> NodeId {
        self.selected
    }

    /// Bounding rectangle of every card.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Number of ancestor generations shown above the selected person.
    pub fn generations(&self) -> u32 {
        self.generations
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

    /// The node whose card contains `point`.
    pub fn node_at(&self, point: Point) -> Option<NodeId> {
        let row = self
            .rows
            .iter()
            .find(|row| point.y >= row.top && point.y <= row.top + row.height)?;
        let nodes = &self.nodes[row.nodes.clone()];
        let start = nodes.partition_point(|node| node.rect.right() < point.x);
        nodes
            .get(start)
            .filter(|node| node.rect.contains(point))
            .map(|_| NodeId::from_index(row.nodes.start + start))
    }

    /// Nodes whose cards intersect `area`.
    pub fn nodes_in(&self, area: Rect) -> impl Iterator<Item = NodeId> + '_ {
        self.rows
            .iter()
            .filter(move |row| row.top <= area.bottom() && row.top + row.height >= area.y)
            .flat_map(move |row| {
                let nodes = &self.nodes[row.nodes.clone()];
                let start = nodes.partition_point(|node| node.rect.right() < area.x);
                let end = nodes.partition_point(|node| node.rect.x <= area.right());
                (row.nodes.start + start..row.nodes.start + end.max(start)).map(NodeId::from_index)
            })
    }

    /// Connector lines intersecting `area`.
    pub fn segments_in(&self, area: Rect) -> impl Iterator<Item = &Segment> + '_ {
        self.bands
            .iter()
            .filter(move |band| band.top <= area.bottom() && band.bottom >= area.y)
            .flat_map(move |band| {
                self.segments[band.segments.clone()]
                    .iter()
                    .filter(move |segment| segment.bounds().intersects(&area))
            })
    }

    /// Every connector line.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }
}

/// Collects the ancestor occurrences generation by generation, each
/// generation in left-to-right order. Returns the occurrences (the selected
/// person first), the index range of each generation, and whether the node
/// budget cut the tree.
fn collect_ancestors(
    tree: &FamilyTree,
    request: &TreeViewRequest,
) -> (Vec<Occurrence>, Vec<Range<usize>>, bool) {
    let mut occurrences = vec![Occurrence {
        person: request.selected,
        sosa: request.sosa.clone(),
        parents: [None, None],
        offset: 0.0,
        x: 0.0,
    }];
    // Generation 0: the selected person alone.
    let selected_level: Range<usize> = 0..1;
    let mut levels = vec![selected_level];
    let max_generations = request.max_generations.unwrap_or(u32::MAX) as usize;
    // Partners and children are added later; keep room for a few of them.
    let budget = request.node_budget.saturating_sub(16).max(1);
    let mut truncated = false;
    while levels.len() <= max_generations {
        let current = levels[levels.len() - 1].clone();
        let count: usize = current
            .clone()
            .map(|index| tree.parents(occurrences[index].person).iter().count())
            .sum();
        if count == 0 {
            break;
        }
        if occurrences.len() + count > budget {
            truncated = true;
            break;
        }
        let start = occurrences.len();
        for index in current {
            for (slot, parent) in tree.parents(occurrences[index].person).iter() {
                let slot_index = match slot {
                    ParentSlot::First => 0,
                    ParentSlot::Second => 1,
                };
                let sosa = occurrences[index]
                    .sosa
                    .as_ref()
                    .map(|sosa| sosa.parent(slot));
                occurrences[index].parents[slot_index] = Some(occurrences.len());
                occurrences.push(Occurrence {
                    person: parent,
                    sosa,
                    parents: [None, None],
                    offset: 0.0,
                    x: 0.0,
                });
            }
        }
        levels.push(start..occurrences.len());
    }
    (occurrences, levels, truncated)
}

/// Computes the horizontal position of every ancestor occurrence.
fn place_ancestors(
    occurrences: &mut [Occurrence],
    levels: &[Range<usize>],
    config: &TreeViewConfig,
) {
    let half_card = config.card.width / 2.0;
    let mut contours: Vec<Option<Contour>> = Vec::new();
    contours.resize_with(occurrences.len(), || None);

    // Deepest generation first: parents are laid out before their child.
    for level in levels.iter().rev() {
        for index in level.clone() {
            let [first, second] = occurrences[index].parents;
            let mut contour = match (first, second) {
                (None, None) => Vec::new(),
                (Some(only), None) | (None, Some(only)) => {
                    occurrences[only].offset = 0.0;
                    contours[only].take().unwrap_or_default()
                }
                (Some(left), Some(right)) => {
                    let left_contour = contours[left].take().unwrap_or_default();
                    let right_contour = contours[right].take().unwrap_or_default();
                    let distance = separation(&left_contour, &right_contour, config);
                    occurrences[left].offset = -distance / 2.0;
                    occurrences[right].offset = distance / 2.0;
                    merge(left_contour, right_contour, distance)
                }
            };
            contour.push((-half_card, half_card));
            contours[index] = Some(contour);
        }
    }

    // Absolute positions, from the selected person up.
    for level in levels {
        for index in level.clone() {
            let x = occurrences[index].x;
            for parent in occurrences[index].parents.into_iter().flatten() {
                occurrences[parent].x = x + occurrences[parent].offset;
            }
        }
    }
}

/// Distance between the centres of two neighbouring subtrees so that their
/// contours keep the required gaps: the couple gap between the two parents
/// themselves, the branch gap between their ancestors.
fn separation(left: &Contour, right: &Contour, config: &TreeViewConfig) -> f32 {
    let mut distance: f32 = config.card.width + config.couple_gap;
    // Generation 0 of both contours is their last element.
    for (generation, ((_, left_right), (right_left, _))) in
        left.iter().rev().zip(right.iter().rev()).enumerate()
    {
        let gap = if generation == 0 {
            config.couple_gap
        } else {
            config.branch_gap
        };
        distance = distance.max(left_right - right_left + gap);
    }
    distance
}

/// Contour of two subtrees placed `distance` apart, relative to the point
/// halfway between them.
fn merge(left: Contour, right: Contour, distance: f32) -> Contour {
    let half = distance / 2.0;
    let (mut longer, shorter, longer_shift, shorter_shift) = if left.len() >= right.len() {
        (left, right, -half, half)
    } else {
        (right, left, half, -half)
    };
    for extent in &mut longer {
        extent.0 += longer_shift;
        extent.1 += longer_shift;
    }
    let offset = longer.len() - shorter.len();
    for (target, (left_edge, right_edge)) in longer[offset..].iter_mut().zip(shorter) {
        target.0 = target.0.min(left_edge + shorter_shift);
        target.1 = target.1.max(right_edge + shorter_shift);
    }
    longer
}

/// The siblings drawn beside a person.
#[derive(Debug, Default)]
struct PlacedSiblings {
    /// Nodes of the full siblings.
    full: Vec<usize>,
    /// Nodes of the half-siblings, with the slot of the person's parent they
    /// share.
    half: Vec<(usize, ParentSlot)>,
    /// Cards placed on the left and on the right of the person.
    left: usize,
    right: usize,
}

/// Where siblings are drawn beside a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// Those born before the person on the left, the others on the right.
    Around,
    /// All of them on the left, the youngest closest.
    Left,
    /// All of them on the right, the eldest closest.
    Right,
}

fn slot_index(slot: ParentSlot) -> usize {
    match slot {
        ParentSlot::First => 0,
        ParentSlot::Second => 1,
    }
}

/// Places the close relatives of the selected person: their siblings
/// around them, the siblings of the parent in the first slot on that
/// parent's left and those of the parent in the second slot on that
/// parent's right. Returns each group with the occurrence it is drawn
/// beside.
fn place_close_relatives(
    builder: &mut Builder,
    tree: &FamilyTree,
    request: &TreeViewRequest,
    occurrences: &[Occurrence],
    occurrence_nodes: &[usize],
) -> Vec<(usize, PlacedSiblings)> {
    let mut groups: Vec<(usize, Side, Role, Vec<Sibling>)> = vec![(
        0,
        Side::Around,
        Role::Sibling,
        tree.siblings(request.selected),
    )];
    for (slot, side) in [
        (ParentSlot::First, Side::Left),
        (ParentSlot::Second, Side::Right),
    ] {
        if let Some(parent) = occurrences[0].parents[slot_index(slot)] {
            let siblings = tree.siblings(occurrences[parent].person);
            groups.push((parent, side, Role::ParentSibling, siblings));
        }
    }
    groups.retain(|group| !group.3.is_empty());
    if groups.is_empty() {
        return Vec::new();
    }
    // A relative can also be an ancestor of the root person.
    let smallest = if request.sosa.is_some() {
        smallest_numbers(tree)
    } else {
        HashMap::new()
    };
    groups
        .into_iter()
        .map(|(occurrence, side, role, siblings)| {
            let beside = Beside {
                person: occurrences[occurrence].person,
                node: occurrence_nodes[occurrence],
                side,
                role,
            };
            let placed = builder.place_siblings(tree, &beside, siblings, &smallest);
            (occurrence, placed)
        })
        .collect()
}

/// The card siblings are drawn beside.
struct Beside {
    person: PersonId,
    node: usize,
    side: Side,
    role: Role,
}

struct Builder {
    config: TreeViewConfig,
    nodes: Vec<Node>,
    /// Final position of each node pushed, once rows are sorted.
    order: Vec<usize>,
    families: Vec<(Vec<usize>, Vec<usize>, usize)>,
}

impl Builder {
    fn new(config: TreeViewConfig) -> Self {
        Self {
            config,
            nodes: Vec::new(),
            order: Vec::new(),
            families: Vec::new(),
        }
    }

    fn push(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// Places the siblings of a person beside their card, on the same row,
    /// in birth order (then by identifier) from left to right.
    fn place_siblings(
        &mut self,
        tree: &FamilyTree,
        beside: &Beside,
        siblings: Vec<Sibling>,
        smallest: &HashMap<PersonId, Sosa>,
    ) -> PlacedSiblings {
        let birth = |person: PersonId| {
            tree.unique_event(person, EventKind::Birth)
                .map_or(Date::Unknown, |event| event.date)
        };
        let order = |a: PersonId, b: PersonId| {
            compare_chronologically(&birth(a), &birth(b)).then(a.cmp(&b))
        };
        let (mut before, mut after): (Vec<_>, Vec<_>) =
            siblings.into_iter().partition(|sibling| match beside.side {
                Side::Around => order(sibling.person, beside.person).is_lt(),
                Side::Left => true,
                Side::Right => false,
            });
        before.sort_by(|a, b| order(a.person, b.person));
        after.sort_by(|a, b| order(a.person, b.person));
        let parents = tree.parents(beside.person);
        let card = self.config.card;
        let step = card.width + self.config.couple_gap;
        let anchor = &self.nodes[beside.node];
        let (center, top, generation) = (anchor.rect.center_x(), anchor.rect.y, anchor.generation);
        let mut placed = PlacedSiblings {
            left: before.len(),
            right: after.len(),
            ..PlacedSiblings::default()
        };
        let positions = before
            .iter()
            .rev()
            .enumerate()
            .map(|(rank, sibling)| (sibling, -(rank as f32 + 1.0)))
            .chain(
                after
                    .iter()
                    .enumerate()
                    .map(|(rank, sibling)| (sibling, rank as f32 + 1.0)),
            );
        for (sibling, offset) in positions {
            let node = self.push(Node {
                person: sibling.person,
                role: beside.role,
                generation,
                sosa: smallest.get(&sibling.person).cloned(),
                rect: Rect::centered_at(center + offset * step, top, card),
            });
            if sibling.full {
                placed.full.push(node);
            } else {
                let shared = tree
                    .parents(sibling.person)
                    .iter()
                    .find_map(|(_, parent)| parents.slot_of(parent));
                if let Some(slot) = shared {
                    placed.half.push((node, slot));
                }
            }
        }
        placed
    }

    /// Places the partners of the selected person beside them, past their
    /// siblings, and their children below them.
    fn place_descendants(
        &mut self,
        tree: &FamilyTree,
        request: &TreeViewRequest,
        selected: usize,
        siblings: Option<&PlacedSiblings>,
    ) {
        let person = request.selected;
        let children = tree.children(person);
        if children.is_empty() {
            return;
        }
        let card = self.config.card;
        let step = card.width + self.config.couple_gap;
        let row_height = card.height + self.config.generation_gap;
        let center = self.nodes[selected].rect.center_x();

        // The child along the current line, whose Sosa number follows from
        // the selected person's.
        let main_child = request
            .sosa
            .as_ref()
            .and_then(Sosa::child)
            .and_then(|sosa| sosa.resolve(tree).map(|child| (child, sosa)))
            .filter(|(child, _)| children.contains(child));

        // Children grouped by their other parent, the main child's group first.
        let mut groups: Vec<(Option<PersonId>, ParentSlot, Vec<PersonId>)> = Vec::new();
        let mut sorted_children = children.to_vec();
        sorted_children
            .sort_by_key(|child| (Some(*child) != main_child.as_ref().map(|m| m.0), *child));
        for child in sorted_children {
            let parents = tree.parents(child);
            let Some(slot) = parents.slot_of(person) else {
                continue;
            };
            let partner = parents.get(slot.other());
            match groups.iter_mut().find(|group| group.0 == partner) {
                Some(group) => group.2.push(child),
                None => groups.push((partner, slot, vec![child])),
            }
        }

        let needs_lookup = groups.len() > 1
            || groups.iter().any(|group| group.2.len() > 1)
            || main_child.is_none();
        let smallest = if needs_lookup && request.sosa.is_some() {
            smallest_numbers(tree)
        } else {
            HashMap::new()
        };
        let number_of = |person: PersonId| smallest.get(&person).cloned();

        // Partners beside the selected person, past their siblings, on the
        // side of their slot: when the selected person is in the first
        // slot, the partner is drawn on the right (mother's side), and the
        // opposite.
        let (mut left, mut right) = siblings.map_or((0.0, 0.0), |siblings| {
            (siblings.left as f32 * step, siblings.right as f32 * step)
        });
        let mut placed: Vec<(f32, Vec<PersonId>, Option<usize>)> = Vec::new();
        for (group_index, (partner, slot, members)) in groups.into_iter().enumerate() {
            let partner_node = partner.map(|partner| {
                let x = if slot == ParentSlot::First {
                    right += step;
                    center + right
                } else {
                    left += step;
                    center - left
                };
                let sosa = match (&main_child, group_index) {
                    (Some((_, child_sosa)), 0) => Some(child_sosa.parent(slot.other())),
                    _ => number_of(partner),
                };
                self.push(Node {
                    person: partner,
                    role: Role::Partner,
                    generation: 0,
                    sosa,
                    rect: Rect::centered_at(x, 0.0, card),
                })
            });
            let couple_center = partner_node.map_or(center, |node| {
                (center + self.nodes[node].rect.center_x()) / 2.0
            });
            placed.push((couple_center, members, partner_node));
        }

        // Children, each group centred under its couple, pushed apart when
        // groups would overlap.
        placed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut next_free = f32::NEG_INFINITY;
        for (group_index, (couple_center, members, partner_node)) in placed.into_iter().enumerate()
        {
            let count = members.len() as f32;
            let width = count * card.width + (count - 1.0) * self.config.couple_gap;
            let start = (couple_center - width / 2.0).max(next_free);
            next_free = start + width + self.config.branch_gap;
            let mut child_nodes = Vec::with_capacity(members.len());
            for (position, child) in members.into_iter().enumerate() {
                let x = start + position as f32 * step + card.width / 2.0;
                let sosa = match &main_child {
                    Some((main, sosa)) if *main == child => Some(sosa.clone()),
                    _ => number_of(child),
                };
                child_nodes.push(self.push(Node {
                    person: child,
                    role: Role::Child,
                    generation: -1,
                    sosa,
                    rect: Rect::centered_at(x, row_height, card),
                }));
            }
            let mut parents = vec![selected];
            parents.extend(partner_node);
            self.families.push((parents, child_nodes, group_index));
        }
    }

    /// Sorts nodes by generation (top row first), then from left to right.
    fn sort_rows(&mut self) {
        let mut indices: Vec<usize> = (0..self.nodes.len()).collect();
        indices.sort_by(|a, b| {
            let (a, b) = (&self.nodes[*a], &self.nodes[*b]);
            b.generation
                .cmp(&a.generation)
                .then(a.rect.x.total_cmp(&b.rect.x))
        });
        let mut order = vec![0; self.nodes.len()];
        for (position, index) in indices.iter().enumerate() {
            order[*index] = position;
        }
        let mut nodes: Vec<Option<Node>> = std::mem::take(&mut self.nodes)
            .into_iter()
            .map(Some)
            .collect();
        self.nodes = indices
            .iter()
            .filter_map(|index| nodes[*index].take())
            .collect();
        for family in &mut self.families {
            for index in family.0.iter_mut().chain(family.1.iter_mut()) {
                *index = order[*index];
            }
        }
        self.order = order;
    }

    /// Gives each card its height, `card_height` of its person but never
    /// less than the configured one, and places the rows again: each as
    /// tall as its tallest card, the selected person's row keeping its top
    /// at y = 0, the generation gap between rows.
    fn set_heights(&mut self, mut card_height: impl FnMut(PersonId) -> f32) {
        let minimum = self.config.card.height;
        let mut row_heights: HashMap<i32, f32> = HashMap::new();
        for node in &mut self.nodes {
            node.rect.height = card_height(node.person).max(minimum);
            let row = row_heights.entry(node.generation).or_insert(minimum);
            *row = row.max(node.rect.height);
        }
        let gap = self.config.generation_gap;
        let mut generations: Vec<i32> = row_heights.keys().copied().collect();
        generations.sort_unstable();
        let mut tops: HashMap<i32, f32> = HashMap::with_capacity(generations.len());
        // Ancestors upwards from the selected person's row, children
        // downwards.
        let mut top = 0.0;
        for generation in generations.iter().copied().filter(|g| *g >= 0) {
            if generation > 0 {
                top -= gap + row_heights[&generation];
            }
            tops.insert(generation, top);
        }
        let mut bottom = row_heights.get(&0).copied().unwrap_or(minimum);
        for generation in generations.iter().rev().copied().filter(|g| *g < 0) {
            tops.insert(generation, bottom + gap);
            bottom += gap + row_heights[&generation];
        }
        for node in &mut self.nodes {
            node.rect.y = tops[&node.generation];
        }
    }

    fn final_index(&self, pushed: usize) -> usize {
        self.order[pushed]
    }

    /// Records a family: parents above, children below. `lane` offsets the
    /// horizontal line of families sharing a parent, so that they stay
    /// distinguishable.
    fn connect(&mut self, parents: &[usize], children: &[usize], lane: usize) {
        self.families
            .push((parents.to_vec(), children.to_vec(), lane));
    }

    fn finish(self, selected: usize, generations: u32, truncated: bool) -> TreeLayout {
        let Builder {
            config,
            nodes,
            families,
            ..
        } = self;

        let mut rows: Vec<Row> = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            match rows.last_mut() {
                Some(row) if row.top == node.rect.y => {
                    row.nodes.end = index + 1;
                    row.height = row.height.max(node.rect.height);
                }
                _ => rows.push(Row {
                    top: node.rect.y,
                    height: node.rect.height,
                    nodes: index..index + 1,
                }),
            }
        }
        // The bottom of each generation's row: its tallest card.
        let row_bottoms: HashMap<i32, f32> = rows
            .iter()
            .filter_map(|row| {
                let node = nodes.get(row.nodes.start)?;
                Some((node.generation, row.top + row.height))
            })
            .collect();

        // Connector segments, grouped by the gap between two rows.
        let mut by_gap: HashMap<i32, Vec<Segment>> = HashMap::new();
        for (parents, children, lane) in &families {
            let (Some(first_parent), Some(first_child)) = (parents.first(), children.first())
            else {
                continue;
            };
            // The horizontal line runs in the middle of the gap under the
            // parents' row; each parent's line starts from their own card.
            let parent_row_bottom = row_bottoms
                .get(&nodes[*first_parent].generation)
                .copied()
                .unwrap_or_else(|| nodes[*first_parent].rect.bottom());
            let child_top = nodes[*first_child].rect.y;
            let middle = (parent_row_bottom + child_top) / 2.0 + *lane as f32 * 6.0;
            let segments = by_gap.entry(nodes[*first_child].generation).or_default();
            let mut low = f32::INFINITY;
            let mut high = f32::NEG_INFINITY;
            for parent in parents {
                let rect = nodes[*parent].rect;
                let x = rect.center_x();
                segments.push(Segment::new(
                    Point::new(x, rect.bottom()),
                    Point::new(x, middle),
                ));
                low = low.min(x);
                high = high.max(x);
            }
            for child in children {
                let x = nodes[*child].rect.center_x();
                segments.push(Segment::new(
                    Point::new(x, middle),
                    Point::new(x, child_top),
                ));
                low = low.min(x);
                high = high.max(x);
            }
            if high > low {
                segments.push(Segment::new(
                    Point::new(low, middle),
                    Point::new(high, middle),
                ));
            }
        }
        let mut gaps: Vec<(i32, Vec<Segment>)> = by_gap.into_iter().collect();
        // Top gap first (higher child generations are higher up).
        gaps.sort_by_key(|gap| std::cmp::Reverse(gap.0));
        let mut segments = Vec::new();
        let mut bands = Vec::new();
        for (_, gap_segments) in gaps {
            let start = segments.len();
            let (top, bottom) = gap_segments.iter().fold(
                (f32::INFINITY, f32::NEG_INFINITY),
                |(top, bottom), segment| {
                    let bounds = segment.bounds();
                    (top.min(bounds.y), bottom.max(bounds.bottom()))
                },
            );
            segments.extend(gap_segments);
            bands.push(Band {
                top,
                bottom,
                segments: start..segments.len(),
            });
        }

        let bounds = nodes
            .iter()
            .map(|node| node.rect)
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

        TreeLayout {
            config,
            nodes,
            rows,
            segments,
            bands,
            selected: NodeId::from_index(selected),
            bounds,
            first_occurrence,
            repeated,
            generations,
            truncated,
        }
    }
}

#[cfg(test)]
mod tests;
