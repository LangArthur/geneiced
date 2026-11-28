//! How two persons of a tree are related ("second cousin", "father-in-law"...)
//! and the chain of persons that links them.
//!
//! **Blood ties.** Two persons are related by blood through a common
//! ancestor when one line goes up from each of them to that ancestor and the
//! two lines meet nowhere else (a person may be their own "ancestor": the
//! direct line). With pedigree collapse, two persons can be related in
//! several ways at once, for example both second and third cousins: every
//! common ancestor that has such a pair of lines gives one tie, through the
//! shortest pair of lines. When the two persons at the top of both lines have
//! the same two parents, the tie goes through that couple (a full
//! relationship, as opposed to a half one through a single ancestor).
//!
//! **Ties by marriage.** Without a blood tie, two persons may still be
//! partners (the two parents of a child), or in-laws named by a word:
//! parent-in-law and their ancestors, child-in-law and their descendants,
//! sibling-in-law, step-parent and step-child. Otherwise they are not
//! related, and the chain goes through their closest common descendant.

use std::cmp::Reverse;
use std::collections::hash_map::Entry;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use crate::event::EventKind;
use crate::id::PersonId;
use crate::relationship::ParentSlot;
use crate::tree::FamilyTree;

/// Blood ties listed at most; the others are counted.
pub const MAX_TIES: usize = 20;

/// What a person is to another one. Generations count the steps between
/// them: 1 for a parent, 2 for a grandparent, and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Relation {
    /// Parent (1), grandparent (2)...
    Ancestor(u32),
    /// Child (1), grandchild (2)...
    Descendant(u32),
    Sibling {
        half: bool,
    },
    /// Uncle or aunt (1), great-uncle (2)...: the sibling of an ancestor.
    Uncle {
        generations: u32,
        half: bool,
    },
    /// Nephew or niece (1), great-nephew (2)...: the descendant of a sibling.
    Nephew {
        generations: u32,
        half: bool,
    },
    /// First cousin (degree 1), second cousin (2)..., `removed` generations
    /// apart. `older` tells whether the cousin belongs to the older
    /// generation (for example a parent's first cousin).
    Cousin {
        degree: u32,
        removed: u32,
        older: bool,
        half: bool,
    },
    /// The other parent of a child; `married` when a marriage event links
    /// them.
    Partner {
        married: bool,
    },
    /// Parent (1), grandparent (2)... of a partner.
    ParentInLaw(u32),
    /// Partner of a child (1), of a grandchild (2)...
    ChildInLaw(u32),
    /// Sibling of a partner, or partner of a sibling.
    SiblingInLaw,
    /// Partner of a parent (1), of a grandparent (2)..., who is not an
    /// ancestor.
    StepParent(u32),
    /// Child (1), grandchild (2)... of a partner, who is not a descendant.
    StepChild(u32),
}

impl Relation {
    /// The relation through a common ancestor reached `up` generations above
    /// the first person and `down` generations above the second one.
    /// `None` when both are zero (the same person).
    pub fn from_lines(up: u32, down: u32, half: bool) -> Option<Relation> {
        Some(match (up, down) {
            (0, 0) => return None,
            (0, down) => Relation::Descendant(down),
            (up, 0) => Relation::Ancestor(up),
            (1, 1) => Relation::Sibling { half },
            (1, down) => Relation::Nephew {
                generations: down - 1,
                half,
            },
            (up, 1) => Relation::Uncle {
                generations: up - 1,
                half,
            },
            (up, down) => Relation::Cousin {
                degree: up.min(down) - 1,
                removed: up.abs_diff(down),
                older: up > down,
                half,
            },
        })
    }

    /// What the first person is to the second one.
    pub fn inverse(self) -> Relation {
        match self {
            Relation::Ancestor(generations) => Relation::Descendant(generations),
            Relation::Descendant(generations) => Relation::Ancestor(generations),
            Relation::Sibling { half } => Relation::Sibling { half },
            Relation::Uncle { generations, half } => Relation::Nephew { generations, half },
            Relation::Nephew { generations, half } => Relation::Uncle { generations, half },
            Relation::Cousin {
                degree,
                removed,
                older,
                half,
            } => Relation::Cousin {
                degree,
                removed,
                older: removed > 0 && !older,
                half,
            },
            Relation::Partner { married } => Relation::Partner { married },
            Relation::ParentInLaw(generations) => Relation::ChildInLaw(generations),
            Relation::ChildInLaw(generations) => Relation::ParentInLaw(generations),
            Relation::SiblingInLaw => Relation::SiblingInLaw,
            Relation::StepParent(generations) => Relation::StepChild(generations),
            Relation::StepChild(generations) => Relation::StepParent(generations),
        }
    }

