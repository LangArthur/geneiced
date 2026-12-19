//! The part of a layout shown in a viewport, and its smooth transitions.
//!
//! A camera looks at a point of the layout (shown at the centre of the
//! viewport) at a zoom level: one layout unit is `zoom` pixels on screen.
//! Positions on screen are given relative to the top-left corner of the
//! viewport, and anchors relative to its centre.

use crate::geometry::{Point, Rect, Size, Vector};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Layout point shown at the centre of the viewport.
    pub center: Point,
    zoom: f32,
}

impl Camera {
    pub const MIN_ZOOM: f32 = 0.05;
    pub const MAX_ZOOM: f32 = 2.5;

    /// A camera at `zoom`, clamped to the supported range.
    pub fn new(center: Point, zoom: f32) -> Self {
        Self {
            center,
            zoom: clamp_zoom(zoom),
        }
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Screen position of a layout point.
    pub fn to_screen(&self, point: Point, viewport: Size) -> Point {
        Point::new(
            (point.x - self.center.x) * self.zoom + viewport.width / 2.0,
            (point.y - self.center.y) * self.zoom + viewport.height / 2.0,
        )
    }

    /// Screen rectangle of a layout rectangle.
    pub fn rect_to_screen(&self, rect: Rect, viewport: Size) -> Rect {
        let origin = self.to_screen(Point::new(rect.x, rect.y), viewport);
        Rect::new(
            origin.x,
            origin.y,
            rect.width * self.zoom,
            rect.height * self.zoom,
        )
    }

    /// Layout point shown at a screen position.
    pub fn to_layout(&self, screen: Point, viewport: Size) -> Point {
        Point::new(
            (screen.x - viewport.width / 2.0) / self.zoom + self.center.x,
            (screen.y - viewport.height / 2.0) / self.zoom + self.center.y,
        )
    }

    /// The part of the layout visible in the viewport.
    pub fn visible(&self, viewport: Size) -> Rect {
        let width = viewport.width / self.zoom;
        let height = viewport.height / self.zoom;
        Rect::new(
            self.center.x - width / 2.0,
            self.center.y - height / 2.0,
            width,
            height,
        )
    }

    /// The camera after the content moved by `delta` pixels on screen, as
    /// when it is dragged.
    pub fn panned(&self, delta: Vector) -> Camera {
        Camera {
            center: self.center - delta * (1.0 / self.zoom),
            zoom: self.zoom,
        }
    }

    /// The camera at `zoom` (clamped), keeping the layout point at `anchor`
    /// (relative to the viewport centre) in place on screen.
    pub fn zoomed_to(&self, zoom: f32, anchor: Vector) -> Camera {
        let zoom = clamp_zoom(zoom);
        let anchored = self.center + anchor * (1.0 / self.zoom);
        Camera {
            center: anchored - anchor * (1.0 / zoom),
            zoom,
        }
    }

    /// The camera showing the whole of `bounds` centred in the viewport
    /// less `padding`, never zoomed in beyond 1.
    pub fn fit(bounds: Rect, viewport: Size, padding: Insets) -> Camera {
        let available = Size::new(
            (viewport.width - padding.left - padding.right).max(1.0),
            (viewport.height - padding.top - padding.bottom).max(1.0),
        );
        let zoom = (available.width / bounds.width.max(1.0))
            .min(available.height / bounds.height.max(1.0))
            .min(1.0);
        let camera = Camera::new(bounds.center(), zoom);
        // The centre of the free area, relative to the viewport centre.
        let shift = Vector::new(
            (padding.left - padding.right) / 2.0,
            (padding.top - padding.bottom) / 2.0,
        );
        Camera {
            center: camera.center - shift * (1.0 / camera.zoom),
            zoom: camera.zoom,
        }
    }
}

/// Space kept free along each edge of a viewport, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    /// The same space along every edge.
    pub const fn uniform(space: f32) -> Self {
        Self {
            top: space,
            right: space,
            bottom: space,
            left: space,
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::new(Point::ORIGIN, 1.0)
    }
}

fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() {
        zoom.clamp(Camera::MIN_ZOOM, Camera::MAX_ZOOM)
    } else {
        1.0
    }
}

