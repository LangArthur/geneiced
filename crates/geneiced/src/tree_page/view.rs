//! Layout of the family tree page.

use std::fmt;

use geneiced_core::{FamilyTree, PersonId, Sosa, TreeViewSettings};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, button, canvas, center, column, container, mouse_area, opaque, pick_list, pin, row,
    rule, scrollable, space, stack, svg, text, text_input, tooltip,
};
use iced::{Alignment, Color, Element, Font, Length, Rectangle, Size, Theme, mouse};

use super::canvas::TreeCanvas;
use super::editor::{Fields, Lookup, heading};
use super::fan::{FanCanvas, FanPainter, FanScene};
use super::outside;
use super::{
    Anchor, ContextMenu, FormPurpose, FullCard, Message, PersonForm, Section, TreeView, ViewMode,
    card, layout_size,
};
use crate::band::Band;
use crate::check::check;
use crate::icons;
use crate::measure;
use crate::modal::{self, Height};
use crate::person_search;
use crate::select::select;
use crate::theme;

pub const SEARCH_INPUT: &str = "tree-search";
pub const COPY_SEARCH_INPUT: &str = "parent-copy-search";
/// The button fitting the chart to the screen, which has an icon and no
/// text.
pub const FIT_BUTTON: &str = "fit-button";
/// Space between the floating box of the tree settings and the edges of the
/// chart.
const FLOATING_MARGIN: f32 = 12.0;
/// Space around the contents of the floating box of the tree settings.
const SETTINGS_PADDING: f32 = 8.0;
/// Size of the texts of the tree settings.
const SETTINGS_TEXT_SIZE: f32 = 14.0;
/// Height of each row of controls of the tree settings.
const SETTINGS_ROW_HEIGHT: f32 = 28.0;
/// Least space between a setting's label and its control.
const SETTINGS_LABEL_GAP: f32 = 16.0;
const SETTINGS_CHECK_SIZE: f32 = 16.0;
/// Space on each side of the generation list's text.
const GENERATIONS_PADDING: f32 = 10.0;
/// Space on each side of the contents of a tree settings button.
const SETTINGS_BUTTON_PADDING: f32 = 12.0;
/// Space between a tree settings button's icon and its label.
const SETTINGS_ICON_GAP: f32 = 6.0;
const SETTINGS_BUTTON_SPACING: f32 = 6.0;
/// Space between the controls floating without a box (the search field, the
/// view buttons) and the edges of the chart.
const CONTROL_MARGIN: f32 = 16.0;
/// Width of the floating search field, as wide as its results.
const SEARCH_WIDTH: f32 = person_search::RESULTS_WIDTH;
const SEARCH_TEXT_SIZE: f32 = 15.0;
const SEARCH_LINE_HEIGHT: f32 = 20.0;
/// Space above and below the text of the search field.
const SEARCH_FIELD_PADDING: f32 = 6.0;
/// Height of the floating search field.
const SEARCH_HEIGHT: f32 = SEARCH_LINE_HEIGHT + 2.0 * SEARCH_FIELD_PADDING;
/// How far the floating search field reaches from the top of the chart.
pub(super) const SEARCH_REACH: f32 = CONTROL_MARGIN + SEARCH_HEIGHT;
/// Space between a summary card and its full card, and around the view.
const CARD_MARGIN: f32 = 12.0;
/// Height kept available for a full card near the bottom of the view.
const CARD_MIN_HEIGHT: f32 = 320.0;
const MENU_WIDTH: f32 = 200.0;
const DIALOG_WIDTH: f32 = 440.0;
const GENERATION_CHOICES: [u32; 17] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 20, 25, 30, 40, 50];

/// An entry of the generation limit list.
#[derive(Debug, Clone, PartialEq)]
struct GenerationChoice {
    limit: Option<u32>,
    label: String,
}

impl fmt::Display for GenerationChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// An entry of the list choosing the other parent of a new child.
#[derive(Debug, Clone, PartialEq)]
struct ParentChoice {
    person: Option<PersonId>,
    label: String,
}

impl fmt::Display for ParentChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// Identifier of the toolbar button showing the view `mode`, which has an
/// icon and no text.
pub fn view_button_id(mode: ViewMode) -> &'static str {
    match mode {
        ViewMode::Tree => "tree-view-button",
        ViewMode::Fan => "fan-chart-button",
    }
}

/// The colour of texts and icons on a primary button.
fn on_primary(theme: &Theme) -> Color {
    theme.extended_palette().primary.base.text
}

