//! Controls floating over a chart (the family tree, the outside persons
//! gallery, the timeline): layers placed at a side of it, icon buttons named
//! by a tooltip, and the rows of the floating boxes of settings.

use iced::widget::{Text, button, container, opaque, row, svg, text, tooltip};
use iced::{Alignment, Color, Element, Length, Theme};

use crate::theme;

/// Space between a floating box and the edges of the chart.
pub const BOX_MARGIN: f32 = 12.0;
/// Space around the contents of a floating box.
pub const BOX_PADDING: f32 = 8.0;
/// Space between the controls floating without a box (a search field, icon
/// buttons) and the edges of the chart.
pub const CONTROL_MARGIN: f32 = 16.0;
/// Size of the texts of a floating box.
pub const TEXT_SIZE: f32 = 14.0;
/// Height of each row of controls of a floating box.
pub const ROW_HEIGHT: f32 = 28.0;

/// Controls floating over the chart in a layer as large as it, at the `x`
/// and `y` side of it, `margin` away from its edges. The chart does not get
/// the pointer over them, gaps between them included.
pub fn placed<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    x: Alignment,
    y: Alignment,
    margin: f32,
) -> Element<'a, M> {
    container(opaque(content))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(x)
        .align_y(y)
        .padding(margin)
        .into()
}

/// A button showing `icon` only, named by a tooltip saying `label`.
pub fn icon_button<'a, M: Clone + 'a>(
    icon: svg::Svg<'a>,
    label: String,
    style: fn(&Theme, button::Status) -> button::Style,
    message: M,
) -> Element<'a, M> {
    tooltip(
        // As high as the text buttons: a 20-pixel icon.
        button(icon).padding([5, 10]).style(style).on_press(message),
        container(text(label).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Top,
    )
    .gap(4)
    .into()
}

/// The colour of texts and icons on a primary button.
pub fn on_primary(theme: &Theme) -> Color {
    theme.extended_palette().primary.base.text
}

/// The colour of texts and icons on a secondary button of a chart.
pub fn on_secondary(theme: &Theme) -> Color {
    theme::floating_button(theme, button::Status::Active).text_color
}

/// A text of a floating box, drawn on one line, shaped as
/// [`measure::text_width`](crate::measure::text_width) measures it.
pub fn row_text<'a>(content: String) -> Text<'a> {
    text(content)
        .size(TEXT_SIZE)
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::None)
}

/// A row of a floating box: its label on the left, its control on the right
/// edge.
pub fn setting<'a, M: 'a>(label: String, control: impl Into<Element<'a, M>>) -> Element<'a, M> {
    row![row_text(label).width(Length::Fill), control.into()]
        .height(Length::Fixed(ROW_HEIGHT))
        .align_y(Alignment::Center)
        .into()
}
