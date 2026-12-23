//! Layout of the timeline page: the timeline, the filters floating at its
//! top right (the list of event types and the person filter), the button
//! fitting it to the screen and the event card.

use geneiced_core::{Event, EventPlace, FamilyTree, PersonId};
use geneiced_i18n::{Localizer, MessageId, msg};
use iced::widget::{
    Column, button, canvas, center, checkbox, column, container, mouse_area, opaque, pin, row,
    rule, scrollable, space, stack, text, text_input, tooltip,
};
use iced::{Alignment, Element, Font, Length};

use super::canvas::TimelineCanvas;
use super::{
    Message, PERSON_SEARCH_INPUT, Panel, TimelineView, event_kind_name, event_name, event_types,
};
use crate::band::Band;
use crate::selectable::selectable;
use crate::{floating, icons, measure, person_search, theme};

/// The button fitting the timeline to the screen, which has an icon and no
/// text.
pub const FIT_BUTTON: &str = "timeline-fit-button";

const CARD_WIDTH: f32 = 320.0;
/// Space between an event and its card, and around the view.
const CARD_MARGIN: f32 = 12.0;
/// Height kept available for a card near the bottom of the view.
const CARD_MIN_HEIGHT: f32 = 260.0;
/// Width of the list of event types, and least width of the box of the
/// filters above it.
const FILTER_WIDTH: f32 = 280.0;
/// Least space between a filter's label and its value.
const FILTER_LABEL_GAP: f32 = 16.0;
/// Space on each side of the contents of a filter's value.
const VALUE_PADDING: f32 = 8.0;
/// Space between a filter's value and its arrow.
const VALUE_ICON_GAP: f32 = 4.0;
/// Space between the button fitting the timeline to the screen and the box
/// of the filters on its right.
const FIT_GAP: f32 = 8.0;
/// Event types listed before the list scrolls.
const FILTER_VISIBLE: usize = 10;
const FILTER_LIST_HEIGHT: f32 = 340.0;

