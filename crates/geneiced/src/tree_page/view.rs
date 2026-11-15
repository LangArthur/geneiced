//! Layout of the family tree page.

use std::fmt;

use geneiced_core::{EventKind, EventRef, FamilyTree, TreeViewSettings};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, button, canvas, center, column, container, mouse_area, opaque, pick_list, pin, row,
    rule, scrollable, space, stack, text, text_input,
};
use iced::{Alignment, Element, Length};

use super::canvas::TreeCanvas;
use super::editor::{Fields, Lookup, heading};
use super::fan::{FanCanvas, FanPainter, FanScene};
use super::{Message, ParentForm, Search, TreeView, ViewMode, card, layout_size};
use crate::theme;

pub const SEARCH_INPUT: &str = "tree-search";
pub const COPY_SEARCH_INPUT: &str = "parent-copy-search";
const TOOLBAR_HEIGHT: f32 = 52.0;
const SEARCH_WIDTH: f32 = 320.0;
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

pub fn view<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let page_content = column![toolbar(page, l), body(page, tree, l)];
    let mut layers: Vec<Element<'a, Message>> = vec![page_content.into()];
    if page.search.open {
        layers.push(
            pin(search_results(&page.search, tree, l, Message::Select))
                .x(CARD_MARGIN)
                .y(TOOLBAR_HEIGHT - 4.0)
                .into(),
        );
    }
    if let Some(menu) = context_menu(page, tree, l) {
        layers.push(menu);
    }
    if let Some(form) = &page.form {
        layers.push(dialog(parent_form(page, form, tree, l)));
    }
    if let Some(dialog_state) = &page.delete {
        layers.push(dialog(delete_dialog(dialog_state, tree, l)));
    }
    stack(layers)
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
        .width(Length::Fixed(SEARCH_WIDTH));
    let (choices, current) = generation_choices(l, page.settings);
    let generations = pick_list(choices, Some(current), |choice: GenerationChoice| {
        Message::GenerationsSelected(choice.limit)
    })
    .padding([5, 10])
    .text_size(14);
    let mode_button = |label: String, mode: ViewMode| {
        let style = if page.mode == mode {
            button::primary
        } else {
            button::secondary
        };
        button(text(label).size(14))
            .padding([6, 12])
            .style(style)
            .on_press(Message::ShowView(mode))
    };
    let modes = row![
        mode_button(l.text(msg::TREE_VIEW_TREE), ViewMode::Tree),
        mode_button(l.text(msg::TREE_VIEW_FAN), ViewMode::Fan),
    ]
    .spacing(2);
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
            duplicates: &page.duplicates,
            hovered: page.hovered,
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
    let anchor = chart.anchor(open.node)?;

    let summary = page.camera.rect_to_screen(anchor, layout_size(viewport));
    let right_side = summary.right() + CARD_MARGIN;
    let x = if right_side + card::WIDTH + CARD_MARGIN <= viewport.width {
        right_side
    } else {
        summary.x - CARD_MARGIN - card::WIDTH
    };
    let x = x.clamp(
        CARD_MARGIN,
        (viewport.width - card::WIDTH - CARD_MARGIN).max(CARD_MARGIN),
    );
    let y = summary
        .y
        .min(viewport.height - CARD_MIN_HEIGHT)
        .max(CARD_MARGIN);
    let max_height = (viewport.height - y - CARD_MARGIN).max(CARD_MIN_HEIGHT / 2.0);

    let info = card::CardInfo {
        sosa: chart.sosa(open.node),
        warnings: geneiced_core::warnings::warnings_of(tree, open.person),
        suspects: page.duplicates.suspects(tree, open.person),
    };
    let content = card::view(
        l,
        tree,
        &open.record,
        &open.editor,
        info,
        &page.pictures,
        &page.pictures_dir,
        max_height,
    );
    let tracked = mouse_area(content)
        .on_enter(Message::CardPointer(true))
        .on_exit(Message::CardPointer(false));
    Some(pin(opaque(tracked)).x(x).y(y).into())
}

/// Search results under a search field; `on_choose` is the message of a
/// result.
fn search_results<'a>(
    search: &Search,
    tree: &FamilyTree,
    l: &Localizer,
    on_choose: fn(geneiced_core::PersonId) -> Message,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = if search.results.is_empty() {
        container(
            text(l.text(msg::TREE_SEARCH_NO_RESULTS))
                .size(14)
                .style(theme::muted),
        )
        .padding([8, 12])
        .into()
    } else {
        let mut list = search
            .results
            .iter()
            .enumerate()
            .filter_map(|(index, id)| Some((index, tree.person(*id)?)))
            .fold(Column::new().spacing(2), |list, (index, person)| {
                let birth = tree
                    .unique_event(person.id, EventKind::Birth)
                    .map_or_else(|| l.text(msg::UNKNOWN), |event| l.date(&event.date));
                let entry = column![
                    text(l.person_name(person)).size(14),
                    text(l.format(msg::TREE_SEARCH_RESULT_BIRTH, &[("date", birth.into())]))
                        .size(12)
                        .style(theme::muted),
                ]
                .spacing(2);
                list.push(
                    button(entry)
                        .width(Length::Fill)
                        .padding([6, 10])
                        .style(theme::list_entry(index == search.highlighted))
                        .on_press(on_choose(person.id)),
                )
            });
        if search.truncated {
            list = list.push(
                container(
                    text(l.format(
                        msg::TREE_SEARCH_MORE_RESULTS,
                        &[("count", search.results.len().into())],
                    ))
                    .size(12)
                    .style(theme::muted),
                )
                .padding([6, 10]),
            );
        }
        scrollable(list).height(Length::Shrink).into()
    };
    let panel = container(body)
        .padding(4)
        .width(Length::Fixed(SEARCH_WIDTH))
        .max_height(480.0)
        .style(theme::panel);
    opaque(panel)
}

