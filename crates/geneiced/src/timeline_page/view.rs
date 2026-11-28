//! Layout of the timeline page: toolbar, timeline, event card and the list
//! of event types.

use geneiced_core::{Event, EventPlace, FamilyTree, PersonId};
use geneiced_i18n::{Localizer, MessageId, msg};
use iced::widget::{
    Column, button, canvas, center, checkbox, column, container, mouse_area, opaque, pin, row,
    rule, scrollable, space, stack, text,
};
use iced::{Alignment, Element, Length, Padding};

use super::canvas::TimelineCanvas;
use super::{Message, TimelineView, event_kind_name, event_name, event_types};
use crate::selectable::selectable;
use crate::theme;

const TOOLBAR_HEIGHT: f32 = 52.0;
const CARD_WIDTH: f32 = 320.0;
/// Space between an event and its card, and around the view.
const CARD_MARGIN: f32 = 12.0;
/// Height kept available for a card near the bottom of the view.
const CARD_MIN_HEIGHT: f32 = 260.0;
const FILTER_WIDTH: f32 = 280.0;
/// Event types listed before the list scrolls.
const FILTER_VISIBLE: usize = 10;
const FILTER_LIST_HEIGHT: f32 = 340.0;

pub fn view<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let content = column![toolbar(page, l), body(page, tree, l)];
    let mut layers: Vec<Element<'a, Message>> = vec![content.into()];
    if page.filter_open {
        layers.push(filter_panel(page, tree, l));
    }
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn toolbar<'a>(page: &'a TimelineView, l: &'a Localizer) -> Element<'a, Message> {
    let mut bar = row![
        text(l.format(msg::TIMELINE_COUNT, &[("count", page.layout.len().into())])).size(14),
        text(l.text(msg::TIMELINE_EXACT_ONLY))
            .size(13)
            .style(theme::muted),
        space::horizontal(),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    let hidden = page.settings.hidden().count();
    if hidden > 0 {
        bar = bar.push(
            text(l.format(msg::TIMELINE_TYPES_HIDDEN, &[("count", hidden.into())]))
                .size(13)
                .style(theme::muted),
        );
    }
    let types_style = if page.filter_open {
        button::primary
    } else {
        button::secondary
    };
    bar = bar
        .push(
            button(text(l.text(msg::TIMELINE_TYPES)).size(14))
                .padding([6, 12])
                .style(types_style)
                .on_press(Message::ToggleFilter),
        )
        .push(
            button(text(l.text(msg::TIMELINE_FIT)).size(14))
                .padding([6, 12])
                .style(button::secondary)
                .on_press_maybe((!page.layout.is_empty()).then_some(Message::Fit)),
        );
    container(bar)
        .padding([0, 12])
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(theme::bar)
        .into()
}

fn body<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let stack_state = match &page.stack {
        Some(stack_state) if !page.layout.is_empty() => stack_state,
        _ => {
            let message = if page.has_dated_events {
                msg::TIMELINE_EMPTY_FILTERED
            } else {
                msg::TIMELINE_EMPTY
            };
            return center(text(l.text(message)).style(theme::muted)).into();
        }
    };
    let timeline = canvas(TimelineCanvas {
        layout: &page.layout,
        stacking: &stack_state.stacking,
        detail: stack_state.detail,
        tree,
        camera: page.camera,
        labels: &page.labels,
        localizer: l,
        hovered: page.hovered,
        revision: page.revision,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> = vec![timeline.into()];
    if let Some(card) = event_card(page, tree, l) {
        layers.push(card);
    }
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The card of the hovered event, next to it.
fn event_card<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Option<Element<'a, Message>> {
    let open = page.card.as_ref()?;
    let placement = page.placement()?;
    let entry = page.layout.entry(open.index)?;
    let row = page.stack.as_ref()?.stacking.row(open.index)?;
    let event = tree.event(open.event)?;
    let viewport = placement.viewport;

    let item = placement.item(entry.day, row);
    let right_side = item.x + item.width + CARD_MARGIN;
    let x = if right_side + CARD_WIDTH + CARD_MARGIN <= viewport.width {
        right_side
    } else {
        item.x - CARD_MARGIN - CARD_WIDTH
    };
    let x = x.clamp(
        CARD_MARGIN,
        (viewport.width - CARD_WIDTH - CARD_MARGIN).max(CARD_MARGIN),
    );
    let y = item
        .y
        .min(viewport.height - CARD_MIN_HEIGHT)
        .max(CARD_MARGIN);

    let tracked = mouse_area(card_content(event, tree, l))
        .on_enter(Message::CardPointer(true))
        .on_exit(Message::CardPointer(false));
    Some(pin(opaque(tracked)).x(x).y(y).into())
}

/// The details of an event, read-only; each person is a link to the family
/// tree page.
fn card_content<'a>(event: &Event, tree: &FamilyTree, l: &Localizer) -> Element<'a, Message> {
    let mut content = column![
        selectable(event_name(tree, event, l))
            .size(18)
            .width(Length::Fill),
        selectable(l.date(&event.date)).size(14).style(theme::muted),
    ]
    .spacing(6);

    content = content.push(person_links(event.participants.as_slice(), tree, l, 15.0));

    let place = event.place.as_ref().map(|place| match place {
        EventPlace::Record(id) => tree
            .place(*id)
            .map_or_else(|| l.text(msg::UNKNOWN), |place| place.name.clone()),
        EventPlace::FreeText(text) => text.clone(),
    });
    // In the order of the full card: the other persons after the place.
    content = content.extend(text_field(
        l,
        msg::EVENT_FIELD_PLACE,
        place.unwrap_or_default(),
    ));
    if !event.associates.is_empty() {
        content = content.push(labelled(
            l,
            msg::EVENT_FIELD_PERSONS,
            person_links(&event.associates, tree, l, 14.0),
        ));
    }
    content = content
        .extend(text_field(
            l,
            msg::EVENT_FIELD_DESCRIPTION,
            event.description.clone(),
        ))
        .extend(text_field(l, msg::EVENT_FIELD_SOURCE, event.source.clone()));
    content = content.push(
        text(l.text(msg::TIMELINE_CARD_HELP))
            .size(12)
            .style(theme::muted),
    );
    container(content)
        .padding(16)
        .width(Length::Fixed(CARD_WIDTH))
        .style(theme::panel)
        .into()
}

/// The names of `persons`, each a link to them.
fn person_links<'a>(
    persons: &[PersonId],
    tree: &FamilyTree,
    l: &Localizer,
    size: f32,
) -> Element<'a, Message> {
    persons
        .iter()
        .fold(Column::new().spacing(4), |links, &person| {
            let name = tree
                .person(person)
                .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person));
            links.push(
                button(text(name).size(size))
                    .padding(0)
                    .style(theme::link)
                    .on_press(Message::ShowPerson(person)),
            )
        })
        .into()
}

