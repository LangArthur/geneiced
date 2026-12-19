//! The cards of the outside persons, drawn on a canvas exactly like the
//! summary cards of the tree view (texts, badges, check of a complete
//! card), in rows as wide as their section, with the pointer interactions
//! of the tree view: hovering a card opens its full card after a delay, a
//! click opens it at once, a right-click opens its menu.
//!
//! The canvas is as high as all the cards and scrolls in a scrollable; the
//! [`Grid`] places the cards, so that the section can place the full card
//! and the menu beside them.

use geneiced_core::{CompletenessIndex, DuplicateIndex, FamilyTree, PersonId, Sex, WarningIndex};
use iced::widget::canvas::{Action, Event, Frame, Geometry, Program};
use iced::{Point, Rectangle, Renderer, Size, Theme, mouse};

use super::Message;
use super::canvas::{CardMarks, CardStyle, draw_card_body, draw_card_marks, draw_card_texts};
use super::labels::Labels;
use super::metrics;
use super::view::SEARCH_REACH;
use crate::click::PendingClick;
use crate::pictures::Pictures;
use crate::theme;

/// Space around the cards.
pub const PADDING: f32 = 16.0;
/// Space above the first row: it starts under the floating search field.
pub const TOP: f32 = SEARCH_REACH + PADDING;
/// Space between the cards of a row.
pub const COLUMN_GAP: f32 = 16.0;
/// Space between the rows: the badges across the top edge of a card and
/// the check across the bottom edge of the card above must not meet.
pub const ROW_GAP: f32 = 28.0;

/// The places of the cards in rows as wide as the gallery, each row as
/// tall as its tallest card (a card grows to show every first name).
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    columns: usize,
    /// The height of each card, in the order of the grid.
    heights: Vec<f32>,
    /// The top of each row, and its height.
    rows: Vec<(f32, f32)>,
}

impl Grid {
    /// The grid of cards of `heights` in a gallery `width` wide: as many
    /// cards per row as fit, at least one.
    pub fn new(width: f32, heights: Vec<f32>) -> Self {
        let room = width - 2.0 * PADDING + COLUMN_GAP;
        let columns = (room / (metrics::CARD_WIDTH + COLUMN_GAP)).floor();
        let columns = if columns >= 1.0 { columns as usize } else { 1 };
        let mut rows = Vec::with_capacity(heights.len().div_ceil(columns));
        let mut top = TOP;
        for row in heights.chunks(columns) {
            let height = row.iter().copied().fold(metrics::CARD_HEIGHT, f32::max);
            rows.push((top, height));
            top += height + ROW_GAP;
        }
        Self {
            columns,
            heights,
            rows,
        }
    }

    /// The grid of `count` cards of the usual height.
    #[cfg(test)]
    pub fn uniform(width: f32, count: usize) -> Self {
        Self::new(width, vec![metrics::CARD_HEIGHT; count])
    }

    /// Height of the canvas holding every card.
    pub fn height(&self) -> f32 {
        self.rows
            .last()
            .map_or(0.0, |(top, height)| top + height + PADDING)
    }

    /// The top of `row`, past the last row as if more cards followed.
    fn row_top(&self, row: usize) -> f32 {
        match self.rows.get(row) {
            Some((top, _)) => *top,
            None => {
                let next = self
                    .rows
                    .last()
                    .map_or(TOP, |(top, height)| top + height + ROW_GAP);
                next + (row - self.rows.len()) as f32 * (metrics::CARD_HEIGHT + ROW_GAP)
            }
        }
    }

    /// The card at `index`, in the canvas's coordinates.
    pub fn card(&self, index: usize) -> Rectangle {
        let (row, column) = (index / self.columns, index % self.columns);
        Rectangle::new(
            Point::new(
                PADDING + column as f32 * (metrics::CARD_WIDTH + COLUMN_GAP),
                self.row_top(row),
            ),
            Size::new(
                metrics::CARD_WIDTH,
                self.heights
                    .get(index)
                    .copied()
                    .unwrap_or(metrics::CARD_HEIGHT),
            ),
        )
    }

