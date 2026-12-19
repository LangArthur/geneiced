//! Layout of the application: menu bar, navigation bar, pages and overlays.

use geneiced_i18n::{Localizer, msg};
use geneiced_storage::TreeState as StoredTreeState;
use iced::widget::{
    Column, button, center, column, container, row, scrollable, space, stack, text,
};
use iced::{Alignment, Element, Length, Padding, Theme};

use crate::app::{App, Dialog, Message, Page, TreeState};
use crate::band::Band;
use crate::clipboard;
use crate::errors;
use crate::icons;
use crate::menu;
use crate::modal::{self, Height};
use crate::theme;
use crate::toast::ToastKind;

/// Width of the navigation bar, on the left of the pages.
pub const NAV_WIDTH: f32 = 230.0;
/// Trees shown in the open dialog before its list scrolls.
const TREE_LIST_VISIBLE: usize = 7;
const TREE_LIST_HEIGHT: f32 = 420.0;
const OPEN_TREE_WIDTH: f32 = 480.0;
/// Width of the notifications, at the bottom centre of the page area.
pub const NOTIFICATION_WIDTH: f32 = 380.0;
/// Space between the notifications and the edges of the window.
pub const NOTIFICATION_MARGIN: f32 = 16.0;

pub fn view(app: &App) -> Element<'_, Message> {
    let mut body = row![];
    if shows_navigation(app) {
        body = body.push(navigation(app));
    }
    body = body.push(content(app));
    // Under the menu bar: what the Edit menu cuts, copies and pastes.
    let body = clipboard::scope(
        body.height(Length::Fill),
        app.clipboard_request(),
        Message::ClipboardAnswered,
    );
    let base = column![menu::bar(app), body];

    let mut layers: Vec<Element<'_, Message>> = vec![base.into()];
    if let Some(open) = app.menu() {
        layers.push(menu::panel(app, open));
    }
    if let Some(dialog) = app.dialog() {
        layers.push(dialog_overlay(app, dialog));
    }
    if !app.toasts().is_empty() || app.available_update().is_some() {
        layers.push(toasts(app));
    }
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Whether the navigation bar is shown on the left of the pages.
fn shows_navigation(app: &App) -> bool {
    app.nav_open() && app.library_failure().is_none()
}

fn navigation(app: &App) -> Element<'_, Message> {
    let l = app.localizer();
    let available = matches!(app.tree(), TreeState::Open(_));
    let entries = Page::ALL
        .into_iter()
        .fold(Column::new().spacing(2), |entries, page| {
            entries.push(
                button(text(l.text(page.title())).size(14))
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(theme::menu_entry(available && app.page() == page))
                    .on_press_maybe(available.then_some(Message::Navigate(page))),
            )
        });
    container(entries)
        .padding(8)
        .width(Length::Fixed(NAV_WIDTH))
        .height(Length::Fill)
        .style(theme::bar)
        .into()
}

fn content(app: &App) -> Element<'_, Message> {
    let l = app.localizer();
    let band = || {
        app.converter()
            .map(|converter| converter.band(l, Message::Converter))
    };
    let page: Element<'_, Message> = if let Some(failure) = app.library_failure() {
        center(
            column![
                text(l.text(msg::LIBRARY_ERROR_TITLE)).size(24),
                text(l.format(
                    msg::LIBRARY_ERROR_HELP,
                    &[("path", failure.location.clone().into())],
                )),
                text(errors::describe(l, &failure.error))
                    .size(13)
                    .style(theme::muted),
            ]
            .spacing(12)
            .max_width(560),
        )
        .into()
    } else {
        match app.tree() {
            TreeState::Loading => with_band(band(), center(text(l.text(msg::LOADING_TREE))).into()),
            TreeState::Closed { has_trees } => with_band(band(), welcome(l, *has_trees)),
            TreeState::Open(workspace) => {
                let tree = workspace.document.tree();
                match app.page() {
                    Page::FamilyTree | Page::OutsidePersons => {
                        crate::tree_page::view(&workspace.view, tree, l, band(), Message::Tree)
                    }
                    Page::Timeline => crate::timeline_page::view(
                        &workspace.timeline,
                        tree,
                        l,
                        band(),
                        Message::Timeline,
                    ),
                    Page::Statistics => with_band(
                        band(),
                        crate::statistics_page::view(&workspace.statistics, tree, l)
                            .map(Message::Statistics),
                    ),
                    Page::Relationship => with_band(
                        band(),
                        crate::kinship_page::view(&workspace.kinship, tree, l)
                            .map(Message::Kinship),
                    ),
                }
            }
        }
    };

    let mut content = column![];
    if app.unsaved_changes() {
        content = content.push(
            container(text(l.text(msg::NOTIFY_UNSAVED_BANNER)).size(14))
                .padding([8, 16])
                .width(Length::Fill)
                .style(theme::banner),
        );
    }
    container(content.push(page))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// A page without a toolbar, with `band` at its top.
