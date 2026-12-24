//! The full card of a person, opened by hovering their summary card. Its
//! fields are edited directly; it also lists the person's relatives, data
//! warnings and suspected duplicates. The add-parent form shows the same
//! fields for the new person.

use std::path::Path;

use geneiced_core::warnings::copies_of;
use geneiced_core::{
    EventId, FamilyTree, NameIndex, Person, PersonId, PersonRecord, Sex, Sosa, Warning,
};
use geneiced_i18n::{Localizer, msg};
use geneiced_storage::pictures;
use iced::widget::{Column, button, column, container, image, row, rule, svg, text};
use iced::{Alignment, ContentFit, Element, Length, Theme};

use super::Message;
use super::editor::{Editor, Fields, Lookup, heading};
use super::labels::BOLD;
use crate::pictures::Pictures;
use crate::selectable::selectable;
use crate::theme;

pub const WIDTH: f32 = 400.0;
const PICTURE: f32 = 72.0;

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

/// The picture of a person: their own thumbnail, or the default picture for
/// their sex.
pub fn picture<'a, M: 'a>(
    person: &Person,
    pictures: &Pictures,
    pictures_dir: &Path,
) -> Element<'a, M> {
    sized_picture(person, pictures, pictures_dir, PICTURE)
}

/// The picture of a person, `size` pixels a side.
pub fn sized_picture<'a, M: 'a>(
    person: &Person,
    pictures: &Pictures,
    pictures_dir: &Path,
    size: f32,
) -> Element<'a, M> {
    let sex = person.sex;
    let content: Element<'a, M> = match &person.picture {
        Some(file) => image(image::Handle::from_path(pictures::thumbnail_path(
            pictures_dir,
            file,
        )))
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Cover)
        .border_radius(8.0)
        .into(),
        None => container(
            svg(pictures.default_for(sex).clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |theme: &Theme, _status| svg::Style {
                    color: Some(theme::tree_colors(theme).sex(sex)),
                }),
        )
        .padding(8)
        .into(),
    };
    container(content)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |theme: &Theme| default_picture_style(theme, sex))
        .into()
}

fn default_picture_style(theme: &Theme, sex: Sex) -> container::Style {
    let colors = theme::tree_colors(theme);
    container::Style {
        background: Some(theme::picture_background(&colors, sex).into()),
        border: iced::Border {
            radius: 8.0.into(),
            ..iced::Border::default()
        },
        ..container::Style::default()
    }
}

/// Localised description of a data warning.
pub fn warning_text(l: &Localizer, tree: &FamilyTree, warning: Warning) -> String {
    let event_name = |id: EventId| {
        tree.event(id).map_or_else(
            || l.text(msg::UNKNOWN),
            |event| l.tree_event_name(tree, event),
        )
    };
    let person_name = |id| {
        tree.person(id)
            .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
    };
    match warning {
        Warning::DeathBeforeBirth => l.text(msg::WARNING_DEATH_BEFORE_BIRTH),
        Warning::AliveTooOld => l.text(msg::WARNING_ALIVE_TOO_OLD),
        Warning::EventBeforeBirth(id) => l.format(
            msg::WARNING_EVENT_BEFORE_BIRTH,
            &[("event", event_name(id).into())],
        ),
        Warning::EventAfterDeath(id) => l.format(
            msg::WARNING_EVENT_AFTER_DEATH,
            &[("event", event_name(id).into())],
        ),
        Warning::DuplicateEvent(id) => l.format(
            msg::WARNING_DUPLICATE_EVENT,
            &[
                ("event", event_name(id).into()),
                ("count", copies_of(tree, id).into()),
            ],
        ),
        Warning::BornAfterChild(id) => l.format(
            msg::WARNING_BORN_AFTER_CHILD,
            &[("name", person_name(id).into())],
        ),
        Warning::ParentBornAfter(id) => l.format(
            msg::WARNING_PARENT_BORN_AFTER,
            &[("name", person_name(id).into())],
        ),
        Warning::TooYoungAtBirthOf { child, youngest } => l.format(
            msg::WARNING_TOO_YOUNG_AT_BIRTH,
            &[
                ("name", person_name(child).into()),
                ("age", i64::from(youngest).into()),
            ],
        ),
        Warning::TooOldAtBirthOf { child, oldest } => l.format(
            msg::WARNING_TOO_OLD_AT_BIRTH,
            &[
                ("name", person_name(child).into()),
                ("age", i64::from(oldest).into()),
            ],
        ),
        Warning::ParentTooYoung { parent, youngest } => l.format(
            msg::WARNING_PARENT_TOO_YOUNG,
            &[
                ("name", person_name(parent).into()),
                ("age", i64::from(youngest).into()),
            ],
        ),
        Warning::ParentTooOld { parent, oldest } => l.format(
            msg::WARNING_PARENT_TOO_OLD,
            &[
                ("name", person_name(parent).into()),
                ("age", i64::from(oldest).into()),
            ],
        ),
        Warning::DiedBeforeBirthOf(id) => l.format(
            msg::WARNING_DIED_BEFORE_CHILD,
            &[("name", person_name(id).into())],
        ),
        Warning::ParentDiedBefore(id) => l.format(
            msg::WARNING_PARENT_DIED_BEFORE,
            &[("name", person_name(id).into())],
        ),
        Warning::Import(id) => tree.import_warning(id).map_or_else(
            || l.text(msg::UNKNOWN),
            |warning| l.import_warning(tree, warning),
        ),
    }
}

