//! Drawing of the notes page and of a note's dialog.

use geneiced_core::note::{self, Note};
use geneiced_core::{Date, FamilyTree, PartialDate};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, Row, button, checkbox, column, container, markdown, mouse_area, row, scrollable, space,
    stack, text, text_editor, text_input, tooltip,
};
use iced::{Alignment, Element, Length, Theme};

use super::editor::{self, NoteEditor, Suggestion};
use super::highlighter::{self, MarkdownHighlighter};
use super::{FILTER_INPUT, Message, NOTE_TEXT, NotesView, TAG_INPUT};
use crate::drop_down::drop_down;
use crate::{icons, modal, theme};

const PAGE_MAX_WIDTH: f32 = 900.0;
const DIALOG_WIDTH: f32 = 760.0;
const EDITOR_HEIGHT: f32 = 420.0;
const SECONDS_PER_DAY: i64 = 86_400;
/// The most tags the filter's list shows before it scrolls.
const LIST_VISIBLE: usize = 8;
const LIST_HEIGHT: f32 = 260.0;

pub fn view<'a>(
    page: &'a NotesView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    theme: &Theme,
) -> Element<'a, Message> {
    let new = button(
        row![
            icons::add(theme::panel_text),
            text(l.text(msg::NOTES_NEW)).size(14)
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 12])
    .style(button::primary)
    .on_press(Message::New);
    let header = row![
        text(l.text(msg::NAV_NOTES)).size(28),
        space::horizontal(),
        new
    ]
    .align_y(Alignment::Center);

    let notes = note::filter(tree, page.selected());
    let list: Element<'a, Message> = if notes.is_empty() {
        let empty = if tree.notes().next().is_none() {
            msg::NOTES_EMPTY
        } else {
            msg::NOTES_NONE_TAGGED
        };
        text(l.text(empty)).style(theme::muted).into()
    } else {
        let settings = markdown::Settings::with_text_size(14, theme::markdown(theme));
        notes
            .into_iter()
            .fold(Column::new().spacing(12), |list, note| {
                list.push(card(page, note, tree, l, settings))
            })
            .into()
    };

    let body = column![header, tag_filter(page, tree, l), list]
        .spacing(24)
        .max_width(PAGE_MAX_WIDTH);
    let content = scrollable(container(body).padding(32).center_x(Length::Fill))
        .style(theme::scrolling)
        .width(Length::Fill)
        .height(Length::Fill);
    // A press outside the filter closes its list.
    let content: Element<'a, Message> = if page.filter_open() {
        mouse_area(content)
            .on_press(Message::CloseFilterList)
            .into()
    } else {
        content.into()
    };
    match page.editor() {
        Some(editor) => stack![
            content,
            modal::backdrop(dialog(editor, tree, l), Some(Message::Close))
        ]
        .into(),
        None => content,
    }
}

/// The filter: a field holding the tags selected, each with a × taking it
/// out, where a tag is typed; its list drops down under it with the tags
/// matching what is typed, ticked when selected, each with a bin deleting
/// it.
fn tag_filter<'a>(
    page: &'a NotesView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let chips = page
        .selected()
        .iter()
        .filter_map(|tag| tree.tag(*tag))
        .fold(Row::new().spacing(6), |chips, tag| {
            let remove = tooltip(
                button(icons::close(theme::muted_text))
                    .padding(2)
                    .style(button::text)
                    .on_press(Message::ToggleTag(tag.id)),
                container(text(l.text(msg::NOTES_UNSELECT_TAG)).size(13))
                    .padding(6)
                    .style(theme::panel),
                tooltip::Position::Top,
            );
            chips.push(
                container(
                    row![text(tag.name.as_str()).size(13), remove]
                        .spacing(2)
                        .align_y(Alignment::Center),
                )
                .padding([2, 4])
                .style(theme::tag_label),
            )
        });
    let input = text_input(&l.text(msg::NOTES_FILTER_PLACEHOLDER), page.filter_input())
        .id(FILTER_INPUT)
        .on_input(Message::FilterTyped)
        .on_submit(Message::SubmitFilter)
        .size(14)
        .padding([4, 4])
        .width(Length::Fill)
        .style(theme::bare_input);
    let toggle = button(icons::chevron_down(theme::muted_text))
        .padding(4)
        .style(button::text)
        .on_press(Message::ToggleFilterList);
    let field = container(
        row![icons::filter(theme::muted_text), chips, input, toggle]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .padding([2, 8])
    .width(Length::Fill)
    .style(theme::tag_field);
    let list = page.filter_open().then(|| tag_list(page, tree, l));
    drop_down(field, list).into()
}