/// A smooth move of the camera from one state to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    from: Camera,
    to: Camera,
    /// For zooms: the screen position (relative to the viewport centre) that
    /// stays in place during the whole transition.
    anchor: Option<Vector>,
}

impl Transition {
    /// Moves the camera, interpolating its centre and zoom.
    pub fn new(from: Camera, to: Camera) -> Self {
        Self {
            from,
            to,
            anchor: None,
        }
    }

    /// Zooms to `zoom` while the layout point at `anchor` stays in place.
    pub fn zoom(from: Camera, zoom: f32, anchor: Vector) -> Self {
        Self {
            from,
            to: from.zoomed_to(zoom, anchor),
            anchor: Some(anchor),
        }
    }

    pub fn target(&self) -> Camera {
        self.to
    }

    /// The camera at `progress` (0 to 1) of the transition, eased so that it
    /// starts fast and ends smoothly.
    pub fn at(&self, progress: f32) -> Camera {
        let t = ease_out_cubic(progress);
        if t >= 1.0 {
            return self.to;
        }
        // Zoom levels are interpolated geometrically, so that zooming feels
        // even at every scale.
        let zoom = (lerp(self.from.zoom.ln(), self.to.zoom.ln(), t)).exp();
        match self.anchor {
            Some(anchor) => self.from.zoomed_to(zoom, anchor),
            None => Camera::new(
                Point::new(
                    lerp(self.from.center.x, self.to.center.x, t),
                    lerp(self.from.center.y, self.to.center.y, t),
                ),
                zoom,
            ),
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Cubic ease-out: fast at the start, slow at the end. Clamped to 0..=1.
pub fn ease_out_cubic(progress: f32) -> f32 {
    let t = if progress.is_nan() {
        1.0
    } else {
        progress.clamp(0.0, 1.0)
    };
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Size = Size::new(800.0, 600.0);

    fn close(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
    }

    #[test]
    fn screen_and_layout_positions_round_trip() {
        let camera = Camera::new(Point::new(100.0, 50.0), 2.0);
        assert_eq!(
            camera.to_screen(Point::new(100.0, 50.0), VIEWPORT),
            Point::new(400.0, 300.0)
        );
        assert_eq!(
            camera.to_screen(Point::new(110.0, 40.0), VIEWPORT),
            Point::new(420.0, 280.0)
        );
        let point = Point::new(-37.5, 12.25);
        assert!(close(
            camera.to_layout(camera.to_screen(point, VIEWPORT), VIEWPORT),
            point
        ));
        assert_eq!(
            camera.visible(VIEWPORT),
            Rect::new(-100.0, -100.0, 400.0, 300.0)
        );
        assert_eq!(
            camera.rect_to_screen(Rect::new(100.0, 50.0, 10.0, 5.0), VIEWPORT),
            Rect::new(400.0, 300.0, 20.0, 10.0)
        );
    }

    #[test]
    fn zoom_is_clamped() {
        assert_eq!(Camera::new(Point::ORIGIN, 100.0).zoom(), Camera::MAX_ZOOM);
        assert_eq!(Camera::new(Point::ORIGIN, 0.0).zoom(), Camera::MIN_ZOOM);
        assert_eq!(Camera::new(Point::ORIGIN, f32::NAN).zoom(), 1.0);
    }

    #[test]
    fn dragging_moves_the_content_with_the_pointer() {
        let camera = Camera::new(Point::ORIGIN, 2.0);
        let point = Point::new(10.0, 10.0);
        let before = camera.to_screen(point, VIEWPORT);
        let after = camera
            .panned(Vector::new(30.0, -8.0))
            .to_screen(point, VIEWPORT);
        assert!(close(after, Point::new(before.x + 30.0, before.y - 8.0)));
    }

    #[test]
    fn zooming_keeps_the_anchor_in_place() {
        let camera = Camera::new(Point::new(20.0, -5.0), 1.0);
        let anchor = Vector::new(150.0, -60.0);
        let screen = Point::new(400.0 + anchor.x, 300.0 + anchor.y);
        let under_pointer = camera.to_layout(screen, VIEWPORT);
        let zoomed = camera.zoomed_to(1.8, anchor);
        assert!((zoomed.zoom() - 1.8).abs() < 1e-6);
        assert!(close(zoomed.to_layout(screen, VIEWPORT), under_pointer));

        let transition = Transition::zoom(camera, 0.4, anchor);
        for progress in [0.0, 0.3, 0.7, 1.0] {
            let camera = transition.at(progress);
            assert!(close(camera.to_layout(screen, VIEWPORT), under_pointer));
        }
        assert_eq!(transition.at(1.0), transition.target());
    }

    #[test]
    fn transitions_interpolate_smoothly() {
        let from = Camera::new(Point::ORIGIN, 1.0);
        let to = Camera::new(Point::new(100.0, -200.0), 0.25);
        let transition = Transition::new(from, to);
        assert_eq!(transition.at(0.0), from);
        assert_eq!(transition.at(1.0), to);
        assert_eq!(transition.at(5.0), to);
        let middle = transition.at(0.5);
        assert!(middle.center.x > 50.0 && middle.center.x < 100.0);
        assert!(middle.zoom() < 1.0 && middle.zoom() > 0.25);
    }

    #[test]
    fn easing_is_monotonic_and_bounded() {
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(f32::NAN), 1.0);
        let mut previous = 0.0;
        for step in 1..=100 {
            let value = ease_out_cubic(step as f32 / 100.0);
            assert!(value >= previous);
            previous = value;
        }
        assert!(ease_out_cubic(0.5) > 0.5);
    }

    #[test]
    fn fitting_shows_the_whole_layout() {
        let bounds = Rect::new(-1000.0, -500.0, 2000.0, 600.0);
        let camera = Camera::fit(bounds, VIEWPORT, Insets::uniform(20.0));
        assert_eq!(camera.center, bounds.center());
        let visible = camera.visible(VIEWPORT);
        assert!(visible.x <= bounds.x && visible.right() >= bounds.right());
        assert!(visible.y <= bounds.y && visible.bottom() >= bounds.bottom());
        // Small layouts are not magnified.
        let small = Camera::fit(
            Rect::new(0.0, 0.0, 10.0, 10.0),
            VIEWPORT,
            Insets::uniform(20.0),
        );
        assert_eq!(small.zoom(), 1.0);
    }

    #[test]
    fn fitting_keeps_the_layout_out_of_the_insets() {
        let padding = Insets {
            top: 90.0,
            right: 10.0,
            bottom: 30.0,
            left: 50.0,
        };
        // Limited by its height, then by its width.
        for bounds in [
            Rect::new(-300.0, -200.0, 600.0, 1200.0),
            Rect::new(-300.0, -200.0, 3000.0, 400.0),
        ] {
            let camera = Camera::fit(bounds, VIEWPORT, padding);
            let screen = camera.rect_to_screen(bounds, VIEWPORT);
            assert!(screen.x >= padding.left - 1e-3);
            assert!(screen.y >= padding.top - 1e-3);
            assert!(screen.right() <= VIEWPORT.width - padding.right + 1e-3);
            assert!(screen.bottom() <= VIEWPORT.height - padding.bottom + 1e-3);
            // Centred in the free area.
            let free = Rect::new(
                padding.left,
                padding.top,
                VIEWPORT.width - padding.left - padding.right,
                VIEWPORT.height - padding.top - padding.bottom,
            );
            assert!(close(screen.center(), free.center()));
        }
        // A small layout, not magnified, is centred in the free area too.
        let small = Rect::new(0.0, 0.0, 10.0, 10.0);
        let camera = Camera::fit(small, VIEWPORT, padding);
        assert_eq!(camera.zoom(), 1.0);
        assert!(close(
            camera.to_screen(small.center(), VIEWPORT),
            Point::new(420.0, 330.0)
        ));
    }
}
