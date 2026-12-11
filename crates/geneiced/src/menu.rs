//! The menu bar: its menus, their entries grouped in sections, and the
//! submenu listing the trees opened recently.
//!
//! The entries are described first ([`sections`], [`submenu_entries`]),
//! with whether they are available now and what they do, then drawn
//! ([`bar`], [`panel`]). While a menu is open, pointing at another menu's
//! button opens that menu instead.

use geneiced_i18n::{MessageId, msg};
use geneiced_storage::TreeId;
use iced::widget::{
    Column, button, container, mouse_area, opaque, row, rule, space, stack, text, tooltip,
};
use iced::{Alignment, Element, Length, Padding, Theme};

use crate::app::{App, Message};
use crate::converter::Calendar;
use crate::{icons, theme};

pub const BAR_HEIGHT: f32 = 40.0;
/// Horizontal position of the first menu, right of the navigation button.
const FIRST_MENU_LEFT: f32 = 48.0;
/// Width of the menus' buttons in the menu bar, the same for all, so that
/// each menu opens under its button whatever the language.
const BUTTON_WIDTH: f32 = 84.0;
const BUTTON_SPACING: f32 = 4.0;
/// Width of the entries of a menu.
const PANEL_WIDTH: f32 = 300.0;
const PANEL_PADDING: f32 = 4.0;
/// Height of an entry of a menu, fixed so that a submenu opens beside its
/// entry.
const ENTRY_HEIGHT: f32 = 34.0;
/// Height of the rule between two sections of a menu.
const SEPARATOR_HEIGHT: f32 = 9.0;

/// Menus of the menu bar, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    File,
    Edit,
    Tools,
    Help,
}

impl Menu {
    pub const ALL: [Menu; 4] = [Menu::File, Menu::Edit, Menu::Tools, Menu::Help];

    fn title(self) -> MessageId {
        match self {
            Menu::File => msg::MENU_FILE,
            Menu::Edit => msg::MENU_EDIT,
            Menu::Tools => msg::MENU_TOOLS,
            Menu::Help => msg::MENU_HELP,
        }
    }

    /// Distance from the left of the window to the menu's button.
    fn left(self) -> f32 {
        let index = Menu::ALL
            .iter()
            .position(|menu| *menu == self)
            .unwrap_or_default();
        // At most four menus: the conversion is exact.
        FIRST_MENU_LEFT + index as f32 * (BUTTON_WIDTH + BUTTON_SPACING)
    }
}

/// Lists opened from an entry of a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submenu {
    /// The trees opened recently.
    OpenRecent,
}

/// What an entry of a menu does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    NewTree,
    Open,
    OpenRecent(TreeId),
    Save,
    SaveAs,
    Export,
    Import,
    Settings,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Find,
    ChangeRoot,
    Converter(Calendar),
    CheckForUpdates,
    About,
}

/// What choosing an entry does: an action, or opening a submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Action(Action),
    Submenu(Submenu),
}

/// An entry of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    /// The keyboard shortcut written at the right of the entry, when it has
    /// one.
    pub shortcut: Option<String>,
    pub target: Target,
    /// Whether the entry can be chosen now.
    pub enabled: bool,
}

impl Entry {
    fn new(label: String, target: Target, enabled: bool) -> Self {
        Self {
            label,
            shortcut: None,
            target,
            enabled,
        }
    }
}

/// The entries of a menu, in sections separated by rules.
pub fn sections(app: &App, menu: Menu) -> Vec<Vec<Entry>> {
    let l = app.localizer();
    let action = |label: MessageId, action: Action, enabled: bool| {
        Entry::new(l.text(label), Target::Action(action), enabled)
    };
    let tree_open = app.workspace().is_some();
    match menu {
        Menu::File => vec![
            vec![
                action(msg::MENU_FILE_NEW_TREE, Action::NewTree, true),
                action(msg::MENU_FILE_OPEN, Action::Open, true),
                Entry::new(
                    l.text(msg::MENU_FILE_OPEN_RECENT),
                    Target::Submenu(Submenu::OpenRecent),
                    !app.recent_trees().is_empty(),
                ),
            ],
            vec![
                action(msg::MENU_FILE_SAVE, Action::Save, tree_open),
                action(msg::MENU_FILE_SAVE_AS, Action::SaveAs, app.tree_ready()),
            ],
            vec![
                action(msg::MENU_FILE_EXPORT, Action::Export, app.tree_ready()),
                action(msg::MENU_FILE_IMPORT, Action::Import, true),
            ],
            vec![action(msg::MENU_FILE_SETTINGS, Action::Settings, true)],
            vec![action(msg::MENU_FILE_QUIT, Action::Quit, true)],
        ],
        Menu::Edit => {
            let targets = app.clipboard_targets();
            vec![
                vec![
                    action(msg::MENU_EDIT_UNDO, Action::Undo, tree_open),
                    action(msg::MENU_EDIT_REDO, Action::Redo, tree_open),
                ],
                vec![
                    action(msg::MENU_EDIT_CUT, Action::Cut, targets.field),
                    action(
                        msg::MENU_EDIT_COPY,
                        Action::Copy,
                        targets.field || targets.selection,
                    ),
                    action(msg::MENU_EDIT_PASTE, Action::Paste, targets.field),
                ],
                vec![action(msg::MENU_EDIT_FIND, Action::Find, app.tree_ready())],
                vec![action(
                    msg::MENU_EDIT_CHANGE_ROOT,
                    Action::ChangeRoot,
                    app.tree_ready(),
                )],
            ]
        }
        Menu::Tools => vec![vec![
            action(
                msg::MENU_TOOLS_REPUBLICAN,
                Action::Converter(Calendar::Republican),
                true,
            ),
            action(
                msg::MENU_TOOLS_JULIAN,
                Action::Converter(Calendar::Julian),
                true,
            ),
        ]],
        Menu::Help => vec![
            vec![action(
                msg::MENU_HELP_CHECK_UPDATES,
                Action::CheckForUpdates,
                !app.checking_for_updates(),
            )],
            vec![action(msg::MENU_HELP_ABOUT, Action::About, true)],
        ],
    }
}