/// The colour of texts and icons on a secondary button.
fn on_secondary(theme: &Theme) -> Color {
    theme.extended_palette().secondary.base.text
}

fn generation_choices(
    l: &Localizer,
    settings: TreeViewSettings,
) -> (Vec<GenerationChoice>, GenerationChoice) {
    let all = GenerationChoice {
        limit: None,
        label: l.text(msg::TREE_GENERATIONS_ALL),
    };
    let mut limits: Vec<u32> = GENERATION_CHOICES.to_vec();
    if let Some(limit) = settings.max_generations()
        && !limits.contains(&limit)
    {
        limits.push(limit);
        limits.sort_unstable();
    }
    let mut choices = vec![all.clone()];
    choices.extend(limits.into_iter().map(|limit| GenerationChoice {
        limit: Some(limit),
        label: limit.to_string(),
    }));
    let current = choices
        .iter()
        .find(|choice| choice.limit == settings.max_generations())
        .cloned()
        .unwrap_or(all);
    (choices, current)
}

/// The family tree page, with `band` at the top of the family tree (under
/// the toolbar of the outside persons section); `wrap` turns its messages
/// into the application's.
pub fn view<'a, M: 'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    band: Option<Band<'a, M>>,
    wrap: fn(Message) -> M,
) -> Element<'a, M> {
    // What floats at the pointer over the chart is placed from its top.
    let chart_top = band.as_ref().map_or(0.0, |band| band.height);
    let page_content: Element<'a, M> = match page.section {
        Section::Tree => {
            let mut content = column![];
            if let Some(band) = band {
                content = content.push(band.content);
            }
            content.push(body(page, tree, l).map(wrap)).into()
        }
        Section::Outside => outside::view(page, tree, l, band, wrap),
    };
    let mut layers: Vec<Element<'a, Message>> = Vec::new();
    // The outside persons section draws the menu over its gallery.
    if let Some(menu) = page.menu.as_ref().filter(|_| page.section == Section::Tree) {
        layers.push(context_menu(
            tree,
            l,
            menu,
            menu.position,
            page.viewport,
            chart_top,
        ));
    }
    if let Some(menu) = background_menu(page, l, chart_top) {
        layers.push(menu);
    }
    // The person form may hold much typing: a click outside it does not
    // close it.
    if let Some(form) = &page.form {
        layers.push(modal::backdrop(person_form(page, form, tree, l), None));
    }
    if let Some(dialog) = &page.delete {
        layers.push(modal::backdrop(
            delete_dialog(dialog, tree, l),
            Some(Message::CloseDialog),
        ));
    }
    let layers =
        std::iter::once(page_content).chain(layers.into_iter().map(|layer| layer.map(wrap)));
    stack(layers.collect::<Vec<_>>())
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Controls floating over the chart in a layer as large as it, at the `x`
/// and `y` side of it, `margin` away from its edges. The chart does not get
/// the pointer over them, gaps between them included.
fn placed<'a>(
    content: impl Into<Element<'a, Message>>,
    x: Alignment,
    y: Alignment,
    margin: f32,
) -> Element<'a, Message> {
    container(opaque(content))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(x)
        .align_y(y)
        .padding(margin)
        .into()
}

/// A button showing `icon` only, named by a tooltip saying `label`.
fn icon_button<'a>(
    icon: svg::Svg<'a>,
    label: String,
    style: fn(&Theme, button::Status) -> button::Style,
    message: Message,
) -> Element<'a, Message> {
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

/// The buttons choosing the view, the active one filled, and the button
/// fitting the chart to the screen.
fn view_buttons<'a>(page: &'a TreeView, l: &'a Localizer) -> Element<'a, Message> {
    let mode_button = |mode: ViewMode| {
        let active = page.mode == mode;
        let style = if active {
            button::primary
        } else {
            button::secondary
        };
        let color = if active { on_primary } else { on_secondary };
        let (icon, label) = match mode {
            ViewMode::Tree => (icons::tree_view(color), msg::TREE_VIEW_TREE),
            ViewMode::Fan => (icons::fan_chart(color), msg::TREE_VIEW_FAN),
        };
        container(icon_button(
            icon,
            l.text(label),
            style,
            Message::ShowView(mode),
        ))
        .id(view_button_id(mode))
    };
    let fit = container(icon_button(
        icons::fit_to_screen(on_secondary),
        l.text(msg::TREE_FIT),
        button::secondary,
        Message::Fit,
    ))
    .id(FIT_BUTTON);
    row![mode_button(ViewMode::Tree), mode_button(ViewMode::Fan), fit]
        .spacing(4)
        .into()
}

