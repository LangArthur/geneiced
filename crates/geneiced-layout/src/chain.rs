//! Layout of the chain of persons that links two relatives, drawn as a
//! diagram of small cards: older generations above younger ones.
//!
//! A chain is split into runs of steps in the same direction. Each run has
//! its own column; the person where the chain turns (the common ancestors
//! at the top of an inverted V, the common descendant at the bottom of a V)
//! is centred between the columns of the two runs they join. A couple of
//! common ancestors takes a card as wide as both columns.

use geneiced_core::kinship::Step;

use crate::geometry::{Point, Rect, Size};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainConfig {
    /// Size of the card of one person.
    pub card: Size,
    /// Horizontal space between two columns of cards.
    pub column_gap: f32,
    /// Vertical space between two generations.
    pub row_gap: f32,
}

impl Default for ChainConfig {
    fn default() -> Self {
        Self {
            card: Size::new(210.0, 58.0),
            column_gap: 36.0,
            row_gap: 30.0,
        }
    }
}

impl ChainConfig {
    /// Width of the card of a couple: two cards and the gap between them.
    pub fn couple_width(&self) -> f32 {
        2.0 * self.card.width + self.column_gap
    }

    fn pitch(&self) -> f32 {
        self.card.width + self.column_gap
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainLayout {
    /// The card of each node of the chain, in order. The diagram starts at
    /// the origin.
    pub cards: Vec<Rect>,
    /// The line drawn for each step, from the older card down to the
    /// younger one.
    pub links: Vec<Vec<Point>>,
    pub size: Size,
}

/// Lays out a chain of `steps.len() + 1` nodes; `couples[i]` tells whether
/// node `i` is a couple.
pub fn layout_chain(steps: &[Step], couples: &[bool], config: ChainConfig) -> ChainLayout {
    let nodes = steps.len() + 1;
    // Generation of each node, upwards from the first one.
    let mut levels = Vec::with_capacity(nodes);
    let mut level = 0_i64;
    levels.push(level);
    for step in steps {
        level += match step {
            Step::Up => 1,
            Step::Down => -1,
        };
        levels.push(level);
    }
    let top = levels.iter().copied().max().unwrap_or(0);

    // Run of each step: a new run starts where the direction changes.
    let mut runs = Vec::with_capacity(steps.len());
    for (index, step) in steps.iter().enumerate() {
        let run = match index {
            0 => 0,
            _ => runs[index - 1] + usize::from(steps[index - 1] != *step),
        };
        runs.push(run);
    }
    let column = |run: usize| run as f32 * config.pitch();
    let center_x = |node: usize| -> f32 {
        if steps.is_empty() {
            return 0.0;
        }
        if node == 0 {
            return column(runs[0]);
        }
        if node == nodes - 1 {
            return column(runs[node - 1]);
        }
        let (before, after) = (runs[node - 1], runs[node]);
        (column(before) + column(after)) / 2.0
    };

    let row_pitch = config.card.height + config.row_gap;
    let mut cards: Vec<Rect> = (0..nodes)
        .map(|node| {
            let width = if couples.get(node).copied().unwrap_or(false) {
                config.couple_width()
            } else {
                config.card.width
            };
            let row = (top - levels[node]) as f32;
            Rect::new(
                center_x(node) - width / 2.0,
                row * row_pitch,
                width,
                config.card.height,
            )
        })
        .collect();

    // Start the diagram at the origin.
    let left = cards
        .iter()
        .map(|card| card.x)
        .fold(f32::INFINITY, f32::min);
    let right = cards
        .iter()
        .map(Rect::right)
        .fold(f32::NEG_INFINITY, f32::max);
    let bottom = cards.iter().map(Rect::bottom).fold(0.0, f32::max);
    for card in &mut cards {
        card.x -= left;
    }

    let links = steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let (older, younger) = match step {
                Step::Up => (cards[index + 1], cards[index]),
                Step::Down => (cards[index], cards[index + 1]),
            };
            let start = Point::new(older.center().x, older.bottom());
            let end = Point::new(younger.center().x, younger.y);
            if (start.x - end.x).abs() < f32::EPSILON {
                vec![start, end]
            } else {
                let middle = (start.y + end.y) / 2.0;
                vec![
                    start,
                    Point::new(start.x, middle),
                    Point::new(end.x, middle),
                    end,
                ]
            }
        })
        .collect();