/// The entries of a submenu.
pub fn submenu_entries(app: &App, submenu: Submenu) -> Vec<Entry> {
    match submenu {
        Submenu::OpenRecent => app
            .recent_trees()
            .into_iter()
            .map(|tree| {
                Entry::new(
                    tree.name.clone(),
                    Target::Action(Action::OpenRecent(tree.id.clone())),
                    true,
                )
            })
            .collect(),
    }
}

fn bar_text(theme: &Theme) -> iced::Color {
    theme.extended_palette().background.weaker.text
}

/// The menu bar: the navigation button, then the menus' buttons.
pub fn bar(app: &App) -> Element<'_, Message> {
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
    let menus = Menu::ALL.into_iter().fold(
        row![toggle]
            .spacing(BUTTON_SPACING)
            .align_y(Alignment::Center),
        |menus, menu| {
            let button = button(
                text(l.text(menu.title()))
                    .size(14)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([6, 12])
            .width(Length::Fixed(BUTTON_WIDTH))
            .style(theme::menu_entry(app.menu() == Some(menu)))
            .on_press_maybe(enabled.then_some(Message::ToggleMenu(menu)));
            menus.push(mouse_area(button).on_enter(Message::MenuHovered(menu)))
        },
    );
    container(menus)
        .padding([0, 4])
        .height(Length::Fixed(BAR_HEIGHT))
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(theme::bar)
        .into()
}

/// An entry drawn in a menu: its label, its shortcut, and an arrow when it
/// opens a submenu.
fn entry_button<'a>(entry: Entry) -> button::Button<'a, Message> {
    let mut line = row![text(entry.label).size(14).width(Length::Fill)]
        .spacing(12)
        .align_y(Alignment::Center);
    if let Some(shortcut) = entry.shortcut {
        line = line.push(text(shortcut).size(13).style(theme::muted));
    }
    let message = match entry.target {
        Target::Action(action) => Message::MenuAction(action),
        Target::Submenu(submenu) => {
            line = line.push(icons::chevron_right(theme::muted_text));
            Message::SubmenuHovered(Some(submenu))
        }
    };
    button(line)
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::menu_entry(false))
        .on_press_maybe(entry.enabled.then_some(message))
}

/// The open menu under its button, with its open submenu beside it. A
/// click anywhere outside them closes the menu.
pub fn panel(app: &App, menu: Menu) -> Element<'_, Message> {
    let sections = sections(app, menu);
    let submenu = app.submenu();
    let mut entries = Column::new().width(Length::Fixed(PANEL_WIDTH));
    // Where the open submenu's entry is, from the top of the entries.
    let mut submenu_top = None;
    let mut top = 0.0;
    for (index, section) in sections.into_iter().enumerate() {
        if index > 0 {
            entries = entries.push(
                container(rule::horizontal(1))
                    .height(Length::Fixed(SEPARATOR_HEIGHT))
                    .padding([4, 8]),
            );
            top += SEPARATOR_HEIGHT;
        }
        for entry in section {
            // Pointing at an entry opens its submenu, or closes the one open.
            let hovered = match entry.target {
                Target::Submenu(target) if entry.enabled => {
                    if submenu == Some(target) {
                        submenu_top = Some(top);
                    }
                    Some(Some(target))
                }
                Target::Submenu(_) | Target::Action(_) => submenu.map(|_| None),
            };
            let button = entry_button(entry).height(Length::Fixed(ENTRY_HEIGHT));
            entries = match hovered {
                Some(hovered) => {
                    entries.push(mouse_area(button).on_enter(Message::SubmenuHovered(hovered)))
                }
                None => entries.push(button),
            };
            top += ENTRY_HEIGHT;
        }
    }
    let left = menu.left();
    let mut layers = vec![
        mouse_area(container(space()).width(Length::Fill).height(Length::Fill))
            .on_press(Message::CloseMenu)
            .into(),
        floating(
            container(entries)
                .padding(PANEL_PADDING)
                .style(theme::panel)
                .into(),
            left,
            BAR_HEIGHT,
        ),
    ];
    if let (Some(submenu), Some(entry_top)) = (submenu, submenu_top) {
        let entries = submenu_entries(app, submenu).into_iter().fold(
            Column::new().width(Length::Fixed(PANEL_WIDTH)),
            |column, entry| column.push(entry_button(entry)),
        );
        layers.push(floating(
            container(entries)
                .padding(PANEL_PADDING)
                .style(theme::panel)
                .into(),
            left + PANEL_WIDTH + 2.0 * PANEL_PADDING,
            BAR_HEIGHT + entry_top,
        ));
    }
    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// A panel at a position of the window, which takes the clicks over it.
fn floating(panel: Element<'_, Message>, left: f32, top: f32) -> Element<'_, Message> {
    container(opaque(panel))
        .padding(Padding {
            top,
            left,
            ..Padding::ZERO
        })
        .into()
}
