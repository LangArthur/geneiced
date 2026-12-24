//! The menu bar: its menus, their entries grouped in sections, and the
//! submenu listing the trees opened recently.
//!
//! The entries are described first ([`sections`], [`submenu_entries`]),
//! with whether they are available now and what they do, then drawn
//! ([`bar`], [`panel`]). While a menu is open, pointing at another menu's
//! button opens that menu instead.

use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_storage::TreeId;
use iced::widget::text::{Shaping, Wrapping};
use iced::widget::{
    Column, button, center, column, container, mouse_area, opaque, row, rule, space, stack, svg,
    text, tooltip,
};
use iced::{Alignment, Element, Font, Length, Padding, Theme};

use crate::app::{App, Message};
use crate::converter::{Calendar, Converter};
use crate::view::NAV_REDUCED_WIDTH;
use crate::{icons, measure, theme};

/// Height of the menu bar, compact like the one of VS Code.
pub const BAR_HEIGHT: f32 = 30.0;
/// Space between the sides of the window and the buttons of the menu bar:
/// the navigation button is centred over the icons of the navigation bar.
const BAR_PADDING: f32 = (NAV_REDUCED_WIDTH - TOGGLE_SIDE) / 2.0;
/// Height of the line under the menu bar, part of the bar's height.
const EDGE: f32 = 1.0;
const BUTTON_SPACING: f32 = 2.0;
/// Space around the icon of the navigation button.
const TOGGLE_PADDING: f32 = 4.0;
/// Width and height of the navigation button.
const TOGGLE_SIDE: f32 = icons::MENU_SIZE + 2.0 * TOGGLE_PADDING;
/// Horizontal position of the first menu, right of the navigation button.
const FIRST_MENU_LEFT: f32 = BAR_PADDING + TOGGLE_SIDE + BUTTON_SPACING;
/// Space around the line between the menus and the Undo button.
const HISTORY_SPACING: f32 = 6.0;
const HISTORY_LINE_HEIGHT: f32 = 16.0;
/// Text size of the menus' titles in the menu bar.
const TITLE_SIZE: f32 = 13.0;
/// Font of the menus' titles, given to them rather than left to the
/// renderer's default, so that they are drawn as they were measured.
const TITLE_FONT: Font = Font::DEFAULT;
/// Space around a menu's title, inside its button.
const TITLE_PADDING: Padding = Padding {
    top: 3.0,
    right: 8.0,
    bottom: 3.0,
    left: 8.0,
};
/// Width of the entries of a menu.
const PANEL_WIDTH: f32 = 300.0;
const PANEL_PADDING: f32 = 4.0;
/// Text size of the entries of a menu.
const ENTRY_SIZE: f32 = 13.0;
/// Height of an entry of a menu, fixed so that a submenu opens beside its
/// entry.
const ENTRY_HEIGHT: f32 = 28.0;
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

    /// Distance from the left of the window to the menu's button, whose
    /// width depends on the language.
    fn left(self, l: &Localizer) -> f32 {
        titles(l)
            .take_while(|title| title.menu != self)
            .fold(FIRST_MENU_LEFT, |left, title| {
                left + title.width + BUTTON_SPACING
            })
    }
}

/// A menu's button in the menu bar.
struct Title {
    menu: Menu,
    label: String,
    /// The width of the button: its label's and the padding.
    width: f32,
}

/// The menus' buttons in the menu bar, in their order.
fn titles(l: &Localizer) -> impl Iterator<Item = Title> + '_ {
    Menu::ALL.into_iter().map(|menu| {
        let label = l.text(menu.title());
        let width = measure::text_width(&label, TITLE_SIZE, TITLE_FONT).ceil() + TITLE_PADDING.x();
        Title { menu, label, width }
    })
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
    /// For an entry showing something that choosing it again hides: whether
    /// it is shown. `None` for the others.
    pub checked: Option<bool>,
}

impl Entry {
    fn new(label: String, target: Target, enabled: bool) -> Self {
        Self {
            label,
            shortcut: None,
            target,
            enabled,
            checked: None,
        }
    }

