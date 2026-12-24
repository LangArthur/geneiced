//! Light and dark themes built from the Geneiced palette, and shared styles.
//!
//! Each palette colour has eight shades, from 1 (darkest) to 8 (lightest).
//! Neutral is used for surfaces and text, Primary for interactive and
//! highlighted elements, and UICP for things that need attention. The light
//! theme adds the colours of [`light`].

use iced::theme::palette::{
    Background, Danger, Extended, Pair, Primary, Secondary, Success, Warning,
};
use iced::theme::{Palette, Theme};
use iced::widget::{button, container, rule, scrollable, text_editor, text_input};
use iced::{Background as Fill, Border, Color, Shadow, Vector};

use geneiced_core::ThemePreference;

/// Shades 1 (darkest) to 8 (lightest) of each palette colour.
pub mod shade {
    use iced::{Color, color};

    pub const PRIMARY: [Color; 8] = [
        color!(0x000900),
        color!(0x002600),
        color!(0x004300),
        color!(0x006A00),
        color!(0x009508),
        color!(0x00BD46),
        color!(0x58E273),
        color!(0x84FD97),
    ];
    pub const NEUTRAL: [Color; 8] = [
        color!(0x030303),
        color!(0x171717),
        color!(0x2F2F2F),
        color!(0x505050),
        color!(0x777777),
        color!(0x9D9D9D),
        color!(0xC1C1C1),
        color!(0xDEDEDE),
    ];
    pub const UICP: [Color; 8] = [
        color!(0x0E0000),
        color!(0x2E0A00),
        color!(0x4D2100),
        color!(0x754200),
        color!(0xA06929),
        color!(0xC89055),
        color!(0xEBB57E),
        color!(0xFFD3A0),
    ];
}

/// Colours of the light theme.
pub mod light {
    use iced::{Color, color};

    /// Borders of the surfaces and separators.
    pub const LINE: Color = color!(0xD4D4D4);
    /// What is under the pointer, tags and the empty part of bars.
    pub const FILL: Color = color!(0xE3E3E3);
    /// The navigation bar.
    pub const BAR: Color = color!(0xEDEDED);
    pub const PAGE: Color = color!(0xF6F6F6);
    /// Cards, panels, dialogs and the menu bar.
    pub const RAISED: Color = color!(0xFFFFFF);
    pub const GREEN: Color = color!(0x00702F);
    /// Behind [`GREEN`] text: the current page, the chosen entry of a list.
    pub const GREEN_TINT: Color = color!(0xDDF3E4);
    /// Badges, notifications and borders of warnings.
    pub const YELLOW: Color = color!(0xF0CE6B);
    /// Behind the texts and links of warnings.
    pub const YELLOW_TINT: Color = color!(0xFFF6DB);
    /// Texts of warnings.
    pub const YELLOW_TEXT: Color = color!(0x735600);
}

/// Shade `n` (1 to 8) of a palette colour.
const fn s(colors: &[Color; 8], n: usize) -> Color {
    colors[n - 1]
}

const fn n(shade: usize) -> Color {
    s(&shade::NEUTRAL, shade)
}

const fn p(shade: usize) -> Color {
    s(&shade::PRIMARY, shade)
}

const fn u(shade: usize) -> Color {
    s(&shade::UICP, shade)
}

const fn pair(color: Color, text: Color) -> Pair {
    Pair { color, text }
}

fn light_extended() -> Extended {
    let on_dark = light::RAISED;
    Extended {
        background: Background {
            base: pair(light::PAGE, n(2)),
            weakest: pair(light::PAGE, n(2)),
            weaker: pair(light::BAR, n(2)),
            weak: pair(light::RAISED, n(2)),
            neutral: pair(light::FILL, n(2)),
            strong: pair(n(5), n(1)),
            stronger: pair(n(4), on_dark),
            strongest: pair(n(3), on_dark),
        },
        primary: Primary {
            base: pair(light::GREEN, on_dark),
            weak: pair(p(7), n(1)),
            strong: pair(p(3), on_dark),
        },
        secondary: Secondary {
            base: pair(n(4), on_dark),
            weak: pair(n(6), n(1)),
            strong: pair(n(3), on_dark),
        },
        success: Success {
            base: pair(light::GREEN, on_dark),
            weak: pair(p(7), n(1)),
            strong: pair(p(3), on_dark),
        },
        warning: Warning {
            base: pair(light::YELLOW, n(2)),
            weak: pair(light::YELLOW_TINT, n(2)),
            strong: pair(light::YELLOW_TEXT, on_dark),
        },
        danger: Danger {
            base: pair(u(3), on_dark),
            weak: pair(u(7), n(1)),
            strong: pair(u(2), on_dark),
        },
        is_dark: false,
    }
}

