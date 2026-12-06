//! Layout of the application: menu bar, navigation bar, pages and overlays.

use geneiced_core::{Language, ParentAges, Settings, ThemePreference, WarningKind, WarningKinds};
use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_storage::TreeState as StoredTreeState;
use iced::widget::{
    Column, button, center, column, container, mouse_area, opaque, radio, row, scrollable, space,
    stack, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length, Padding, Theme};

use crate::app::{App, Dialog, Menu, Message, Page, TreeState};
use crate::check::check;
use crate::errors;
use crate::icons;
use crate::theme;
use crate::toast::ToastKind;

const MENU_BAR_HEIGHT: f32 = 40.0;
const NAV_WIDTH: f32 = 230.0;
/// Horizontal position of the File menu, right of the navigation button.
const FILE_MENU_LEFT: f32 = 48.0;
/// Width of the menus' buttons in the menu bar, the same for all, so that
/// each menu opens under its button whatever the language.
const MENU_BUTTON_WIDTH: f32 = 84.0;
const MENU_BUTTON_SPACING: f32 = 4.0;
/// Trees shown in the open dialog before its list scrolls.
const TREE_LIST_VISIBLE: usize = 7;
const TREE_LIST_HEIGHT: f32 = 420.0;

fn bar_text(theme: &Theme) -> iced::Color {
    theme.extended_palette().background.weaker.text
}

pub fn view(app: &App) -> Element<'_, Message> {
    let mut body = row![];
    if app.nav_open() && app.library_failure().is_none() {
        body = body.push(navigation(app));
    }
    body = body.push(content(app));
    let base = column![menu_bar(app), body.height(Length::Fill)];

    let mut layers: Vec<Element<'_, Message>> = vec![base.into()];
    if let Some(menu) = app.menu() {
        layers.push(menu_panel(app, menu));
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

fn menu_bar(app: &App) -> Element<'_, Message> {
    let l = app.localizer();
    let enabled = app.library_failure().is_none();
    let toggle = button(icons::menu(bar_text))
        .padding(8)
        .style(theme::menu_entry(false))
        .on_press_maybe(enabled.then_some(Message::ToggleNavigation));
    let toggle = tooltip(
        toggle,
        container(text(l.text(msg::MENU_TOGGLE_NAVIGATION)).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Bottom,
    );
    let menu = |label: MessageId, menu: Menu| {
        button(
            text(l.text(label))
                .size(14)
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .padding([6, 12])
        .width(Length::Fixed(MENU_BUTTON_WIDTH))
        .style(theme::menu_entry(app.menu() == Some(menu)))
        .on_press_maybe(enabled.then_some(Message::ToggleMenu(menu)))
    };
    let menus = row![
        toggle,
        menu(msg::MENU_FILE, Menu::File),
        menu(msg::MENU_TREE, Menu::Tree),
        menu(msg::MENU_HELP, Menu::Help),
    ]
    .spacing(MENU_BUTTON_SPACING)
    .align_y(Alignment::Center);
    container(menus)
        .padding([0, 4])
        .height(Length::Fixed(MENU_BAR_HEIGHT))
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(theme::bar)
        .into()
}

/// The entries of an open menu, under its button.
fn menu_panel(app: &App, menu: Menu) -> Element<'_, Message> {
    let l = app.localizer();
    let entry = |label: MessageId, message: Option<Message>| {
        button(text(l.text(label)).size(14))
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::menu_entry(false))
            .on_press_maybe(message)
    };
    let (entries, position) = match menu {
        Menu::File => (
            column![
                entry(msg::MENU_FILE_NEW_TREE, Some(Message::ShowNewTree)),
                entry(msg::MENU_FILE_OPEN_TREE, Some(Message::ShowOpenTree)),
            ],
            0_u8,
        ),
        Menu::Tree => (
            column![entry(
                msg::MENU_TREE_CHANGE_ROOT,
                app.can_change_root().then_some(Message::ShowChangeRoot),
            )],
            1_u8,
        ),
        Menu::Help => (
            column![entry(msg::MENU_HELP_ABOUT, Some(Message::ShowAbout))],
            2_u8,
        ),
    };
    let panel = container(entries.spacing(2).width(Length::Fixed(240.0)))
        .padding(4)
        .style(theme::panel);

    // A click anywhere outside the menu closes it.
    let dismiss = mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
        .on_press(Message::CloseMenu);
    let left = FILE_MENU_LEFT + f32::from(position) * (MENU_BUTTON_WIDTH + MENU_BUTTON_SPACING);
    let positioned = container(opaque(panel)).padding(Padding {
        top: MENU_BAR_HEIGHT,
        left,
        ..Padding::ZERO
    });
    stack![dismiss, positioned].into()
}

