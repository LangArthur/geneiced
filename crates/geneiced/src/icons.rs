//! Vector icons, drawn in the current text colour, and the application
//! icon. The icons made by others are in `assets`, with their credits in
//! the README.

use iced::widget::{Svg, svg};
use iced::{Color, Length, Theme, window};
use image::imageops::{self, FilterType};

use crate::theme;

const MENU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h16"/></svg>"#;
const CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"#;
/// An arrow head pointing right, for entries opening a submenu.
const CHEVRON_RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 5l7 7-7 7"/></svg>"#;
const BIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"/></svg>"#;
/// Two chain links holding each other, along the rising diagonal.
const LINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="rotate(-45 12 12)"><rect x="2" y="8" width="11" height="8" rx="4"/><rect x="11" y="8" width="11" height="8" rx="4"/></g></svg>"#;
/// The two chain links apart, with marks across the gap.
const UNLINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="rotate(-45 12 12)"><rect x="1.5" y="8" width="9" height="8" rx="4"/><rect x="13.5" y="8" width="9" height="8" rx="4"/><path d="M12 3.5v2.5M12 18v2.5"/></g></svg>"#;

/// A tick, for the menu entry of what is shown.
const CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>"#;

/// An arrow head pointing down, for a value opening a list.
const CHEVRON_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 9l7 7 7-7"/></svg>"#;
/// A funnel, for filters.
const FILTER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 5h16l-6 7.5V19l-4-2v-4.5z"/></svg>"#;
/// A plus sign, for adding a new record.
const ADD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#;
/// A house, for going back to the root person.
const HOME: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 11l9-7 9 7M5.5 9.5V20h13V9.5M10 20v-5.5h4V20"/></svg>"#;
/// An arrow turning back to the left, for going back to the person
/// selected before.
const REDO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 14l5-5-5-5M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/></svg>"#;
const PREVIOUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/></svg>"#;
/// Two parents joined above their child.
const TREE_VIEW: &[u8] = include_bytes!("../assets/tree-view.svg");
/// A half fan of cells in rings around a disc.
const FAN_CHART: &[u8] = include_bytes!("../assets/fan-chart.svg");
/// Four corner brackets around the screen.
const FIT_TO_SCREEN: &[u8] = include_bytes!("../assets/fit-to-screen.svg");
/// A person with a question mark beside them: known, but not yet placed
/// in the family tree.
const OUTSIDE_PERSONS: &[u8] = include_bytes!("../assets/outside-persons.svg");
/// Events hanging above and below a line of time.
const TIMELINE: &[u8] = include_bytes!("../assets/timeline.svg");
/// A pie chart of three slices.
const STATISTICS: &[u8] = include_bytes!("../assets/statistics.svg");
/// Three persons joined to a point between them.
const RELATIONSHIP: &[u8] = include_bytes!("../assets/relationship.svg");
/// A notepad with three lines of text.
const NOTES: &[u8] = include_bytes!("../assets/notes.svg");

/// The application icon, 512 pixels a side.
const APPLICATION: &[u8] = include_bytes!("../assets/geneiced.png");
/// Side of the window icon, in pixels. On Windows it is only the small icon
/// of the title bar (the executable holds the others, see `build.rs`);
/// other systems may show it larger.
const WINDOW_ICON_SIZE: u32 = if cfg!(windows) { 32 } else { 128 };

fn icon<'a>(bytes: &'static [u8], size: f32, color: fn(&Theme) -> Color) -> Svg<'a> {
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(color(theme)),
        })
}

/// Side of the [`menu`] icon.
pub const MENU_SIZE: f32 = 20.0;

/// The hamburger icon that expands or reduces the navigation bar.
pub fn menu<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(MENU, MENU_SIZE, color)
}

pub fn close<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(CLOSE, 14.0, color)
}

/// The arrow of a menu entry opening a submenu.
pub fn chevron_right<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(CHEVRON_RIGHT, 14.0, color)
}

/// Side of the [`check`] icon.
pub const CHECK_SIZE: f32 = 14.0;

/// The tick of a menu entry whose tool is shown.
pub fn check<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(CHECK, CHECK_SIZE, color)
}

/// Side of the [`chevron_down`] icon.
pub const CHEVRON_SIZE: f32 = 14.0;

/// The arrow of a value opening a list.
pub fn chevron_down<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(CHEVRON_DOWN, CHEVRON_SIZE, color)
}

/// Marks filters.
pub fn filter<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(FILTER, 14.0, color)
}

