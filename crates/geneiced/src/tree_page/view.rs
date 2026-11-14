//! Layout of the family tree page.

use std::fmt;

use geneiced_core::{EventKind, FamilyTree, TreeSettings};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, button, canvas, center, column, container, mouse_area, opaque, pick_list, pin, row,
    space, stack, text, text_input,
};
use iced::{Alignment, Element, Length};

use super::canvas::TreeCanvas;
use super::{Message, TreeView, card, layout_size};
use crate::theme;

pub const SEARCH_INPUT: &str = "tree-search";
const TOOLBAR_HEIGHT: f32 = 52.0;
const SEARCH_WIDTH: f32 = 320.0;
/// Space between a summary card and its full card, and around the view.
const CARD_MARGIN: f32 = 12.0;
/// Height kept available for a full card near the bottom of the view.
const CARD_MIN_HEIGHT: f32 = 320.0;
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
    settings: TreeSettings,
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
    if page.search.open {
        stack![page_content, search_results(page, tree, l)].into()
    } else {
        page_content.into()
    }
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
    let mut bar = row![search, space::horizontal()]
        .spacing(10)
        .align_y(Alignment::Center);
    if let Some(layout) = page.layout.as_ref().filter(|layout| layout.truncated()) {
        bar = bar.push(
            text(l.format(
                msg::TREE_TRUNCATED,
                &[("count", i64::from(layout.generations()).into())],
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
    let Some(layout) = &page.layout else {
        return center(text(l.text(msg::TREE_UNAVAILABLE)).style(theme::muted)).into();
    };
    let tree_canvas = canvas(TreeCanvas {
        layout,
        tree,
        camera: page.camera,
        labels: &page.labels,
        localizer: l,
        pictures: &page.pictures,
        hovered: page.hovered,
        revision: page.revision,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> = vec![tree_canvas.into()];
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
    let layout = page.layout.as_ref()?;
    let viewport = page.viewport?;
    let node = layout.node(open.node)?;
    let person = tree.person(open.person)?;

    let summary = page.camera.rect_to_screen(node.rect, layout_size(viewport));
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

    let content = card::view(
        l,
        tree,
        person,
        node.sosa.as_ref(),
        &page.pictures,
        max_height,
    );
    let tracked = mouse_area(content)
        .on_enter(Message::CardPointer(true))
        .on_exit(Message::CardPointer(false));
    Some(pin(opaque(tracked)).x(x).y(y).into())
}

fn search_results<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let search = &page.search;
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
                        .on_press(Message::Select(person.id)),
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
        iced::widget::scrollable(list).height(Length::Shrink).into()
    };
    let panel = container(body)
        .padding(4)
        .width(Length::Fixed(SEARCH_WIDTH))
        .max_height(480.0)
        .style(theme::panel);
    pin(opaque(panel))
        .x(CARD_MARGIN)
        .y(TOOLBAR_HEIGHT - 4.0)
        .into()
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;

    use super::*;

    #[test]
    fn the_generation_list_includes_the_current_limit() {
        let l = Localizer::new(Language::English);
        let mut settings = TreeSettings::default();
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
