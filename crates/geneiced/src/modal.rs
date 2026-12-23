//! The frame of the dialogs shown over the window: a title with a close
//! button (×) on its right, the contents, and the action buttons at the
//! bottom right. A dialog has no Close or Cancel button: it closes with
//! the ×, Escape, or a click outside it ([`backdrop`]).

use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Row, button, center, column, container, mouse_area, opaque, row, scrollable, space, text,
    tooltip,
};
use iced::{Alignment, Element, Length, Padding};

use crate::check::RING_OUTSET;
use crate::icons;
use crate::theme;

/// Largest height of a dialog whose contents scroll.
const SCROLLING_MAX_HEIGHT: f32 = 760.0;
/// Space kept between a dialog and the edges of the window.
const MARGIN: f32 = 24.0;
/// Space between the edges of a dialog and what it holds.
const PADDING: f32 = 24.0;
/// Space between the title, the contents and the buttons.
const SPACING: f32 = 16.0;
/// Identifier of the close button of a dialog, which has an icon and no
/// text, so that tests can click it.
pub const CLOSE_BUTTON: &str = "dialog-close";

/// How the contents of a dialog fit in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Height {
    /// The dialog is as high as its contents.
    Contents,
    /// The contents scroll, the dialog as high as the window allows.
    Scrolling,
}

/// The close button (×) of a dialog, named by a tooltip; disabled when
/// `on_close` is `None` (while the dialog cannot close).
pub fn close_button<'a, M: Clone + 'a>(l: &Localizer, on_close: Option<M>) -> Element<'a, M> {
    let button = button(icons::close(theme::muted_text))
        .padding(6)
        .style(button::text)
        .on_press_maybe(on_close);
    container(tooltip(
        button,
        container(text(l.text(msg::DIALOG_CLOSE)).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Bottom,
    ))
    .id(CLOSE_BUTTON)
    .into()
}

/// The title of a dialog, `content` (its text, or a heading of its own),
/// with the close button on its right.
pub fn title_bar<'a, M: Clone + 'a>(
    l: &Localizer,
    content: impl Into<Element<'a, M>>,
    on_close: Option<M>,
) -> Element<'a, M> {
    row![
        container(content).width(Length::Fill),
        close_button(l, on_close)
    ]
    .spacing(8)
    .align_y(Alignment::Start)
    .into()
}

/// A dialog `width` wide, with its `title`, `body` and the action
/// `buttons`; the × sends `on_close` (disabled when `None`).
pub fn frame<'a, M: Clone + 'a>(
    l: &Localizer,
    title: String,
    body: impl Into<Element<'a, M>>,
    buttons: Vec<Element<'a, M>>,
    width: f32,
    height: Height,
    on_close: Option<M>,
) -> Element<'a, M> {
    let title = title_bar(l, text(title).size(22), on_close);
    let mut content = match height {
        Height::Contents => column![title, body.into()].spacing(SPACING),
        // The scrolling area clips the focus rings: it gets room for them,
        // taken from the space around it so that the contents stay aligned.
        Height::Scrolling => column![
            container(title).padding(Padding::ZERO.left(RING_OUTSET)),
            scrollable(container(body).padding(Padding::new(RING_OUTSET).right(16)))
                .style(theme::scrolling)
                .height(Length::Fill),
        ]
        .spacing(SPACING - RING_OUTSET),
    };
    if !buttons.is_empty() {
        content = content.push(
            buttons
                .into_iter()
                .fold(Row::new().spacing(8).push(space::horizontal()), Row::push),
        );
    }
    let card = match height {
        Height::Contents => container(content).padding(PADDING),
        Height::Scrolling => container(content)
            .padding(Padding::new(PADDING).left(PADDING - RING_OUTSET))
            .max_height(SCROLLING_MAX_HEIGHT),
    };
    card.width(Length::Fixed(width)).style(theme::panel).into()
}

/// `dialog` centred over a dimmed window, which it keeps from the pointer;
/// a press outside the dialog sends `on_outside`, when given.
pub fn backdrop<'a, M: Clone + 'a>(
    dialog: impl Into<Element<'a, M>>,
    on_outside: Option<M>,
) -> Element<'a, M> {
    // The dialog takes the presses made on it, so that only those outside
    // reach the area around it.
    let centred = center(opaque(dialog))
        .padding(MARGIN)
        .style(theme::backdrop);
    let area = mouse_area(centred);
    let area = match on_outside {
        Some(message) => area.on_press(message),
        None => area,
    };
    opaque(area)
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;
    use iced::widget::column;
    use iced_test::selector::Candidate;
    use iced_test::simulator;

    use super::*;
    use crate::check::check;

    #[test]
    fn focus_rings_fit_in_the_scrolling_contents() {
        let l = Localizer::new(Language::English);
        let body = column![check("First", false, |_| ()), check("Last", false, |_| ())];
        let mut ui = simulator(frame(
            &l,
            "Title".into(),
            body,
            Vec::new(),
            400.0,
            Height::Scrolling,
            Some(()),
        ));
        let (area, contents) = ui
            .find(|candidate: Candidate<'_>| match candidate {
                Candidate::Scrollable {
                    bounds,
                    content_bounds,
                    ..
                } => Some((bounds, content_bounds)),
                _ => None,
            })
            .unwrap();
        let title = ui.find("Title").unwrap().bounds();
        let mut checks = Vec::new();
        let _ = ui.find(|candidate: Candidate<'_>| {
            if let Candidate::Focusable { bounds, .. } = candidate {
                checks.push(bounds);
            }
            None::<()>
        });
        assert_eq!(checks.len(), 2);
        for check in checks {
            assert_eq!(check.x, title.x);
            let ring = check.expand(RING_OUTSET);
            assert!(ring.x >= area.x);
            assert!(ring.x + ring.width <= area.x + area.width);
            assert!(ring.y >= contents.y);
            assert!(ring.y + ring.height <= contents.y + contents.height);
        }
    }
}