/// The tags of the filter's list, ticked when selected.
fn tag_list<'a>(
    page: &'a NotesView,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let tags = page.listed_tags(tree);
    if tags.is_empty() {
        let empty = if tree.tags().next().is_none() {
            msg::NOTES_NO_TAGS
        } else {
            msg::NOTES_NO_MATCHING_TAG
        };
        return container(text(l.text(empty)).size(13).style(theme::muted))
            .padding(12)
            .width(Length::Fill)
            .style(theme::suggestions)
            .into();
    }
    let count = tags.len();
    let rows = tags
        .into_iter()
        .fold(Column::new().spacing(2), |rows, tag| {
            let id = tag.id;
            let tick = checkbox(page.selected().contains(&id))
                .label(tag.name.as_str())
                .text_size(14)
                .on_toggle(move |_| Message::ToggleTag(id));
            let delete = tooltip(
                button(icons::bin())
                    .padding(4)
                    .style(theme::link)
                    .on_press(Message::DeleteTag(id)),
                container(
                    text(l.format(msg::NOTES_DELETE_TAG, &[("name", tag.name.clone().into())]))
                        .size(13),
                )
                .padding(6)
                .style(theme::panel),
                tooltip::Position::Left,
            );
            rows.push(
                row![tick, space::horizontal(), delete]
                    .spacing(8)
                    .padding([2, 4])
                    .align_y(Alignment::Center),
            )
        });
    // A shrinking scrollable never scrolls: long lists get a fixed height.
    let height = if count > LIST_VISIBLE {
        Length::Fixed(LIST_HEIGHT)
    } else {
        Length::Shrink
    };
    container(scrollable(rows).style(theme::scrolling).height(height))
        .padding(8)
        .width(Length::Fill)
        .style(theme::suggestions)
        .into()
}

/// A note in the list: when it was created, its tags, its first lines, and
/// its bin. A press opens it.
fn card<'a>(
    page: &'a NotesView,
    note: &'a Note,
    tree: &'a FamilyTree,
    l: &'a Localizer,
    settings: markdown::Settings,
) -> Element<'a, Message> {
    let id = note.id;
    let delete = tooltip(
        button(icons::bin())
            .padding(6)
            .style(theme::link)
            .on_press(Message::Delete(id)),
        container(text(l.text(msg::NOTES_DELETE)).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Top,
    );
    let top = row![
        text(created_text(l, note.created))
            .size(12)
            .style(theme::muted),
        tag_labels(note, tree).wrap(),
        space::horizontal(),
        delete,
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    let preview: Element<'a, Message> = match page.preview(id) {
        Some((items, cut)) if !items.is_empty() => {
            // A link of the preview opens the note, like the rest of it.
            let shown = markdown::view(items, settings).map(move |_| Message::Open(id));
            if cut {
                column![shown, text("…").style(theme::muted)].into()
            } else {
                shown
            }
        }
        _ => text(l.text(msg::NOTES_EMPTY_NOTE))
            .style(theme::muted)
            .into(),
    };
    button(column![top, preview].spacing(8))
        .padding(16)
        .width(Length::Fill)
        .style(theme::note_card)
        .on_press(Message::Open(id))
        .into()
}

fn tag_labels<'a>(note: &'a Note, tree: &'a FamilyTree) -> Row<'a, Message> {
    note.tags
        .iter()
        .filter_map(|tag| tree.tag(*tag))
        .fold(Row::new().spacing(6), |labels, tag| {
            labels.push(
                container(text(tag.name.as_str()).size(12))
                    .padding([2, 8])
                    .style(theme::tag_label),
            )
        })
}