    /// Whether the relation is a blood relationship.
    pub fn is_blood(self) -> bool {
        matches!(
            self,
            Relation::Ancestor(_)
                | Relation::Descendant(_)
                | Relation::Sibling { .. }
                | Relation::Uncle { .. }
                | Relation::Nephew { .. }
                | Relation::Cousin { .. }
        )
    }
}

/// A move along a chain of persons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// To a parent.
    Up,
    /// To a child.
    Down,
    /// To a spouse with no child in common, in the same generation.
    /// Partners with a common child are linked through that child instead.
    Spouse,
}

impl Step {
    /// How far the step takes a chain, to find the closest tie: a marriage
    /// without a child is as close as one with a child (down to the child,
    /// then up to the other parent).
    fn cost(self) -> usize {
        match self {
            Step::Up | Step::Down => 1,
            Step::Spouse => 2,
        }
    }
}

/// A place of a chain: one person, or the two common ancestors of a full
/// relationship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChainNode {
    Person(PersonId),
    /// The first is in the first parent slot of the child below them.
    Couple(PersonId, PersonId),
}

impl ChainNode {
    pub fn persons(self) -> impl Iterator<Item = PersonId> {
        let (first, second) = match self {
            ChainNode::Person(person) => (person, None),
            ChainNode::Couple(a, b) => (a, Some(b)),
        };
        std::iter::once(first).chain(second)
    }
}

/// The persons linking a first person to a second one: `nodes[0]` is the
/// first person, and `steps[i]` goes from `nodes[i]` to `nodes[i + 1]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chain {
    nodes: Vec<ChainNode>,
    steps: Vec<Step>,
}

impl Chain {
    pub fn nodes(&self) -> &[ChainNode] {
        &self.nodes
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Builds a chain from persons and the steps between them. `None` when
    /// a person appears twice or the steps do not match the persons.
    fn of_persons(persons: Vec<PersonId>, steps: Vec<Step>) -> Option<Chain> {
        if steps.len() + 1 != persons.len() {
            return None;
        }
        let mut seen = HashSet::with_capacity(persons.len());
        if !persons.iter().all(|person| seen.insert(*person)) {
            return None;
        }
        Some(Chain {
            nodes: persons.into_iter().map(ChainNode::Person).collect(),
            steps,
        })
    }

    /// How far the chain goes, to find the closest tie.
    fn cost(&self) -> usize {
        self.steps.iter().map(|step| step.cost()).sum()
    }
}

/// One way two persons are related.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tie {
    /// What the second person is to the first one.
    pub relation: Relation,
    /// What the first person is to the second one.
    pub inverse: Relation,
    /// From the first person to the second one.
    pub chain: Chain,
}

impl Tie {
    fn new(relation: Relation, chain: Chain) -> Self {
        Self {
            relation,
            inverse: relation.inverse(),
            chain,
        }
    }
}

/// How two persons are related.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kinship {
    SamePerson,
    /// Blood ties, closest first, at most [`MAX_TIES`]; `omitted` more exist.
    Blood {
        ties: Vec<Tie>,
        omitted: usize,
    },
    /// No blood tie, but a named tie by marriage (the closest one).
    Affinity(Tie),
    /// No tie with a name. The chain goes through their closest common
    /// descendant, when they have one.
    Unrelated {
        chain: Option<Chain>,
    },
}

/// How `second` is related to `first`. `None` when one of them is not in
/// the tree.
pub fn kinship(tree: &FamilyTree, first: PersonId, second: PersonId) -> Option<Kinship> {
    tree.person(first)?;
    tree.person(second)?;
    if first == second {
        return Some(Kinship::SamePerson);
    }
    let mut ties = blood_ties(tree, first, second);
    if !ties.is_empty() {
        let omitted = ties.len().saturating_sub(MAX_TIES);
        ties.truncate(MAX_TIES);
        return Some(Kinship::Blood { ties, omitted });
    }
    if let Some(tie) = affinity(tree, first, second) {
        return Some(Kinship::Affinity(tie));
    }
    Some(Kinship::Unrelated {
        chain: through_common_descendant(tree, first, second),
    })
}