/// Widths in the box of the tree settings, from its texts: as wide as its
/// widest row, so that the controls of every row end on the same edge.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SettingsWidths {
    /// Width of the rows, inside the box's padding.
    content: f32,
    /// Width of the generation list.
    list: f32,
    /// Width of each of the two buttons, which share a row.
    button: f32,
}

impl SettingsWidths {
    /// The widths for the labels of the rows (`relatives` only in the tree
    /// view), the `choices` of the generation list and the buttons' labels,
    /// with `width` measuring a text on one line.
    fn of(
        relatives: Option<&str>,
        generations: &str,
        choices: &[GenerationChoice],
        buttons: [&str; 2],
        width: impl Fn(&str) -> f32,
    ) -> Self {
        let widest = |texts: &mut dyn Iterator<Item = &str>| {
            texts.map(&width).fold(0.0_f32, f32::max).ceil()
        };
        // The list's text, its arrow (as wide as the text is high) and the
        // space around both.
        let list = widest(&mut choices.iter().map(|choice| choice.label.as_str()))
            + SETTINGS_TEXT_SIZE
            + 3.0 * GENERATIONS_PADDING;
        let button = widest(&mut buttons.into_iter())
            + icons::BUTTON_ICON_SIZE
            + SETTINGS_ICON_GAP
            + 2.0 * SETTINGS_BUTTON_PADDING;
        let rows = [
            relatives.map_or(0.0, |label| {
                width(label).ceil() + SETTINGS_LABEL_GAP + SETTINGS_CHECK_SIZE
            }),
            width(generations).ceil() + SETTINGS_LABEL_GAP + list,
            2.0 * button + SETTINGS_BUTTON_SPACING,
        ];
        Self {
            content: rows.into_iter().fold(0.0, f32::max),
            list,
            button,
        }
    }
}

/// A text of the tree settings, drawn on one line as it was measured.
fn settings_text<'a>(content: String) -> iced::widget::Text<'a> {
    text(content)
        .size(SETTINGS_TEXT_SIZE)
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::None)
}

/// A setting: its label on the left, its control on the right edge.
fn setting<'a>(label: String, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![settings_text(label).width(Length::Fill), control.into()]
        .height(Length::Fixed(SETTINGS_ROW_HEIGHT))
        .align_y(Alignment::Center)
        .into()
}

/// A button of the tree settings: an icon and a label, outlined, disabled
/// without a `message`.
fn settings_button<'a>(
    icon: fn(fn(&Theme) -> Color) -> svg::Svg<'a>,
    label: String,
    width: f32,
    message: Option<Message>,
) -> Element<'a, Message> {
    let color = if message.is_some() {
        theme::panel_text
    } else {
        theme::disabled_text
    };
    let content = row![icon(color), settings_text(label)]
        .spacing(SETTINGS_ICON_GAP)
        .align_y(Alignment::Center);
    button(container(content).center(Length::Fill))
        .width(Length::Fixed(width))
        .height(Length::Fixed(SETTINGS_ROW_HEIGHT))
        .padding([0.0, SETTINGS_BUTTON_PADDING])
        .style(theme::outlined)
        .on_press_maybe(message)
        .into()
}

