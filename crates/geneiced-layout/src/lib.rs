//! Layout of the Geneiced views: where each card and line goes, independently
//! of any user interface, so that it can be unit-tested.
//!
//! - [`tree_view`]: the selected person, their ancestors, partner and
//!   children;
//! - [`camera`]: the part of a layout shown on screen, and smooth moves.

pub mod camera;
pub mod geometry;
pub mod tree_view;

pub use camera::{Camera, Transition};
pub use geometry::{Point, Rect, Segment, Size, Vector};
pub use tree_view::{Node, NodeId, Role, TreeLayout, TreeViewConfig, TreeViewRequest};
