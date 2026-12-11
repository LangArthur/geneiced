//! The frame of the dialogs shown over the window: a title, the contents,
//! and the buttons at the bottom right.

use iced::widget::{Row, column, container, scrollable, space, text};
use iced::{Element, Length};

use crate::theme;

/// Largest height of a dialog whose contents scroll.
const SCROLLING_MAX_HEIGHT: f32 = 760.0;

/// How the contents of a dialog fit in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Height {
    /// The dialog is as high as its contents.
    Contents,
    /// The contents scroll, the dialog as high as the window allows.
    Scrolling,
}

/// A dialog `width` wide, with its `title`, `body` and `buttons`.
pub fn frame<'a, M: 'a>(
    title: String,
    body: impl Into<Element<'a, M>>,
    buttons: Vec<Element<'a, M>>,
    width: f32,
    height: Height,
) -> Element<'a, M> {
    let actions = buttons
        .into_iter()
        .fold(Row::new().spacing(8).push(space::horizontal()), Row::push);
    let card = match height {
        Height::Contents => {
            container(column![text(title).size(22), body.into(), actions].spacing(16))
        }
        Height::Scrolling => container(
            column![
                text(title).size(22),
                scrollable(container(body).padding(iced::Padding {
                    right: 16.0,
                    ..iced::Padding::ZERO
                }))
                .height(Length::Fill),
                actions,
            ]
            .spacing(16),
        )
        .max_height(SCROLLING_MAX_HEIGHT),
    };
    card.padding(24)
        .width(Length::Fixed(width))
        .style(theme::panel)
        .into()
}