/// A value of the event card under its label.
fn labelled<'a>(
    l: &Localizer,
    label: MessageId,
    value: Element<'a, Message>,
) -> Element<'a, Message> {
    column![text(l.text(label)).size(12).style(theme::muted), value]
        .spacing(2)
        .into()
}

/// A text of the event card under its label, left out when empty.
fn text_field<'a>(l: &Localizer, label: MessageId, value: String) -> Option<Element<'a, Message>> {
    (!value.trim().is_empty()).then(|| {
        labelled(
            l,
            label,
            selectable(value).size(14).width(Length::Fill).into(),
        )
    })
}

/// The list of event types, under the toolbar on the right.
fn filter_panel<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let kinds = event_types(tree);
    let count = kinds.len();
    let list = kinds
        .into_iter()
        .fold(Column::new().spacing(6), |list, kind| {
            list.push(
                checkbox(page.settings.is_shown(kind))
                    .label(event_kind_name(tree, kind, l))
                    .text_size(14)
                    .on_toggle(move |shown| Message::TypeToggled(kind, shown)),
            )
        });
    // A shrinking scrollable never scrolls: long lists get a fixed height.
    let height = if count > FILTER_VISIBLE {
        Length::Fixed(FILTER_LIST_HEIGHT)
    } else {
        Length::Shrink
    };
    let outside = checkbox(page.settings.include_outside())
        .label(l.text(msg::TIMELINE_INCLUDE_OUTSIDE))
        .text_size(14)
        .on_toggle(Message::OutsideToggled);
    let actions = row![
        button(text(l.text(msg::TIMELINE_TYPES_ALL)).size(13))
            .padding([4, 8])
            .style(button::text)
            .on_press(Message::AllTypes(true)),
        button(text(l.text(msg::TIMELINE_TYPES_NONE)).size(13))
            .padding([4, 8])
            .style(button::text)
            .on_press(Message::AllTypes(false)),
    ]
    .spacing(4);
    let panel = container(
        column![
            actions,
            scrollable(container(list).padding([4, 8])).height(height),
            rule::horizontal(1),
            container(outside).padding([4, 8]),
        ]
        .spacing(6),
    )
    .padding(8)
    .width(Length::Fixed(FILTER_WIDTH))
    .style(theme::panel);

    // A click anywhere outside the list closes it.
    let dismiss = mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
        .on_press(Message::CloseFilter);
    let positioned = container(opaque(panel))
        .width(Length::Fill)
        .align_x(Alignment::End)
        .padding(Padding {
            top: TOOLBAR_HEIGHT,
            right: CARD_MARGIN,
            ..Padding::ZERO
        });
    stack![dismiss, positioned].into()
}
