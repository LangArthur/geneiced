//! Sizes of texts measured before they are drawn, for the layouts that
//! depend on them.

use iced::advanced::text::{self, Paragraph as _};
use iced::{Font, Pixels, alignment};

type Paragraph = <iced::Renderer as text::Renderer>::Paragraph;

/// Width of `content` on one line, with advanced shaping.
pub fn text_width(content: &str, size: f32, font: Font) -> f32 {
    Paragraph::with_text(text::Text {
        content,
        bounds: iced::Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}