    ChainLayout {
        cards,
        links,
        size: Size::new((right - left).max(0.0), bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use Step::{Down, Up};

    fn config() -> ChainConfig {
        ChainConfig {
            card: Size::new(100.0, 40.0),
            column_gap: 20.0,
            row_gap: 10.0,
        }
    }

    fn overlaps(a: &Rect, b: &Rect) -> bool {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    fn assert_apart(layout: &ChainLayout) {
        for (i, a) in layout.cards.iter().enumerate() {
            for b in &layout.cards[i + 1..] {
                assert!(!overlaps(a, b), "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn a_single_person_is_one_card() {
        let layout = layout_chain(&[], &[false], config());
        assert_eq!(layout.cards, [Rect::new(0.0, 0.0, 100.0, 40.0)]);
        assert!(layout.links.is_empty());
        assert_eq!(layout.size, Size::new(100.0, 40.0));
    }

    #[test]
    fn a_direct_line_is_one_column_with_the_ancestor_on_top() {
        let layout = layout_chain(&[Up, Up], &[false; 3], config());
        let ys: Vec<f32> = layout.cards.iter().map(|card| card.y).collect();
        assert_eq!(ys, [100.0, 50.0, 0.0]);
        assert!(layout.cards.iter().all(|card| card.x == 0.0));
        // Straight lines from the older card down to the younger one.
        assert_eq!(
            layout.links[0],
            [Point::new(50.0, 90.0), Point::new(50.0, 100.0)]
        );
        assert_eq!(layout.size, Size::new(100.0, 140.0));
    }

    #[test]
    fn common_ancestors_are_centred_above_both_lines() {
        // First cousins through a couple: up two, down two.
        let couples = [false, false, true, false, false];
        let layout = layout_chain(&[Up, Up, Down, Down], &couples, config());
        assert_apart(&layout);
        let couple = layout.cards[2];
        assert_eq!(couple.y, 0.0);
        assert_eq!(couple.width, 220.0);
        // The couple spans both columns exactly.
        assert_eq!(couple.x, layout.cards[1].x);
        assert_eq!(couple.right(), layout.cards[3].right());
        assert_eq!(layout.cards[0].x, layout.cards[1].x);
        assert_eq!(layout.cards[3].x, layout.cards[4].x);
        assert_eq!(layout.cards[4].x - layout.cards[0].x, 120.0);
        // Elbows from the couple down to each line.
        let link = &layout.links[1];
        assert_eq!(link.len(), 4);
        assert_eq!(link[0], Point::new(couple.center().x, 40.0));
        assert_eq!(link[3], Point::new(layout.cards[1].center().x, 50.0));
        assert_eq!(layout.size, Size::new(220.0, 140.0));
    }

    #[test]
    fn lines_of_different_lengths_start_at_their_own_level() {
        // A first cousin once removed: up three, down two.
        let layout = layout_chain(&[Up, Up, Up, Down, Down], &[false; 6], config());
        assert_apart(&layout);
        assert_eq!(layout.cards[0].y, 150.0);
        assert_eq!(layout.cards[5].y, 100.0);
        assert_eq!(layout.cards[3].y, 0.0);
    }

    #[test]
    fn partners_meet_at_their_child_below() {
        let layout = layout_chain(&[Down, Up], &[false; 3], config());
        assert_apart(&layout);
        assert_eq!(layout.cards[0].y, 0.0);
        assert_eq!(layout.cards[2].y, 0.0);
        assert_eq!(layout.cards[1].y, 50.0);
        assert_eq!(
            layout.cards[1].center().x,
            (layout.cards[0].center().x + layout.cards[2].center().x) / 2.0
        );
    }

    #[test]
    fn zigzags_get_a_column_per_run() {
        // A step-parent: up to the parent, down to their other child, up
        // to that child's other parent.
        let layout = layout_chain(&[Up, Down, Up], &[false; 4], config());
        assert_apart(&layout);
        let xs: Vec<f32> = layout.cards.iter().map(|card| card.center().x).collect();
        assert_eq!(xs, [50.0, 110.0, 230.0, 290.0]);
        let ys: Vec<f32> = layout.cards.iter().map(|card| card.y).collect();
        assert_eq!(ys, [50.0, 0.0, 50.0, 0.0]);
    }
}
