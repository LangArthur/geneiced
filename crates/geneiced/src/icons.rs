//! Vector icons, drawn in the current text colour.

use iced::widget::{Svg, svg};
use iced::{Color, Length, Theme};

use crate::theme;

const MENU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h16"/></svg>"#;
const CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"#;
const BIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"/></svg>"#;

fn icon(bytes: &'static [u8], size: f32, color: fn(&Theme) -> Color) -> Svg<'static> {
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(color(theme)),
        })
}

/// The hamburger icon that opens the navigation bar.
pub fn menu(color: fn(&Theme) -> Color) -> Svg<'static> {
    icon(MENU, 20.0, color)
}

pub fn close(color: fn(&Theme) -> Color) -> Svg<'static> {
    icon(CLOSE, 14.0, color)
}

/// A bin, for removing an item: muted, in the danger colour under the
/// pointer.
pub fn bin() -> Svg<'static> {
    icon(BIN, 16.0, theme::muted_text).style(|theme: &Theme, status| svg::Style {
        color: Some(match status {
            svg::Status::Hovered => theme::danger_text(theme),
            svg::Status::Idle => theme::muted_text(theme),
        }),
    })
}