fn dark_extended() -> Extended {
    Extended {
        background: Background {
            base: pair(n(2), n(8)),
            weakest: pair(n(2), n(8)),
            weaker: pair(n(3), n(8)),
            weak: pair(n(3), n(8)),
            neutral: pair(n(4), n(8)),
            strong: pair(n(5), n(1)),
            stronger: pair(n(6), n(1)),
            strongest: pair(n(7), n(1)),
        },
        primary: Primary {
            base: pair(p(6), n(1)),
            weak: pair(p(4), n(8)),
            strong: pair(p(7), n(1)),
        },
        secondary: Secondary {
            base: pair(n(6), n(1)),
            weak: pair(n(4), n(8)),
            strong: pair(n(7), n(1)),
        },
        success: Success {
            base: pair(p(6), n(1)),
            weak: pair(p(4), n(8)),
            strong: pair(p(7), n(1)),
        },
        warning: Warning {
            base: pair(u(7), n(1)),
            weak: pair(u(4), n(8)),
            strong: pair(u(8), n(1)),
        },
        danger: Danger {
            base: pair(u(6), n(1)),
            weak: pair(u(4), n(8)),
            strong: pair(u(7), n(1)),
        },
        is_dark: true,
    }
}

fn base_palette(extended: &Extended) -> Palette {
    Palette {
        background: extended.background.base.color,
        text: extended.background.base.text,
        primary: extended.primary.base.color,
        success: extended.success.base.color,
        warning: extended.warning.base.color,
        danger: extended.danger.base.color,
    }
}

/// The iced theme for a theme preference.
pub fn theme(preference: ThemePreference) -> Theme {
    let (name, extended) = match preference {
        ThemePreference::Light => ("Geneiced Light", light_extended()),
        ThemePreference::Dark => ("Geneiced Dark", dark_extended()),
    };
    Theme::custom_with_fn(name, base_palette(&extended), move |_| extended)
}

/// Style of secondary text widgets.
pub fn muted(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(muted_text(theme)),
    }
}

/// Secondary text (help, subtitles), readable on every surface.
pub fn muted_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        n(6)
    } else {
        n(4)
    }
}

/// Borders of the surfaces and of the fields at rest.
fn line(theme: &Theme) -> Color {
    let palette = theme.extended_palette();
    if palette.is_dark {
        palette.background.neutral.color
    } else {
        light::LINE
    }
}

/// A black shadow or dimming, `dark` and `light` being its opacity in each
/// theme.
fn shade_of_black(theme: &Theme, dark: f32, light: f32) -> Color {
    let opacity = if theme.extended_palette().is_dark {
        dark
    } else {
        light
    };
    Color::from_rgba(0.0, 0.0, 0.0, opacity)
}

/// What is chosen among others: a tint in the light theme, `dark` in the
/// dark one.
fn chosen(theme: &Theme, dark: Pair) -> Pair {
    if theme.extended_palette().is_dark {
        dark
    } else {
        pair(light::GREEN_TINT, light::GREEN)
    }
}

/// Lines between the parts of a surface.
pub fn separator(theme: &Theme) -> rule::Style {
    let default = rule::default(theme);
    if theme.extended_palette().is_dark {
        default
    } else {
        rule::Style {
            color: light::LINE,
            ..default
        }
    }
}

/// Lines at the edge of the menu bar and between its parts, like the borders
/// of the surfaces.
pub fn edge(theme: &Theme) -> rule::Style {
    rule::Style {
        color: line(theme),
        ..rule::default(theme)
    }
}

/// Scrolling areas: in the light theme, their bar at rest is a mid-grey, the
/// default one being nearly black.
pub fn scrolling(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let palette = theme.extended_palette();
    let mut style = scrollable::default(theme, status);
    if !palette.is_dark {
        let at_rest = Fill::from(palette.background.strongest.color);
        for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
            if rail.scroller.background == at_rest {
                rail.scroller.background = palette.background.strong.color.into();
            }
        }
    }
    style
}

/// Surface of floating panels: dialogs, menus and notifications.
pub fn panel(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: Some(palette.background.weak.text),
        border: Border {
            color: line(theme),
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow {
            color: shade_of_black(theme, 0.25, 0.14),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        snap: true,
    }
}

/// Controls floating over a chart: a panel with tiny rounded corners and a
/// lighter shadow.
pub fn floating(theme: &Theme) -> container::Style {
    let panel = panel(theme);
    container::Style {
        border: Border {
            radius: 4.0.into(),
            ..panel.border
        },
        shadow: Shadow {
            color: shade_of_black(theme, 0.2, 0.1),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        ..panel
    }
}

/// The menu bar, apart from the navigation bar beside it: raised in the
/// light theme, and in the tone of the page in the dark one, whose raised
/// surfaces have the tone of the navigation bar.
pub fn menu_bar(theme: &Theme) -> container::Style {
    let background = theme.extended_palette().background;
    let surface = if theme.extended_palette().is_dark {
        background.base
    } else {
        background.weak
    };
    container::Style {
        background: Some(surface.color.into()),
        text_color: Some(surface.text),
        ..container::Style::default()
    }
}

/// The converter band: the page's own tone, so that it stands apart from
/// the navigation bar beside it and the menu bar above it, a line under it
/// separating it from the page.
pub fn band(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        text_color: Some(palette.background.base.text),
        ..container::Style::default()
    }
}

/// The navigation bar.
pub fn bar(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weaker.color.into()),
        text_color: Some(palette.background.weaker.text),
        border: Border {
            color: palette.background.neutral.color,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

/// Dims the interface behind a dialog.
pub fn backdrop(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(shade_of_black(theme, 0.45, 0.3).into()),
        ..container::Style::default()
    }
}

/// Error notifications and banners.
pub fn attention(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.warning.base.color.into()),
        text_color: Some(palette.warning.base.text),
        border: Border {
            radius: 8.0.into(),
            ..Border::default()
        },
        ..panel(theme)
    }
}