/// A blood tie before it is turned into a [`Tie`]: the lines from each
/// person up to the common ancestor, both included.
#[derive(Debug, Clone)]
struct Lines {
    ancestor: PersonId,
    first: Vec<PersonId>,
    second: Vec<PersonId>,
}

impl Lines {
    fn up(&self) -> u32 {
        generations(self.first.len())
    }

    fn down(&self) -> u32 {
        generations(self.second.len())
    }

    fn length(&self) -> u32 {
        self.up() + self.down()
    }

    /// The persons below the ancestor at the top of each line, when neither
    /// person is the ancestor.
    fn tops(&self) -> Option<(PersonId, PersonId)> {
        let top = |line: &[PersonId]| line.len().checked_sub(2).map(|index| line[index]);
        Some((top(&self.first)?, top(&self.second)?))
    }
}

/// Number of steps along a line of `persons` persons.
fn generations(persons: usize) -> u32 {
    u32::try_from(persons.saturating_sub(1)).unwrap_or(u32::MAX)
}

/// Every blood tie between two distinct persons, closest first.
fn blood_ties(tree: &FamilyTree, first: PersonId, second: PersonId) -> Vec<Tie> {
    let first_side = tree.ancestors_and_self(first);
    let second_side = tree.ancestors_and_self(second);
    let mut common: Vec<PersonId> = first_side
        .iter()
        .copied()
        .filter(|person| second_side.contains(person))
        .collect();
    common.sort();

    let mut found: Vec<Lines> = Vec::new();
    for ancestor in common {
        if !may_branch(tree, ancestor, first, second, &first_side, &second_side) {
            continue;
        }
        if let Some((first_line, second_line)) =
            disjoint_lines(tree, ancestor, first, second, &first_side, &second_side)
        {
            found.push(Lines {
                ancestor,
                first: first_line,
                second: second_line,
            });
        }
    }

    // Couples: when the persons at the top of both lines have the same two
    // parents, the tie goes through both of them. The other parent is then
    // not listed on their own, unless they also have a closer tie.
    let length_of: HashMap<PersonId, u32> = found
        .iter()
        .map(|lines| (lines.ancestor, lines.length()))
        .collect();
    let mut ties: Vec<(Lines, ChainNode)> = found
        .into_iter()
        .map(|lines| {
            let node = couple_partner(tree, &lines).map_or(
                ChainNode::Person(lines.ancestor),
                |(partner, slot)| match slot {
                    ParentSlot::First => ChainNode::Couple(lines.ancestor, partner),
                    ParentSlot::Second => ChainNode::Couple(partner, lines.ancestor),
                },
            );
            (lines, node)
        })
        .collect();
    // Closest first; at equal length, couples come first so that they
    // absorb the separate tie of their other member.
    ties.sort_by(|(a, a_node), (b, b_node)| {
        a.length()
            .cmp(&b.length())
            .then(a.up().abs_diff(a.down()).cmp(&b.up().abs_diff(b.down())))
            .then(
                matches!(b_node, ChainNode::Couple(..))
                    .cmp(&matches!(a_node, ChainNode::Couple(..))),
            )
            .then(a.ancestor.cmp(&b.ancestor))
    });
    let mut merged: HashSet<PersonId> = HashSet::new();
    ties.retain(|(lines, node)| {
        if merged.contains(&lines.ancestor) {
            return false;
        }
        for member in node.persons() {
            if member != lines.ancestor && length_of.get(&member) == Some(&lines.length()) {
                merged.insert(member);
            }
        }
        // A later tie through the same couple is the same tie.
        merged.insert(lines.ancestor);
        true
    });
    ties.into_iter()
        .filter_map(|(lines, node)| {
            let half = lines.tops().is_some() && matches!(node, ChainNode::Person(_));
            let relation = Relation::from_lines(lines.up(), lines.down(), half)?;
            Some(Tie::new(relation, blood_chain(&lines, node)))
        })
        .collect()
}

