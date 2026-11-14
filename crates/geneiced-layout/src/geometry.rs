//! Plane geometry in layout units. The y axis points down, as on screen.

use std::ops::{Add, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const ORIGIN: Point = Point { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector {
    pub x: f32,
    pub y: f32,
}

impl Vector {
    pub const ZERO: Vector = Vector { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl Add<Vector> for Point {
    type Output = Point;

    fn add(self, vector: Vector) -> Point {
        Point::new(self.x + vector.x, self.y + vector.y)
    }
}

impl Sub<Vector> for Point {
    type Output = Point;

    fn sub(self, vector: Vector) -> Point {
        Point::new(self.x - vector.x, self.y - vector.y)
    }
}

impl Sub for Point {
    type Output = Vector;

    fn sub(self, other: Point) -> Vector {
        Vector::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Vector {
    type Output = Vector;

    fn mul(self, factor: f32) -> Vector {
        Vector::new(self.x * factor, self.y * factor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// An axis-aligned rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The rectangle of `size` centred horizontally on `center_x`, with its
    /// top at `top`.
    pub fn centered_at(center_x: f32, top: f32, size: Size) -> Self {
        Self::new(center_x - size.width / 2.0, top, size.width, size.height)
    }

    /// The smallest rectangle containing both points.
    pub fn spanning(a: Point, b: Point) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.width / 2.0
    }

    pub fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    /// Edges included.
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }

    /// Whether the rectangles overlap or touch.
    pub fn intersects(&self, other: &Rect) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// The rectangle grown by `margin` on every side.
    pub fn expanded(&self, margin: f32) -> Rect {
        Rect::new(
            self.x - margin,
            self.y - margin,
            self.width + 2.0 * margin,
            self.height + 2.0 * margin,
        )
    }
}

/// A straight line between two points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub from: Point,
    pub to: Point,
}

impl Segment {
    pub const fn new(from: Point, to: Point) -> Self {
        Self { from, to }
    }

    pub fn bounds(&self) -> Rect {
        Rect::spanning(self.from, self.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles() {
        let a = Rect::new(0.0, 0.0, 10.0, 20.0);
        assert_eq!(a.right(), 10.0);
        assert_eq!(a.bottom(), 20.0);
        assert_eq!(a.center(), Point::new(5.0, 10.0));
        assert!(a.contains(Point::new(10.0, 20.0)));
        assert!(!a.contains(Point::new(10.1, 5.0)));
        let b = Rect::new(10.0, 5.0, 5.0, 5.0);
        assert!(a.intersects(&b));
        assert!(!a.intersects(&Rect::new(11.0, 0.0, 1.0, 1.0)));
        assert_eq!(a.union(&b), Rect::new(0.0, 0.0, 15.0, 20.0));
        assert_eq!(a.expanded(1.0), Rect::new(-1.0, -1.0, 12.0, 22.0));
        assert_eq!(
            Rect::centered_at(0.0, 5.0, Size::new(4.0, 2.0)),
            Rect::new(-2.0, 5.0, 4.0, 2.0)
        );
        assert_eq!(
            Segment::new(Point::new(3.0, 4.0), Point::new(1.0, 1.0)).bounds(),
            Rect::new(1.0, 1.0, 2.0, 3.0)
        );
    }

    #[test]
    fn points_and_vectors() {
        let p = Point::new(1.0, 2.0);
        let v = Vector::new(3.0, -1.0);
        assert_eq!(p + v, Point::new(4.0, 1.0));
        assert_eq!(p - v, Point::new(-2.0, 3.0));
        assert_eq!(Point::new(4.0, 1.0) - p, v);
        assert_eq!(v * 2.0, Vector::new(6.0, -2.0));
    }
}