fn with_band<'a>(
    band: Option<Band<'a, Message>>,
    page: Element<'a, Message>,
) -> Element<'a, Message> {
    match band {
        Some(band) => column![band.content, page].into(),
        None => page,
    }
}

fn welcome(l: &Localizer, has_trees: bool) -> Element<'_, Message> {
    let mut actions = column![
        button(text(l.text(msg::WELCOME_CREATE_TREE)).size(16))
            .padding([10, 20])
            .style(button::primary)
            .on_press(Message::ShowNewTree)
    ]
    .spacing(8)
    .align_x(Alignment::Center);
    if has_trees {
        actions = actions.push(
            button(text(l.text(msg::WELCOME_OPEN_TREE)).size(14))
                .padding([8, 16])
                .style(button::text)
                .on_press(Message::ShowOpenTree),
        );
    }
    center(
        column![
            text(l.text(msg::WELCOME_TITLE)).size(30),
            text(l.text(msg::WELCOME_SUBTITLE)).style(theme::muted),
            actions,
        ]
        .spacing(16)
        .align_x(Alignment::Center),
    )
    .into()
}

fn dialog_overlay<'a>(app: &'a App, dialog: &'a Dialog) -> Element<'a, Message> {
    let l = app.localizer();
    let card: Element<'a, Message> = match dialog {
        Dialog::NewTree(form) => form.view(l).map(Message::NewTree),
        Dialog::OpenTree(listing) => open_tree_dialog(app, listing.as_deref()),
        Dialog::SaveAs(form) => form.view(l).map(Message::SaveAs),
        Dialog::Export => match app.workspace() {
            Some(workspace) => crate::export_dialog::view(
                &workspace.export,
                l,
                Message::Export,
                Message::CloseDialog,
            ),
            // The dialog belongs to an open tree.
            None => return space().into(),
        },
        Dialog::Import => {
            crate::import_dialog::view(app.import(), l, Message::Import, Message::CloseDialog)
        }
        Dialog::Settings => crate::settings_dialog::view(app),
        Dialog::ChangeRoot(dialog) => match app.tree() {
            TreeState::Open(workspace) => dialog
                .view(workspace.document.tree(), l)
                .map(Message::ChangeRoot),
            // The dialog belongs to an open tree.
            TreeState::Loading | TreeState::Closed { .. } => return space().into(),
        },
        Dialog::ImportSummary(summary) => summary.view(l).map(Message::Import),
        Dialog::About(about) => about.view(l),
    };
    // A click outside the dialog closes it, as its × does.
    modal::backdrop(card, Some(Message::CloseDialog))
}

