//! Telling a click from a drag on the canvases, where a press starts a drag
//! of the view but a click on an item opens its card.

use iced::Point;

/// How far the pointer may move between the press and the release of a
/// click, in pixels. Farther, it is a drag.
pub const TOLERANCE: f32 = 4.0;

/// A press on `target` that becomes a click if it is released near where it
/// started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingClick<T> {
    origin: Point,
    target: T,
}

impl<T: Copy> PendingClick<T> {
    pub fn new(origin: Point, target: T) -> Self {
        Self { origin, target }
    }

    /// The click after the pointer moved to `position`: `None` once it went
    /// too far.
    pub fn moved(self, position: Point) -> Option<Self> {
        (self.origin.distance(position) <= TOLERANCE).then_some(self)
    }

    pub fn target(self) -> T {
        self.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_moves_keep_the_click() {
        let click = PendingClick::new(Point::new(10.0, 10.0), 7);
        let click = click.moved(Point::new(12.0, 13.0)).unwrap();
        assert_eq!(click.target(), 7);
        assert!(click.moved(Point::new(10.0, 15.0)).is_none());
    }
}
