//! The frame of the dialogs shown over the window: a title with a close
//! button (×) on its right, the contents, and the action buttons at the
//! bottom right. A dialog has no Close or Cancel button: it closes with
//! the ×, Escape, or a click outside it ([`backdrop`]).

use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Row, button, center, column, container, mouse_area, opaque, row, scrollable, space, text,
    tooltip,
};
use iced::{Alignment, Element, Length};

use crate::icons;
use crate::theme;

/// Largest height of a dialog whose contents scroll.
const SCROLLING_MAX_HEIGHT: f32 = 760.0;
/// Space kept between a dialog and the edges of the window.
const MARGIN: f32 = 24.0;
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
        Height::Contents => column![title, body.into()],
        Height::Scrolling => column![
            title,
            scrollable(container(body).padding(iced::Padding {
                right: 16.0,
                ..iced::Padding::ZERO
            }))
            .height(Length::Fill),
        ],
    };
    if !buttons.is_empty() {
        content = content.push(
            buttons
                .into_iter()
                .fold(Row::new().spacing(8).push(space::horizontal()), Row::push),
        );
    }
    let card = match height {
        Height::Contents => container(content.spacing(16)),
        Height::Scrolling => container(content.spacing(16)).max_height(SCROLLING_MAX_HEIGHT),
    };
    card.padding(24)
        .width(Length::Fixed(width))
        .style(theme::panel)
        .into()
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
