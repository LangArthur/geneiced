//! Buttons with an icon, which is drawn in the colour the style of its button
//! gives to texts: an icon never needs a colour of its own on a button.

use iced::widget::{Svg, button, row, svg, text};
use iced::{Alignment, Color, Element, Theme};

use crate::theme;

/// The style of a button.
pub type Style = fn(&Theme, button::Status) -> button::Style;

/// An icon of [`icons`](crate::icons), its colour not chosen yet.
pub type Icon<'a> = fn(fn(&Theme) -> Color) -> Svg<'a>;

/// `icon` as it is drawn on a button of this `style`, `enabled` or not.
pub fn icon<'a>(icon: Icon<'a>, style: Style, enabled: bool) -> Svg<'a> {
    let status = if enabled {
        button::Status::Active
    } else {
        button::Status::Disabled
    };
    // The icons take a plain function, which cannot hold `style`: the colour
    // given here is replaced.
    icon(theme::panel_text).style(move |theme: &Theme, _status| svg::Style {
        color: Some(style(theme, status).text_color),
    })
}

/// A button showing an icon and its label, disabled without a `message`.
pub fn labelled<'a, M: Clone + 'a>(
    icon: Icon<'a>,
    label: String,
    style: Style,
    message: Option<M>,
) -> Element<'a, M> {
    button(
        row![
            self::icon(icon, style, message.is_some()),
            text(label).size(14)
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 12])
    .style(style)
    .on_press_maybe(message)
    .into()
}

#[cfg(test)]
mod tests {
    use geneiced_core::settings::ThemePreference;
    use iced_test::Simulator;

    use super::*;
    use crate::{floating, icons};

    const STYLES: [(&str, Style); 5] = [
        ("primary", button::primary),
        ("secondary", theme::secondary),
        ("floating", theme::floating_button),
        ("chosen floating", theme::chosen_floating_button),
        ("outlined", theme::outlined),
    ];

    /// Whether `color` is seen on `content` drawn in `theme`.
    fn shows(content: Element<'_, ()>, theme: &Theme, color: Color) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let snapshot = Simulator::with_size(iced::Settings::default(), (60.0, 40.0), content)
            .snapshot(theme)
            .unwrap();
        // The first comparison with a missing picture saves it, under a name
        // completed with the renderer's.
        assert!(snapshot.matches_image(dir.path().join("button")).unwrap());
        let saved = dir.path().read_dir().unwrap().next().unwrap().unwrap();
        let color = color.into_rgba8();
        image::open(saved.path())
            .unwrap()
            .into_rgba8()
            .pixels()
            .any(|pixel| (0..3).all(|i| pixel.0[i].abs_diff(color[i]) <= 2))
    }

    /// Checks that an icon has the colour of texts on the button made by
    /// `button`, without a label so that only the icon can show it.
    fn check(status: button::Status, button: impl Fn(Style) -> Element<'static, ()>) {
        for preference in ThemePreference::ALL {
            let theme = theme::theme(preference);
            for (name, style) in STYLES {
                let color = style(&theme, status).text_color;
                // A faded colour is mixed with what is under it.
                if color.a < 1.0 {
                    continue;
                }
                assert!(
                    shows(button(style), &theme, color),
                    "{preference:?} {name} {status:?}"
                );
            }
        }
    }

    #[test]
    fn an_icon_beside_a_label_has_the_colour_of_texts() {
        check(button::Status::Active, |style| {
            labelled(icons::add, String::new(), style, Some(()))
        });
    }

    #[test]
    fn an_icon_alone_has_the_colour_of_texts() {
        check(button::Status::Active, |style| {
            floating::icon_button(icons::add, String::new(), style, ())
        });
    }

    #[test]
    fn an_icon_is_disabled_with_its_button() {
        check(button::Status::Disabled, |style| {
            labelled(icons::add, String::new(), style, None)
        });
    }

    /// An icon does not know that the pointer is on its button.
    #[test]
    fn the_texts_of_a_button_keep_their_colour_under_the_pointer() {
        for preference in ThemePreference::ALL {
            let theme = theme::theme(preference);
            for (name, style) in STYLES {
                let color = |status| style(&theme, status).text_color;
                for status in [button::Status::Hovered, button::Status::Pressed] {
                    assert_eq!(
                        color(status),
                        color(button::Status::Active),
                        "{preference:?} {name} {status:?}"
                    );
                }
            }
        }
    }
}
