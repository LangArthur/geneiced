//! The full card of a person, opened by hovering their summary card. Its
//! fields are edited directly; it also lists the person's relatives, data
//! warnings and suspected duplicates. The add-parent form shows the same
//! fields for the new person.

use std::path::Path;

use geneiced_core::{
    EventId, EventKind, FamilyTree, ImportIssue, ImportSubject, ImportWarningId, NameIndex, Person,
    PersonId, PersonRecord, Sex, Sosa, Warning,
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
        .width(Length::Fixed(PICTURE))
        .height(Length::Fixed(PICTURE))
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

/// The name of an event as warnings give it, or `None` when it is gone.
fn event_label(l: &Localizer, tree: &FamilyTree, id: EventId) -> Option<String> {
    tree.event(id).map(|event| {
        let custom = match event.kind {
            EventKind::Custom(id) => tree.event_type(id).map(|t| t.name.as_str()),
            _ => None,
        };
        l.event_name(event, custom)
    })
}

/// Localised description of a data warning.
pub fn warning_text(l: &Localizer, tree: &FamilyTree, warning: Warning) -> String {
    let event_name = |id| event_label(l, tree, id).unwrap_or_else(|| l.text(msg::UNKNOWN));
    let person_name = |id| {
        tree.person(id)
            .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
    };
    match warning {
        Warning::DeathBeforeBirth => l.text(msg::WARNING_DEATH_BEFORE_BIRTH),
        Warning::EventBeforeBirth(id) => l.format(
            msg::WARNING_EVENT_BEFORE_BIRTH,
            &[("event", event_name(id).into())],
        ),
        Warning::EventAfterDeath(id) => l.format(
            msg::WARNING_EVENT_AFTER_DEATH,
            &[("event", event_name(id).into())],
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
        Warning::Import(id) => import_warning_text(l, tree, id),
    }
}

/// The text of an import warning: what the import did, and the value as it
/// was in the imported file.
pub fn import_warning_text(l: &Localizer, tree: &FamilyTree, id: ImportWarningId) -> String {
    let Some(warning) = tree.import_warning(id) else {
        return l.text(msg::UNKNOWN);
    };
    let message = match warning.issue {
        ImportIssue::DateNotUnderstood => msg::WARNING_IMPORT_DATE_NOT_UNDERSTOOD,
        ImportIssue::JulianDateConverted => msg::WARNING_IMPORT_JULIAN_CONVERTED,
        ImportIssue::JulianDateKept => msg::WARNING_IMPORT_JULIAN_KEPT,
        ImportIssue::RepublicanDateConverted => msg::WARNING_IMPORT_REPUBLICAN_CONVERTED,
        ImportIssue::DateQualifierChanged => msg::WARNING_IMPORT_QUALIFIER_CHANGED,
        ImportIssue::PictureFromThumbnail => msg::WARNING_IMPORT_PICTURE_THUMBNAIL,
        ImportIssue::PictureNotImported => msg::WARNING_IMPORT_PICTURE_NOT_IMPORTED,
    };
    let event = match warning.subject {
        ImportSubject::EventDate(event) => event_label(l, tree, event),
        ImportSubject::Picture(_) => None,
    };
    l.format(
        message,
        &[
            ("event", event.unwrap_or_default().into()),
            ("original", warning.original.clone().into()),
        ],
    )
}

/// What the full card shows besides the editable fields.
#[derive(Debug)]
pub struct CardInfo<'a> {
    pub sosa: Option<&'a Sosa>,
    pub warnings: Vec<Warning>,
    pub suspects: Vec<PersonId>,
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
    };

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
    if !info.warnings.is_empty() {
        let list = info.warnings.iter().fold(
            column![text(l.text(msg::FULL_CARD_WARNINGS)).size(13).font(BOLD)].spacing(4),
            |list, warning| {
                list.push(
                    selectable(warning_text(l, tree, *warning))
                        .size(13)
                        .width(Length::Fill),
                )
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
    sections.push(rule::horizontal(1).into());
    sections.push(fields.life().map(Message::Editor));
    sections.push(rule::horizontal(1).into());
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
        (l.text(msg::FULL_CARD_PARENTS), parents),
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
    let mut relationships = Vec::new();
    for (title, persons) in groups {
        if let Some(section) = relatives(l, tree, title, &persons) {
            relationships.push(section);
        }
    }
    if !relationships.is_empty() {
        sections.push(rule::horizontal(1).into());
        sections.push(Column::with_children(relationships).spacing(10).into());
    }

    let content = Column::with_children(sections).spacing(14).padding(16);
    container(iced::widget::scrollable(content).height(Length::Shrink))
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
                    .style(button::secondary)
                    .on_press(Message::Merge {
                        kept: person,
                        other: *other,
                    }),
                button(text(l.text(msg::DUPLICATE_DISTINCT)).size(12))
                    .padding([4, 8])
                    .style(button::secondary)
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