/// A message spanning the width of the page, such as the unsaved changes
/// warning.
pub fn banner(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.warning.base.color.into()),
        text_color: Some(palette.warning.base.text),
        ..container::Style::default()
    }
}

/// Inputs of the full card and the add-parent form: discreet until they
/// are hovered or focused, so that the card still reads like a card.
pub fn field_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let palette = theme.extended_palette();
    let base = text_input::default(theme, status);
    let border = match status {
        text_input::Status::Focused { .. } => Border {
            color: palette.primary.base.color,
            width: 2.0,
            radius: 4.0.into(),
        },
        text_input::Status::Hovered => Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 4.0.into(),
        },
        text_input::Status::Active | text_input::Status::Disabled => Border {
            color: line(theme),
            width: 1.0,
            radius: 4.0.into(),
        },
    };
    text_input::Style {
        background: palette.background.base.color.into(),
        border,
        placeholder: muted_text(theme),
        ..base
    }
}

/// The text inputs beside lists to choose from, filled like these lists.
pub fn list_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let surface = theme.extended_palette().background.weak;
    text_input::Style {
        background: surface.color.into(),
        value: surface.text,
        ..text_input::default(theme, status)
    }
}

/// A field holding other widgets (a text input drawn with [`bare_input`]
/// and labels), drawn like an idle [`field_input`].
pub fn tag_field(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        text_color: Some(palette.background.base.text),
        border: Border {
            color: line(theme),
            width: 1.0,
            radius: 4.0.into(),
        },
        ..container::Style::default()
    }
}

/// A text input inside a [`tag_field`], which draws its border.
pub fn bare_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        ..field_input(theme, status)
    }
}

/// Text editors of the full card and forms, drawn like [`field_input`].
pub fn field_editor(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let palette = theme.extended_palette();
    let base = text_editor::default(theme, status);
    let border = match status {
        text_editor::Status::Focused { .. } => Border {
            color: palette.primary.base.color,
            width: 2.0,
            radius: 4.0.into(),
        },
        text_editor::Status::Hovered => Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 4.0.into(),
        },
        text_editor::Status::Active | text_editor::Status::Disabled => Border {
            color: line(theme),
            width: 1.0,
            radius: 4.0.into(),
        },
    };
    text_editor::Style {
        background: palette.background.base.color.into(),
        border,
        placeholder: muted_text(theme),
        ..base
    }
}

/// Text of validation errors.
pub fn error_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(danger_text(theme)),
    }
}

/// Error text readable on panels.
pub fn danger_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        iced::color!(0xFF8A80)
    } else {
        iced::color!(0x8C1D18)
    }
}

/// Text of warnings given while a value is typed, before it is refused.
pub fn warning_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(attention_text(theme)),
    }
}

/// Text of warnings, readable on panels and on the page background.
pub fn attention_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        u(7)
    } else {
        light::YELLOW_TEXT
    }
}

/// The list of place suggestions under a place field.
pub fn suggestions(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        text_color: Some(palette.background.base.text),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..container::Style::default()
    }
}

/// The cards of the statistics and relationship calculator pages, on the
/// page background.
pub fn section_card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: Some(palette.background.weak.text),
        border: Border {
            color: line(theme),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}

/// A note of the notes page, which opens it: a card on the page
/// background, outlined in the link colour under the pointer.
pub fn note_card(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let border = match status {
        button::Status::Hovered | button::Status::Pressed => link_text(theme),
        button::Status::Active | button::Status::Disabled => line(theme),
    };
    button::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: palette.background.weak.text,
        border: Border {
            color: border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..button::Style::default()
    }
}

