//! The outside persons section: the persons known to be related to the
//! family but not linked to it yet. They are listed by name, with a search,
//! and the full card of the chosen one is shown beside the list, with the
//! actions linking them to the tree.

use geneiced_core::{EventKind, FamilyTree, Person};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{Column, button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::card::{self, CardInfo};
use super::{FullCard, Message, TreeView};
use crate::theme;

pub const SEARCH_INPUT: &str = "outside-search";
const LIST_WIDTH: f32 = 380.0;
const TOOLBAR_HEIGHT: f32 = 52.0;
const PANEL_PADDING: f32 = 16.0;
/// Height given to the full card when the page size is not known yet.
const DEFAULT_CARD_HEIGHT: f32 = 640.0;

pub fn view<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let total = page.membership.outside_count();
    let search = text_input(
        &l.text(msg::OUTSIDE_SEARCH_PLACEHOLDER),
        &page.outside_query,
    )
    .id(SEARCH_INPUT)
    .on_input(Message::OutsideQuery)
    .padding([6, 10])
    .width(Length::Fixed(LIST_WIDTH - 24.0));
    let toolbar = container(
        row![
            search,
            text(l.format(msg::OUTSIDE_COUNT, &[("count", total.into())]))
                .size(13)
                .style(theme::muted),
            space::horizontal(),
            button(text(l.text(msg::OUTSIDE_NEW)).size(14))
                .padding([6, 12])
                .style(button::primary)
                .on_press(Message::NewOutsidePerson),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([0, 12])
    .height(Length::Fixed(TOOLBAR_HEIGHT))
    .width(Length::Fill)
    .align_y(Alignment::Center)
    .style(theme::bar);

    let open = page
        .card
        .as_ref()
        .filter(|card| card.node.is_none())
        .map(|card| card.person);
    let persons = page.outside_persons(tree);
    let list: Element<'a, Message> = if persons.is_empty() {
        let empty = if total == 0 {
            msg::OUTSIDE_EMPTY
        } else {
            msg::OUTSIDE_NO_MATCH
        };
        container(text(l.text(empty)).size(14).style(theme::muted))
            .padding(16)
            .into()
    } else {
        let entries = persons.into_iter().filter_map(|id| tree.person(id)).fold(
            Column::new().spacing(4),
            |list, person| {
                let entry = row![
                    card::picture(person, &page.pictures, &page.pictures_dir),
                    column![
                        text(l.person_name(person)).size(15),
                        text(life_dates(tree, person, l))
                            .size(12)
                            .style(theme::muted),
                    ]
                    .spacing(4),
                ]
                .spacing(12)
                .align_y(Alignment::Center);
                list.push(
                    button(entry)
                        .width(Length::Fill)
                        .padding([6, 10])
                        .style(theme::list_entry(open == Some(person.id)))
                        .on_press(Message::OpenOutside(person.id)),
                )
            },
        );
        scrollable(entries.padding(12)).height(Length::Fill).into()
    };
    let list = container(list)
        .width(Length::Fixed(LIST_WIDTH))
        .height(Length::Fill);

    let detail: Element<'a, Message> = match page.card.as_ref().filter(|card| card.node.is_none()) {
        Some(open) => card_panel(page, open, tree, l),
        None => container(text(l.text(msg::OUTSIDE_HELP)).size(14).style(theme::muted))
            .padding(24)
            .width(Length::Fill)
            .into(),
    };
    column![toolbar, row![list, detail].height(Length::Fill)].into()
}

/// The birth and death dates of a person, as on the summary cards.
fn life_dates(tree: &FamilyTree, person: &Person, l: &Localizer) -> String {
    let date = |kind| {
        tree.unique_event(person.id, kind)
            .map_or_else(|| l.text(msg::UNKNOWN), |event| l.date(&event.date))
    };
    format!(
        "{} · {}",
        l.format(msg::CARD_BIRTH, &[("date", date(EventKind::Birth).into())]),
        l.format(msg::CARD_DEATH, &[("date", date(EventKind::Death).into())]),
    )
}

/// The full card of the chosen outside person, under the actions linking
/// them to the tree.
fn card_panel<'a>(
    page: &'a TreeView,
    open: &'a FullCard,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let person = open.person;
    let action = |label: String, message: Option<Message>| {
        button(text(label).size(14))
            .padding([6, 12])
            .style(button::secondary)
            .on_press_maybe(message)
    };
    let can_add_parent = !tree.parents(person).is_full();
    let actions = row![
        action(
            l.text(msg::MENU_ADD_PARENT),
            can_add_parent.then_some(Message::AddParent(person)),
        ),
        action(l.text(msg::MENU_ADD_CHILD), Some(Message::AddChild(person))),
        action(l.text(msg::MENU_DELETE), Some(Message::Delete(person))),
        space::horizontal(),
        action(l.text(msg::OUTSIDE_CLOSE), Some(Message::CloseCard)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let max_height = page.viewport.map_or(DEFAULT_CARD_HEIGHT, |viewport| {
        (viewport.height - 2.0 * PANEL_PADDING - 48.0).max(DEFAULT_CARD_HEIGHT / 2.0)
    });
    let info = CardInfo {
        sosa: None,
        warnings: geneiced_core::warnings::warnings_of(tree, person, page.warnings.ages()),
        suspects: page.duplicates.suspects(tree, person),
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
    container(
        column![
            text(l.text(msg::OUTSIDE_LINK_HELP))
                .size(12)
                .style(theme::muted),
            actions,
            content
        ]
        .spacing(10)
        .width(Length::Fixed(card::WIDTH)),
    )
    .padding(PANEL_PADDING)
    .into()
}
