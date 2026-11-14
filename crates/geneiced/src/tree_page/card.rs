//! The full card of a person, opened by hovering their summary card. In this
//! version it only displays; editing comes with milestone 3.

use geneiced_core::{
    Event, EventKind, EventPlace, FamilyTree, Participants, Person, PersonId, Sosa,
};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{Column, button, column, container, row, scrollable, svg, text};
use iced::{Alignment, Element, Length, Theme};

use super::Message;
use super::labels::BOLD;
use crate::pictures::Pictures;
use crate::theme;

pub const WIDTH: f32 = 360.0;
const PICTURE: f32 = 72.0;

fn heading<'a>(label: String) -> Element<'a, Message> {
    text(label).size(13).font(BOLD).into()
}

/// A relative: their name as a link that selects them.
fn link<'a>(l: &Localizer, tree: &FamilyTree, person: PersonId) -> Element<'a, Message> {
    let name = tree
        .person(person)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person));
    button(text(name).size(14))
        .padding([2, 4])
        .style(theme::link)
        .on_press(Message::Select(person))
        .into()
}

fn place_name(tree: &FamilyTree, place: &EventPlace) -> Option<String> {
    match place {
        EventPlace::Record(id) => tree.place(*id).map(|place| place.name.clone()),
        EventPlace::FreeText(text) => Some(text.clone()),
    }
}

/// The partners of a person: the other parents of their children.
fn partners(tree: &FamilyTree, person: PersonId) -> Vec<PersonId> {
    let mut partners = Vec::new();
    for child in tree.children(person) {
        if let Some(partner) = tree.parents(*child).partner_of(person)
            && !partners.contains(&partner)
        {
            partners.push(partner);
        }
    }
    partners.sort();
    partners
}

/// A section listing relatives, omitted when there are none.
fn relatives<'a>(
    l: &Localizer,
    tree: &FamilyTree,
    title: String,
    persons: &[PersonId],
) -> Option<Element<'a, Message>> {
    if persons.is_empty() {
        return None;
    }
    let links = persons
        .iter()
        .fold(Column::new().spacing(0), |links, person| {
            links.push(link(l, tree, *person))
        });
    Some(column![heading(title), links].spacing(4).into())
}

fn event<'a>(
    l: &Localizer,
    tree: &FamilyTree,
    person: PersonId,
    event: &Event,
) -> Element<'a, Message> {
    let custom_name = match event.kind {
        EventKind::Custom(id) => tree
            .event_type(id)
            .map(|event_type| event_type.name.as_str()),
        _ => None,
    };
    let title = format!(
        "{} — {}",
        l.event_kind(event.kind, custom_name),
        l.date(&event.date)
    );
    let mut lines = column![text(title).size(14).font(BOLD)].spacing(2);
    if let Some(place) = event
        .place
        .as_ref()
        .and_then(|place| place_name(tree, place))
    {
        lines = lines.push(
            text(l.format(msg::FULL_CARD_PLACE, &[("place", place.into())]))
                .size(13)
                .style(theme::muted),
        );
    }
    if let Participants::Couple(a, b) = event.participants {
        let other = if a == person { b } else { a };
        lines = lines.push(
            row![
                text(l.text(msg::FULL_CARD_WITH))
                    .size(13)
                    .style(theme::muted),
                link(l, tree, other)
            ]
            .spacing(2)
            .align_y(Alignment::Center),
        );
    }
    if !event.description.is_empty() {
        lines = lines.push(text(event.description.clone()).size(13));
    }
    if !event.source.is_empty() {
        lines = lines.push(
            text(l.format(
                msg::FULL_CARD_SOURCE,
                &[("source", event.source.clone().into())],
            ))
            .size(13)
            .style(theme::muted),
        );
    }
    lines.into()
}