/// A tag given to a note.
pub fn tag_label(theme: &Theme) -> container::Style {
    let neutral = theme.extended_palette().background.neutral;
    container::Style {
        background: Some(neutral.color.into()),
        text_color: Some(neutral.text),
        border: Border {
            radius: 10.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The Markdown of a note, drawn on a card or a panel.
pub fn markdown(theme: &Theme) -> iced::widget::markdown::Style {
    let neutral = theme.extended_palette().background.neutral;
    iced::widget::markdown::Style {
        font: iced::Font::DEFAULT,
        inline_code_highlight: iced::advanced::text::Highlight {
            background: neutral.color.into(),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
        },
        inline_code_padding: iced::Padding::from([0, 2]),
        inline_code_color: neutral.text,
        inline_code_font: iced::Font::MONOSPACE,
        code_block_font: iced::Font::MONOSPACE,
        link_color: link_text(theme),
    }
}

/// The empty part of a bar of the statistics page.
pub fn bar_track(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.neutral.color.into()),
        border: Border {
            radius: 3.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The filled part of a bar of the statistics page.
pub fn bar_fill(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().primary.base.color.into()),
        border: Border {
            radius: 3.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// Sections that need attention in a full card: data warnings and
/// suspected duplicates.
pub fn attention_box(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.warning.weak.color.into()),
        text_color: Some(palette.warning.weak.text),
        border: Border {
            color: palette.warning.base.color,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}

/// A colour by sex. Blue and pink are not part of the palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SexColors {
    pub male: Color,
    pub female: Color,
    pub unknown: Color,
}

impl SexColors {
    fn of(&self, sex: geneiced_core::Sex) -> Color {
        match sex {
            geneiced_core::Sex::Male => self.male,
            geneiced_core::Sex::Female => self.female,
            geneiced_core::Sex::Unknown => self.unknown,
        }
    }
}

/// Colours of the tree view, drawn on a canvas rather than with widgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeColors {
    pub canvas: Color,
    pub card: Color,
    pub text: Color,
    pub muted: Color,
    pub line: Color,
    /// Ring around the selected person's card.
    pub selected: Color,
    /// Border of the card under the pointer.
    pub hovered: Color,
    /// Card borders, silhouettes and marks of the timeline: too soft in the
    /// light theme for a text to be drawn on them.
    pub marks: SexColors,
    /// Badges holding a text.
    pub badges: SexColors,
    pub on_badge: Color,
    /// Marker of repeated nodes.
    pub repeated: Color,
    pub on_repeated: Color,
    /// Check of a complete card.
    pub complete: Color,
    pub on_complete: Color,
    /// Shadow under the cards.
    pub shadow: Color,
}

impl TreeColors {
    pub fn sex(&self, sex: geneiced_core::Sex) -> Color {
        self.marks.of(sex)
    }

    pub fn badge(&self, sex: geneiced_core::Sex) -> Color {
        self.badges.of(sex)
    }
}

pub fn tree_colors(theme: &Theme) -> TreeColors {
    let palette = theme.extended_palette();
    if palette.is_dark {
        let sexes = SexColors {
            male: iced::color!(0x6E9EFF),
            female: iced::color!(0xF28AC0),
            unknown: n(6),
        };
        TreeColors {
            canvas: n(2),
            card: n(3),
            text: n(8),
            muted: n(6),
            line: n(5),
            selected: p(6),
            hovered: p(7),
            marks: sexes,
            badges: sexes,
            on_badge: n(1),
            repeated: palette.warning.base.color,
            on_repeated: palette.warning.base.text,
            complete: palette.success.base.color,
            on_complete: palette.success.base.text,
            shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
        }
    } else {
        TreeColors {
            canvas: light::PAGE,
            card: light::RAISED,
            text: n(2),
            muted: n(4),
            line: n(5),
            selected: light::GREEN,
            hovered: p(5),
            marks: SexColors {
                male: iced::color!(0x6C8DD2),
                female: iced::color!(0xCB729B),
                unknown: n(5),
            },
            badges: SexColors {
                male: iced::color!(0x4A70C4),
                female: iced::color!(0xB8517F),
                unknown: n(4),
            },
            on_badge: light::RAISED,
            repeated: palette.warning.base.color,
            on_repeated: palette.warning.base.text,
            complete: palette.success.base.color,
            on_complete: palette.success.base.text,
            shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.1),
        }
    }
}

/// Surface of a person's default picture: their sex colour, faded into the
/// card.
pub fn picture_background(colors: &TreeColors, sex: geneiced_core::Sex) -> Color {
    faded_sex(colors, sex, 0.2)
}

/// Surface of a person's cell in the fan chart: their sex colour, faded into
/// the card colour. Cell texts use [`TreeColors::text`] (the muted colour
/// lacks contrast on some tints).
pub fn fan_cell(colors: &TreeColors, sex: geneiced_core::Sex) -> Color {
    faded_sex(colors, sex, 0.25)
}

/// The sex colour mixed into the card colour, `share` being the part of the
/// sex colour.
fn faded_sex(colors: &TreeColors, sex: geneiced_core::Sex, share: f32) -> Color {
    let tint = colors.sex(sex);
    let card = colors.card;
    let mix = |a: f32, b: f32| a * share + b * (1.0 - share);
    Color::from_rgb(
        mix(tint.r, card.r),
        mix(tint.g, card.g),
        mix(tint.b, card.b),
    )
}

/// The card of a person in the chain diagram of the relationship
/// calculator: a border in the sex colour, or the selected colour for the
/// two persons compared (`emphasized`).
pub fn chain_card(
    sex: geneiced_core::Sex,
    emphasized: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = tree_colors(theme);
        let (color, width) = match (status, emphasized) {
            (button::Status::Hovered | button::Status::Pressed, _) => (colors.hovered, 3.0),
            (_, true) => (colors.selected, 3.0),
            (_, false) => (colors.sex(sex), 2.0),
        };
        button::Style {
            background: Some(colors.card.into()),
            text_color: colors.text,
            border: Border {
                color,
                width,
                radius: 8.0.into(),
            },
            shadow: Shadow {
                color: colors.shadow,
                offset: Vector::new(0.0, 1.0),
                blur_radius: 4.0,
            },
            snap: true,
        }
    }
}

/// The colour of links, readable on every surface.
pub fn link_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        p(7)
    } else {
        light::GREEN
    }
}

