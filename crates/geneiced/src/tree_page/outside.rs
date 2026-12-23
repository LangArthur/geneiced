//! The outside persons section: the persons known to be related to the
//! family but not linked to it yet. They are shown as a gallery of cards
//! drawn like the summary cards of the tree, with a search. As on the
//! tree, hovering a card opens its full card beside it after a delay, a
//! click opens it at once and a right-click opens the menu adding a
//! parent or a child, or deleting the person.

use geneiced_core::{FamilyTree, PersonId};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{button, canvas, container, responsive, scrollable, stack, text};
use iced::{Alignment, Element, Length, Padding, Point, Rectangle, Size};

use super::gallery::{self, GalleryCanvas};
use super::view::{context_menu, full_card_beside, search_field};
use super::{Anchor, Message, Section, TreeView};
use crate::floating::{CONTROL_MARGIN, icon_button, on_primary, placed};
use crate::{icons, theme};

pub const SEARCH_INPUT: &str = "outside-search";
/// The scrollable holding the gallery.
pub const GALLERY: &str = "outside-gallery";
/// The "+" button adding an outside person.
pub const NEW_BUTTON: &str = "new-outside-person";
/// Space around the texts of the section.
const PANEL_PADDING: f32 = 16.0;

/// The section: the gallery of the outside persons listed (matching the
/// search, or all of them by name), or a text saying why it is empty, with
/// the search field floating at the top and the button adding a person at
/// the bottom right.
pub(super) fn body<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let persons = page.outside_persons(tree);
    if persons.is_empty() {
        let empty = if page.membership.outside_count() == 0 {
            msg::OUTSIDE_EMPTY
        } else {
            msg::OUTSIDE_NO_MATCH
        };
        let why = container(text(l.text(empty)).size(14).style(theme::muted))
            .padding(Padding::new(PANEL_PADDING).top(gallery::TOP));
        return stack![why, new_button(l), search_bar(page, l)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }
    responsive(move |size| gallery(page, tree, l, persons.clone(), size)).into()
}

/// The search field, floating at the top centre, its placeholder giving
/// the number of outside persons.
fn search_bar<'a>(page: &'a TreeView, l: &'a Localizer) -> Element<'a, Message> {
    let total = page.membership.outside_count();
    let input = search_field(
        &l.format(msg::OUTSIDE_SEARCH_PLACEHOLDER, &[("count", total.into())]),
        &page.outside_query,
        SEARCH_INPUT,
    )
    .on_input(Message::OutsideQuery);
    placed(input, Alignment::Center, Alignment::Start, CONTROL_MARGIN)
}

/// The button adding an outside person, at the bottom right, named by its
/// tooltip.
fn new_button<'a>(l: &'a Localizer) -> Element<'a, Message> {
    let add = container(icon_button(
        icons::add(on_primary),
        l.text(msg::OUTSIDE_NEW),
        button::primary,
        Message::NewOutsidePerson,
    ))
    .id(NEW_BUTTON);
    placed(add, Alignment::End, Alignment::End, CONTROL_MARGIN)
}

/// The cards of `persons` in a gallery of `size`, with the button adding
/// a person, the full card, the search field and the menu of a card over
/// them, in this order (as on the family tree).
fn gallery<'a>(
    page: &'a TreeView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    persons: Vec<PersonId>,
    size: Size,
) -> Element<'a, Message> {
    let grid = page.gallery_grid(size.width, &persons);
    let height = grid.height();
    // The offset reported by the scrollable may be past its end once the
    // gallery shrank.
    let offset = page
        .outside_offset
        .clamp(0.0, (height - size.height).max(0.0));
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
    .height(Length::Fixed(height));
    let scrolled = scrollable(cards)
        .style(theme::scrolling)
        .id(GALLERY)
        .on_scroll(|viewport| Message::OutsideScrolled(viewport.absolute_offset().y))
        .width(Length::Fill)
        .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> = vec![scrolled.into(), new_button(l)];
    layers.extend(full_card);
    layers.push(search_bar(page, l));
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
