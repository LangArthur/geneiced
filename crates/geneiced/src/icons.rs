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
/// Two arrows in opposite directions, one above the other.
const SWAP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h15M15 4l4 4-4 4M20 16H5M9 12l-4 4 4 4"/></svg>"#;
const BIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"/></svg>"#;
/// Two chain links holding each other, along the rising diagonal.
const LINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="rotate(-45 12 12)"><rect x="2" y="8" width="11" height="8" rx="4"/><rect x="11" y="8" width="11" height="8" rx="4"/></g></svg>"#;
/// The two chain links apart, with marks across the gap.
const UNLINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="rotate(-45 12 12)"><rect x="1.5" y="8" width="9" height="8" rx="4"/><rect x="13.5" y="8" width="9" height="8" rx="4"/><path d="M12 3.5v2.5M12 18v2.5"/></g></svg>"#;

/// Two parents joined above their child.
const TREE_VIEW: &[u8] = include_bytes!("../assets/tree-view.svg");
/// A half fan of cells in rings around a disc.
const FAN_CHART: &[u8] = include_bytes!("../assets/fan-chart.svg");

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

/// The hamburger icon that opens the navigation bar.
pub fn menu<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(MENU, 20.0, color)
}

pub fn close<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(CLOSE, 14.0, color)
}

/// The arrow of a menu entry opening a submenu.
pub fn chevron_right<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(CHEVRON_RIGHT, 14.0, color)
}

/// Swaps two things, such as the calendars of a converter.
pub fn swap<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(SWAP, 16.0, color)
}

/// The tree view of the family tree page.
pub fn tree_view<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(TREE_VIEW, 20.0, color)
}

/// The fan chart of the family tree page.
pub fn fan_chart<'a>(color: fn(&Theme) -> Color) -> Svg<'a> {
    icon(FAN_CHART, 20.0, color)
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
