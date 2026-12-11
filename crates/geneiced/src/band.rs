//! A band under the toolbar of a page, such as a calendar converter.

use iced::Element;

/// A band shown under the toolbar of the page, or at its top when it has
/// none.
pub struct Band<'a, Message> {
    pub content: Element<'a, Message>,
    /// Its height, fixed, so that what floats over the page (such as a
    /// context menu at the pointer) can be placed under it.
    pub height: f32,
}