/// "Created on …", the day in UTC.
fn created_text(l: &Localizer, created: i64) -> String {
    let date = PartialDate::from_day_number(created.div_euclid(SECONDS_PER_DAY))
        .map_or(Date::Unknown, Date::On);
    l.format(msg::NOTES_CREATED, &[("date", l.date(&date).into())])
}

/// The dialog of the note being edited: its Markdown and its tags.
fn dialog<'a>(
    editor: &'a NoteEditor,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let title = match editor.note() {
        Some(_) => l.text(msg::NOTE_TITLE),
        None => l.text(msg::NOTES_NEW),
    };
    let text_area = text_editor(editor.content())
        .id(NOTE_TEXT)
        .placeholder(l.text(msg::NOTE_PLACEHOLDER))
        .on_action(|action| Message::Editor(editor::Message::Edit(action)))
        .height(Length::Fixed(EDITOR_HEIGHT))
        .padding(12)
        .size(15)
        .style(theme::field_editor)
        .highlight_with::<MarkdownHighlighter>((), highlighter::format);
    let mut body = Column::new().spacing(12);
    if let Some(created) = editor.created() {
        body = body.push(text(created_text(l, created)).size(12).style(theme::muted));
    }
    body = body.push(text_area).push(tags_field(editor, tree, l));
    modal::frame(
        l,
        title,
        body,
        Vec::new(),
        DIALOG_WIDTH,
        modal::Height::Contents,
        Some(Message::Close),
    )
}

/// The tags of the note, each with a button taking it off, the field where
/// a tag is typed, and the tags matching what is typed.
fn tags_field<'a>(
    editor: &'a NoteEditor,
    tree: &'a FamilyTree,
    l: &'a Localizer,
) -> Element<'a, Message> {
    let given =
        editor
            .tags()
            .iter()
            .enumerate()
            .fold(Row::new().spacing(6), |given, (index, name)| {
                let remove = tooltip(
                    button(icons::close(theme::muted_text))
                        .padding(2)
                        .style(button::text)
                        .on_press(Message::Editor(editor::Message::RemoveTag(index))),
                    container(text(l.text(msg::NOTE_REMOVE_TAG)).size(13))
                        .padding(6)
                        .style(theme::panel),
                    tooltip::Position::Top,
                );
                given.push(
                    container(
                        row![text(name.as_str()).size(13), remove]
                            .spacing(2)
                            .align_y(Alignment::Center),
                    )
                    .padding([2, 4])
                    .style(theme::tag_label),
                )
            });
    let input = text_input(&l.text(msg::NOTE_ADD_TAG), editor.tag_input())
        .id(TAG_INPUT)
        .on_input(|typed| Message::Editor(editor::Message::TagTyped(typed)))
        .on_submit(Message::Editor(editor::Message::SubmitTag))
        .size(14)
        .padding([4, 8])
        .width(Length::Fixed(220.0))
        .style(theme::field_input);
    let mut field = column![
        row![
            text(l.text(msg::NOTES_TAGS)).size(14).style(theme::muted),
            given.wrap(),
            input
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    ]
    .spacing(4);
    let suggestions = editor.suggestions(tree);
    if !suggestions.is_empty() {
        let list = suggestions
            .into_iter()
            .fold(Column::new().spacing(2), |list, suggestion| {
                let (label, name) = match suggestion {
                    Suggestion::Existing(name) => (name.clone(), name),
                    Suggestion::New(name) => (
                        l.format(msg::NOTE_CREATE_TAG, &[("name", name.clone().into())]),
                        name,
                    ),
                };
                list.push(
                    button(text(label).size(13))
                        .padding([4, 8])
                        .width(Length::Fill)
                        .style(theme::list_entry(false))
                        .on_press(Message::Editor(editor::Message::AddTag(name))),
                )
            });
        field = field.push(
            container(list)
                .padding(4)
                .width(Length::Fixed(320.0))
                .style(theme::suggestions),
        );
    }
    field.into()
}