/// What the full card shows besides the editable fields, and which of
/// them it shows.
#[derive(Debug)]
pub struct CardInfo<'a> {
    pub sosa: Option<&'a Sosa>,
    pub warnings: Vec<Warning>,
    pub suspects: Vec<PersonId>,
    /// Whether the married name field is shown.
    pub married_name: bool,
    /// Whether the tick "Is alive" is shown.
    pub alive: bool,
}

/// The content of the full card of a person of the tree.
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    l: &'a Localizer,
    tree: &'a FamilyTree,
    record: &'a PersonRecord,
    editor: &'a Editor,
    info: CardInfo<'_>,
    names: &'a NameIndex,
    pictures: &Pictures,
    pictures_dir: &Path,
    max_height: f32,
) -> Element<'a, Message> {
    let person = &record.person;
    let partner_list = tree.partners(person.id);
    let fields = Fields {
        editor,
        record,
        lookup: Lookup {
            tree,
            draft: None,
            names,
        },
        l,
        married_name: info.married_name,
        alive: info.alive,
        duplicated: info
            .warnings
            .iter()
            .filter_map(|warning| match warning {
                Warning::DuplicateEvent(id) => Some(*id),
                _ => None,
            })
            .collect(),
    };
    // A copy of an event is flagged beside it, in the life section.
    let warnings: Vec<Warning> = info
        .warnings
        .into_iter()
        .filter(|warning| !matches!(warning, Warning::DuplicateEvent(_)))
        .collect();

    let mut subtitle = l.sex_long(person.sex);
    if let Some(sosa) = info.sosa {
        subtitle.push_str(" · ");
        subtitle.push_str(&l.format(msg::CARD_SOSA, &[("number", sosa.to_string().into())]));
    }
    let mut names = column![
        selectable(l.person_name(person))
            .size(19)
            .font(BOLD)
            .width(Length::Fill)
    ]
    .spacing(2);
    if let Some(title) = person.title() {
        names = names.push(selectable(title).size(14).width(Length::Fill));
    }
    let names = names
        .push(selectable(subtitle).size(13).style(theme::muted))
        .push(fields.picture_actions().map(Message::Editor));
    let header = row![
        picture(person, pictures, pictures_dir),
        names.width(Length::Fill)
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut sections: Vec<Element<'a, Message>> = vec![header.into()];
    if !warnings.is_empty() {
        let list = warnings.iter().fold(
            column![text(l.text(msg::FULL_CARD_WARNINGS)).size(13).font(BOLD)].spacing(4),
            |list, warning| {
                let line = selectable(warning_text(l, tree, *warning))
                    .size(13)
                    .width(Length::Fill);
                match warning {
                    // An import warning goes once the value is checked.
                    Warning::Import(id) => list.push(
                        row![
                            line,
                            button(text(l.text(msg::FULL_CARD_DISMISS)).size(12))
                                .padding([2, 8])
                                .style(theme::secondary)
                                .on_press(Message::DismissImportWarning(*id)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ),
                    _ => list.push(line),
                }
            },
        );
        sections.push(
            container(list)
                .padding(10)
                .width(Length::Fill)
                .style(theme::attention_box)
                .into(),
        );
    }
    if !info.suspects.is_empty() {
        sections.push(duplicates(l, tree, person.id, &info.suspects));
    }
    sections.push(fields.names().map(Message::Editor));
    sections.push(rule::horizontal(1).style(theme::separator).into());
    sections.push(fields.life().map(Message::Editor));
    sections.push(rule::horizontal(1).style(theme::separator).into());
    sections.push(fields.notes().map(Message::Editor));

    let parents: Vec<PersonId> = tree.parents(person.id).iter().map(|(_, id)| id).collect();
    let mut children = tree.children(person.id).to_vec();
    children.sort();
    let (full, half): (Vec<_>, Vec<_>) = tree
        .siblings(person.id)
        .into_iter()
        .partition(|sibling| sibling.full);
    let full: Vec<PersonId> = full.into_iter().map(|sibling| sibling.person).collect();
    let half: Vec<PersonId> = half.into_iter().map(|sibling| sibling.person).collect();
    let groups = [
        (
            l.format(msg::FULL_CARD_SIBLINGS, &[("count", full.len().into())]),
            full,
        ),
        (
            l.format(
                msg::FULL_CARD_HALF_SIBLINGS,
                &[("count", half.len().into())],
            ),
            half,
        ),
        (
            l.format(
                msg::FULL_CARD_PARTNERS,
                &[("count", partner_list.len().into())],
            ),
            partner_list,
        ),
        (
            l.format(msg::FULL_CARD_CHILDREN, &[("count", children.len().into())]),
            children,
        ),
    ];
    let mut relationships: Vec<Element<'a, Message>> = fields
        .parents(&parents)
        .map(|section| section.map(Message::Editor))
        .into_iter()
        .collect();
    for (title, persons) in groups {
        if let Some(section) = relatives(l, tree, title, &persons) {
            relationships.push(section);
        }
    }
    if !relationships.is_empty() {
        sections.push(rule::horizontal(1).style(theme::separator).into());
        sections.push(Column::with_children(relationships).spacing(10).into());
    }

    let content = Column::with_children(sections).spacing(14).padding(16);
    container(
        iced::widget::scrollable(content)
            .style(theme::scrolling)
            .height(Length::Shrink),
    )
    .width(Length::Fixed(WIDTH))
    .max_height(max_height)
    .style(theme::panel)
    .into()
}

/// The suspected duplicates of a person, with the actions on them.
fn duplicates<'a>(
    l: &Localizer,
    tree: &FamilyTree,
    person: PersonId,
    suspects: &[PersonId],
) -> Element<'a, Message> {
    let list = suspects.iter().fold(
        column![text(l.text(msg::FULL_CARD_DUPLICATES)).size(13).font(BOLD)].spacing(6),
        |list, other| {
            let actions = row![
                button(text(l.text(msg::DUPLICATE_MERGE)).size(12))
                    .padding([4, 8])
                    .style(theme::secondary)
                    .on_press(Message::Merge {
                        kept: person,
                        other: *other,
                    }),
                button(text(l.text(msg::DUPLICATE_DISTINCT)).size(12))
                    .padding([4, 8])
                    .style(theme::secondary)
                    .on_press(Message::Distinct(person, *other)),
            ]
            .spacing(6);
            list.push(column![link(l, tree, *other), actions].spacing(4))
        },
    );
    container(list)
        .padding(10)
        .width(Length::Fill)
        .style(theme::attention_box)
        .into()
}
