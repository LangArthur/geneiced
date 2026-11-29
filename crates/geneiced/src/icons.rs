//! Vector icons, drawn in the current text colour.

use iced::widget::{Svg, svg};
use iced::{Color, Length, Theme};

use crate::theme;

const MENU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h16"/></svg>"#;
const CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"#;
const BIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"/></svg>"#;
/// Two chain links holding each other, along the rising diagonal.
const LINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="rotate(-45 12 12)"><rect x="2" y="8" width="11" height="8" rx="4"/><rect x="11" y="8" width="11" height="8" rx="4"/></g></svg>"#;
/// The two chain links apart, with marks across the gap.
const UNLINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="rotate(-45 12 12)"><rect x="1.5" y="8" width="9" height="8" rx="4"/><rect x="13.5" y="8" width="9" height="8" rx="4"/><path d="M12 3.5v2.5M12 18v2.5"/></g></svg>"#;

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