/// The other common ancestor of a tie, when the persons at the top of both
/// lines have the same two parents, with the slot of the tie's ancestor.
fn couple_partner(tree: &FamilyTree, lines: &Lines) -> Option<(PersonId, ParentSlot)> {
    let (top_first, top_second) = lines.tops()?;
    let parents = tree.parents(top_first);
    let partner = parents.partner_of(lines.ancestor)?;
    tree.parents(top_second).slot_of(partner)?;
    Some((partner, parents.slot_of(lines.ancestor)?))
}

/// The chain of a blood tie: up the first line to the ancestor (or couple),
/// then down the second line.
fn blood_chain(lines: &Lines, top: ChainNode) -> Chain {
    let below = |line: &[PersonId]| line[..line.len() - 1].to_vec();
    let first = below(&lines.first);
    let mut second = below(&lines.second);
    second.reverse();
    let mut steps = vec![Step::Up; first.len()];
    steps.extend(std::iter::repeat_n(Step::Down, second.len()));
    let nodes = first
        .into_iter()
        .map(ChainNode::Person)
        .chain(std::iter::once(top))
        .chain(second.into_iter().map(ChainNode::Person))
        .collect();
    Chain { nodes, steps }
}

/// Whether two lines from `ancestor` may part at once: they must start with
/// different children, unless the ancestor is one of the two persons. Most
/// common ancestors fail this cheap test, which spares the search of lines.
fn may_branch(
    tree: &FamilyTree,
    ancestor: PersonId,
    first: PersonId,
    second: PersonId,
    first_side: &HashSet<PersonId>,
    second_side: &HashSet<PersonId>,
) -> bool {
    if ancestor == first || ancestor == second {
        return true;
    }
    let children = tree.children(ancestor);
    children.iter().any(|toward_first| {
        first_side.contains(toward_first)
            && children.iter().any(|toward_second| {
                toward_second != toward_first && second_side.contains(toward_second)
            })
    })
}

/// The shortest pair of lines going up from `first` and from `second` to
/// `ancestor` that share no person but the ancestor, both persons included
/// at the start and the ancestor at the end. `None` when no such pair
/// exists.
///
/// This is a minimum-cost flow of two units from both persons to the
/// ancestor, each person carrying at most one unit (successive shortest
/// paths, with potentials so that Dijkstra's algorithm applies to the
/// residual graph). Only the persons between the ancestor and the two
/// persons take part.
fn disjoint_lines(
    tree: &FamilyTree,
    ancestor: PersonId,
    first: PersonId,
    second: PersonId,
    first_side: &HashSet<PersonId>,
    second_side: &HashSet<PersonId>,
) -> Option<(Vec<PersonId>, Vec<PersonId>)> {
    // The persons descending from the ancestor towards either person, in a
    // deterministic order.
    let mut persons = vec![ancestor];
    let mut index: HashMap<PersonId, usize> = HashMap::from([(ancestor, 0)]);
    let mut position = 0;
    while let Some(&person) = persons.get(position) {
        position += 1;
        let mut children: Vec<PersonId> = tree
            .children(person)
            .iter()
            .copied()
            .filter(|child| first_side.contains(child) || second_side.contains(child))
            .collect();
        children.sort();
        for child in children {
            if let Entry::Vacant(entry) = index.entry(child) {
                entry.insert(persons.len());
                persons.push(child);
            }
        }
    }
    let (&first_index, &second_index) = (index.get(&first)?, index.get(&second)?);

    // Each person is split into an entry node (2i) and an exit node
    // (2i + 1) joined by an edge of capacity 1; the ancestor's entry node is
    // the sink. Moving to a parent costs 1.
    let mut flow = Flow::new(2 * persons.len() + 1);
    let source = 2 * persons.len();
    let sink = 0;
    for (i, person) in persons.iter().enumerate() {
        if i != 0 {
            flow.add_edge(2 * i, 2 * i + 1, 0);
        }
        for (_, parent) in tree.parents(*person).iter() {
            if let Some(&j) = index.get(&parent) {
                flow.add_edge(2 * i + 1, 2 * j, 1);
            }
        }
    }
    flow.add_edge(source, 2 * first_index, 0);
    flow.add_edge(source, 2 * second_index, 0);
    if !flow.augment(source, sink) || !flow.augment(source, sink) {
        return None;
    }

    let line = |start: usize| -> Option<Vec<PersonId>> {
        let mut line = vec![persons[start]];
        let mut node = 2 * start;
        let mut guard = 0;
        while node != sink {
            node = flow.used_edge_from(node)?;
            if node.is_multiple_of(2) {
                line.push(persons[node / 2]);
            }
            guard += 1;
            if guard > 2 * persons.len() + 2 {
                return None;
            }
        }
        Some(line)
    };
    Some((line(first_index)?, line(second_index)?))
}