/// The settings of the chart (close relatives, generation limit) and the
/// person selection buttons.
fn tree_settings<'a>(page: &'a TreeView, l: &'a Localizer) -> Element<'a, Message> {
    let (choices, current) = generation_choices(l, page.settings);
    // The fan chart shows no close relatives.
    let relatives = (page.mode == ViewMode::Tree).then(|| l.text(msg::TREE_CLOSE_RELATIVES));
    let generations = l.text(msg::TREE_GENERATIONS);
    let root = l.text(msg::TREE_SHOW_ROOT);
    let previous = l.text(msg::TREE_SHOW_PREVIOUS);
    let widths = SettingsWidths::of(
        relatives.as_deref(),
        &generations,
        &choices,
        [&root, &previous],
        |content| measure::text_width(content, SETTINGS_TEXT_SIZE, Font::DEFAULT),
    );

    let mut content = column![].spacing(6);
    // Above the controls, so that they stay in place when it shows.
    if let Some(chart) = page.chart().filter(|chart| chart.truncated()) {
        content = content.push(
            text(l.format(
                msg::TREE_TRUNCATED,
                &[("count", i64::from(chart.generations()).into())],
            ))
            .size(13)
            .style(theme::muted),
        );
    }
    if let Some(label) = relatives {
        let shown = page.settings.show_close_relatives();
        // A press on the label toggles it too.
        content = content.push(
            mouse_area(setting(
                label,
                check("", shown, Message::CloseRelativesShown)
                    .size(SETTINGS_CHECK_SIZE)
                    .spacing(0),
            ))
            .on_press(Message::CloseRelativesShown(!shown))
            .interaction(mouse::Interaction::Pointer),
        );
    }
    let list = pick_list(choices, Some(current), |choice: GenerationChoice| {
        Message::GenerationsSelected(choice.limit)
    })
    .width(Length::Fixed(widths.list))
    .padding([5.0, GENERATIONS_PADDING])
    .text_size(SETTINGS_TEXT_SIZE)
    // Shaped as its choices were measured.
    .text_shaping(text::Shaping::Advanced);
    content = content.push(setting(generations, list));
    content = content.push(container(rule::horizontal(1)).padding([2, 0]));
    content = content.push(
        row![
            settings_button(icons::home, root, widths.button, Some(Message::ShowRoot)),
            settings_button(
                icons::previous,
                previous,
                widths.button,
                page.has_previous().then_some(Message::ShowPrevious),
            ),
        ]
        .spacing(SETTINGS_BUTTON_SPACING),
    );
    container(content)
        .width(Length::Fixed(widths.content + 2.0 * SETTINGS_PADDING))
        .padding(SETTINGS_PADDING)
        .style(theme::floating)
        .into()
}

/// The search bar floating at the top of the chart, with its results under
/// it.
fn search_bar<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let input = text_input(&l.text(msg::TREE_SEARCH_PLACEHOLDER), &page.search.query)
        .id(SEARCH_INPUT)
        .on_input(Message::SearchChanged)
        .on_submit(Message::SearchSubmitted)
        .size(SEARCH_TEXT_SIZE)
        .line_height(text::LineHeight::Absolute(SEARCH_LINE_HEIGHT.into()))
        .padding([SEARCH_FIELD_PADDING, 10.0])
        .width(Length::Fixed(SEARCH_WIDTH));
    let mut bar = column![input].spacing(4);
    if page.search.open {
        bar = bar.push(person_search::results(
            &page.search,
            tree,
            l,
            Message::Select,
        ));
    }
    placed(bar, Alignment::Center, Alignment::Start, CONTROL_MARGIN)
}

/// Where the floating search field is in a chart of `area` size.
fn search_bounds(area: Size) -> Rectangle {
    Rectangle::new(
        iced::Point::new((area.width - SEARCH_WIDTH) / 2.0, CONTROL_MARGIN),
        Size::new(SEARCH_WIDTH, SEARCH_HEIGHT),
    )
}