fn open_tree_dialog<'a>(
    app: &'a App,
    listing: Option<&'a [geneiced_storage::TreeSummary]>,
) -> Element<'a, Message> {
    let l = app.localizer();
    let current = match app.tree() {
        TreeState::Open(workspace) => Some(&workspace.id),
        _ => None,
    };
    let body: Element<'a, Message> = match listing {
        None => text(l.text(msg::LOADING_LIBRARY))
            .style(theme::muted)
            .into(),
        Some([]) => text(l.text(msg::OPEN_TREE_EMPTY))
            .style(theme::muted)
            .into(),
        Some(trees) => {
            let entries = trees
                .iter()
                .fold(Column::new().spacing(2), |entries, summary| {
                    let is_current = current == Some(&summary.id);
                    let (label, detail, enabled) = match &summary.state {
                        StoredTreeState::Available { name } => (
                            name.clone(),
                            is_current.then(|| l.text(msg::OPEN_TREE_CURRENT)),
                            !is_current,
                        ),
                        StoredTreeState::Unavailable { reason } => (
                            summary.id.to_string(),
                            Some(l.format(
                                msg::OPEN_TREE_UNAVAILABLE,
                                &[("reason", errors::unavailable(l, *reason).into())],
                            )),
                            false,
                        ),
                    };
                    let mut lines = column![text(label).size(15)].spacing(2);
                    if let Some(detail) = detail {
                        lines = lines.push(text(detail).size(12));
                    }
                    entries.push(
                        button(lines)
                            .width(Length::Fill)
                            .padding([8, 12])
                            .style(theme::menu_entry(false))
                            .on_press_maybe(enabled.then(|| Message::OpenTree(summary.id.clone()))),
                    )
                });
            // A shrinking scrollable never scrolls: long lists get a fixed
            // height instead.
            let height = if trees.len() > TREE_LIST_VISIBLE {
                Length::Fixed(TREE_LIST_HEIGHT)
            } else {
                Length::Shrink
            };
            scrollable(entries).height(height).into()
        }
    };
    modal::frame(
        l,
        l.text(msg::OPEN_TREE_TITLE),
        body,
        Vec::new(),
        OPEN_TREE_WIDTH,
        Height::Contents,
        Some(Message::CloseDialog),
    )
}

type ContainerStyle = fn(&Theme) -> container::Style;
type ColorOf = fn(&Theme) -> iced::Color;

fn toasts(app: &App) -> Element<'_, Message> {
    let mut items = Column::new().spacing(8);
    if let Some(version) = app.available_update() {
        items = items.push(update_notification(app.localizer(), version));
    }
    let items = app.toasts().iter().fold(items, |items, toast| {
        let (style, icon_color): (ContainerStyle, ColorOf) = match toast.kind {
            ToastKind::Info => (theme::panel, |theme| {
                theme.extended_palette().background.weak.text
            }),
            ToastKind::Error => (theme::attention, |theme| {
                theme.extended_palette().warning.base.text
            }),
        };
        items.push(
            container(
                row![
                    text(toast.text.clone()).size(14).width(Length::Fill),
                    button(icons::close(icon_color))
                        .padding(4)
                        .style(button::text)
                        .on_press(Message::DismissToast(toast.id)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(style),
        )
    });
    // Centred on the page area, right of the navigation bar.
    let navigation = if shows_navigation(app) {
        NAV_WIDTH
    } else {
        0.0
    };
    container(items.width(Length::Fixed(NOTIFICATION_WIDTH)))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .padding(Padding::new(NOTIFICATION_MARGIN).left(navigation + NOTIFICATION_MARGIN))
        .into()
}

/// The announcement of a newer version, which stays until it is closed.
fn update_notification<'a>(
    l: &Localizer,
    version: &geneiced_update::Version,
) -> Element<'a, Message> {
    let icon_color = |theme: &Theme| theme.extended_palette().background.weak.text;
    let announcement = text(l.format(
        msg::UPDATE_AVAILABLE,
        &[
            ("version", version.to_string().into()),
            ("current", geneiced_update::CURRENT.into()),
        ],
    ))
    .size(14)
    .width(Length::Fill);
    let actions = row![
        button(text(l.text(msg::UPDATE_DOWNLOAD)).size(14))
            .padding([6, 14])
            .style(button::primary)
            .on_press(Message::DownloadUpdate),
        button(text(l.text(msg::UPDATE_SKIP)).size(14))
            .padding([6, 8])
            .style(theme::link)
            .on_press(Message::SkipUpdate),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    container(
        row![
            column![announcement, actions].spacing(10),
            button(icons::close(icon_color))
                .padding(4)
                .style(button::text)
                .on_press(Message::DismissUpdate),
        ]
        .spacing(8)
        .align_y(Alignment::Start),
    )
    .padding([12, 14])
    .width(Length::Fill)
    .style(theme::panel)
    .into()
}