/// Text buttons that look like links, for example the relatives listed on a
/// full card.
pub fn link(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let color = link_text(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(palette.background.neutral.color.into())
        }
        _ => None,
    };
    button::Style {
        background,
        text_color: color,
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// The highlighted entry of a list, such as the search result chosen with the
/// arrow keys.
pub fn list_entry(highlighted: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let palette = theme.extended_palette();
        let background = match (highlighted, status) {
            (true, _) => Some(chosen(theme, palette.primary.weak)),
            (false, button::Status::Hovered | button::Status::Pressed) => {
                Some(palette.background.neutral)
            }
            (false, _) => None,
        };
        button::Style {
            background: background.map(|pair| pair.color.into()),
            text_color: background.map_or(palette.background.weak.text, |pair| pair.text),
            border: Border {
                radius: 6.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

/// Buttons drawn on a panel: outlined in the panel's tones, filled under the
/// pointer, faded when disabled.
pub fn outlined(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text_color, border) = match status {
        button::Status::Active => (
            None,
            palette.background.weak.text,
            palette.background.stronger.color,
        ),
        button::Status::Hovered | button::Status::Pressed => (
            Some(palette.background.neutral.color.into()),
            palette.background.neutral.text,
            palette.background.stronger.color,
        ),
        button::Status::Disabled => (None, disabled_text(theme), line(theme)),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            color: border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..button::Style::default()
    }
}

/// Buttons beside or instead of a primary one. In the light theme, where a
/// dark fill would stand out more than the primary button, they are
/// [`outlined`] on a raised surface.
pub fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    if palette.is_dark {
        return button::secondary(theme, status);
    }
    let style = outlined(theme, status);
    button::Style {
        background: style
            .background
            .or_else(|| Some(palette.background.weak.color.into())),
        // As round as the primary buttons.
        border: Border {
            radius: 2.0.into(),
            ..style.border
        },
        ..style
    }
}

/// Secondary buttons floating over a chart, bordered like the [`floating`]
/// boxes beside them.
pub fn floating_button(theme: &Theme, status: button::Status) -> button::Style {
    let style = secondary(theme, status);
    if theme.extended_palette().is_dark {
        return style;
    }
    button::Style {
        border: Border {
            color: line(theme),
            ..style.border
        },
        ..style
    }
}

/// The [`floating_button`] of what is shown, among others: in the colours of
/// the current page in the navigation bar.
pub fn chosen_floating_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    if palette.is_dark {
        return button::primary(theme, status);
    }
    let colors = chosen(theme, palette.primary.base);
    button::Style {
        background: Some(colors.color.into()),
        text_color: colors.text,
        ..floating_button(theme, status)
    }
}

/// The value of a filter, which opens its list: an [`outlined`] button,
/// outlined in the link colour while the filter is `active` (it leaves
/// something out), its text too unless filled (under the pointer, or while
/// its list is `open`), where the link colour lacks contrast.
pub fn filter_value(active: bool, open: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let status = match status {
            button::Status::Active if open => button::Status::Hovered,
            status => status,
        };
        let mut style = outlined(theme, status);
        if active {
            style.border.color = link_text(theme);
            if style.background.is_none() {
                style.text_color = link_text(theme);
            }
        }
        style
    }
}

/// Text and icons of an [`outlined`] button on a panel.
pub fn panel_text(theme: &Theme) -> Color {
    theme.extended_palette().background.weak.text
}

/// Text and icons of what is disabled: [`outlined`] buttons, entries of
/// menus.
pub fn disabled_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        n(5)
    } else {
        n(6)
    }
}