/// A unit-capacity flow network, for [`disjoint_lines`].
#[derive(Debug)]
struct Flow {
    edges: Vec<Edge>,
    outgoing: Vec<Vec<usize>>,
    /// Potentials: shortest distances from the source in the residual graph
    /// of the previous search.
    potential: Vec<Option<i64>>,
}

#[derive(Debug, Clone, Copy)]
struct Edge {
    to: usize,
    capacity: u8,
    cost: i64,
    /// Whether the edge is part of the network rather than a residual one.
    forward: bool,
}

impl Flow {
    fn new(nodes: usize) -> Self {
        Self {
            edges: Vec::new(),
            outgoing: vec![Vec::new(); nodes],
            potential: vec![Some(0); nodes],
        }
    }

    fn add_edge(&mut self, from: usize, to: usize, cost: i64) {
        // Edge 2k is the network edge, 2k + 1 its residual reverse edge.
        self.outgoing[from].push(self.edges.len());
        self.edges.push(Edge {
            to,
            capacity: 1,
            cost,
            forward: true,
        });
        self.outgoing[to].push(self.edges.len());
        self.edges.push(Edge {
            to: from,
            capacity: 0,
            cost: -cost,
            forward: false,
        });
    }

    /// Sends one unit along the cheapest path from `source` to `sink`.
    /// Returns `false` when no path is left.
    fn augment(&mut self, source: usize, sink: usize) -> bool {
        let nodes = self.outgoing.len();
        let mut distance: Vec<Option<i64>> = vec![None; nodes];
        let mut through: Vec<Option<usize>> = vec![None; nodes];
        let mut queue = BinaryHeap::new();
        distance[source] = Some(0);
        queue.push(Reverse((0_i64, source)));
        while let Some(Reverse((reduced, node))) = queue.pop() {
            if distance[node].is_some_and(|best| reduced > best) {
                continue;
            }
            let Some(here) = self.potential[node] else {
                continue;
            };
            for &edge_index in &self.outgoing[node] {
                let edge = self.edges[edge_index];
                if edge.capacity == 0 {
                    continue;
                }
                // Nodes unreachable in the previous search stay unreachable.
                let Some(there) = self.potential[edge.to] else {
                    continue;
                };
                let next = reduced + edge.cost + here - there;
                if distance[edge.to].is_none_or(|best| next < best) {
                    distance[edge.to] = Some(next);
                    through[edge.to] = Some(edge_index);
                    queue.push(Reverse((next, edge.to)));
                }
            }
        }
        if distance[sink].is_none() {
            return false;
        }
        for (potential, reduced) in self.potential.iter_mut().zip(&distance) {
            *potential = match (*reduced, *potential) {
                (Some(reduced), Some(previous)) => Some(reduced + previous),
                _ => None,
            };
        }
        let mut node = sink;
        while node != source {
            let Some(edge_index) = through[node] else {
                return false;
            };
            self.edges[edge_index].capacity -= 1;
            self.edges[edge_index ^ 1].capacity += 1;
            node = self.edges[edge_index ^ 1].to;
        }
        true
    }

    /// The node reached from `node` by the network edge that carries flow.
    fn used_edge_from(&self, node: usize) -> Option<usize> {
        self.outgoing[node]
            .iter()
            .map(|&index| self.edges[index])
            .find(|edge| edge.forward && edge.capacity == 0)
            .map(|edge| edge.to)
    }
}

