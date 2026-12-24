//! The Markdown of the note being edited, styled as it is typed (see
//! [`geneiced_core::note::markup`]).

use std::ops::Range;

use geneiced_core::note::markup::{LineState, Markup, style_line};
use iced::advanced::text::highlighter::{self, Highlighter};
use iced::font::{Style, Weight};
use iced::{Font, Theme};

use crate::theme;

/// Styles the lines of a note, keeping what each line starts inside of so
/// that only the lines from a change on are styled again.
#[derive(Debug)]
pub struct MarkdownHighlighter {
    /// What each line styled so far starts inside of; the state after the
    /// last one is that of the next line.
    states: Vec<LineState>,
    /// The next line to style.
    line: usize,
}

impl Highlighter for MarkdownHighlighter {
    type Settings = ();
    type Highlight = Markup;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Markup)>;

    fn new(_settings: &Self::Settings) -> Self {
        Self {
            states: vec![LineState::default()],
            line: 0,
        }
    }

    fn update(&mut self, _settings: &Self::Settings) {}

    fn change_line(&mut self, line: usize) {
        self.line = line.min(self.states.len() - 1);
        self.states.truncate(self.line + 1);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        let mut state = self.states.get(self.line).copied().unwrap_or_default();
        let spans = style_line(line, &mut state);
        self.line += 1;
        self.states.truncate(self.line);
        self.states.push(state);
        spans.into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

const BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

/// How a part of the Markdown is drawn in the editor.
pub fn format(markup: &Markup, theme: &Theme) -> highlighter::Format<Font> {
    let (color, font) = match markup {
        Markup::Syntax => (Some(theme::muted_text(theme)), None),
        Markup::Heading => (Some(theme::link_text(theme)), Some(BOLD)),
        Markup::Strong => (None, Some(BOLD)),
        Markup::Emphasis => (
            None,
            Some(Font {
                style: Style::Italic,
                ..Font::DEFAULT
            }),
        ),
        Markup::StrongEmphasis => (
            None,
            Some(Font {
                style: Style::Italic,
                ..BOLD
            }),
        ),
        Markup::Code => (None, Some(Font::MONOSPACE)),
        Markup::Link => (Some(theme::link_text(theme)), None),
        Markup::Quote => (
            Some(theme::muted_text(theme)),
            Some(Font {
                style: Style::Italic,
                ..Font::DEFAULT
            }),
        ),
    };
    highlighter::Format { color, font }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styles(highlighter: &mut MarkdownHighlighter, line: &str) -> Vec<Markup> {
        highlighter
            .highlight_line(line)
            .map(|(_, markup)| markup)
            .collect()
    }

    #[test]
    fn a_change_styles_again_from_the_changed_line() {
        let mut highlighter = MarkdownHighlighter::new(&());
        assert_eq!(styles(&mut highlighter, "```"), [Markup::Syntax]);
        assert_eq!(styles(&mut highlighter, "# code"), [Markup::Code]);
        assert_eq!(highlighter.current_line(), 2);

        // The fence is typed away: the second line is a heading again.
        highlighter.change_line(0);
        assert_eq!(highlighter.current_line(), 0);
        assert!(styles(&mut highlighter, "text").is_empty());
        assert_eq!(
            styles(&mut highlighter, "# code"),
            [Markup::Syntax, Markup::Heading]
        );

        // A change past the lines styled starts from the last one known.
        highlighter.change_line(10);
        assert_eq!(highlighter.current_line(), 2);
    }

    #[test]
    fn syntax_is_muted_and_headings_bold() {
        let theme = Theme::Light;
        assert_eq!(
            format(&Markup::Syntax, &theme).color,
            Some(theme::muted_text(&theme))
        );
        assert_eq!(format(&Markup::Heading, &theme).font, Some(BOLD));
        assert_eq!(format(&Markup::Code, &theme).font, Some(Font::MONOSPACE));
        assert_eq!(format(&Markup::Strong, &theme).color, None);
    }
}