/// The chart, with the controls floating over it: the search bar at the
/// top, the tree settings at the bottom left and the view buttons at the
/// bottom right. The full card is drawn over them, except the search bar,
/// which it stays under, and the search results.
fn body<'a>(page: &'a TreeView, tree: &'a FamilyTree, l: &'a Localizer) -> Element<'a, Message> {
    let chart: Element<'a, Message> = match (page.mode, &page.layout, &page.fan) {
        (ViewMode::Tree, Some(layout), _) => canvas(TreeCanvas {
            layout,
            tree,
            camera: page.camera,
            labels: &page.labels,
            localizer: l,
            pictures: &page.pictures,
            warnings: &page.warnings,
            completeness: &page.completeness,
            duplicates: &page.duplicates,
            hovered: page.hovered.and_then(Anchor::node),
            revision: page.revision,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        (ViewMode::Fan, _, Some(layout)) => {
            let scene = FanScene {
                layout,
                tree,
                camera: page.camera,
                localizer: l,
                warnings: &page.warnings,
                duplicates: &page.duplicates,
                completeness: &page.completeness,
                cache: &page.fan_cache,
            };
            // The painter draws, the canvas over it handles the pointer.
            stack![
                FanPainter::new(scene),
                canvas(FanCanvas {
                    scene,
                    revision: page.revision,
                })
                .width(Length::Fill)
                .height(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        }
        _ => center(text(l.text(msg::TREE_UNAVAILABLE)).style(theme::muted)).into(),
    };

    let mut layers: Vec<Element<'a, Message>> = vec![
        chart,
        placed(
            tree_settings(page, l),
            Alignment::Start,
            Alignment::End,
            FLOATING_MARGIN,
        ),
        placed(
            view_buttons(page, l),
            Alignment::End,
            Alignment::End,
            CONTROL_MARGIN,
        ),
    ];
    layers.extend(full_card(page, tree, l));
    layers.push(search_bar(page, tree, l));
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The full card, next to its summary card.
fn full_card<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Option<Element<'a, Message>> {
    let open = page.card.as_ref()?;
    let chart = page.chart()?;
    let viewport = page.viewport?;
    let node = open.anchor.node()?;
    let anchor = chart.anchor(node)?;
    let summary = page.camera.rect_to_screen(anchor, layout_size(viewport));
    let summary = Rectangle::new(
        iced::Point::new(summary.x, summary.y),
        Size::new(summary.width, summary.height),
    );
    Some(full_card_beside(
        page,
        open,
        tree,
        l,
        summary,
        viewport,
        chart.sosa(node),
    ))
}

/// Where a full card goes beside `summary`, its summary card, in an area
/// of `area` size, and the height it may take: on the right of the summary
/// card if it fits, else on its left, as high as the area allows, and under
/// `clear` (a part of the area kept visible) when it would be over it.
fn card_place(summary: Rectangle, area: Size, clear: Option<Rectangle>) -> (iced::Point, f32) {
    let right_side = summary.x + summary.width + CARD_MARGIN;
    let x = if right_side + card::WIDTH + CARD_MARGIN <= area.width {
        right_side
    } else {
        summary.x - CARD_MARGIN - card::WIDTH
    };
    let x = x.clamp(
        CARD_MARGIN,
        (area.width - card::WIDTH - CARD_MARGIN).max(CARD_MARGIN),
    );
    let top = clear
        .filter(|clear| x < clear.x + clear.width && clear.x < x + card::WIDTH)
        .map_or(CARD_MARGIN, |clear| clear.y + clear.height + CARD_MARGIN);
    let y = summary.y.min(area.height - CARD_MIN_HEIGHT).max(top);
    let max_height = (area.height - y - CARD_MARGIN).max(CARD_MIN_HEIGHT / 2.0);
    (iced::Point::new(x, y), max_height)
}

/// The full card `open` beside `summary`, its summary card, in an area of
/// `area` size (see [`card_place`]). On the chart, it stays under the
/// floating search bar.
pub(super) fn full_card_beside<'a>(
    page: &'a TreeView,
    open: &'a FullCard,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    summary: Rectangle,
    area: Size,
    sosa: Option<&'a Sosa>,
) -> Element<'a, Message> {
    let search = matches!(open.anchor, Anchor::Node(_)).then(|| search_bounds(area));
    let (position, max_height) = card_place(summary, area, search);
    let info = card::CardInfo {
        sosa,
        warnings: geneiced_core::warnings::warnings_of(tree, open.person, page.warnings.checks()),
        suspects: page.duplicates.suspects(tree, open.person),
    };
    let content = card::view(
        l,
        tree,
        &open.record,
        &open.editor,
        info,
        &page.index,
        &page.pictures,
        &page.pictures_dir,
        max_height,
    );
    let tracked = mouse_area(content)
        .on_enter(Message::CardPointer(true))
        .on_exit(Message::CardPointer(false));
    pin(opaque(tracked)).x(position.x).y(position.y).into()
}