/// The partners of a person, sorted by partner: the other parents of their
/// children, each with their common child of smallest identifier, and the
/// partners of their marriages without a common child (`None`).
fn partners(tree: &FamilyTree, person: PersonId) -> Vec<(PersonId, Option<PersonId>)> {
    let mut partners: Vec<(PersonId, Option<PersonId>)> = Vec::new();
    for &child in tree.children(person) {
        let Some(partner) = tree.parents(child).partner_of(person) else {
            continue;
        };
        match partners.iter_mut().find(|(known, _)| *known == partner) {
            Some((_, Some(common))) => *common = (*common).min(child),
            _ => partners.push((partner, Some(child))),
        }
    }
    for event in tree.events_of(person) {
        if event.kind != EventKind::Marriage {
            continue;
        }
        for spouse in event.participants.others(person) {
            if !partners.iter().any(|(known, _)| *known == spouse) {
                partners.push((spouse, None));
            }
        }
    }
    partners.sort();
    partners
}

/// The persons and steps from `person` to their partner: down to their
/// common child and up to the partner, or side by side without one.
fn partner_link(
    person: PersonId,
    partner: PersonId,
    child: Option<PersonId>,
) -> (Vec<PersonId>, Vec<Step>) {
    match child {
        Some(child) => (vec![person, child, partner], vec![Step::Down, Step::Up]),
        None => (vec![person, partner], vec![Step::Spouse]),
    }
}

fn married(tree: &FamilyTree, a: PersonId, b: PersonId) -> bool {
    tree.events_of(a).iter().any(|event| {
        event.kind == EventKind::Marriage
            && event.participants.len() == 2
            && event.participants.contains(a)
            && event.participants.contains(b)
    })
}

/// The shortest line going up from `from` to `to`, both included.
fn line_up(tree: &FamilyTree, from: PersonId, to: PersonId) -> Option<Vec<PersonId>> {
    shortest_line(from, to, |person| {
        tree.parents(person)
            .iter()
            .map(|(_, parent)| parent)
            .collect()
    })
}

/// The shortest line going down from `from` to `to`, both included.
fn line_down(tree: &FamilyTree, from: PersonId, to: PersonId) -> Option<Vec<PersonId>> {
    shortest_line(from, to, |person| {
        let mut children = tree.children(person).to_vec();
        children.sort();
        children
    })
}

/// Breadth-first search from `from` to `to` along `next`.
fn shortest_line(
    from: PersonId,
    to: PersonId,
    next: impl Fn(PersonId) -> Vec<PersonId>,
) -> Option<Vec<PersonId>> {
    let mut previous: HashMap<PersonId, PersonId> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    let mut seen = HashSet::from([from]);
    while let Some(person) = queue.pop_front() {
        if person == to {
            let mut line = vec![to];
            let mut current = to;
            while let Some(&before) = previous.get(&current) {
                line.push(before);
                current = before;
            }
            line.reverse();
            return Some(line);
        }
        for neighbour in next(person) {
            if seen.insert(neighbour) {
                previous.insert(neighbour, person);
                queue.push_back(neighbour);
            }
        }
    }
    None
}

/// A parent shared by two distinct persons, the one of smallest identifier.
fn shared_parent(tree: &FamilyTree, a: PersonId, b: PersonId) -> Option<PersonId> {
    let theirs = tree.parents(b);
    tree.parents(a)
        .iter()
        .map(|(_, parent)| parent)
        .filter(|parent| theirs.slot_of(*parent).is_some())
        .min()
}

