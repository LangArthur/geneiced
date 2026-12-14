//! Layout of the family tree page.

use std::fmt;

use geneiced_core::{FamilyTree, PersonId, Sosa, TreeViewSettings};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, button, canvas, center, column, container, mouse_area, opaque, pick_list, pin, row,
    rule, scrollable, space, stack, text, text_input, tooltip,
};
use iced::{Alignment, Color, Element, Length, Rectangle, Size, Theme};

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
use crate::modal::{self, Height};
use crate::person_search;
use crate::select::select;
use crate::theme;

pub const SEARCH_INPUT: &str = "tree-search";
pub const COPY_SEARCH_INPUT: &str = "parent-copy-search";
const TOOLBAR_HEIGHT: f32 = 52.0;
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

/// The family tree page, with `band` under its toolbar; `wrap` turns its
/// messages into the application's.
pub fn view<'a, M: 'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    band: Option<Band<'a, M>>,
    wrap: fn(Message) -> M,
) -> Element<'a, M> {
    // What floats at the pointer over the chart is placed from its top.
    let chart_top = TOOLBAR_HEIGHT + band.as_ref().map_or(0.0, |band| band.height);
    let page_content: Element<'a, M> = match page.section {
        Section::Tree => {
            let mut content = column![toolbar(page, l).map(wrap)];
            if let Some(band) = band {
                content = content.push(band.content);
            }
            content.push(body(page, tree, l).map(wrap)).into()
        }
        Section::Outside => outside::view(page, tree, l, band, wrap),
    };
    let mut layers: Vec<Element<'a, Message>> = Vec::new();
    if page.search.open {
        layers.push(
            pin(person_search::results(
                &page.search,
                tree,
                l,
                Message::Select,
            ))
            .x(CARD_MARGIN)
            .y(TOOLBAR_HEIGHT - 4.0)
            .into(),
        );
    }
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

fn toolbar<'a>(page: &'a TreeView, l: &'a Localizer) -> Element<'a, Message> {
    let search = text_input(&l.text(msg::TREE_SEARCH_PLACEHOLDER), &page.search.query)
        .id(SEARCH_INPUT)
        .on_input(Message::SearchChanged)
        .on_submit(Message::SearchSubmitted)
        .padding([6, 10])
        .width(Length::Fixed(person_search::RESULTS_WIDTH));
    let (choices, current) = generation_choices(l, page.settings);
    let generations = pick_list(choices, Some(current), |choice: GenerationChoice| {
        Message::GenerationsSelected(choice.limit)
    })
    .padding([5, 10])
    .text_size(14);
    // Icons named by their tooltip, the active view's button filled.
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
        let button = tooltip(
            // As high as the text buttons: a 20-pixel icon.
            button(icon)
                .padding([5, 10])
                .style(style)
                .on_press(Message::ShowView(mode)),
            container(text(l.text(label)).size(13))
                .padding(6)
                .style(theme::panel),
            tooltip::Position::Bottom,
        );
        container(button).id(view_button_id(mode))
    };
    let modes = row![mode_button(ViewMode::Tree), mode_button(ViewMode::Fan)].spacing(2);
    let mut bar = row![search, modes, space::horizontal()]
        .spacing(10)
        .align_y(Alignment::Center);
    if let Some(chart) = page.chart().filter(|chart| chart.truncated()) {
        bar = bar.push(
            text(l.format(
                msg::TREE_TRUNCATED,
                &[("count", i64::from(chart.generations()).into())],
            ))
            .size(13)
            .style(theme::muted),
        );
    }
    if page.mode == ViewMode::Tree {
        bar = bar.push(
            check(
                l.text(msg::TREE_CLOSE_RELATIVES),
                page.settings.show_close_relatives(),
                Message::CloseRelativesShown,
            )
            .size(16)
            .text_size(14),
        );
    }
    bar = bar
        .push(text(l.text(msg::TREE_GENERATIONS)).size(14))
        .push(generations)
        .push(
            button(text(l.text(msg::TREE_FIT)).size(14))
                .padding([6, 12])
                .style(button::secondary)
                .on_press(Message::Fit),
        )
        .push(
            button(text(l.text(msg::TREE_SHOW_ROOT)).size(14))
                .padding([6, 12])
                .style(button::secondary)
                .on_press(Message::ShowRoot),
        )
        .push(
            button(text(l.text(msg::TREE_SHOW_PREVIOUS)).size(14))
                .padding([6, 12])
                .style(button::secondary)
                .on_press_maybe(page.has_previous().then_some(Message::ShowPrevious)),
        );
    container(bar)
        .padding([0, 12])
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(theme::bar)
        .into()
}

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
        _ => return center(text(l.text(msg::TREE_UNAVAILABLE)).style(theme::muted)).into(),
    };

    let mut layers: Vec<Element<'a, Message>> = vec![chart];
    if let Some(card) = full_card(page, tree, l) {
        layers.push(card);
    }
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

/// The full card `open` beside `summary`, its summary card, in an area of
/// `area` size: on the right of the summary card if it fits, else on its
/// left, as high as the area allows.
pub(super) fn full_card_beside<'a>(
    page: &'a TreeView,
    open: &'a FullCard,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    summary: Rectangle,
    area: Size,
    sosa: Option<&'a Sosa>,
) -> Element<'a, Message> {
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
    let y = summary
        .y
        .min(area.height - CARD_MIN_HEIGHT)
        .max(CARD_MARGIN);
    let max_height = (area.height - y - CARD_MARGIN).max(CARD_MIN_HEIGHT / 2.0);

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
    pin(opaque(tracked)).x(x).y(y).into()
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
}