/// The timeline page, with `band` at its top; `wrap` turns its messages
/// into the application's.
pub fn view<'a, M: 'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    band: Option<Band<'a, M>>,
    wrap: fn(Message) -> M,
) -> Element<'a, M> {
    let mut content = column![];
    if let Some(band) = band {
        content = content.push(band.content);
    }
    content
        .push(body(page, tree, l).map(wrap))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The timeline with its controls floating over it at the top right (see
/// [`filters`]). The card of an event is drawn over them (it is closed while
/// a list is open).
fn body<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let mut layers = vec![timeline(page, tree, l)];
    if page.panel.is_some() {
        // A click anywhere outside the filters and their list closes it.
        layers.push(
            mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
                .on_press(Message::CloseFilter)
                .into(),
        );
    }
    layers.push(filters(page, tree, l));
    layers.extend(event_card(page, tree, l));
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Whether there are events to draw.
fn shows_timeline(page: &TimelineView) -> bool {
    page.stack.is_some() && !page.layout.is_empty()
}

/// The events on their axis, or a text saying why there is none.
fn timeline<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let stack_state = match &page.stack {
        Some(stack_state) if !page.layout.is_empty() => stack_state,
        _ => {
            let message = if !page.has_dated_events {
                msg::TIMELINE_EMPTY
            } else if !page.persons.is_empty() {
                msg::TIMELINE_EMPTY_PERSONS
            } else {
                msg::TIMELINE_EMPTY_FILTERED
            };
            return center(text(l.text(message)).style(theme::muted)).into();
        }
    };
    canvas(TimelineCanvas {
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
    .height(Length::Fill)
    .into()
}

/// The filters, floating at the top right in a box: each its label on the
/// left and its value on the right, which opens its list under the box,
/// then the note saying which events are placed. On the left of the box,
/// the button fitting the timeline to the screen, when there are events.
fn filters<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let hidden = page.settings.hidden().count();
    let chosen = page.persons.len();
    let types = l.text(msg::TIMELINE_TYPES);
    let types_value = l.format(msg::TIMELINE_TYPES_VALUE, &[("count", hidden.into())]);
    let persons = l.text(msg::TIMELINE_PERSONS);
    let persons_value = l.format(msg::TIMELINE_PERSONS_VALUE, &[("count", chosen.into())]);
    let width = filters_width(
        [(&types, &types_value), (&persons, &persons_value)],
        |content| measure::text_width(content, floating::TEXT_SIZE, Font::DEFAULT),
    );

    let heading = row![
        icons::filter(theme::muted_text),
        text(l.text(msg::TIMELINE_FILTERS))
            .size(13)
            .style(theme::muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let content = column![
        heading,
        floating::setting(
            types,
            filter_value(
                types_value,
                hidden > 0,
                page.panel == Some(Panel::Types),
                Message::ToggleFilter,
            ),
        ),
        floating::setting(
            persons,
            filter_value(
                persons_value,
                chosen > 0,
                page.panel == Some(Panel::Persons),
                Message::TogglePersons,
            ),
        ),
        container(rule::horizontal(1).style(theme::separator)).padding([2, 0]),
        // The whole sentence, on as many lines as the box needs.
        text(l.text(msg::TIMELINE_EXACT_ONLY))
            .size(13)
            .style(theme::muted),
    ]
    .spacing(6);
    // The button stays beside the box, whatever the width of the list under
    // them.
    let mut top = row![].spacing(FIT_GAP);
    if shows_timeline(page) {
        top = top.push(
            container(floating::icon_button(
                icons::fit_to_screen(floating::on_secondary),
                l.text(msg::TIMELINE_FIT),
                theme::floating_button,
                Message::Fit,
            ))
            .id(FIT_BUTTON),
        );
    }
    let top = top.push(
        container(content)
            .width(Length::Fixed(width))
            .padding(floating::BOX_PADDING)
            .style(theme::floating),
    );
    let mut controls = column![top].spacing(4).align_x(Alignment::End);
    match page.panel {
        Some(Panel::Types) => controls = controls.push(filter_panel(page, tree, l)),
        Some(Panel::Persons) => controls = controls.push(persons_panel(page, tree, l)),
        None => {}
    }
    floating::placed(
        controls,
        Alignment::End,
        Alignment::Start,
        floating::BOX_MARGIN,
    )
}

/// Width of the box of the filters: as wide as the list of event types
/// under it, or as its widest row of a label and a value when that is wider,
/// `width` measuring a text on one line.
fn filters_width(rows: [(&str, &str); 2], width: impl Fn(&str) -> f32) -> f32 {
    let widest = rows
        .into_iter()
        .map(|(label, value)| {
            width(label).ceil()
                + FILTER_LABEL_GAP
                + width(value).ceil()
                + VALUE_ICON_GAP
                + icons::CHEVRON_SIZE
                + 2.0 * VALUE_PADDING
        })
        .fold(0.0, f32::max);
    (widest + 2.0 * floating::BOX_PADDING).max(FILTER_WIDTH)
}

/// The value of a filter, which opens its list: highlighted while the
/// filter is `active`, filled while its list is `open`.
fn filter_value<'a>(
    value: String,
    active: bool,
    open: bool,
    message: Message,
) -> Element<'a, Message> {
    let color = if active {
        theme::link_text
    } else {
        theme::panel_text
    };
    let content = row![floating::row_text(value), icons::chevron_down(color)]
        .spacing(VALUE_ICON_GAP)
        .align_y(Alignment::Center);
    button(container(content).center_y(Length::Fill))
        .height(Length::Fixed(floating::ROW_HEIGHT))
        .padding([0.0, VALUE_PADDING])
        .style(theme::filter_value(active, open))
        .on_press(message)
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
            scrollable(container(list).padding([4, 8]))
                .style(theme::scrolling)
                .height(height),
            rule::horizontal(1).style(theme::separator),
            container(outside).padding([4, 8]),
        ]
        .spacing(6),
    )
    .padding(8)
    .width(Length::Fixed(FILTER_WIDTH))
    .style(theme::panel);
    panel.into()
}