/// Buttons of the menu bar: plain text on the bar, highlighted in the tone
/// of the navigation bar under the pointer and while `open` (their menu is
/// open).
pub fn menu_title(open: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let palette = theme.extended_palette();
        let highlighted =
            open || matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (background, text_color) = match status {
            button::Status::Disabled => (None, disabled_text(theme)),
            _ if highlighted => (
                Some(palette.background.weaker.color.into()),
                palette.background.weaker.text,
            ),
            _ => (None, palette.background.base.text),
        };
        button::Style {
            background,
            text_color,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

/// Entries of menus and of the navigation bar; `selected` highlights the
/// current page.
pub fn menu_entry(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let palette = theme.extended_palette();
        let background = match (selected, status) {
            (true, _) => Some(chosen(theme, palette.primary.base)),
            (false, button::Status::Hovered | button::Status::Pressed) => {
                Some(palette.background.neutral)
            }
            (false, _) => None,
        };
        let text_color = match status {
            button::Status::Disabled => disabled_text(theme),
            _ => background.map_or(palette.background.weak.text, |pair| pair.text),
        };
        button::Style {
            background: background.map(|pair| pair.color.into()),
            text_color,
            border: Border {
                radius: 6.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

/// The colour of the icon of an entry drawn with [`menu_entry`]: its text
/// colour when `enabled`, else the colour of its disabled text.
pub fn menu_entry_icon(selected: bool, enabled: bool) -> fn(&Theme) -> Color {
    if !enabled {
        disabled_text
    } else if selected {
        |theme| chosen(theme, theme.extended_palette().primary.base).text
    } else {
        |theme| theme.extended_palette().background.weak.text
    }
}

#[cfg(test)]
mod tests {
    use geneiced_core::Sex;
    use iced::widget::pick_list;

    use super::*;

    /// WCAG relative luminance.
    fn luminance(color: Color) -> f32 {
        let channel = |c: f32| {
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn pairs(extended: &Extended) -> Vec<(&'static str, Pair)> {
        let background = &extended.background;
        vec![
            ("background.base", background.base),
            ("background.weakest", background.weakest),
            ("background.weaker", background.weaker),
            ("background.weak", background.weak),
            ("background.neutral", background.neutral),
            ("background.strong", background.strong),
            ("background.stronger", background.stronger),
            ("background.strongest", background.strongest),
            ("primary.base", extended.primary.base),
            ("primary.weak", extended.primary.weak),
            ("primary.strong", extended.primary.strong),
            ("secondary.base", extended.secondary.base),
            ("secondary.weak", extended.secondary.weak),
            ("secondary.strong", extended.secondary.strong),
            ("success.base", extended.success.base),
            ("success.weak", extended.success.weak),
            ("success.strong", extended.success.strong),
            ("warning.base", extended.warning.base),
            ("warning.weak", extended.warning.weak),
            ("warning.strong", extended.warning.strong),
            ("danger.base", extended.danger.base),
            ("danger.weak", extended.danger.weak),
            ("danger.strong", extended.danger.strong),
        ]
    }

    #[test]
    fn every_text_and_background_pair_meets_wcag_aa() {
        for (theme, extended) in [("light", light_extended()), ("dark", dark_extended())] {
            for (name, pair) in pairs(&extended) {
                let ratio = contrast(pair.color, pair.text);
                assert!(ratio >= 4.5, "{theme} {name}: contrast {ratio:.2}");
            }
            // Text drawn directly on panels and bars.
            let weak = extended.background.weak;
            let weaker = extended.background.weaker;
            assert!(contrast(weak.color, weak.text) >= 4.5, "{theme} panels");
            assert!(contrast(weaker.color, weaker.text) >= 4.5, "{theme} bars");
        }
    }

    #[test]
    fn the_menu_bar_stands_apart_from_the_navigation_bar() {
        let color = |background: Option<iced::Background>| match background {
            Some(iced::Background::Color(color)) => color,
            other => panic!("not a plain colour: {other:?}"),
        };
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let menu_bar = color(menu_bar(&theme).background);
            let navigation = color(bar(&theme).background);
            assert_ne!(menu_bar, navigation, "{preference:?}");
            let edge = edge(&theme).color;
            assert_ne!(edge, menu_bar, "{preference:?}");
            assert_ne!(edge, navigation, "{preference:?}");

            let title = menu_title(false)(&theme, button::Status::Active);
            let ratio = contrast(menu_bar, title.text_color);
            assert!(ratio >= 4.5, "{preference:?} titles: contrast {ratio:.2}");
            // Highlighted in the tone of the navigation bar.
            let open = menu_title(true)(&theme, button::Status::Active);
            let highlight = color(open.background);
            assert_eq!(highlight, navigation, "{preference:?}");
            let ratio = contrast(highlight, open.text_color);
            assert!(ratio >= 4.5, "{preference:?} open: contrast {ratio:.2}");
        }
    }

    #[test]
    fn the_icons_of_entries_have_the_colour_of_their_texts() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            for (selected, enabled) in [(false, false), (false, true), (true, true)] {
                let status = if enabled {
                    button::Status::Active
                } else {
                    button::Status::Disabled
                };
                let text = menu_entry(selected)(&theme, status).text_color;
                let icon = menu_entry_icon(selected, enabled)(&theme);
                assert_eq!(icon, text, "{preference:?} {selected} {enabled}");
            }
        }
    }

    #[test]
    fn outlined_buttons_are_readable_on_panels() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let panel = theme.extended_palette().background.weak.color;
            let active = outlined(&theme, button::Status::Active);
            let ratio = contrast(panel, active.text_color);
            assert!(ratio >= 4.5, "{preference:?} text: contrast {ratio:.2}");
            // WCAG asks 3:1 for the boundary of a control.
            let ratio = contrast(panel, active.border.color);
            assert!(ratio >= 3.0, "{preference:?} border: contrast {ratio:.2}");
            let hovered = outlined(&theme, button::Status::Hovered);
            let fill = match hovered.background {
                Some(iced::Background::Color(color)) => color,
                other => panic!("not a plain colour: {other:?}"),
            };
            let ratio = contrast(fill, hovered.text_color);
            assert!(ratio >= 4.5, "{preference:?} hovered: contrast {ratio:.2}");
            // Disabled buttons look faded, not like the others.
            let disabled = outlined(&theme, button::Status::Disabled);
            assert!(contrast(panel, disabled.text_color) < contrast(panel, active.text_color));
        }
    }

    #[test]
    fn active_filters_are_readable_and_stand_out() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let palette = theme.extended_palette();
            let panel = palette.background.weak.color;
            let idle = filter_value(false, false)(&theme, button::Status::Active);
            let active = filter_value(true, false)(&theme, button::Status::Active);
            assert_ne!(active.text_color, idle.text_color);
            let ratio = contrast(panel, active.text_color);
            assert!(ratio >= 4.5, "{preference:?} active: contrast {ratio:.2}");
            let ratio = contrast(panel, active.border.color);
            assert!(ratio >= 3.0, "{preference:?} border: contrast {ratio:.2}");
            // Filled while its list is open, or under the pointer.
            for (active, open) in [(false, true), (true, true), (true, false)] {
                let style = filter_value(active, open)(&theme, button::Status::Hovered);
                let fill = match style.background {
                    Some(iced::Background::Color(color)) => color,
                    other => panic!("not a plain colour: {other:?}"),
                };
                let ratio = contrast(fill, style.text_color);
                assert!(
                    ratio >= 4.5,
                    "{preference:?} {active} {open}: contrast {ratio:.2}"
                );
            }
            let open = filter_value(false, true)(&theme, button::Status::Active);
            assert_eq!(
                open.background,
                Some(palette.background.neutral.color.into())
            );
            // Filled, an active filter keeps its outline.
            let filled = filter_value(true, true)(&theme, button::Status::Active);
            assert_eq!(filled.border.color, active.border.color);
        }
    }

    #[test]
    fn notes_are_readable() {
        let color = |background: Option<iced::Background>| match background {
            Some(iced::Background::Color(color)) => color,
            other => panic!("not a plain colour: {other:?}"),
        };
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            for status in [button::Status::Active, button::Status::Hovered] {
                let card = note_card(&theme, status);
                let fill = color(card.background);
                let ratio = contrast(fill, card.text_color);
                assert!(ratio >= 4.5, "{preference:?} card: contrast {ratio:.2}");
                let ratio = contrast(fill, muted_text(&theme));
                assert!(ratio >= 4.5, "{preference:?} date: contrast {ratio:.2}");
                let ratio = contrast(fill, link_text(&theme));
                assert!(ratio >= 4.5, "{preference:?} links: contrast {ratio:.2}");
            }
            let tag = tag_label(&theme);
            let ratio = contrast(color(tag.background), tag.text_color.unwrap_or_default());
            assert!(ratio >= 4.5, "{preference:?} tag: contrast {ratio:.2}");
            let code = markdown(&theme);
            let ratio = contrast(
                color(Some(code.inline_code_highlight.background)),
                code.inline_code_color,
            );
            assert!(ratio >= 4.5, "{preference:?} code: contrast {ratio:.2}");
        }
    }

    #[test]
    fn muted_text_meets_wcag_aa_on_every_surface() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let muted = muted_text(&theme);
            let background = theme.extended_palette().background;
            for surface in [background.base, background.weak, background.weaker] {
                let ratio = contrast(surface.color, muted);
                assert!(ratio >= 4.5, "{preference:?}: contrast {ratio:.2}");
            }
        }
    }

    #[test]
    fn tree_view_text_meets_wcag_aa() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let colors = tree_colors(&theme);
            let pairs = [
                ("text", colors.card, colors.text),
                ("muted", colors.card, colors.muted),
                // Dates of the timeline axis.
                ("muted on canvas", colors.canvas, colors.muted),
                ("male", colors.badges.male, colors.on_badge),
                ("female", colors.badges.female, colors.on_badge),
                ("unknown", colors.badges.unknown, colors.on_badge),
                ("repeated", colors.repeated, colors.on_repeated),
                ("complete", colors.complete, colors.on_complete),
            ];
            for (name, background, text) in pairs {
                let ratio = contrast(background, text);
                assert!(ratio >= 4.5, "{preference:?} {name}: contrast {ratio:.2}");
            }
            // Texts of the fan chart cells.
            for sex in [Sex::Male, Sex::Female, Sex::Unknown] {
                let ratio = contrast(fan_cell(&colors, sex), colors.text);
                assert!(
                    ratio >= 4.5,
                    "{preference:?} fan {sex:?}: contrast {ratio:.2}"
                );
            }
            // Links on panels.
            let link = link(&theme, button::Status::Active).text_color;
            let panel = theme.extended_palette().background.weak.color;
            let ratio = contrast(panel, link);
            assert!(ratio >= 4.5, "{preference:?} link: contrast {ratio:.2}");
            // Errors on panels, and warnings in their boxes.
            let ratio = contrast(panel, danger_text(&theme));
            assert!(ratio >= 4.5, "{preference:?} errors: contrast {ratio:.2}");
            for surface in [panel, theme.extended_palette().background.base.color] {
                let ratio = contrast(surface, attention_text(&theme));
                assert!(
                    ratio >= 4.5,
                    "{preference:?} warning text: contrast {ratio:.2}"
                );
            }
            let warning = theme.extended_palette().warning.weak;
            let ratio = contrast(warning.color, warning.text);
            assert!(ratio >= 4.5, "{preference:?} warnings: contrast {ratio:.2}");
            // Typed text and placeholders in the inputs of the cards.
            let input = field_input(&theme, text_input::Status::Active);
            let background = theme.extended_palette().background.base.color;
            for (name, color) in [("value", input.value), ("placeholder", input.placeholder)] {
                let ratio = contrast(background, color);
                assert!(
                    ratio >= 4.5,
                    "{preference:?} input {name}: contrast {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn inputs_beside_lists_are_filled_like_them_and_readable() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let list = pick_list::default(&theme, pick_list::Status::Active);
            for status in [
                text_input::Status::Active,
                text_input::Status::Hovered,
                text_input::Status::Focused { is_hovered: false },
            ] {
                let input = list_input(&theme, status);
                assert_eq!(input.background, list.background, "{preference:?}");
                let background = fill(Some(input.background));
                for (name, color) in [("value", input.value), ("placeholder", input.placeholder)] {
                    let ratio = contrast(background, color);
                    assert!(ratio >= 4.5, "{preference:?} {name}: {ratio:.2}");
                }
            }
        }
    }

    fn fill(background: Option<iced::Background>) -> Color {
        match background {
            Some(iced::Background::Color(color)) => color,
            other => panic!("not a plain colour: {other:?}"),
        }
    }

    #[test]
    fn raised_surfaces_are_lighter_than_the_page() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let page = luminance(theme.extended_palette().background.base.color);
            for (name, style) in [
                ("panel", panel(&theme)),
                ("floating", floating(&theme)),
                ("section card", section_card(&theme)),
            ] {
                let surface = luminance(fill(style.background));
                assert!(surface > page, "{preference:?} {name}");
            }
            let colors = tree_colors(&theme);
            assert!(luminance(colors.card) > luminance(colors.canvas));
        }
    }

    #[test]
    fn links_and_muted_text_are_readable_on_tinted_surfaces() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let palette = theme.extended_palette();
            let warning = fill(attention_box(&theme).background);
            let hovered = fill(link(&theme, button::Status::Hovered).background);
            // The duplicates of a full card are links in a warning box.
            for (name, surface) in [
                ("page", palette.background.base.color),
                ("bar", palette.background.weaker.color),
                ("panel", palette.background.weak.color),
                ("hovered", hovered),
                ("warning", warning),
            ] {
                let ratio = contrast(surface, link_text(&theme));
                assert!(ratio >= 4.5, "{preference:?} link, {name}: {ratio:.2}");
            }
            let ratio = contrast(warning, attention_text(&theme));
            assert!(ratio >= 4.5, "{preference:?} warning: {ratio:.2}");
        }
        // The dates under the names found by a search.
        let day = theme(ThemePreference::Light);
        let entry = fill(list_entry(true)(&day, button::Status::Active).background);
        let ratio = contrast(entry, muted_text(&day));
        assert!(ratio >= 4.5, "chosen, muted: {ratio:.2}");
    }

    #[test]
    fn chosen_entries_are_readable_and_stand_out() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            for (name, chosen, hovered) in [
                (
                    "menu",
                    menu_entry(true)(&theme, button::Status::Active),
                    menu_entry(false)(&theme, button::Status::Hovered),
                ),
                (
                    "list",
                    list_entry(true)(&theme, button::Status::Active),
                    list_entry(false)(&theme, button::Status::Hovered),
                ),
                (
                    "floating",
                    chosen_floating_button(&theme, button::Status::Active),
                    floating_button(&theme, button::Status::Hovered),
                ),
            ] {
                for style in [chosen, hovered] {
                    let ratio = contrast(fill(style.background), style.text_color);
                    assert!(ratio >= 4.5, "{preference:?} {name}: {ratio:.2}");
                }
                assert_ne!(chosen.background, hovered.background, "{preference:?}");
            }
        }
    }

    #[test]
    fn a_chosen_button_has_the_colours_of_the_current_page() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let button = chosen_floating_button(&theme, button::Status::Active);
            let page = menu_entry(true)(&theme, button::Status::Active);
            assert_eq!(button.background, page.background, "{preference:?}");
            assert_eq!(button.text_color, page.text_color, "{preference:?}");
        }
    }

    #[test]
    fn secondary_buttons_are_readable() {
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            for style in [secondary, floating_button] {
                for status in [button::Status::Active, button::Status::Hovered] {
                    let style = style(&theme, status);
                    let ratio = contrast(fill(style.background), style.text_color);
                    assert!(ratio >= 4.5, "{preference:?} {status:?}: {ratio:.2}");
                }
            }
        }
        let day = theme(ThemePreference::Light);
        let style = secondary(&day, button::Status::Active);
        assert_eq!(fill(style.background), light::RAISED);
        let ratio = contrast(light::RAISED, style.border.color);
        assert!(ratio >= 3.0, "border: {ratio:.2}");
    }

    #[test]
    fn scrollbars_are_visible_and_react_to_the_pointer() {
        let status = |hovered| scrollable::Status::Hovered {
            is_horizontal_scrollbar_hovered: false,
            is_vertical_scrollbar_hovered: hovered,
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        for preference in ThemePreference::ALL {
            let theme = theme(preference);
            let background = theme.extended_palette().background;
            let bar = |hovered| {
                let rail = scrolling(&theme, status(hovered)).vertical_rail;
                fill(Some(rail.scroller.background))
            };
            for surface in [background.base, background.weak] {
                // WCAG asks 3:1 for the parts of a control.
                let ratio = contrast(surface.color, bar(false));
                assert!(ratio >= 3.0, "{preference:?}: {ratio:.2}");
            }
            assert_ne!(bar(false), bar(true), "{preference:?}");
        }
    }

    #[test]
    fn the_marks_of_the_sexes_are_visible() {
        for preference in ThemePreference::ALL {
            let colors = tree_colors(&theme(preference));
            for sex in [Sex::Male, Sex::Female, Sex::Unknown] {
                // WCAG asks 3:1 for graphics: the borders are between the
                // card and the canvas, the timeline marks on the canvas.
                for surface in [colors.card, colors.canvas] {
                    let ratio = contrast(surface, colors.sex(sex));
                    assert!(ratio >= 3.0, "{preference:?} {sex:?}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn known_contrast_values() {
        assert!((contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(n(8), n(8)) - 1.0).abs() < 0.001);
    }

    #[test]
    fn themes_expose_their_palettes() {
        let day = theme(ThemePreference::Light);
        let dark = theme(ThemePreference::Dark);
        assert!(!day.extended_palette().is_dark);
        assert!(dark.extended_palette().is_dark);
        assert_eq!(day.palette().primary, light::GREEN);
        assert_eq!(dark.palette().background, n(2));
    }
}
