//! The outside persons section: the persons known to be related to the
//! family but not linked to it yet. They are shown as a gallery of cards
//! drawn like the summary cards of the tree, with a search; the full card
//! of the chosen one is shown in a drawer over the gallery, on the right,
//! under the actions linking them to the tree.

use geneiced_core::{FamilyTree, Person};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, Row, button, column, container, opaque, row, scrollable, space, stack, text, text_input,
};
use iced::{Alignment, Element, Length};

use super::card::{self, CardInfo};
use super::labels::BOLD;
use super::{FullCard, Message, TreeView, metrics};
use crate::band::Band;
use crate::person_search;
use crate::theme;

pub const SEARCH_INPUT: &str = "outside-search";
const TOOLBAR_HEIGHT: f32 = 52.0;
/// Space around the gallery and the full card, and between the cards.
const PANEL_PADDING: f32 = 16.0;
const GAP: f32 = 12.0;
/// Space between the first names and the dates of a card.
const DATES_GAP: f32 = 6.0;

/// The section, with `band` under its toolbar; `wrap` turns its messages
/// into the application's.
pub fn view<'a, M: 'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    band: Option<Band<'a, M>>,
    wrap: fn(Message) -> M,
) -> Element<'a, M> {
    let total = page.membership.outside_count();
    let search = text_input(
        &l.text(msg::OUTSIDE_SEARCH_PLACEHOLDER),
        &page.outside_query,
    )
    .id(SEARCH_INPUT)
    .on_input(Message::OutsideQuery)
    .padding([6, 10])
    .width(Length::Fixed(person_search::RESULTS_WIDTH));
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

    let open = page.card.as_ref().filter(|card| card.node.is_none());
    let mut layers = vec![gallery(page, tree, open, l)];
    if let Some(open) = open {
        layers.push(card_panel(page, open, tree, l));
    }
    let mut content = column![Element::from(toolbar).map(wrap)];
    if let Some(band) = band {
        content = content.push(band.content);
    }
    content
        .push(Element::from(stack(layers).width(Length::Fill).height(Length::Fill)).map(wrap))
        .into()
}

/// The cards of the outside persons listed (matching the search, or all of
/// them by name), wrapped in rows as wide as the page.
fn gallery<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    open: Option<&FullCard>,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let persons = page.outside_persons(tree);
    if persons.is_empty() {
        let empty = if page.membership.outside_count() == 0 {
            msg::OUTSIDE_EMPTY
        } else {
            msg::OUTSIDE_NO_MATCH
        };
        return container(text(l.text(empty)).size(14).style(theme::muted))
            .padding(PANEL_PADDING)
            .into();
    }
    let open = open.map(|card| card.person);
    let cards = Row::with_children(
        persons
            .into_iter()
            .filter_map(|id| tree.person(id))
            .map(|person| person_card(page, person, open == Some(person.id), l)),
    )
    .spacing(GAP)
    .wrap()
    .vertical_spacing(GAP);
    let content = column![
        text(l.text(msg::OUTSIDE_HELP)).size(13).style(theme::muted),
        cards,
    ]
    .spacing(GAP)
    .padding(PANEL_PADDING)
    .width(Length::Fill);
    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The card of an outside person, drawn like their summary card on the
/// tree: picture, last name, first names, birth and death. A click opens
/// their full card; the open one is outlined like the selected person.
fn person_card<'a>(
    page: &'a TreeView,
    person: &Person,
    open: bool,
    l: &Localizer,
) -> Element<'a, Message> {
    let texts: Column<'a, Message> = match page.labels.get(person.id) {
        Some(label) => column![
            text(label.last_name.clone())
                .size(metrics::NAME_SIZE)
                .font(BOLD),
            text(label.first_name.clone()).size(metrics::FIRST_NAMES_SIZE),
            space::vertical().height(Length::Fixed(DATES_GAP)),
            text(label.birth.clone())
                .size(metrics::DATE_SIZE)
                .style(theme::muted),
            text(label.death.clone())
                .size(metrics::DATE_SIZE)
                .style(theme::muted),
        ],
        // The texts are prepared with the section: this is only a fallback.
        None => column![
            text(l.person_name(person))
                .size(metrics::NAME_SIZE)
                .font(BOLD)
        ],
    };
    let content = row![
        card::sized_picture(person, &page.pictures, &page.pictures_dir, metrics::PICTURE),
        texts.width(Length::Fill),
    ]
    .spacing(metrics::TEXT_X - metrics::PADDING - metrics::PICTURE)
    .align_y(Alignment::Center);
    button(content)
        .padding(metrics::PADDING)
        .width(Length::Fixed(metrics::CARD_WIDTH))
        .height(Length::Fixed(metrics::CARD_HEIGHT))
        .style(theme::chain_card(person.sex, open))
        .on_press(Message::OpenOutside(person.id))
        .into()
}

/// The full card of the chosen outside person, in a drawer on the right
/// over the gallery, under the actions linking them to the tree. The card
/// scrolls within the height left under the actions.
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
    let info = CardInfo {
        sosa: None,
        warnings: geneiced_core::warnings::warnings_of(tree, person, page.warnings.checks()),
        suspects: page.duplicates.suspects(tree, person),
    };
    // The column gives the card the height left under the actions.
    let content = card::view(
        l,
        tree,
        &open.record,
        &open.editor,
        info,
        &page.index,
        &page.pictures,
        &page.pictures_dir,
        f32::INFINITY,
    );
    let drawer = container(
        column![
            text(l.text(msg::OUTSIDE_LINK_HELP))
                .size(12)
                .style(theme::muted),
            actions,
            content,
        ]
        .spacing(10)
        .width(Length::Fixed(card::WIDTH)),
    )
    .padding(PANEL_PADDING)
    .height(Length::Fill)
    .style(theme::drawer);
    container(opaque(drawer))
        .align_right(Length::Fill)
        .height(Length::Fill)
        .into()
}