/// The menu of a right-clicked card, at the pointer.
fn context_menu<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Option<Element<'a, Message>> {
    let menu = page.menu.as_ref()?;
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
    let (x, y) = match page.viewport {
        Some(viewport) => (
            menu.position
                .x
                .min(viewport.width - MENU_WIDTH - CARD_MARGIN)
                .max(0.0),
            menu.position.y.min(viewport.height - 100.0).max(0.0),
        ),
        None => (menu.position.x, menu.position.y),
    };
    Some(
        stack![dismiss, pin(opaque(panel)).x(x).y(y + TOOLBAR_HEIGHT)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    )
}

/// A card centred over the page, which it dims.
fn dialog<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    opaque(center(content).padding(24).style(theme::backdrop))
}

fn delete_dialog<'a>(
    dialog: &super::DeleteDialog,
    tree: &FamilyTree,
    l: &Localizer,
) -> Element<'a, Message> {
    let name = tree
        .person(dialog.person)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person));
    let ancestors = dialog.count.saturating_sub(1);
    let content = column![
        text(l.format(msg::DELETE_TITLE, &[("name", name.clone().into())])).size(20),
        text(l.format(
            msg::DELETE_SUMMARY,
            &[
                ("count", dialog.count.into()),
                ("ancestors", ancestors.into()),
                ("name", name.into()),
            ],
        ))
        .size(14),
        text(l.text(msg::DELETE_KEPT)).size(13).style(theme::muted),
        row![
            space::horizontal(),
            button(text(l.text(msg::DIALOG_CANCEL)))
                .style(button::secondary)
                .padding([8, 16])
                .on_press(Message::CloseDialog),
            button(text(l.text(msg::DELETE_CONFIRM)))
                .style(button::danger)
                .padding([8, 16])
                .on_press(Message::ConfirmDelete),
        ]
        .spacing(8),
    ]
    .spacing(14);
    container(content)
        .padding(24)
        .width(Length::Fixed(DIALOG_WIDTH))
        .style(theme::panel)
        .into()
}

fn parent_form<'a>(
    page: &'a TreeView,
    form: &'a ParentForm,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let child_name = tree
        .person(form.child)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person));
    // The new parent can share events with the child's other parent.
    let partners: Vec<_> = tree.parents(form.child).iter().map(|(_, id)| id).collect();
    let record = form.draft.record();
    let fields = Fields {
        editor: &form.editor,
        record,
        lookup: Lookup {
            tree,
            draft: Some(&form.draft),
        },
        l,
        partners,
    };

    let copy_input = text_input(&l.text(msg::PARENT_FORM_COPY_PLACEHOLDER), &form.copy.query)
        .id(COPY_SEARCH_INPUT)
        .on_input(Message::CopySearch)
        .padding([6, 10]);
    let mut copy = column![
        heading(l.text(msg::PARENT_FORM_COPY)),
        text(l.text(msg::PARENT_FORM_COPY_HELP))
            .size(12)
            .style(theme::muted),
        copy_input,
    ]
    .spacing(4);
    if form.copy.open {
        copy = copy.push(search_results(&form.copy, tree, l, Message::CopyPerson));
    }

    let header = row![
        card::picture(&record.person, &page.pictures, &page.pictures_dir),
        column![
            text(l.format(msg::PARENT_FORM_TITLE, &[("name", child_name.into())])).size(19),
            fields.picture_actions().map(Message::Editor),
        ]
        .spacing(4)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut sections: Vec<Element<'a, Message>> = vec![
        header.into(),
        copy.into(),
        rule::horizontal(1).into(),
        heading(l.text(msg::PARENT_FORM_NEW)),
        fields.names().map(Message::Editor),
        rule::horizontal(1).into(),
        fields.unique_event(EventRef::Birth).map(Message::Editor),
        rule::horizontal(1).into(),
        fields.unique_event(EventRef::Death).map(Message::Editor),
        rule::horizontal(1).into(),
        fields.events().map(Message::Editor),
        rule::horizontal(1).into(),
        fields.notes().map(Message::Editor),
    ];
    if let Some(error) = &form.error {
        sections.push(text(error.clone()).size(13).style(theme::error_text).into());
    }
    let actions = row![
        space::horizontal(),
        button(text(l.text(msg::DIALOG_CANCEL)))
            .style(button::secondary)
            .padding([8, 16])
            .on_press(Message::CloseDialog),
        button(text(l.text(msg::PARENT_FORM_SAVE)))
            .style(button::primary)
            .padding([8, 16])
            .on_press(Message::SaveParent),
    ]
    .spacing(8);
    // The fields scroll in the height left by the buttons, which stay
    // visible.
    let content = column![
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