    /// The entry as a toggle of something, ticked when it is `shown`.
    fn toggle(self, shown: bool) -> Self {
        Self {
            checked: Some(shown),
            ..self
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
                    action(msg::MENU_EDIT_UNDO, Action::Undo, app.can_step(false)),
                    action(msg::MENU_EDIT_REDO, Action::Redo, app.can_step(true)),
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
        Menu::Tools => {
            let open = app.converter().map(Converter::calendar);
            let converter = |label: MessageId, calendar: Calendar| {
                action(label, Action::Converter(calendar), true).toggle(open == Some(calendar))
            };
            vec![vec![
                converter(msg::MENU_TOOLS_REPUBLICAN, Calendar::Republican),
                converter(msg::MENU_TOOLS_JULIAN, Calendar::Julian),
            ]]
        }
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
    theme.extended_palette().background.base.text
}

/// Identifiers of the Undo and Redo buttons, which have no text, so that
/// tests can click them.
pub const UNDO_BUTTON: &str = "menu-undo";
pub const REDO_BUTTON: &str = "menu-redo";

/// Whether there is something to undo and to redo.
#[derive(Debug, Clone, Copy)]
struct Steps {
    undo: bool,
    redo: bool,
}

/// The Undo or Redo button of the menu bar, named by a tooltip.
fn history_button<'a>(
    icon: fn(fn(&Theme) -> iced::Color) -> svg::Svg<'a>,
    hint: String,
    id: &'static str,
    action: Action,
    enabled: bool,
) -> Element<'a, Message> {
    let color = if enabled {
        bar_text
    } else {
        theme::disabled_text
    };
    let button = tooltip(
        button(center(icon(color)))
            .padding(0)
            .width(Length::Fixed(TOGGLE_SIDE))
            .height(Length::Fixed(TOGGLE_SIDE))
            .style(theme::menu_title(false))
            .on_press_maybe(enabled.then_some(Message::MenuAction(action))),
        container(text(hint).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Bottom,
    );
    container(button).id(id).into()
}

/// The menu bar: the navigation button, the menus' buttons, then Undo and
/// Redo.
pub fn bar(app: &App) -> Element<'_, Message> {
    bar_of(
        app.localizer(),
        app.menu(),
        app.library_failure().is_none(),
        app.settings().navigation_expanded,
        Steps {
            undo: app.can_step(false),
            redo: app.can_step(true),
        },
    )
}

/// The menu bar with the `open` menu's button highlighted; its buttons only
/// react when `enabled`.
fn bar_of<'a>(
    l: &Localizer,
    open: Option<Menu>,
    enabled: bool,
    navigation_expanded: bool,
    steps: Steps,
) -> Element<'a, Message> {
    let toggle = button(icons::menu(bar_text))
        .padding(TOGGLE_PADDING)
        .width(Length::Fixed(TOGGLE_SIDE))
        .height(Length::Fixed(TOGGLE_SIDE))
        .style(theme::menu_title(false))
        .on_press_maybe(enabled.then_some(Message::ToggleNavigation));
    let toggle_name = if navigation_expanded {
        msg::MENU_REDUCE_NAVIGATION
    } else {
        msg::MENU_EXPAND_NAVIGATION
    };
    let toggle = tooltip(
        toggle,
        container(text(l.text(toggle_name)).size(13))
            .padding(6)
            .style(theme::panel),
        tooltip::Position::Bottom,
    );
    let menus = titles(l).fold(
        row![toggle]
            .spacing(BUTTON_SPACING)
            .align_y(Alignment::Center),
        |menus, title| {
            // Shaped and kept on one line as it was measured.
            let label = text(title.label)
                .size(TITLE_SIZE)
                .font(TITLE_FONT)
                .shaping(Shaping::Advanced)
                .wrapping(Wrapping::None)
                .width(Length::Fill)
                .align_x(Alignment::Center);
            let button = button(label)
                .padding(TITLE_PADDING)
                .width(Length::Fixed(title.width))
                .style(theme::menu_title(open == Some(title.menu)))
                .on_press_maybe(enabled.then_some(Message::ToggleMenu(title.menu)));
            menus.push(mouse_area(button).on_enter(Message::MenuHovered(title.menu)))
        },
    );
    let line = container(rule::vertical(1).style(theme::edge))
        .height(Length::Fixed(HISTORY_LINE_HEIGHT))
        .padding([0.0, HISTORY_SPACING]);
    let buttons = menus
        .push(line)
        .push(history_button(
            icons::undo,
            l.text(msg::MENU_UNDO_HINT),
            UNDO_BUTTON,
            Action::Undo,
            steps.undo,
        ))
        .push(history_button(
            icons::redo,
            l.text(msg::MENU_REDO_HINT),
            REDO_BUTTON,
            Action::Redo,
            steps.redo,
        ));
    column![
        container(buttons)
            .padding([0.0, BAR_PADDING])
            .height(Length::Fixed(BAR_HEIGHT - EDGE))
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .style(theme::menu_bar),
        rule::horizontal(EDGE).style(theme::edge),
    ]
    .into()
}