/// The closest named tie by marriage between two persons with no blood tie.
fn affinity(tree: &FamilyTree, first: PersonId, second: PersonId) -> Option<Tie> {
    use Step::{Down, Up};

    // Candidates in order of preference at equal length.
    let mut candidates: Vec<(Relation, Option<Chain>)> = Vec::new();
    let first_partners = partners(tree, first);
    let second_partners = partners(tree, second);

    if let Some(&(_, child)) = first_partners.iter().find(|(p, _)| *p == second) {
        let (persons, steps) = partner_link(first, second, child);
        candidates.push((
            Relation::Partner {
                married: married(tree, first, second),
            },
            Chain::of_persons(persons, steps),
        ));
    }
    // The second person is a relative of the first one's partner: the chain
    // goes to the partner, then along their line.
    for &(partner, child) in &first_partners {
        if partner == second {
            continue;
        }
        let (start, start_steps) = partner_link(first, partner, child);
        let through_partner = |rest: &[PersonId], rest_steps: &[Step]| {
            let mut persons = start.clone();
            persons.extend_from_slice(rest);
            let mut steps = start_steps.clone();
            steps.extend_from_slice(rest_steps);
            Chain::of_persons(persons, steps)
        };
        if let Some(line) = line_up(tree, partner, second) {
            candidates.push((
                Relation::ParentInLaw(generations(line.len())),
                through_partner(&line[1..], &vec![Up; line.len() - 1]),
            ));
        }
        if let Some(parent) = shared_parent(tree, partner, second) {
            candidates.push((
                Relation::SiblingInLaw,
                through_partner(&[parent, second], &[Up, Down]),
            ));
        }
        if let Some(line) = line_down(tree, partner, second) {
            candidates.push((
                Relation::StepChild(generations(line.len())),
                through_partner(&line[1..], &vec![Down; line.len() - 1]),
            ));
        }
    }
    // The second person is the partner of a relative of the first one: the
    // chain goes along the first one's line to that relative, then to their
    // partner.
    for &(partner, child) in &second_partners {
        if partner == first {
            continue;
        }
        let (end, end_steps) = partner_link(partner, second, child);
        let to_partner = |mut persons: Vec<PersonId>, mut steps: Vec<Step>| {
            persons.extend_from_slice(&end[1..]);
            steps.extend_from_slice(&end_steps);
            Chain::of_persons(persons, steps)
        };
        if let Some(line) = line_down(tree, first, partner) {
            let steps = vec![Down; line.len() - 1];
            candidates.push((
                Relation::ChildInLaw(generations(line.len())),
                to_partner(line, steps),
            ));
        }
        if let Some(parent) = shared_parent(tree, first, partner) {
            candidates.push((
                Relation::SiblingInLaw,
                to_partner(vec![first, parent, partner], vec![Up, Down]),
            ));
        }
        if let Some(line) = line_up(tree, first, partner) {
            let steps = vec![Up; line.len() - 1];
            candidates.push((
                Relation::StepParent(generations(line.len())),
                to_partner(line, steps),
            ));
        }
    }
    candidates
        .into_iter()
        .filter_map(|(relation, chain)| Some((relation, chain?)))
        .min_by_key(|(_, chain)| chain.cost())
        .map(|(relation, chain)| Tie::new(relation, chain))
}

/// Distances going down from a person to their descendants, with the
/// person each one was reached from.
fn descendants(tree: &FamilyTree, person: PersonId) -> HashMap<PersonId, (u32, Option<PersonId>)> {
    let mut reached = HashMap::from([(person, (0, None))]);
    let mut queue = VecDeque::from([person]);
    while let Some(current) = queue.pop_front() {
        let distance = reached.get(&current).map_or(0, |(distance, _)| *distance);
        let mut children = tree.children(current).to_vec();
        children.sort();
        for child in children {
            if let Entry::Vacant(entry) = reached.entry(child) {
                entry.insert((distance + 1, Some(current)));
                queue.push_back(child);
            }
        }
    }
    reached
}

/// The chain from `first` down to their closest common descendant with
/// `second`, then up to `second`.
fn through_common_descendant(
    tree: &FamilyTree,
    first: PersonId,
    second: PersonId,
) -> Option<Chain> {
    let from_first = descendants(tree, first);
    let from_second = descendants(tree, second);
    let (meeting, _) = from_first
        .iter()
        .filter_map(|(person, (distance, _))| {
            let (other, _) = from_second.get(person)?;
            Some((*person, distance + other))
        })
        .min_by(|(a, da), (b, db)| da.cmp(db).then(a.cmp(b)))?;
    let walk = |reached: &HashMap<PersonId, (u32, Option<PersonId>)>| {
        let mut line = vec![meeting];
        let mut current = meeting;
        while let Some((_, Some(previous))) = reached.get(&current) {
            line.push(*previous);
            current = *previous;
        }
        line
    };
    let mut persons = walk(&from_first);
    persons.reverse();
    let down = persons.len() - 1;
    let up_line = walk(&from_second);
    let up = up_line.len() - 1;
    persons.extend(&up_line[1..]);
    let mut steps = vec![Step::Down; down];
    steps.extend(std::iter::repeat_n(Step::Up, up));
    Chain::of_persons(persons, steps)
}

#[cfg(test)]
mod tests;