/// The menu of a right-clicked card, at `position` of an area of `area`
/// size when known, which is `top` pixels below the top of the layer the
/// menu is drawn in.
pub(super) fn context_menu<'a>(
    tree: &'a FamilyTree,
    l: &'a Localizer,
    menu: &'a ContextMenu,
    position: iced::Point,
    area: Option<Size>,
    top: f32,
) -> Element<'a, Message> {
    let person = menu.person;
    let can_add = !tree.parents(person).is_full();
    let can_delete = person != tree.root();
    let entry = |label: String, enabled: bool, message: Message| {
        button(text(label).size(14))
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::menu_entry(false))
            .on_press_maybe(enabled.then_some(message))
    };
    let entries = match menu.slot {
        // An empty cell of the fan: its missing parent can be added.
        Some(slot) => column![entry(
            l.text(msg::MENU_ADD_PARENT),
            can_add,
            Message::AddParentAt {
                child: person,
                slot
            }
        )],
        None => column![
            entry(
                l.text(msg::MENU_ADD_PARENT),
                can_add,
                Message::AddParent(person)
            ),
            entry(l.text(msg::MENU_ADD_CHILD), true, Message::AddChild(person)),
            entry(
                l.text(msg::MENU_DELETE),
                can_delete,
                Message::Delete(person)
            ),
        ],
    };
    let panel = container(entries.spacing(2).width(Length::Fixed(MENU_WIDTH)))
        .padding(4)
        .style(theme::panel);
    // A click anywhere outside the menu closes it.
    let dismiss = mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
        .on_press(Message::CloseMenu)
        .on_right_press(Message::CloseMenu);
    let (x, y) = match area {
        Some(area) => (
            position
                .x
                .min(area.width - MENU_WIDTH - CARD_MARGIN)
                .max(0.0),
            position.y.min(area.height - 100.0).max(0.0),
        ),
        None => (position.x, position.y),
    };
    stack![dismiss, pin(opaque(panel)).x(x).y(y + top)]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The menu of a right-click on the background of the tree, at the
/// pointer.
fn background_menu<'a>(
    page: &'a TreeView,
    l: &'a Localizer,
    chart_top: f32,
) -> Option<Element<'a, Message>> {
    let position = page.background_menu?;
    let entry = button(text(l.text(msg::MENU_ADD_OUTSIDE_PERSON)).size(14))
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::menu_entry(false))
        .on_press(Message::NewOutsidePerson);
    let panel = container(column![entry].width(Length::Fixed(MENU_WIDTH)))
        .padding(4)
        .style(theme::panel);
    let dismiss = mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
        .on_press(Message::CloseMenu)
        .on_right_press(Message::CloseMenu);
    let (x, y) = match page.viewport {
        Some(viewport) => (
            position
                .x
                .min(viewport.width - MENU_WIDTH - CARD_MARGIN)
                .max(0.0),
            position.y.min(viewport.height - 60.0).max(0.0),
        ),
        None => (position.x, position.y),
    };
    Some(
        stack![dismiss, pin(opaque(panel)).x(x).y(y + chart_top)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    )
}

/// The confirmation of a deletion, with the number of persons deleted.
fn delete_dialog<'a>(
    dialog: &super::DeleteDialog,
    tree: &FamilyTree,
    l: &Localizer,
) -> Element<'a, Message> {
    let name = tree
        .person(dialog.person)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person));
    let others = dialog.count.saturating_sub(1);
    let body = column![
        text(l.format(
            msg::DELETE_SUMMARY,
            &[
                ("count", dialog.count.into()),
                ("others", others.into()),
                ("name", name.clone().into()),
            ],
        ))
        .size(14),
        text(l.text(msg::DELETE_KEPT)).size(13).style(theme::muted),
    ]
    .spacing(14);
    let delete = button(text(l.text(msg::DELETE_CONFIRM)))
        .style(button::danger)
        .padding([8, 16])
        .on_press(Message::ConfirmDelete);
    modal::frame(
        l,
        l.format(msg::DELETE_TITLE, &[("name", name.into())]),
        body,
        vec![delete.into()],
        DIALOG_WIDTH,
        Height::Contents,
        Some(Message::CloseDialog),
    )
}

/// The note of the form adding a parent: the full siblings who get the new
/// parent too.
fn siblings_note<'a>(
    tree: &FamilyTree,
    child: PersonId,
    l: &Localizer,
) -> Option<Element<'a, Message>> {
    let family = tree.family_of(child)?;
    let name = |person: PersonId| {
        tree.person(person)
            .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
    };
    let mut siblings: Vec<PersonId> = tree
        .family_children(family)
        .iter()
        .copied()
        .filter(|sibling| *sibling != child)
        .collect();
    if siblings.is_empty() {
        return None;
    }
    siblings.sort();
    let names = siblings
        .into_iter()
        .map(name)
        .collect::<Vec<_>>()
        .join(", ");
    Some(
        text(l.format(
            msg::PARENT_FORM_SIBLINGS,
            &[("names", names.into()), ("name", name(child).into())],
        ))
        .size(13)
        .style(theme::muted)
        .into(),
    )
}