fn navigation(app: &App) -> Element<'_, Message> {
    let l = app.localizer();
    let tree_open = matches!(app.tree(), TreeState::Open(_));
    let entries = Page::ALL
        .into_iter()
        .fold(Column::new().spacing(2), |entries, page| {
            // Tree pages need an open tree; settings are always available.
            // Settings and imports need no open tree.
            let available = tree_open || matches!(page, Page::Settings | Page::Import);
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
    } else if app.page() == Page::Settings {
        settings_page(app)
    } else if app.page() == Page::Import {
        crate::import_page::view(app.import(), l).map(Message::Import)
    } else {
        match app.tree() {
            TreeState::Loading => center(text(l.text(msg::LOADING_TREE))).into(),
            TreeState::Closed { has_trees } => welcome(l, *has_trees),
            TreeState::Open(workspace) => match app.page() {
                Page::FamilyTree | Page::OutsidePersons => {
                    crate::tree_page::view(&workspace.view, workspace.document.tree(), l)
                        .map(Message::Tree)
                }
                Page::Timeline => {
                    crate::timeline_page::view(&workspace.timeline, workspace.document.tree(), l)
                        .map(Message::Timeline)
                }
                Page::Statistics => crate::statistics_page::view(
                    &workspace.statistics,
                    workspace.document.tree(),
                    l,
                )
                .map(Message::Statistics),
                Page::Relationship => {
                    crate::kinship_page::view(&workspace.kinship, workspace.document.tree(), l)
                        .map(Message::Kinship)
                }
                Page::Export => crate::export_page::view(&workspace.export, l).map(Message::Export),
                Page::Import | Page::Settings => settings_page(app),
            },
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

fn settings_page(app: &App) -> Element<'_, Message> {
    let l = app.localizer();
    let settings = app.settings();
    let section = |title: String, body: Element<'static, Message>| {
        column![text(title).size(17), body].spacing(8)
    };

    let languages = Language::ALL
        .into_iter()
        .fold(row![].spacing(24), |row, language| {
            row.push(radio(
                l.language_name(language),
                language,
                Some(settings.language),
                Message::LanguageSelected,
            ))
        });
    let themes = ThemePreference::ALL
        .into_iter()
        .fold(row![].spacing(24), |row, preference| {
            let label = match preference {
                ThemePreference::Light => l.text(msg::SETTINGS_THEME_LIGHT),
                ThemePreference::Dark => l.text(msg::SETTINGS_THEME_DARK),
            };
            row.push(radio(
                label,
                preference,
                Some(app.effective_theme()),
                Message::ThemeSelected,
            ))
        });
    let range = Settings::UNDO_HISTORY_SIZE_RANGE;
    let undo = column![
        text_input("", app.undo_history_size_draft())
            .on_input(Message::UndoHistorySizeChanged)
            .padding(8)
            .width(Length::Fixed(120.0)),
        text(l.format(
            msg::SETTINGS_UNDO_HISTORY_HELP,
            &[
                ("min", (*range.start()).into()),
                ("max", (*range.end()).into()),
            ],
        ))
        .size(13)
        .style(theme::muted),
    ]
    .spacing(6);

    let (youngest, oldest) = app.parent_age_drafts();
    let age_input = |label: String, draft: &str, is_oldest: bool| {
        column![
            text(label).size(13),
            text_input("", draft)
                .on_input(move |draft| Message::ParentAgeChanged {
                    oldest: is_oldest,
                    draft,
                })
                .padding(8)
                .width(Length::Fixed(120.0)),
        ]
        .spacing(4)
    };
    let (young_range, old_range) = (ParentAges::YOUNGEST_RANGE, ParentAges::OLDEST_RANGE);
    let parent_ages = column![
        text(l.text(msg::SETTINGS_PARENT_AGES)).size(15),
        row![
            age_input(l.text(msg::SETTINGS_PARENT_YOUNGEST), youngest, false),
            age_input(l.text(msg::SETTINGS_PARENT_OLDEST), oldest, true),
        ]
        .spacing(16),
        text(l.format(
            msg::SETTINGS_PARENT_AGES_HELP,
            &[
                ("youngest_min", i64::from(*young_range.start()).into()),
                ("youngest_max", i64::from(*young_range.end()).into()),
                ("oldest_min", i64::from(*old_range.start()).into()),
                ("oldest_max", i64::from(*old_range.end()).into()),
            ],
        ))
        .size(13)
        .style(theme::muted),
    ]
    .spacing(6);

    // Buttons ticking or unticking every kind (disabled when nothing would
    // change), a tick per kind of data warning, then the ages the parent
    // checks use.
    let all_button = |label: MessageId, kinds: WarningKinds, on: bool| {
        button(text(l.text(label)).size(13))
            .padding([4, 10])
            .style(button::secondary)
            .on_press_maybe(
                (settings.warning_kinds != kinds).then_some(Message::AllWarningsToggled(on)),
            )
    };
    let warnings = WarningKind::ALL
        .into_iter()
        .fold(
            column![
                text(l.text(msg::SETTINGS_WARNINGS_HELP))
                    .size(13)
                    .style(theme::muted),
                row![
                    all_button(msg::SETTINGS_WARNINGS_TICK_ALL, WarningKinds::ALL, true),
                    all_button(msg::SETTINGS_WARNINGS_UNTICK_ALL, WarningKinds::NONE, false),
                ]
                .spacing(8),
            ]
            .spacing(8),
            |list, kind| {
                list.push(check(
                    l.text(warning_kind_label(kind)),
                    settings.warning_kinds.contains(kind),
                    move |on| Message::WarningToggled(kind, on),
                ))
            },
        )
        .push(space().height(8))
        .push(parent_ages);

    let updates = column![
        check(
            l.text(msg::SETTINGS_CHECK_UPDATES),
            settings.check_for_updates,
            Message::CheckForUpdatesToggled,
        ),
        text(l.format(
            msg::SETTINGS_CHECK_UPDATES_HELP,
            &[("version", geneiced_update::CURRENT.into())],
        ))
        .size(13)
        .style(theme::muted),
    ]
    .spacing(6);

    let page = column![
        text(l.text(msg::SETTINGS_TITLE)).size(28),
        section(l.text(msg::SETTINGS_LANGUAGE), languages.into()),
        section(l.text(msg::SETTINGS_THEME), themes.into()),
        section(l.text(msg::SETTINGS_UNDO_HISTORY), undo.into()),
        section(l.text(msg::SETTINGS_WARNINGS), warnings.into()),
        section(l.text(msg::SETTINGS_UPDATES), updates.into()),
    ]
    .spacing(28)
    .max_width(640);
    scrollable(container(page).padding(32).width(Length::Fill)).into()
}

/// The label of the tick turning `kind` on or off.
fn warning_kind_label(kind: WarningKind) -> MessageId {
    match kind {
        WarningKind::DeathBeforeBirth => msg::SETTINGS_WARNING_DEATH_BEFORE_BIRTH,
        WarningKind::EventBeforeBirth => msg::SETTINGS_WARNING_EVENT_BEFORE_BIRTH,
        WarningKind::EventAfterDeath => msg::SETTINGS_WARNING_EVENT_AFTER_DEATH,
        WarningKind::ParentBornAfterChild => msg::SETTINGS_WARNING_PARENT_BORN_AFTER_CHILD,
        WarningKind::ParentTooYoung => msg::SETTINGS_WARNING_PARENT_TOO_YOUNG,
        WarningKind::ParentTooOld => msg::SETTINGS_WARNING_PARENT_TOO_OLD,
        WarningKind::ParentDiedBeforeBirth => msg::SETTINGS_WARNING_PARENT_DIED_BEFORE_BIRTH,
    }
}

fn dialog_overlay<'a>(app: &'a App, dialog: &'a Dialog) -> Element<'a, Message> {
    let l = app.localizer();
    let card: Element<'a, Message> = match dialog {
        Dialog::NewTree(form) => form.view(l).map(Message::NewTree),
        Dialog::OpenTree(listing) => open_tree_dialog(app, listing.as_deref()),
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
    opaque(center(card).style(theme::backdrop))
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
    let close = button(text(l.text(msg::DIALOG_CLOSE)))
        .style(button::secondary)
        .padding([8, 16])
        .on_press(Message::CloseDialog);
    container(
        column![
            text(l.text(msg::OPEN_TREE_TITLE)).size(22),
            body,
            row![space::horizontal(), close],
        ]
        .spacing(16),
    )
    .padding(24)
    .width(Length::Fixed(480.0))
    .style(theme::panel)
    .into()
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
    container(items.width(Length::Fixed(380.0)))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::End)
        .padding(16)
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