/// Side of the icons of text buttons.
pub const BUTTON_ICON_SIZE: f32 = 16.0;

/// Selects the root person again.
pub fn home<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(HOME, BUTTON_ICON_SIZE, color)
}

/// Undoes the last change.
pub fn undo<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(PREVIOUS, BUTTON_ICON_SIZE, color)
}

/// Redoes the last change undone.
pub fn redo<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(REDO, BUTTON_ICON_SIZE, color)
}

/// Selects the person selected before.
pub fn previous<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(PREVIOUS, BUTTON_ICON_SIZE, color)
}

/// Side of the icons of the view buttons and of the navigation bar.
pub const PAGE_ICON_SIZE: f32 = 20.0;

/// The tree view of the family tree page, and the family tree in the
/// navigation bar.
pub fn tree_view<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(TREE_VIEW, PAGE_ICON_SIZE, color)
}

/// The outside persons section in the navigation bar.
pub fn outside_persons<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(OUTSIDE_PERSONS, PAGE_ICON_SIZE, color)
}

/// The timeline in the navigation bar.
pub fn timeline<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(TIMELINE, PAGE_ICON_SIZE, color)
}

/// The statistics in the navigation bar.
pub fn statistics<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(STATISTICS, PAGE_ICON_SIZE, color)
}

/// The relationship calculator in the navigation bar.
pub fn relationship<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(RELATIONSHIP, PAGE_ICON_SIZE, color)
}

/// The notes in the navigation bar.
pub fn notes<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(NOTES, PAGE_ICON_SIZE, color)
}

/// The fan chart of the family tree page.
pub fn fan_chart<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(FAN_CHART, PAGE_ICON_SIZE, color)
}

/// Adds a new outside person.
pub fn add<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(ADD, 20.0, color)
}

/// Fits the chart of the family tree page to the screen.
pub fn fit_to_screen<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(FIT_TO_SCREEN, 20.0, color)
}

/// The application icon of the window, `None` (logged) if it cannot be
/// made.
pub fn application() -> Option<window::Icon> {
    let pixels = application_pixels(WINDOW_ICON_SIZE)?;
    window::icon::from_rgba(pixels, WINDOW_ICON_SIZE, WINDOW_ICON_SIZE)
        .inspect_err(|error| tracing::warn!(%error, "the application icon cannot be used"))
        .ok()
}

/// The application icon as a picture `size` pixels a side, `None` (logged)
/// if it cannot be made. Make it once: a handle identifies its picture in
/// the renderer's cache.
pub fn application_picture(size: u32) -> Option<iced::widget::image::Handle> {
    let pixels = application_pixels(size)?;
    Some(iced::widget::image::Handle::from_rgba(size, size, pixels))
}

/// The RGBA pixels of the application icon, `size` pixels a side.
fn application_pixels(size: u32) -> Option<Vec<u8>> {
    let decoded = image::load_from_memory_with_format(APPLICATION, image::ImageFormat::Png)
        .inspect_err(|error| tracing::warn!(%error, "the application icon cannot be read"))
        .ok()?
        .into_rgba8();
    Some(imageops::resize(&decoded, size, size, FilterType::Lanczos3).into_raw())
}

/// A bin, for removing an item: muted, in the danger colour under the
/// pointer.
pub fn bin<'a>() -> Svg<'a> {
    action(BIN, 16.0, theme::danger_text)
}

/// A chain link, for sharing an event with a person: muted, in the link
/// colour under the pointer.
pub fn link<'a>() -> Svg<'a> {
    action(LINK, 14.0, theme::link_text)
}

/// A broken chain link, for no longer sharing an event with a person:
/// muted, in the link colour under the pointer.
pub fn unlink<'a>() -> Svg<'a> {
    action(UNLINK, 14.0, theme::link_text)
}

/// The icon of an action button: muted, in the `hovered` colour under the
/// pointer.
fn action<'a>(bytes: &'static [u8], size: f32, hovered: fn(&Theme) -> Color) -> Svg<'a> {
    icon(bytes, size, theme::muted_text).style(move |theme: &Theme, status| svg::Style {
        color: Some(match status {
            svg::Status::Hovered => hovered(theme),
            svg::Status::Idle => theme::muted_text(theme),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_application_icon_is_made_at_its_size() {
        assert!(application().is_some());
        let decoded =
            image::load_from_memory_with_format(APPLICATION, image::ImageFormat::Png).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (512, 512));
    }
}