    /// The index of the card under `position`, in the canvas's
    /// coordinates.
    pub fn index_at(&self, position: Point) -> Option<usize> {
        let x = position.x - PADDING;
        if x < 0.0 || position.y < TOP {
            return None;
        }
        let column = (x / (metrics::CARD_WIDTH + COLUMN_GAP)).floor() as usize;
        // The last row starting above the position.
        let row = self
            .rows
            .partition_point(|(top, _)| *top <= position.y)
            .checked_sub(1)?;
        let index = row * self.columns + column;
        (column < self.columns && index < self.heights.len() && self.card(index).contains(position))
            .then_some(index)
    }
}

/// The gallery drawn on a canvas.
#[derive(Debug)]
pub struct GalleryCanvas<'a> {
    /// The persons listed, in the order of the grid.
    pub persons: Vec<PersonId>,
    pub grid: Grid,
    /// The part of the canvas in view, so that only its cards are drawn.
    pub visible: Rectangle,
    pub tree: &'a FamilyTree,
    pub labels: &'a Labels,
    pub pictures: &'a Pictures,
    pub warnings: &'a WarningIndex,
    pub duplicates: &'a DuplicateIndex,
    pub completeness: &'a CompletenessIndex,
    pub hovered: Option<PersonId>,
    /// The person whose full card is open, outlined like the selected
    /// person of the tree.
    pub open: Option<PersonId>,
}

#[derive(Debug, Default)]
pub struct GalleryState {
    /// The size of the part in view, as last published.
    view: Option<Size>,
    hovered: Option<PersonId>,
    /// A press on a card that opens its full card if it is a click.
    click: Option<PendingClick<PersonId>>,
}

impl GalleryCanvas<'_> {
    fn person_at(&self, position: Point) -> Option<PersonId> {
        self.grid
            .index_at(position)
            .and_then(|index| self.persons.get(index).copied())
    }

    fn hovered_at(&self, cursor: mouse::Cursor, bounds: Rectangle) -> Option<PersonId> {
        cursor
            .position_in(bounds)
            .and_then(|position| self.person_at(position))
    }

    fn publish_hover(
        &self,
        state: &mut GalleryState,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Option<Action<Message>> {
        let hovered = self.hovered_at(cursor, bounds);
        if hovered == state.hovered {
            return None;
        }
        state.hovered = hovered;
        Some(Action::publish(Message::HoverOutside(hovered)))
    }
}

