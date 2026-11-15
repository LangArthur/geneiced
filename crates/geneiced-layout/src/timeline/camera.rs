//! The part of the timeline shown in a viewport, and its smooth transitions.
//!
//! Positions are given in pixels from the left edge of the viewport, and
//! zoom anchors relative to its centre. Days are `f64`: day numbers reach
//! millions, and at the largest zoom a day spans many pixels.

use crate::camera::ease_out_cubic;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeCamera {
    /// Day shown at the horizontal centre of the viewport.
    pub center: f64,
    pixels_per_day: f64,
    /// How far the rows are scrolled up, in pixels: 0 shows the first row
    /// just above the axis.
    pub scroll: f32,
}

impl TimeCamera {
    /// About 10,000 years (every supported year) in 730 pixels.
    pub const MIN_PIXELS_PER_DAY: f64 = 2e-4;
    pub const MAX_PIXELS_PER_DAY: f64 = 120.0;

    /// A camera at `pixels_per_day`, clamped to the supported range.
    pub fn new(center: f64, pixels_per_day: f64, scroll: f32) -> Self {
        Self {
            center: if center.is_finite() { center } else { 0.0 },
            pixels_per_day: clamp_scale(pixels_per_day),
            scroll,
        }
    }

    pub fn pixels_per_day(&self) -> f64 {
        self.pixels_per_day
    }

    /// Horizontal position of a day in a viewport `width` pixels wide.
    pub fn x_of(&self, day: f64, width: f32) -> f32 {
        ((day - self.center) * self.pixels_per_day) as f32 + width / 2.0
    }

    /// Day shown at a horizontal position.
    pub fn day_at(&self, x: f32, width: f32) -> f64 {
        f64::from(x - width / 2.0) / self.pixels_per_day + self.center
    }

    /// The camera after the content moved by `dx`, `dy` pixels on screen,
    /// as when it is dragged. Dragging down scrolls the rows up.
    pub fn panned(&self, dx: f32, dy: f32) -> Self {
        Self {
            center: self.center - f64::from(dx) / self.pixels_per_day,
            pixels_per_day: self.pixels_per_day,
            scroll: self.scroll + dy,
        }
    }

    pub fn with_scroll(self, scroll: f32) -> Self {
        Self { scroll, ..self }
    }

    /// The camera at `pixels_per_day` (clamped), keeping the day at `anchor`
    /// pixels from the viewport centre in place.
    pub fn zoomed_to(&self, pixels_per_day: f64, anchor: f32) -> Self {
        let pixels_per_day = clamp_scale(pixels_per_day);
        let anchored = self.center + f64::from(anchor) / self.pixels_per_day;
        Self {
            center: anchored - f64::from(anchor) / pixels_per_day,
            pixels_per_day,
            scroll: self.scroll,
        }
    }

    /// The camera showing the days from `first` to `last` in a viewport
    /// `width` pixels wide, with `padding` pixels on each side and room for
    /// an item `item_width` pixels wide starting on the last day. The rows
    /// are scrolled back to the axis.
    pub fn fit(first: f64, last: f64, width: f32, padding: f32, item_width: f32) -> Self {
        let available = f64::from(width - 2.0 * padding - item_width);
        let span = (last - first).max(1.0);
        let pixels_per_day = clamp_scale(available / span);
        // The content, from the first day to the end of the last item, is
        // centred.
        let center = (first + last) / 2.0 + f64::from(item_width) / (2.0 * pixels_per_day);
        Self::new(center, pixels_per_day, 0.0)
    }
}

fn clamp_scale(pixels_per_day: f64) -> f64 {
    if pixels_per_day.is_finite() {
        pixels_per_day.clamp(
            TimeCamera::MIN_PIXELS_PER_DAY,
            TimeCamera::MAX_PIXELS_PER_DAY,
        )
    } else {
        1.0
    }
}

/// A smooth move of the timeline camera from one state to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeTransition {
    from: TimeCamera,
    to: TimeCamera,
    /// For zooms: the position (relative to the viewport centre) whose day
    /// stays in place during the whole transition.
    anchor: Option<f32>,
}

impl TimeTransition {
    /// Moves the camera, interpolating its centre, scale and scroll.
    pub fn new(from: TimeCamera, to: TimeCamera) -> Self {
        Self {
            from,
            to,
            anchor: None,
        }
    }

    /// Zooms to `pixels_per_day` while the day at `anchor` stays in place.
    pub fn zoom(from: TimeCamera, pixels_per_day: f64, anchor: f32) -> Self {
        Self {
            from,
            to: from.zoomed_to(pixels_per_day, anchor),
            anchor: Some(anchor),
        }
    }

    pub fn target(&self) -> TimeCamera {
        self.to
    }

    /// The camera at `progress` (0 to 1) of the transition, eased so that it
    /// starts fast and ends smoothly.
    pub fn at(&self, progress: f32) -> TimeCamera {
        let t = ease_out_cubic(progress);
        if t >= 1.0 {
            return self.to;
        }
        let t64 = f64::from(t);
        // Scales are interpolated geometrically, so that zooming feels even
        // at every scale.
        let pixels_per_day = (self.from.pixels_per_day.ln()
            + (self.to.pixels_per_day.ln() - self.from.pixels_per_day.ln()) * t64)
            .exp();
        let scroll = self.from.scroll + (self.to.scroll - self.from.scroll) * t;
        match self.anchor {
            Some(anchor) => self
                .from
                .zoomed_to(pixels_per_day, anchor)
                .with_scroll(scroll),
            None => TimeCamera::new(
                self.from.center + (self.to.center - self.from.center) * t64,
                pixels_per_day,
                scroll,
            ),
        }
    }
}