/// The content of the full card of `person`, shown at the occurrence
/// numbered `sosa`.
pub fn view<'a>(
    l: &Localizer,
    tree: &FamilyTree,
    person: &Person,
    sosa: Option<&Sosa>,
    pictures: &Pictures,
    max_height: f32,
) -> Element<'a, Message> {
    let sex = person.sex;
    let picture = container(
        svg(pictures.default_for(sex).clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &Theme, _status| svg::Style {
                color: Some(theme::tree_colors(theme).sex(sex)),
            }),
    )
    .padding(8)
    .width(Length::Fixed(PICTURE))
    .height(Length::Fixed(PICTURE))
    .style(move |theme: &Theme| {
        let colors = theme::tree_colors(theme);
        container::Style {
            background: Some(theme::picture_background(&colors, sex).into()),
            border: iced::Border {
                radius: 8.0.into(),
                ..iced::Border::default()
            },
            ..container::Style::default()
        }
    });

    let mut subtitle = l.sex_long(sex);
    if let Some(sosa) = sosa {
        subtitle.push_str(" · ");
        subtitle.push_str(&l.format(msg::CARD_SOSA, &[("number", sosa.to_string().into())]));
    }
    let mut names = column![
        text(l.person_name(person)).size(19).font(BOLD),
        text(subtitle).size(13).style(theme::muted),
    ]
    .spacing(2);
    if let Some(married) = &person.married_name {
        names = names.push(
            text(l.format(
                msg::FULL_CARD_MARRIED_NAME,
                &[("name", married.clone().into())],
            ))
            .size(13),
        );
    }
    if !person.nicknames.is_empty() {
        names = names.push(
            text(l.format(
                msg::FULL_CARD_NICKNAMES,
                &[("names", person.nicknames.join(", ").into())],
            ))
            .size(13),
        );
    }
    let header = row![picture, names.width(Length::Fill)]
        .spacing(12)
        .align_y(Alignment::Center);

    let mut sections: Vec<Element<'a, Message>> = vec![header.into()];
    for kind in [EventKind::Birth, EventKind::Death] {
        let event = tree.unique_event(person.id, kind);
        let mut lines = column![
            heading(l.event_kind(kind, None)),
            text(event.map_or_else(|| l.text(msg::UNKNOWN), |event| l.date(&event.date))).size(14),
        ]
        .spacing(2);
        if let Some(place) = event
            .and_then(|event| event.place.as_ref())
            .and_then(|place| place_name(tree, place))
        {
            lines = lines.push(text(place).size(13).style(theme::muted));
        }
        sections.push(lines.into());
    }
    if !person.profession.is_empty() {
        sections.push(
            column![
                heading(l.text(msg::FULL_CARD_PROFESSION)),
                text(person.profession.clone()).size(14)
            ]
            .spacing(2)
            .into(),
        );
    }

    let parents: Vec<PersonId> = tree.parents(person.id).iter().map(|(_, id)| id).collect();
    let partners = partners(tree, person.id);
    let mut children = tree.children(person.id).to_vec();
    children.sort();
    let groups = [
        (l.text(msg::FULL_CARD_PARENTS), parents),
        (
            l.format(msg::FULL_CARD_PARTNERS, &[("count", partners.len().into())]),
            partners,
        ),
        (
            l.format(msg::FULL_CARD_CHILDREN, &[("count", children.len().into())]),
            children,
        ),
    ];
    for (title, persons) in groups {
        if let Some(section) = relatives(l, tree, title, &persons) {
            sections.push(section);
        }
    }

    let events = tree.events_of(person.id);
    let event_list: Element<'a, Message> = if events.is_empty() {
        text(l.text(msg::FULL_CARD_NO_EVENTS))
            .size(13)
            .style(theme::muted)
            .into()
    } else {
        events
            .iter()
            .fold(Column::new().spacing(10), |list, item| {
                list.push(event(l, tree, person.id, item))
            })
            .into()
    };
    sections.push(
        column![heading(l.text(msg::FULL_CARD_EVENTS)), event_list]
            .spacing(6)
            .into(),
    );
    if !person.notes.is_empty() {
        sections.push(
            column![
                heading(l.text(msg::FULL_CARD_NOTES)),
                text(person.notes.clone()).size(14)
            ]
            .spacing(2)
            .into(),
        );
    }

    let content = Column::with_children(sections).spacing(14).padding(16);
    container(scrollable(content).height(Length::Shrink))
        .width(Length::Fixed(WIDTH))
        .max_height(max_height)
        .style(theme::panel)
        .into()
}

#[cfg(test)]
mod tests {
    use geneiced_core::{Operation, ParentSlot};

    use super::*;

    #[test]
    fn partners_are_the_other_parents_of_the_children() {
        let mut tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(0)));
        let root = tree.root();
        let (father, mother, other) = (
            tree.new_person_id(),
            tree.new_person_id(),
            tree.new_person_id(),
        );
        let link = |child, slot, parent| Operation::SetParent {
            child,
            slot,
            old: None,
            new: Some(parent),
        };
        tree.apply_all(&[
            Operation::InsertPerson(Person::new(father)),
            Operation::InsertPerson(Person::new(mother)),
            Operation::InsertPerson(Person::new(other)),
            link(root, ParentSlot::First, father),
            link(root, ParentSlot::Second, mother),
            // The mother's own mother is `other`, her father is `father`:
            // he has two partners.
            link(mother, ParentSlot::First, father),
            link(mother, ParentSlot::Second, other),
        ])
        .unwrap();
        assert_eq!(partners(&tree, father), [mother, other]);
        assert_eq!(partners(&tree, mother), [father]);
        assert!(partners(&tree, root).is_empty());
    }
}