impl Program<Message> for GalleryCanvas<'_> {
    type State = GalleryState;

    fn update(
        &self,
        state: &mut GalleryState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        // Checked on window events only, so that no pointer event is lost.
        let view = Size::new(bounds.width, self.visible.height);
        if matches!(event, Event::Window(_)) && state.view != Some(view) {
            state.view = Some(view);
            return Some(Action::publish(Message::OutsideResized(view)));
        }
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let (Some(click), Some(position)) = (state.click, cursor.position()) {
                    state.click = click.moved(position);
                }
                self.publish_hover(state, cursor, bounds)
            }
            // The cards may have moved under a still pointer (a scroll, a
            // search).
            Event::Window(iced::window::Event::RedrawRequested(_)) => {
                self.publish_hover(state, cursor, bounds)
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hovered.take()?;
                Some(Action::publish(Message::HoverOutside(None)))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                state.click = self
                    .person_at(position)
                    .zip(cursor.position())
                    .map(|(person, origin)| PendingClick::new(origin, person));
                Some(Action::publish(Message::Pressed).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let click = state.click.take()?;
                Some(Action::publish(Message::OpenOutside(click.target())).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                state.click = None;
                let person = self.person_at(position)?;
                Some(Action::publish(Message::OutsideMenu { person, position }).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &GalleryState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let colors = theme::tree_colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        // Badges overflow the cards a little.
        let visible = self.visible.expand(metrics::BADGE);
        for (index, person) in self.persons.iter().enumerate() {
            let card = self.grid.card(index);
            if !card.intersects(&visible) {
                continue;
            }
            let style = CardStyle {
                colors: &colors,
                sex: self
                    .tree
                    .person(*person)
                    .map_or(Sex::Unknown, |person| person.sex),
                selected: self.open == Some(*person),
                hovered: self.hovered == Some(*person),
                zoom: 1.0,
            };
            let texts = self.labels.get(*person);
            let picture = texts.and_then(|texts| texts.picture.as_ref());
            draw_card_body(&mut frame, card, &style, self.pictures, picture);
            if let Some(texts) = texts {
                let order = self.labels.name_order();
                draw_card_texts(&mut frame, card, texts, order, &colors, 1.0);
            }
            let marks = CardMarks {
                warning: self.warnings.has_warnings(*person),
                duplicate: self.duplicates.is_suspected(self.tree, *person),
                complete: self.completeness.is_complete(*person),
            };
            draw_card_marks(&mut frame, card, marks, &colors, 1.0);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &GalleryState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match self.hovered_at(cursor, bounds) {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_rows_as_wide_as_the_gallery() {
        // Room for three cards: 2 × 16 + 3 × 248 + 2 × 16 = 808.
        let grid = Grid::uniform(808.0, 7);
        assert_eq!(grid.columns, 3);
        assert_eq!(Grid::uniform(807.0, 7).columns, 2);
        // Never fewer than one card per row.
        assert_eq!(Grid::uniform(100.0, 7).columns, 1);

        let fourth = grid.card(3);
        assert_eq!(fourth.position(), Point::new(PADDING, TOP + 104.0 + 28.0));
        let sixth = grid.card(5);
        assert_eq!(sixth.x, PADDING + 2.0 * (248.0 + 16.0));
        // Three rows, the first under the search field.
        assert_eq!(grid.card(0).y, TOP);
        assert!(grid.card(0).y > SEARCH_REACH);
        assert_eq!(grid.height(), TOP + PADDING + 3.0 * 104.0 + 2.0 * 28.0);
        assert_eq!(Grid::uniform(808.0, 0).height(), 0.0);
    }

    #[test]
    fn a_row_is_as_tall_as_its_tallest_card() {
        let tall = 104.0 + 36.0;
        let heights = vec![104.0, tall, 104.0, 104.0, 104.0];
        let grid = Grid::new(808.0, heights);
        assert_eq!(grid.card(1).height, tall);
        assert_eq!(grid.card(0).height, 104.0);
        // The second row starts under the tall card.
        assert_eq!(grid.card(3).y, TOP + tall + ROW_GAP);
        assert_eq!(grid.height(), TOP + tall + ROW_GAP + 104.0 + PADDING);
        // The bottom of the tall card is found; under the shorter one
        // beside it, nothing.
        let low = TOP + tall - 5.0;
        assert_eq!(
            grid.index_at(Point::new(grid.card(1).center_x(), low)),
            Some(1)
        );
        assert_eq!(
            grid.index_at(Point::new(grid.card(0).center_x(), low)),
            None
        );
        assert_eq!(grid.index_at(grid.card(4).center()), Some(4));
    }

    #[test]
    fn the_card_under_the_pointer_is_found() {
        let grid = Grid::uniform(808.0, 7);
        for index in 0..7 {
            let card = grid.card(index);
            assert_eq!(grid.index_at(card.center()), Some(index));
            assert_eq!(grid.index_at(card.position()), Some(index));
        }
        // Between the cards, in the padding, past the last card.
        let first = grid.card(0);
        assert_eq!(
            grid.index_at(Point::new(first.x + first.width + 4.0, first.y + 10.0)),
            None
        );
        assert_eq!(grid.index_at(Point::new(4.0, first.y + 10.0)), None);
        assert_eq!(
            grid.index_at(Point::new(first.x + 10.0, first.y - 10.0)),
            None
        );
        assert_eq!(
            grid.index_at(Point::new(first.x + 10.0, first.y + first.height + 10.0)),
            None
        );
        let missing = grid.card(8);
        assert_eq!(grid.index_at(missing.center()), None);
        // Right of the last column.
        assert_eq!(grid.index_at(Point::new(805.0, first.y + 10.0)), None);
    }
}