/// The list choosing the other parent of a new child: unknown, or one of
/// the parent's partners.
fn other_parent<'a>(
    tree: &FamilyTree,
    parent: PersonId,
    current: Option<PersonId>,
    l: &Localizer,
) -> Element<'a, Message> {
    let mut choices = vec![ParentChoice {
        person: None,
        label: l.text(msg::UNKNOWN),
    }];
    choices.extend(tree.partners(parent).into_iter().map(|partner| {
        ParentChoice {
            person: Some(partner),
            label: tree
                .person(partner)
                .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person)),
        }
    }));
    let selected = choices
        .iter()
        .find(|choice| choice.person == current)
        .cloned();
    let list = select(choices, selected, |choice: ParentChoice| {
        Message::OtherParent(choice.person)
    })
    .padding([4, 8])
    .text_size(14)
    .width(Length::Fill);
    column![heading(l.text(msg::CHILD_FORM_OTHER_PARENT)), list]
        .spacing(4)
        .into()
}

fn relative_name_of(tree: &FamilyTree, person: PersonId, l: &Localizer) -> String {
    tree.person(person)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
}

fn person_form<'a>(
    page: &'a TreeView,
    form: &'a PersonForm,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let relative_name = form.purpose.person().map_or_else(
        || l.text(msg::UNKNOWN),
        |person| relative_name_of(tree, person, l),
    );
    let (title, copy_help, save) = match form.purpose {
        FormPurpose::Parent(_) => (
            msg::PARENT_FORM_TITLE,
            msg::PARENT_FORM_COPY_HELP,
            msg::PARENT_FORM_SAVE,
        ),
        FormPurpose::Child(_) => (
            msg::CHILD_FORM_TITLE,
            msg::CHILD_FORM_COPY_HELP,
            msg::CHILD_FORM_SAVE,
        ),
        FormPurpose::Outside => (
            msg::OUTSIDE_FORM_TITLE,
            msg::CHILD_FORM_COPY_HELP,
            msg::OUTSIDE_FORM_SAVE,
        ),
        FormPurpose::Spouse { .. } => (
            msg::SPOUSE_FORM_TITLE,
            msg::CHILD_FORM_COPY_HELP,
            msg::SPOUSE_FORM_SAVE,
        ),
    };
    let record = form.draft.record();
    let fields = Fields {
        editor: &form.editor,
        record,
        lookup: Lookup {
            tree,
            draft: Some(&form.draft),
            names: &page.index,
        },
        l,
    };

    let copy_input = text_input(&l.text(msg::PARENT_FORM_COPY_PLACEHOLDER), &form.copy.query)
        .id(COPY_SEARCH_INPUT)
        .on_input(Message::CopySearch)
        .padding([6, 10]);
    let mut copy = column![
        heading(l.text(msg::PARENT_FORM_COPY)),
        text(l.text(copy_help)).size(12).style(theme::muted),
        copy_input,
    ]
    .spacing(4);
    if form.copy.open {
        copy = copy.push(person_search::results(
            &form.copy,
            tree,
            l,
            Message::CopyPerson,
        ));
    }

    let title = modal::title_bar(
        l,
        text(l.format(title, &[("name", relative_name.into())])).size(19),
        Some(Message::CloseDialog),
    );
    let header = row![
        card::picture(&record.person, &page.pictures, &page.pictures_dir),
        container(fields.picture_actions().map(Message::Editor)).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut sections: Vec<Element<'a, Message>> = vec![header.into()];
    match form.purpose {
        FormPurpose::Parent(child) => sections.extend(siblings_note(tree, child, l)),
        FormPurpose::Child(parent) => {
            sections.push(other_parent(tree, parent, form.other_parent, l));
        }
        FormPurpose::Spouse { person, .. } => sections.push(
            text(l.format(
                msg::SPOUSE_FORM_NOTE,
                &[("name", relative_name_of(tree, person, l).into())],
            ))
            .size(13)
            .style(theme::muted)
            .into(),
        ),
        FormPurpose::Outside => {}
    }
    // An outside person and a spouse are always new ones: a spouse who
    // exists is chosen in the search of the marriage.
    if !matches!(
        form.purpose,
        FormPurpose::Outside | FormPurpose::Spouse { .. }
    ) {
        sections.extend([
            copy.into(),
            rule::horizontal(1).into(),
            heading(l.text(msg::PARENT_FORM_NEW)),
        ]);
    }
    sections.extend([
        fields.names().map(Message::Editor),
        rule::horizontal(1).into(),
        fields.life().map(Message::Editor),
        rule::horizontal(1).into(),
        fields.notes().map(Message::Editor),
    ]);
    if let Some(error) = &form.error {
        sections.push(text(error.clone()).size(13).style(theme::error_text).into());
    }
    let actions = row![
        space::horizontal(),
        button(text(l.text(save)))
            .style(button::primary)
            .padding([8, 16])
            .on_press(Message::SaveForm),
    ];
    // The fields scroll in the height left by the title and the buttons,
    // which stay visible.
    let content = column![
        title,
        scrollable(Column::with_children(sections).spacing(14).padding(4)).height(Length::Fill),
        actions,
    ]
    .spacing(14);
    container(content)
        .padding(20)
        .width(Length::Fixed(card::WIDTH + 40.0))
        .height(Length::Fill)
        .style(theme::panel)
        .into()
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;

    use super::*;

    #[test]
    fn the_generation_list_includes_the_current_limit() {
        let l = Localizer::new(Language::English);
        let mut settings = TreeViewSettings::default();
        let (choices, current) = generation_choices(&l, settings);
        assert_eq!(current.label, "All");
        assert_eq!(choices.len(), GENERATION_CHOICES.len() + 1);

        settings.set_max_generations(Some(13));
        let (choices, current) = generation_choices(&l, settings);
        assert_eq!(current.limit, Some(13));
        assert!(
            choices
                .windows(2)
                .skip(1)
                .all(|pair| pair[0].limit < pair[1].limit)
        );
    }

    #[test]
    fn the_tree_settings_are_as_wide_as_their_widest_row() {
        // Seven units a letter.
        let width = |text: &str| 7.0 * text.chars().count() as f32;
        let choice = |label: &str| GenerationChoice {
            limit: None,
            label: label.to_owned(),
        };
        let choices = [choice("All"), choice("10")];
        let buttons = ["Root person", "Previous person"];
        let widths = SettingsWidths::of(
            Some("Close relatives"),
            "Generations",
            &choices,
            buttons,
            width,
        );
        // The list holds its widest choice, its arrow and its padding.
        assert_eq!(
            widths.list,
            21.0 + SETTINGS_TEXT_SIZE + 3.0 * GENERATIONS_PADDING
        );
        // Both buttons hold the longer label; their row is the widest.
        let button =
            105.0 + icons::BUTTON_ICON_SIZE + SETTINGS_ICON_GAP + 2.0 * SETTINGS_BUTTON_PADDING;
        assert_eq!(widths.button, button);
        assert_eq!(widths.content, 2.0 * button + SETTINGS_BUTTON_SPACING);

        // A long label widens the box, its control staying on the right.
        let long = "Show the close relatives of the selected person";
        let wider = SettingsWidths::of(Some(long), "Generations", &choices, buttons, width);
        assert_eq!(
            wider.content,
            width(long) + SETTINGS_LABEL_GAP + SETTINGS_CHECK_SIZE
        );
        // Without the tick (fan chart), its label takes no room.
        let fan = SettingsWidths::of(None, "Generations", &choices, buttons, width);
        assert_eq!(fan, widths);
    }

    #[test]
    fn a_full_card_stays_under_the_search_bar() {
        let area = Size::new(1400.0, 800.0);
        let search = search_bounds(area);
        assert!((search.center_x() - area.width / 2.0).abs() < 1e-3);
        assert_eq!(search.y + search.height, SEARCH_REACH);
        let card_size = Size::new(248.0, 104.0);

        // Beside a summary card at the top, under the search bar.
        let summary = Rectangle::new(iced::Point::new(500.0, 20.0), card_size);
        let (position, max_height) = card_place(summary, area, Some(search));
        assert_eq!(position.x, summary.x + summary.width + CARD_MARGIN);
        assert_eq!(position.y, SEARCH_REACH + CARD_MARGIN);
        assert_eq!(max_height, area.height - position.y - CARD_MARGIN);
        // Without the search bar, it is level with its summary card.
        let (position, _) = card_place(summary, area, None);
        assert_eq!(position.y, summary.y);
        // Beside the search bar, it goes as high as its summary card.
        let right = Rectangle::new(iced::Point::new(640.0, 20.0), card_size);
        let (position, _) = card_place(right, area, Some(search));
        assert!(position.x > search.x + search.width);
        assert_eq!(position.y, right.y);
        // Lower summary cards are not moved.
        let low = Rectangle::new(iced::Point::new(500.0, 300.0), card_size);
        let (position, _) = card_place(low, area, Some(search));
        assert_eq!(position.y, low.y);
    }
}
