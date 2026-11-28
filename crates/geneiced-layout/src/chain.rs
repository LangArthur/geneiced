//! Layout of the chain of persons that links two relatives, drawn as a
//! diagram of small cards: older generations above younger ones.
//!
//! A chain is split into runs of steps in the same direction. Each run has
//! its own column; the person where the chain turns (the common ancestors
//! at the top of an inverted V, the common descendant at the bottom of a V)
//! is centred between the columns of the two runs they join. A couple of
//! common ancestors takes a card as wide as both columns. Spouses without a
//! child stand side by side on the same row, one column apart, joined by a
//! horizontal line.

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
    /// younger one, or from the left card to the right one for spouses.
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
            Step::Spouse => 0,
        };
        levels.push(level);
    }
    let top = levels.iter().copied().max().unwrap_or(0);

    // Centre of each node, in columns, from left to right: a run of steps in
    // the same direction stays in its column; where the direction changes,
    // the next run is one column further and the person where the chain
    // turns is centred between both; a spouse is one column further.
    let mut columns = vec![0.0_f32; nodes];
    for (index, step) in steps.iter().enumerate() {
        let here = columns[index];
        columns[index + 1] = match step {
            Step::Spouse => here + 1.0,
            _ if index > 0 && steps[index - 1] != Step::Spouse && steps[index - 1] != *step => {
                columns[index] = here + 0.5;
                here + 1.0
            }
            _ => here,
        };
    }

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
                columns[node] * config.pitch() - width / 2.0,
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
                Step::Spouse => {
                    // Side by side: from the edge of one card to the other.
                    let (left, right) = (cards[index], cards[index + 1]);
                    let y = left.center().y;
                    return vec![Point::new(left.right(), y), Point::new(right.x, y)];
                }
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

    use Step::{Down, Spouse, Up};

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

    /// The card centres of a layout, and the rows of its cards.
    fn centres_and_rows(layout: &ChainLayout) -> (Vec<f32>, Vec<f32>) {
        layout
            .cards
            .iter()
            .map(|card| (card.center().x, card.y))
            .unzip()
    }

    #[test]
    fn spouses_stand_side_by_side() {
        let layout = layout_chain(&[Spouse], &[false; 2], config());
        assert_eq!(
            layout.cards,
            [
                Rect::new(0.0, 0.0, 100.0, 40.0),
                Rect::new(120.0, 0.0, 100.0, 40.0)
            ]
        );
        // A horizontal line between the two cards.
        assert_eq!(
            layout.links,
            [vec![Point::new(100.0, 20.0), Point::new(120.0, 20.0)]]
        );
        assert_eq!(layout.size, Size::new(220.0, 40.0));
    }

    #[test]
    fn in_laws_continue_beside_the_spouse() {
        // A step-parent: up to the father, then beside him to his wife.
        let layout = layout_chain(&[Up, Spouse], &[false; 3], config());
        assert_apart(&layout);
        assert_eq!(
            centres_and_rows(&layout),
            (vec![50.0, 50.0, 170.0], vec![50.0, 0.0, 0.0])
        );

        // A parent-in-law: beside to the wife, then up to her father.
        let layout = layout_chain(&[Spouse, Up], &[false; 3], config());
        assert_apart(&layout);
        assert_eq!(
            centres_and_rows(&layout),
            (vec![50.0, 170.0, 170.0], vec![50.0, 50.0, 0.0])
        );

        // A sibling-in-law from either side: the common parent is centred
        // above the wife and her sister.
        let layout = layout_chain(&[Spouse, Up, Down], &[false; 4], config());
        assert_apart(&layout);
        assert_eq!(
            centres_and_rows(&layout),
            (vec![50.0, 170.0, 230.0, 290.0], vec![50.0, 50.0, 0.0, 50.0])
        );
        let layout = layout_chain(&[Up, Down, Spouse], &[false; 4], config());
        assert_apart(&layout);
        assert_eq!(
            centres_and_rows(&layout),
            (vec![50.0, 110.0, 170.0, 290.0], vec![50.0, 0.0, 50.0, 50.0])
        );

        // A child-in-law: down to the daughter, then beside her to her
        // husband; the line between them is horizontal.
        let layout = layout_chain(&[Down, Spouse], &[false; 3], config());
        assert_apart(&layout);
        assert_eq!(
            centres_and_rows(&layout),
            (vec![50.0, 50.0, 170.0], vec![0.0, 50.0, 50.0])
        );
        assert_eq!(
            layout.links[1],
            [Point::new(100.0, 70.0), Point::new(120.0, 70.0)]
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
