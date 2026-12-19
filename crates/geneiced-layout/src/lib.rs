//! Layout of the Geneiced views: where each card and line goes, independently
//! of any user interface, so that it can be unit-tested.
//!
//! - [`tree_view`]: the selected person, their ancestors, partner and
//!   children;
//! - [`fan_chart`]: the selected person at the centre of a circle, their
//!   ancestors in rings around them;
//! - [`timeline`]: the events with an exact date on a time axis, stacked in
//!   rows, with the ticks of the axis;
//! - [`chain`]: the chain of persons linking two relatives;
//! - [`camera`]: the part of a layout shown on screen, and smooth moves.

pub mod camera;
pub mod chain;
pub mod fan_chart;
pub mod geometry;
pub mod timeline;
pub mod tree_view;

pub use camera::{Camera, Insets, Transition};
pub use chain::{ChainConfig, ChainLayout, layout_chain};
pub use fan_chart::{
    Cell, EmptySlot, FanChartConfig, FanHit, FanLayout, FanNode, LabelBox, Orientation,
};
pub use geometry::{Point, Rect, Segment, Size, Vector};
pub use timeline::axis::{Tick, TickSpacing};
pub use timeline::camera::{TimeCamera, TimeTransition};
pub use timeline::{Stacking, TimelineEntry, TimelineLayout};
pub use tree_view::{Node, NodeId, Role, TreeLayout, TreeViewConfig, TreeViewRequest};