/// The person filter: the chosen persons, each removable, the link opening
/// the search that adds one (or the search itself), and the tick showing
/// the events where they are other persons too.
fn persons_panel<'a>(
    page: &'a TimelineView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let help = if page.persons.is_empty() {
        msg::TIMELINE_PERSONS_HELP
    } else {
        msg::TIMELINE_PERSONS_CHOSEN
    };
    let mut content = column![text(l.text(help)).size(13).style(theme::muted)].spacing(8);
    let name = |person: PersonId| {
        tree.person(person)
            .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
    };
    for &person in &page.persons {
        content = content.push(
            row![
                text(name(person)).size(14),
                space::horizontal(),
                tooltip(
                    button(text("×").size(14))
                        .padding([0, 6])
                        .style(theme::link)
                        .on_press(Message::RemovePerson(person)),
                    container(text(l.text(msg::TIMELINE_REMOVE_PERSON)).size(13))
                        .padding(6)
                        .style(theme::panel),
                    tooltip::Position::Top,
                ),
            ]
            .align_y(Alignment::Center),
        );
    }
    content = match &page.person_search {
        None => content.push(
            button(text(l.text(msg::EVENT_ADD_PERSON)).size(13))
                .padding([2, 4])
                .style(theme::link)
                .on_press(Message::OpenPersonSearch),
        ),
        Some(search) => {
            let mut content = content.push(
                text_input(&l.text(msg::EVENT_PERSON_SEARCH_PLACEHOLDER), &search.query)
                    .id(PERSON_SEARCH_INPUT)
                    .on_input(Message::PersonQuery)
                    .on_submit(Message::PersonSubmit)
                    .padding([4, 8])
                    .size(14)
                    .style(theme::field_input),
            );
            if search.open {
                content = content.push(person_search::results(search, tree, l, Message::AddPerson));
            }
            content
        }
    };
    let related = column![
        checkbox(page.related_events)
            .label(l.text(msg::TIMELINE_RELATED_EVENTS))
            .text_size(14)
            .on_toggle(Message::RelatedToggled),
        text(l.text(msg::TIMELINE_RELATED_EVENTS_HELP))
            .size(12)
            .style(theme::muted),
    ]
    .spacing(4);
    content = content
        .push(rule::horizontal(1).style(theme::separator))
        .push(related);
    if !page.persons.is_empty() {
        content = content.push(
            button(text(l.text(msg::TIMELINE_SHOW_EVERYONE)).size(13))
                .padding([4, 8])
                .style(button::text)
                .on_press(Message::ShowEveryone),
        );
    }
    let panel = container(content)
        .padding(12)
        .width(Length::Fixed(person_search::RESULTS_WIDTH + 24.0))
        .style(theme::panel);
    panel.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_are_as_wide_as_their_list_or_their_widest_row() {
        // Seven units a letter.
        let width = |text: &str| 7.0 * text.chars().count() as f32;
        let short = filters_width([("Event types", "All"), ("Persons", "Everyone")], width);
        assert_eq!(short, FILTER_WIDTH);
        let label = "A very long label of a filter";
        let long = filters_width([(label, "12 hidden"), ("Persons", "Everyone")], width);
        let row = width(label)
            + FILTER_LABEL_GAP
            + width("12 hidden")
            + VALUE_ICON_GAP
            + icons::CHEVRON_SIZE
            + 2.0 * VALUE_PADDING;
        assert_eq!(long, row + 2.0 * floating::BOX_PADDING);
        assert!(long > FILTER_WIDTH);
    }
}
