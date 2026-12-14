//! The outside persons section: the persons known to be related to the
//! family but not linked to it yet. They are shown as a gallery of cards
//! drawn like the summary cards of the tree, with a search. As on the
//! tree, hovering a card opens its full card beside it after a delay, a
//! click opens it at once and a right-click opens the menu adding a
//! parent or a child, or deleting the person.

use geneiced_core::{FamilyTree, PersonId};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    button, canvas, column, container, responsive, row, scrollable, space, stack, text, text_input,
};
use iced::{Alignment, Element, Length, Point, Rectangle, Size};

use super::gallery::{GalleryCanvas, Grid};
use super::view::{context_menu, full_card_beside};
use super::{Anchor, Message, Section, TreeView};
use crate::band::Band;
use crate::person_search;
use crate::theme;

pub const SEARCH_INPUT: &str = "outside-search";
/// The scrollable holding the gallery.
pub const GALLERY: &str = "outside-gallery";
const TOOLBAR_HEIGHT: f32 = 52.0;
/// Space around the texts of the section.
const PANEL_PADDING: f32 = 16.0;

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

    let mut content = column![Element::from(toolbar).map(wrap)];
    if let Some(band) = band {
        content = content.push(band.content);
    }
    content.push(body(page, tree, l).map(wrap)).into()
}

/// The gallery of the outside persons listed (matching the search, or all
/// of them by name), under a line of help, or a text saying why it is
/// empty.
fn body<'a>(page: &'a TreeView, tree: &'a FamilyTree, l: &'a Localizer) -> Element<'a, Message> {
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
    let help = container(text(l.text(msg::OUTSIDE_HELP)).size(13).style(theme::muted))
        .padding(iced::Padding {
            top: PANEL_PADDING / 2.0,
            right: PANEL_PADDING,
            bottom: 0.0,
            left: PANEL_PADDING,
        })
        .width(Length::Fill);
    let gallery = responsive(move |size| gallery(page, tree, l, persons.clone(), size));
    column![help, gallery].into()
}

/// The cards of `persons` in a gallery of `size`, with the full card and
/// the menu of a card over them.
fn gallery<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    persons: Vec<PersonId>,
    size: Size,
) -> Element<'a, Message> {
    let grid = Grid::new(size.width, persons.len());
    // The offset reported by the scrollable may be past its end once the
    // gallery shrank.
    let offset = page
        .outside_offset
        .clamp(0.0, (grid.height() - size.height).max(0.0));
    let open = page
        .card
        .as_ref()
        .filter(|card| card.anchor == Anchor::Outside(card.person));
    let hovered = match page.hovered {
        Some(Anchor::Outside(person)) => Some(person),
        _ => None,
    };
    // The full card beside the card of its person, if listed.
    let full_card = open.and_then(|open| {
        let index = persons.iter().position(|person| *person == open.person)?;
        let card = grid.card(index);
        let summary = Rectangle::new(Point::new(card.x, card.y - offset), card.size());
        Some(full_card_beside(page, open, tree, l, summary, size, None))
    });
    let cards = canvas(GalleryCanvas {
        persons,
        grid,
        visible: Rectangle::new(Point::new(0.0, offset), size),
        tree,
        labels: &page.labels,
        pictures: &page.pictures,
        warnings: &page.warnings,
        duplicates: &page.duplicates,
        completeness: &page.completeness,
        hovered,
        open: open.map(|card| card.person),
    })
    .width(Length::Fill)
    .height(Length::Fixed(grid.height()));
    let scrolled = scrollable(cards)
        .id(GALLERY)
        .on_scroll(|viewport| Message::OutsideScrolled(viewport.absolute_offset().y))
        .width(Length::Fill)
        .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> = vec![scrolled.into()];
    layers.extend(full_card);
    if let Some(menu) = page
        .menu
        .as_ref()
        .filter(|_| page.section == Section::Outside)
    {
        // The menu stays beside its card when the gallery scrolls.
        let position = Point::new(menu.position.x, menu.position.y - offset);
        layers.push(context_menu(tree, l, menu, position, Some(size), 0.0));
    }
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