/// An entry drawn in a menu: its tick in the `ticks` column of a menu that
/// has one, its label, its shortcut, and an arrow when it opens a submenu.
fn entry_button<'a>(entry: Entry, ticks: bool) -> button::Button<'a, Message> {
    let mut line = row![]
        .spacing(12)
        .height(Length::Fill)
        .align_y(Alignment::Center);
    if ticks {
        let tick: Element<'a, Message> = if entry.checked == Some(true) {
            icons::check(theme::panel_text).into()
        } else {
            space().into()
        };
        line = line.push(container(tick).width(Length::Fixed(icons::CHECK_SIZE)));
    }
    line = line.push(text(entry.label).size(ENTRY_SIZE).width(Length::Fill));
    if let Some(shortcut) = entry.shortcut {
        line = line.push(text(shortcut).size(ENTRY_SIZE - 1.0).style(theme::muted));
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
        .height(Length::Fixed(ENTRY_HEIGHT))
        .padding([0, 12])
        .style(theme::menu_entry(false))
        .on_press_maybe(entry.enabled.then_some(message))
}

/// The open menu under its button, with its open submenu beside it. A
/// click anywhere outside them closes the menu.
pub fn panel(app: &App, menu: Menu) -> Element<'_, Message> {
    let sections = sections(app, menu);
    // The labels of a menu with a toggle leave room for its tick.
    let ticks = sections
        .iter()
        .flatten()
        .any(|entry| entry.checked.is_some());
    let submenu = app.submenu();
    let mut entries = Column::new().width(Length::Fixed(PANEL_WIDTH));
    // Where the open submenu's entry is, from the top of the entries.
    let mut submenu_top = None;
    let mut top = 0.0;
    for (index, section) in sections.into_iter().enumerate() {
        if index > 0 {
            entries = entries.push(
                container(rule::horizontal(1).style(theme::separator))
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
            let button = entry_button(entry, ticks);
            entries = match hovered {
                Some(hovered) => {
                    entries.push(mouse_area(button).on_enter(Message::SubmenuHovered(hovered)))
                }
                None => entries.push(button),
            };
            top += ENTRY_HEIGHT;
        }
    }
    let left = menu.left(app.localizer());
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
            |column, entry| column.push(entry_button(entry, false)),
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

#[cfg(test)]
mod tests {
    use geneiced_core::settings::Language;
    use iced_test::simulator;

    use super::*;

    /// The buttons are as wide as their titles, which depend on the
    /// language, and each menu opens under its button.
    #[test]
    fn menus_open_under_buttons_as_wide_as_their_titles() {
        for language in [Language::English, Language::French] {
            let l = Localizer::new(language);
            let mut ui = simulator(bar_of(
                &l,
                None,
                true,
                true,
                Steps {
                    undo: true,
                    redo: false,
                },
            ));
            for menu in Menu::ALL {
                let label = l.text(menu.title());
                // The title fills its button inside the padding.
                let bounds = match ui.find(label.as_str()) {
                    Ok(target) => target.bounds(),
                    Err(error) => panic!("cannot find {label:?}: {error}"),
                };
                let width = measure::text_width(&label, TITLE_SIZE, TITLE_FONT);
                assert!(
                    (bounds.width - width.ceil()).abs() < 0.01,
                    "{label:?}: {} wide for a title of {width}",
                    bounds.width,
                );
                let button_left = bounds.x - TITLE_PADDING.left;
                assert!(
                    (button_left - menu.left(&l)).abs() < 0.01,
                    "{label:?} is drawn at {button_left}, its menu opens at {}",
                    menu.left(&l),
                );
                assert!(bounds.height + TITLE_PADDING.y() <= BAR_HEIGHT);
            }
        }
    }
}
