//! Application state and update logic.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use geneiced_core::{
    Applied, CardDisplay, Document, Language, LongNames, NameOrder, ParentAges, PersonId, Settings,
    ThemePreference, TreeSettings, WarningKind, WarningKinds,
};
use geneiced_i18n::{Arg, Localizer, MessageId, msg};
use geneiced_storage::{
    Autosaver, Library, OpenedTree, RecentTree, StorageError, TreeId, TreeSummary,
};
use geneiced_update::{Checker, GENEICED, UpdateError, Version};
use iced::{Subscription, Task, Theme, event, keyboard, mouse, system, time, widget, window};

use crate::about::About;
use crate::background;
use crate::change_root;
use crate::clipboard::{self, Targets};
use crate::clock;
use crate::converter::{self, Converter};
use crate::errors;
use crate::export_dialog::{self, ExportView};
use crate::handoff::Handoff;
use crate::import_dialog::{self, ImportError, ImportOutcome, ImportSummary, ImportView};
use crate::kinship_page::{self, KinshipView};
use crate::menu::{self, Menu, Submenu};
use crate::new_tree;
use crate::notes_page::{self, NotesView};
use crate::save_as;
use crate::shortcuts::{Shortcut, shortcut};
use crate::statistics_page::{self, StatisticsView};
use crate::theme;
use crate::timeline_page::{self, TimelineView};
use crate::toast::{ToastKind, Toasts};
use crate::tree_page::{self, Notice, TreeView, TypingStep};

/// Most trees listed in the "Open recent" submenu.
const RECENT_SHOWN: usize = 10;
/// An identifier no widget has: focusing it takes the focus away from
/// every field.
const NO_FOCUS: &str = "no-focus";

/// Pages of the navigation bar, which show the open tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    FamilyTree,
    /// The outside persons section of the family tree page.
    OutsidePersons,
    Timeline,
    Notes,
    Statistics,
    Relationship,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::FamilyTree,
        Page::OutsidePersons,
        Page::Timeline,
        Page::Notes,
        Page::Statistics,
        Page::Relationship,
    ];

    pub fn title(self) -> MessageId {
        match self {
            Page::FamilyTree => msg::NAV_FAMILY_TREE,
            Page::OutsidePersons => msg::NAV_OUTSIDE_PERSONS,
            Page::Timeline => msg::NAV_TIMELINE,
            Page::Notes => msg::NAV_NOTES,
            Page::Statistics => msg::NAV_STATISTICS,
            Page::Relationship => msg::NAV_RELATIONSHIP,
        }
    }

    /// Whether the page is a section of the family tree page.
    pub fn shows_tree_view(self) -> bool {
        matches!(self, Page::FamilyTree | Page::OutsidePersons)
    }

    fn section(self) -> Option<tree_page::Section> {
        match self {
            Page::FamilyTree => Some(tree_page::Section::Tree),
            Page::OutsidePersons => Some(tree_page::Section::Outside),
            _ => None,
        }
    }
}

/// An open tree.
#[derive(Debug)]
pub struct Workspace {
    pub id: TreeId,
    pub document: Document,
    /// The family tree page of this tree.
    pub view: TreeView,
    /// The timeline page of this tree.
    pub timeline: TimelineView,
    /// The statistics page of this tree.
    pub statistics: StatisticsView,
    /// The relationship calculator page of this tree.
    pub kinship: KinshipView,
    /// The notes page of this tree.
    pub notes: NotesView,
    /// The export dialog of this tree.
    pub export: ExportView,
    autosaver: Autosaver,
    /// Number of the next background save.
    next_save: u64,
    /// Latest save that failed and was not followed by a successful one.
    failed_save: Option<u64>,
}

impl Workspace {
    /// Saves applied operations in the background, in order.
    fn persist(&mut self, applied: &Applied) -> Task<Message> {
        let tree = self.id.clone();
        let save = self.next_save;
        self.next_save += 1;
        Task::perform(
            self.autosaver.persist(applied.operations.clone()),
            move |result| Message::Persisted {
                tree: tree.clone(),
                save,
                result: result.map_err(Arc::new),
            },
        )
    }

    /// Saves the view options of the tree in the background.
    fn save_view_settings(&self) -> Task<Message> {
        let tree = self.id.clone();
        Task::perform(
            self.autosaver.save_settings(TreeSettings {
                tree_view: self.view.settings(),
                timeline: self.timeline.settings().clone(),
            }),
            move |result| Message::TreeSettingsSaved {
                tree: tree.clone(),
                result: result.map_err(Arc::new),
            },
        )
    }

    /// Records the outcome of a save. Saves happen in order, so a success
    /// means every earlier change is saved too; outcomes may arrive out of
    /// order, so an older success does not hide a newer failure.
    fn saved(&mut self, save: Option<u64>, ok: bool) {
        let latest = save.unwrap_or(u64::MAX);
        if ok {
            if self.failed_save.is_some_and(|failed| latest > failed) {
                self.failed_save = None;
            }
        } else {
            self.failed_save = Some(self.failed_save.map_or(latest, |failed| failed.max(latest)));
        }
    }
}

#[derive(Debug)]
pub enum TreeState {
    /// A tree is being opened.
    Loading,
    /// No tree is open: the start screen is shown.
    Closed {
        has_trees: bool,
    },
    Open(Box<Workspace>),
}

#[derive(Debug)]
pub enum Dialog {
    NewTree(new_tree::Form),
    /// `None` while the trees are being listed.
    OpenTree(Option<Vec<TreeSummary>>),
    /// A copy of the open tree under a new name.
    SaveAs(save_as::Form),
    /// The export of the open tree, whose state is kept in its workspace.
    Export,
    /// The import of a file, whose state is kept in the application.
    Import,
    Settings,
    ChangeRoot(change_root::Dialog),
    /// What an import did, after it opened the new tree.
    ImportSummary(ImportSummary),
    About(About),
}

/// Why a tree is being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// An existing tree, chosen by the user or opened at start-up.
    Existing,
    /// A tree just created.
    Created,
    /// A copy of the tree, just saved.
    Copy,
}

/// Why the parent ages typed in the settings are not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentAgesProblem {
    /// One of the fields is empty.
    Missing,
    /// The youngest is not below the oldest.
    NotInOrder,
}

/// The Edit menu's requests to the [clipboard scope](clipboard::scope).
#[derive(Debug, Default)]
struct ClipboardState {
    /// Serial number of the latest request.
    serial: u64,
    /// The request not answered yet.
    request: Option<clipboard::Request>,
    /// What the Edit menu could act on, at the latest answer.
    targets: Targets,
}

/// Why the library could not be opened at start-up.
#[derive(Debug)]
pub struct LibraryFailure {
    pub location: String,
    pub error: StorageError,
}

#[derive(Debug, Clone)]
pub enum Message {
    SystemTheme(iced::theme::Mode),
    /// Expands or reduces the navigation bar.
    ToggleNavigation,
    ToggleMenu(Menu),
    CloseMenu,
    /// The pointer is over a menu's button: while another menu is open, it
    /// opens this one instead.
    MenuHovered(Menu),
    /// The pointer is over an entry of the open menu: the submenu it opens,
    /// if any, opens.
    SubmenuHovered(Option<Submenu>),
    /// An entry of a menu was chosen.
    MenuAction(menu::Action),
    Navigate(Page),
    ShowNewTree,
    ShowOpenTree,
    /// Opens the dialog changing the root person of the open tree.
    ShowChangeRoot,
    CloseDialog,
    NewTree(new_tree::Message),
    ChangeRoot(change_root::Message),
    TreesListed(Result<Vec<TreeSummary>, Arc<StorageError>>),
    /// The trees opened recently, most recent first.
    RecentTreesListed(Result<Vec<RecentTree>, Arc<StorageError>>),
    OpenTree(TreeId),
    TreeOpened {
        opening: Opening,
        result: Handoff<Result<OpenedTree, StorageError>>,
    },
    SaveAs(save_as::Message),
    /// The copy of the tree was saved, under this name.
    TreeCopied {
        name: String,
        result: Result<TreeId, Arc<StorageError>>,
    },
    /// The clipboard scope answered the request of this serial number.
    ClipboardAnswered(u64, Targets),
    Converter(converter::Message),
    Persisted {
        tree: TreeId,
        save: u64,
        result: Result<(), Arc<StorageError>>,
    },
    Flushed {
        tree: TreeId,
        result: Result<(), Arc<StorageError>>,
    },
    Tree(tree_page::Message),
    Timeline(timeline_page::Message),
    Statistics(statistics_page::Message),
    Kinship(kinship_page::Message),
    Notes(notes_page::Message),
    Export(export_dialog::Message),
    Import(import_dialog::Message),
    /// An import finished.
    Imported(Handoff<Result<ImportOutcome, ImportError>>),
    TreeSettingsSaved {
        tree: TreeId,
        result: Result<(), Arc<StorageError>>,
    },
    LanguageSelected(Language),
    ThemeSelected(ThemePreference),
    /// The married name field was shown (`true`) or hidden.
    MarriedNameToggled(bool),
    /// Whether "Is alive" is hidden for the persons too old for it.
    HideAliveToggled(bool),
    /// The summary cards were set to show every first name (`true`) or the
    /// first one only.
    AllFirstNamesToggled(bool),
    /// How every first name fits on a summary card was chosen.
    LongNamesSelected(LongNames),
    /// Which name comes first on the summary cards was chosen.
    NameOrderSelected(NameOrder),
    UndoHistorySizeChanged(String),
    /// The youngest (`false`) or oldest (`true`) parent age was typed.
    ParentAgeChanged {
        oldest: bool,
        draft: String,
    },
    SettingsSaved(Result<(), Arc<StorageError>>),
    /// A kind of data warning was turned on or off.
    WarningToggled(WarningKind, bool),
    /// Every kind of data warning was turned on (`true`) or off.
    AllWarningsToggled(bool),
    CheckForUpdatesToggled(bool),
    /// Whether a complete card needs exact dates was turned on or off.
    StrictCompletionToggled(bool),
    /// The update check ended, with the newer version to announce if any.
    UpdateChecked(Result<Option<Version>, Arc<UpdateError>>),
    /// The update check asked from the Help menu ended, with the newer
    /// version if any, even one skipped.
    ManualUpdateChecked(Result<Option<Version>, Arc<UpdateError>>),
    /// Opens the page of the announced version.
    DownloadUpdate,
    /// Never announces the announced version again.
    SkipUpdate,
    /// Closes the announcement until the next start.
    DismissUpdate,
    SkippedVersionSaved(Result<(), Arc<StorageError>>),
    ShowAbout,
    /// Opens a web page in the browser.
    OpenPage(String),
    OpenThirdPartyLicences,
    Shortcut(Shortcut),
    /// A mouse button was pressed anywhere in the window.
    PointerPressed,
    DismissToast(u64),
    Tick(Instant),
    /// The window is being closed.
    CloseRequested,
    ReadyToClose(Result<(), Arc<StorageError>>),
}

pub struct App {
    library: Result<Library, LibraryFailure>,
    settings: Settings,
    system_theme: Option<ThemePreference>,
    theme: Theme,
    localizer: Localizer,
    page: Page,
    tree: TreeState,
    menu: Option<Menu>,
    /// The submenu open in the open menu.
    submenu: Option<Submenu>,
    /// The trees opened recently, most recent first, the open one included.
    recent: Vec<RecentTree>,
    clipboard: ClipboardState,
    /// The calendar converter shown under the toolbar.
    converter: Option<Converter>,
    /// An update check asked from the Help menu is running.
    checking_updates: bool,
    dialog: Option<Dialog>,
    toasts: Toasts,
    /// Closing was requested once while changes could not be saved.
    close_warned: bool,
    undo_history_size_draft: String,
    /// The youngest and oldest parent ages as typed.
    parent_age_drafts: (String, String),
    settings_saves: SettingsSaves,
    /// The import dialog, which works with or without an open tree.
    import: ImportView,
    /// The newer version announced, until the announcement is closed.
    update: Option<Version>,
}

/// Orders the background saves of the settings, so that a slow save never
/// overwrites a newer one.
#[derive(Debug, Default)]
struct SettingsSaves {
    /// Generation of the latest settings handed to a save.
    latest: u64,
    /// Generation of the settings on disk.
    saved: Arc<Mutex<u64>>,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let library = match library_root() {
            Ok(root) => Library::open(&root).map_err(|error| LibraryFailure {
                location: root.display().to_string(),
                error,
            }),
            Err(error) => Err(LibraryFailure {
                location: String::new(),
                error,
            }),
        };
        Self::start(library, Settings::new(system_language()))
    }

    /// Starts on the given library; `defaults` apply to settings never saved.
    fn start(
        library: Result<Library, LibraryFailure>,
        defaults: Settings,
    ) -> (Self, Task<Message>) {
        let settings = match &library {
            Ok(library) => library.load_settings(defaults).unwrap_or_else(|error| {
                tracing::error!(%error, "cannot load the settings");
                defaults
            }),
            Err(failure) => {
                tracing::error!(
                    location = failure.location,
                    error = %failure.error,
                    "cannot open the library"
                );
                defaults
            }
        };

        let mut tasks = vec![system::theme().map(Message::SystemTheme)];
        let tree = match &library {
            Ok(library) => match library.last_tree() {
                Ok(Some(id)) => {
                    tasks.push(open_tree(library.clone(), id, Opening::Existing));
                    TreeState::Loading
                }
                Ok(None) => {
                    tasks.push(list_trees(library.clone()));
                    TreeState::Closed { has_trees: false }
                }
                Err(error) => {
                    tracing::error!(%error, "cannot read the last opened tree");
                    tasks.push(list_trees(library.clone()));
                    TreeState::Closed { has_trees: false }
                }
            },
            Err(_) => TreeState::Closed { has_trees: false },
        };
        if let Ok(library) = &library {
            tasks.push(list_recent(library.clone()));
            if settings.check_for_updates {
                tasks.push(check_for_update(library.clone(), false));
            }
        }

        let app = Self {
            library,
            theme: theme::theme(settings.theme.unwrap_or(ThemePreference::Light)),
            localizer: Localizer::new(settings.language),
            undo_history_size_draft: settings.undo_history_size().to_string(),
            parent_age_drafts: (
                settings.parent_ages.youngest().to_string(),
                settings.parent_ages.oldest().to_string(),
            ),
            settings,
            system_theme: None,
            page: Page::FamilyTree,
            tree,
            menu: None,
            submenu: None,
            recent: Vec::new(),
            clipboard: ClipboardState::default(),
            converter: None,
            checking_updates: false,
            dialog: None,
            toasts: Toasts::default(),
            close_warned: false,
            settings_saves: SettingsSaves::default(),
            import: ImportView::default(),
            update: None,
        };
        (app, Task::batch(tasks))
    }

    pub fn localizer(&self) -> &Localizer {
        &self.localizer
    }

    pub fn library_failure(&self) -> Option<&LibraryFailure> {
        self.library.as_ref().err()
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn tree(&self) -> &TreeState {
        &self.tree
    }

    /// The open menu of the menu bar.
    pub fn menu(&self) -> Option<Menu> {
        self.menu
    }

    /// The submenu open in the open menu.
    pub fn submenu(&self) -> Option<Submenu> {
        self.submenu
    }

    /// The open tree.
    pub fn workspace(&self) -> Option<&Workspace> {
        match &self.tree {
            TreeState::Open(workspace) => Some(workspace),
            _ => None,
        }
    }

    /// Whether a tree is open without a dialog of the family tree page
    /// over it, so that it can be saved as a copy, exported, searched or
    /// get another root person.
    pub fn tree_ready(&self) -> bool {
        self.workspace()
            .is_some_and(|workspace| !workspace.view.has_dialog())
    }

    /// The trees opened recently that can be opened, most recent first:
    /// the open tree is left out.
    pub fn recent_trees(&self) -> Vec<&RecentTree> {
        let open = self.workspace().map(|workspace| &workspace.id);
        self.recent
            .iter()
            .filter(|tree| Some(&tree.id) != open)
            .take(RECENT_SHOWN)
            .collect()
    }

    /// What the Edit menu can cut, copy or paste.
    pub fn clipboard_targets(&self) -> Targets {
        self.clipboard.targets
    }

    /// The request for the clipboard scope, until it is answered.
    pub fn clipboard_request(&self) -> Option<clipboard::Request> {
        self.clipboard.request
    }

    /// The calendar converter shown under the toolbar.
    pub fn converter(&self) -> Option<&Converter> {
        self.converter.as_ref()
    }

    /// An update check asked from the Help menu is running.
    pub fn checking_for_updates(&self) -> bool {
        self.checking_updates
    }

    pub fn import(&self) -> &ImportView {
        &self.import
    }

    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    pub fn toasts(&self) -> &Toasts {
        &self.toasts
    }

    /// The newer version announced.
    pub fn available_update(&self) -> Option<&Version> {
        self.update.as_ref()
    }

    /// A save failed and was not retried successfully yet.
    pub fn unsaved_changes(&self) -> bool {
        match &self.tree {
            TreeState::Open(workspace) => workspace.failed_save.is_some(),
            _ => false,
        }
    }

    pub fn undo_history_size_draft(&self) -> &str {
        &self.undo_history_size_draft
    }

    /// The youngest and oldest parent ages as typed.
    pub fn parent_age_drafts(&self) -> (&str, &str) {
        (&self.parent_age_drafts.0, &self.parent_age_drafts.1)
    }

    /// The parent ages as typed, or why the settings cannot take them.
    pub fn typed_parent_ages(&self) -> Result<ParentAges, ParentAgesProblem> {
        let (youngest, oldest) = self.parent_age_drafts();
        let (Ok(youngest), Ok(oldest)) = (youngest.parse(), oldest.parse()) else {
            return Err(ParentAgesProblem::Missing);
        };
        ParentAges::new(youngest, oldest).ok_or(ParentAgesProblem::NotInOrder)
    }

    /// The theme actually applied: the chosen one, else the operating
    /// system's, else light.
    pub fn effective_theme(&self) -> ThemePreference {
        self.settings
            .theme
            .or(self.system_theme)
            .unwrap_or(ThemePreference::Light)
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    /// Whether an undo, or a redo with `redo`, would change something: the
    /// typing in the field being typed first, then the tree, as
    /// [`Shortcut::Undo`] does.
    pub fn can_step(&self, redo: bool) -> bool {
        let TreeState::Open(workspace) = &self.tree else {
            return false;
        };
        if self.dialog.is_some() {
            return false;
        }
        let typing = if self.page == Page::Notes {
            workspace.notes.can_step_typing(redo)
        } else if self.page.shows_tree_view() {
            workspace.view.can_step_typing(redo)
        } else {
            None
        };
        typing.unwrap_or_else(|| {
            let history = workspace.document.history();
            let step = if redo {
                history.can_redo()
            } else {
                history.can_undo()
            };
            step && !workspace.view.has_dialog()
        })
    }

    pub fn title(&self) -> String {
        match &self.tree {
            TreeState::Open(workspace) => self.localizer.format(
                msg::WINDOW_TITLE_TREE,
                &[("tree", workspace.document.tree().name().into())],
            ),
            _ => self.localizer.text(msg::APP_TITLE),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            event::listen_with(on_event),
            window::close_requests().map(|_| Message::CloseRequested),
            system::theme_changes().map(Message::SystemTheme),
        ];
        if !self.toasts.is_empty() {
            subscriptions.push(time::every(Duration::from_millis(250)).map(Message::Tick));
        }
        if let TreeState::Open(workspace) = &self.tree {
            match self.page {
                Page::FamilyTree | Page::OutsidePersons => {
                    subscriptions.push(workspace.view.subscription().map(Message::Tree));
                }
                Page::Timeline => {
                    subscriptions.push(workspace.timeline.subscription().map(Message::Timeline));
                }
                _ => {}
            }
        }
        Subscription::batch(subscriptions)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        // The pages built from the tree follow it whatever changed it
        // (edits, undo, redo), once they are shown.
        if let TreeState::Open(workspace) = &mut self.tree {
            let document = &workspace.document;
            match self.page {
                Page::Timeline => workspace.timeline.refresh(document, &self.localizer),
                Page::Statistics => workspace.statistics.refresh(
                    document,
                    self.settings.warning_checks(clock::current_day()),
                    self.settings.completeness_checks(),
                ),
                Page::Relationship => workspace.kinship.refresh(document, &self.localizer),
                Page::Notes => workspace.notes.refresh(document),
                Page::FamilyTree | Page::OutsidePersons => {}
            }
            if matches!(self.dialog, Some(Dialog::Export)) {
                workspace.export.refresh(document);
            }
        }
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SystemTheme(mode) => {
                self.system_theme = match mode {
                    iced::theme::Mode::Light => Some(ThemePreference::Light),
                    iced::theme::Mode::Dark => Some(ThemePreference::Dark),
                    iced::theme::Mode::None => None,
                };
                self.refresh_theme();
                Task::none()
            }
            Message::ToggleNavigation => {
                self.settings.navigation_expanded = !self.settings.navigation_expanded;
                self.save_settings()
            }
            Message::ToggleMenu(menu) => {
                let open = (self.menu != Some(menu) && self.library.is_ok()).then_some(menu);
                self.open_menu(open)
            }
            Message::CloseMenu => self.open_menu(None),
            Message::MenuHovered(menu) => {
                if self.menu.is_some_and(|open| open != menu) {
                    return self.open_menu(Some(menu));
                }
                Task::none()
            }
            Message::SubmenuHovered(submenu) => {
                if self.menu.is_some() {
                    self.submenu = submenu;
                }
                Task::none()
            }
            Message::MenuAction(action) => {
                // Closed first: the actions run on the page under it.
                let _ = self.open_menu(None);
                self.menu_action(action)
            }
            Message::Navigate(page) => {
                // The note being edited is saved and closed with its page.
                let saved = if self.page == Page::Notes && page != Page::Notes {
                    self.close_note()
                } else {
                    Task::none()
                };
                self.page = page;
                if let Some(section) = page.section()
                    && let TreeState::Open(workspace) = &mut self.tree
                {
                    let outcome = workspace.view.set_section(
                        section,
                        &mut workspace.document,
                        &self.localizer,
                    );
                    return Task::batch([saved, self.tree_outcome(outcome)]);
                }
                // The calculator starts from the person shown in the tree.
                if page == Page::Relationship
                    && let TreeState::Open(workspace) = &mut self.tree
                {
                    let selected = workspace.view.selected_person();
                    workspace
                        .kinship
                        .prefill(selected, &workspace.document, &self.localizer);
                }
                saved
            }
            Message::ShowNewTree => {
                self.menu = None;
                if self.library.is_err() {
                    return Task::none();
                }
                self.dialog = Some(Dialog::NewTree(new_tree::Form::default()));
                widget::operation::focus(new_tree::NAME_INPUT)
            }
            Message::ShowOpenTree => {
                self.menu = None;
                let Ok(library) = &self.library else {
                    return Task::none();
                };
                self.dialog = Some(Dialog::OpenTree(None));
                list_trees(library.clone())
            }
            Message::ShowChangeRoot => {
                self.menu = None;
                if !self.tree_ready() {
                    return Task::none();
                }
                let TreeState::Open(workspace) = &mut self.tree else {
                    return Task::none();
                };
                // The field being typed in a full card is saved first.
                let saved = workspace
                    .view
                    .commit_pending(&mut workspace.document, &self.localizer);
                let dialog = change_root::Dialog::new(
                    workspace.document.tree(),
                    workspace.view.selected_person(),
                    &self.localizer,
                );
                self.dialog = Some(Dialog::ChangeRoot(dialog));
                Task::batch([
                    self.tree_outcome(saved),
                    widget::operation::focus(change_root::SEARCH_INPUT),
                ])
            }
            Message::CloseDialog => {
                self.close_dialog();
                Task::none()
            }
            Message::NewTree(message) => self.update_new_tree(message),
            Message::ChangeRoot(message) => self.update_change_root(message),
            Message::TreesListed(result) => {
                match result {
                    Ok(trees) => {
                        if let TreeState::Closed { has_trees } = &mut self.tree {
                            *has_trees = !trees.is_empty();
                        }
                        if let Some(Dialog::OpenTree(listing)) = &mut self.dialog {
                            *listing = Some(trees);
                        }
                    }
                    Err(error) => {
                        if matches!(self.dialog, Some(Dialog::OpenTree(_))) {
                            self.dialog = None;
                        }
                        self.notify_error(msg::NOTIFY_LIST_FAILED, &error);
                    }
                }
                Task::none()
            }
            Message::OpenTree(id) => {
                self.dialog = None;
                let Ok(library) = &self.library else {
                    return Task::none();
                };
                if let TreeState::Open(workspace) = &self.tree
                    && workspace.id == id
                {
                    return Task::none();
                }
                // The open tree stays open until the other one is loaded.
                if !matches!(self.tree, TreeState::Open(_)) {
                    self.tree = TreeState::Loading;
                }
                open_tree(library.clone(), id, Opening::Existing)
            }
            Message::RecentTreesListed(result) => {
                match result {
                    Ok(recent) => self.recent = recent,
                    Err(error) => self.notify_error(msg::NOTIFY_RECENT_FAILED, &error),
                }
                Task::none()
            }
            Message::TreeOpened { opening, result } => {
                let Some(result) = result.take() else {
                    return Task::none();
                };
                self.tree_opened(opening, result)
            }
            Message::SaveAs(message) => self.update_save_as(message),
            Message::TreeCopied { name, result } => match result {
                Ok(id) => {
                    if matches!(self.dialog, Some(Dialog::SaveAs(_))) {
                        self.dialog = None;
                    }
                    let Ok(library) = &self.library else {
                        return Task::none();
                    };
                    open_tree(library.clone(), id, Opening::Copy)
                }
                Err(error) => {
                    tracing::error!(name, %error, "cannot save a copy of the tree");
                    if let Some(Dialog::SaveAs(form)) = &mut self.dialog {
                        form.failed();
                    }
                    self.notify_error(msg::NOTIFY_COPY_FAILED, &error);
                    Task::none()
                }
            },
            Message::ClipboardAnswered(serial, targets) => {
                if self
                    .clipboard
                    .request
                    .is_some_and(|request| request.serial == serial)
                {
                    self.clipboard.request = None;
                }
                if serial == self.clipboard.serial {
                    self.clipboard.targets = targets;
                }
                Task::none()
            }
            Message::Converter(message) => {
                if let Some(converter) = &mut self.converter
                    && converter.update(message) == converter::Action::Close
                {
                    self.converter = None;
                }
                Task::none()
            }
            Message::Persisted { tree, save, result } => {
                self.saved(&tree, Some(save), result);
                Task::none()
            }
            Message::Flushed { tree, result } => {
                self.saved(&tree, None, result);
                Task::none()
            }
            Message::Tree(message) => {
                let TreeState::Open(workspace) = &mut self.tree else {
                    return Task::none();
                };
                let before = workspace.view.settings();
                let outcome =
                    workspace
                        .view
                        .update(message, &mut workspace.document, &self.localizer);
                let settings = if workspace.view.settings() == before {
                    Task::none()
                } else {
                    workspace.save_view_settings()
                };
                Task::batch([settings, self.tree_outcome(outcome)])
            }
            Message::Timeline(timeline_page::Message::ShowPerson(person))
            | Message::Statistics(statistics_page::Message::ShowPerson(person))
            | Message::Kinship(kinship_page::Message::ShowPerson(person)) => {
                self.show_person(person)
            }
            Message::Statistics(statistics_page::Message::DismissImportWarning(id)) => {
                // Dismissed by the family tree page, as from the full card:
                // undoable, saved, and the card and badges follow.
                self.handle(Message::Tree(tree_page::Message::DismissImportWarning(id)))
            }
            Message::Statistics(message) => {
                if let TreeState::Open(workspace) = &mut self.tree {
                    workspace.statistics.update(message);
                }
                Task::none()
            }
            Message::Export(message) => {
                let TreeState::Open(workspace) = &mut self.tree else {
                    return Task::none();
                };
                let (task, notices) =
                    workspace
                        .export
                        .update(message, &workspace.document, &self.localizer);
                self.show_notices(notices);
                task.map(Message::Export)
            }
            Message::Import(message) => self.update_import(message),
            Message::Imported(result) => {
                let Some(result) = result.take() else {
                    return Task::none();
                };
                self.imported(result)
            }
            Message::Notes(message) => {
                let TreeState::Open(workspace) = &mut self.tree else {
                    return Task::none();
                };
                let outcome = workspace.notes.update(
                    message,
                    &mut workspace.document,
                    &self.localizer,
                    Instant::now(),
                    clock::current_time(),
                );
                self.notes_outcome(outcome)
            }
            Message::Kinship(message) => {
                if let TreeState::Open(workspace) = &mut self.tree {
                    workspace.kinship.update(
                        message,
                        &workspace.document,
                        workspace.view.name_index(),
                        &self.localizer,
                    );
                }
                Task::none()
            }
            Message::Timeline(message) => {
                let TreeState::Open(workspace) = &mut self.tree else {
                    return Task::none();
                };
                let before = workspace.timeline.settings().clone();
                let task = workspace
                    .timeline
                    .update(
                        message,
                        &workspace.document,
                        workspace.view.name_index(),
                        &self.localizer,
                    )
                    .map(Message::Timeline);
                if *workspace.timeline.settings() == before {
                    task
                } else {
                    Task::batch([task, workspace.save_view_settings()])
                }
            }
            Message::PointerPressed => match self.tree_page_workspace() {
                Some(workspace) => workspace.view.pointer_pressed().map(Message::Tree),
                None => Task::none(),
            },
            Message::TreeSettingsSaved { tree, result } => {
                let current =
                    matches!(&self.tree, TreeState::Open(workspace) if workspace.id == tree);
                if let Err(error) = result
                    && current
                {
                    self.notify_error(msg::NOTIFY_TREE_SETTINGS_FAILED, &error);
                }
                Task::none()
            }
            Message::LanguageSelected(language) => {
                if self.settings.language == language {
                    return Task::none();
                }
                self.settings.language = language;
                self.localizer = Localizer::new(language);
                if let TreeState::Open(workspace) = &mut self.tree {
                    let tree = workspace.document.tree();
                    workspace.view.language_changed(tree, &self.localizer);
                    workspace.timeline.language_changed(tree, &self.localizer);
                    workspace.kinship.language_changed(tree, &self.localizer);
                }
                self.save_settings()
            }
            Message::ThemeSelected(preference) => {
                self.settings.theme = Some(preference);
                self.refresh_theme();
                self.save_settings()
            }
            Message::MarriedNameToggled(shown) => {
                let display = CardDisplay {
                    married_name: shown,
                    ..self.settings.card_display
                };
                self.set_card_display(display)
            }
            Message::HideAliveToggled(hidden) => {
                let display = CardDisplay {
                    hide_alive_when_too_old: hidden,
                    ..self.settings.card_display
                };
                self.set_card_display(display)
            }
            Message::AllFirstNamesToggled(shown) => {
                let display = CardDisplay {
                    all_first_names: shown,
                    ..self.settings.card_display
                };
                self.set_card_display(display)
            }
            Message::LongNamesSelected(long_names) => {
                let display = CardDisplay {
                    long_names,
                    ..self.settings.card_display
                };
                self.set_card_display(display)
            }
            Message::NameOrderSelected(name_order) => {
                let display = CardDisplay {
                    name_order,
                    ..self.settings.card_display
                };
                self.set_card_display(display)
            }
            Message::UndoHistorySizeChanged(draft) => {
                let draft: String = draft.chars().filter(char::is_ascii_digit).take(4).collect();
                let valid = draft
                    .parse::<usize>()
                    .ok()
                    .filter(|size| Settings::UNDO_HISTORY_SIZE_RANGE.contains(size));
                self.undo_history_size_draft = draft;
                match valid {
                    Some(size) if size != self.settings.undo_history_size() => {
                        self.settings.set_undo_history_size(size);
                        if let TreeState::Open(workspace) = &mut self.tree {
                            workspace.document.set_history_capacity(size);
                        }
                        self.save_settings()
                    }
                    _ => Task::none(),
                }
            }
            Message::ParentAgeChanged { oldest, draft } => {
                let draft: String = draft.chars().filter(char::is_ascii_digit).take(3).collect();
                if oldest {
                    self.parent_age_drafts.1 = draft;
                } else {
                    self.parent_age_drafts.0 = draft;
                }
                match self.typed_parent_ages() {
                    Ok(ages) if ages != self.settings.parent_ages => {
                        self.settings.parent_ages = ages;
                        self.warning_checks_changed();
                        self.save_settings()
                    }
                    _ => Task::none(),
                }
            }
            Message::WarningToggled(kind, on) => {
                if self.settings.warning_kinds.contains(kind) == on {
                    return Task::none();
                }
                self.settings.warning_kinds.set(kind, on);
                self.warning_checks_changed();
                self.save_settings()
            }
            Message::AllWarningsToggled(on) => {
                let kinds = if on {
                    WarningKinds::ALL
                } else {
                    WarningKinds::NONE
                };
                if self.settings.warning_kinds == kinds {
                    return Task::none();
                }
                self.settings.warning_kinds = kinds;
                self.warning_checks_changed();
                self.save_settings()
            }
            Message::SettingsSaved(result) => {
                if let Err(error) = result {
                    self.notify_error(msg::NOTIFY_SETTINGS_FAILED, &error);
                }
                Task::none()
            }
            Message::CheckForUpdatesToggled(check) => {
                self.settings.check_for_updates = check;
                self.save_settings()
            }
            Message::StrictCompletionToggled(strict) => {
                if self.settings.strict_completion == strict {
                    return Task::none();
                }
                self.settings.strict_completion = strict;
                self.completeness_checks_changed();
                self.save_settings()
            }
            Message::UpdateChecked(result) => {
                match result {
                    // Turned off while the check was running.
                    _ if !self.settings.check_for_updates => {}
                    Ok(Some(version)) => {
                        tracing::info!(%version, "a newer version is available");
                        self.update = Some(version);
                    }
                    Ok(None) => tracing::info!("no newer version to announce"),
                    Err(error) => tracing::warn!(%error, "the update check failed"),
                }
                Task::none()
            }
            Message::ManualUpdateChecked(result) => {
                self.checking_updates = false;
                match result {
                    Ok(Some(version)) => {
                        tracing::info!(%version, "a newer version is available");
                        self.update = Some(version);
                    }
                    Ok(None) => {
                        let text = self.localizer.format(
                            msg::NOTIFY_UP_TO_DATE,
                            &[("version", geneiced_update::CURRENT.into())],
                        );
                        self.notify(ToastKind::Info, text);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the update check failed");
                        self.notify(
                            ToastKind::Error,
                            self.localizer.text(msg::NOTIFY_UPDATE_CHECK_FAILED),
                        );
                    }
                }
                Task::none()
            }
            Message::DownloadUpdate => {
                if let Some(version) = self.update.take() {
                    self.open_page(&GENEICED.release_page(&version));
                }
                Task::none()
            }
            Message::SkipUpdate => {
                let (Some(version), Ok(library)) = (self.update.take(), &self.library) else {
                    return Task::none();
                };
                let library = library.clone();
                Task::perform(
                    background::run(move || library.set_skipped_version(&version.to_string())),
                    |result| Message::SkippedVersionSaved(result.map_err(Arc::new)),
                )
            }
            Message::DismissUpdate => {
                self.update = None;
                Task::none()
            }
            Message::SkippedVersionSaved(result) => {
                if let Err(error) = result {
                    self.notify_error(msg::NOTIFY_SKIP_FAILED, &error);
                }
                Task::none()
            }
            Message::ShowAbout => {
                self.menu = None;
                self.dialog = Some(Dialog::About(About::new()));
                Task::none()
            }
            Message::OpenPage(url) => {
                self.open_page(&url);
                Task::none()
            }
            Message::OpenThirdPartyLicences => {
                let Some(Dialog::About(about)) = &self.dialog else {
                    return Task::none();
                };
                if let Some(path) = about.licences()
                    && let Err(error) = crate::opener::open(path)
                {
                    tracing::error!(path = %path.display(), %error, "cannot open the third-party licences");
                    self.notify(
                        ToastKind::Error,
                        self.localizer.text(msg::NOTIFY_LICENCES_NOT_OPENED),
                    );
                }
                Task::none()
            }
            Message::Shortcut(shortcut) => self.shortcut(shortcut),
            Message::DismissToast(id) => {
                self.toasts.dismiss(id);
                Task::none()
            }
            Message::Tick(now) => {
                self.toasts.expire(now);
                Task::none()
            }
            Message::CloseRequested => self.close(),
            Message::ReadyToClose(result) => {
                if let Err(error) = result
                    && !self.close_warned
                {
                    // Warn once; closing again quits anyway.
                    self.close_warned = true;
                    if let TreeState::Open(workspace) = &mut self.tree {
                        workspace.saved(None, false);
                    }
                    self.notify_error(msg::NOTIFY_SAVE_FAILED, &error);
                    return Task::none();
                }
                // Stops the autosave worker once it wrote everything.
                self.tree = TreeState::Closed { has_trees: true };
                iced::exit()
            }
        }
    }

    fn update_new_tree(&mut self, message: new_tree::Message) -> Task<Message> {
        let Some(Dialog::NewTree(form)) = &mut self.dialog else {
            return Task::none();
        };
        match form.update(message) {
            new_tree::Action::None => Task::none(),
            new_tree::Action::Cancel => {
                self.dialog = None;
                Task::none()
            }
            new_tree::Action::Create { name, root } => {
                let Ok(library) = &self.library else {
                    return Task::none();
                };
                let library = library.clone();
                Task::perform(
                    background::run(move || library.create_tree(&name, *root)),
                    |result| Message::TreeOpened {
                        opening: Opening::Created,
                        result: Handoff::new(result),
                    },
                )
            }
        }
    }

    fn update_import(&mut self, message: import_dialog::Message) -> Task<Message> {
        match message {
            import_dialog::Message::OpenReport(path) => {
                if let Err(error) = crate::opener::open(&path) {
                    tracing::error!(path = %path.display(), %error, "cannot open the import report");
                    let text = self.localizer.format(
                        msg::NOTIFY_REPORT_NOT_OPENED,
                        &[("path", path.display().to_string().into())],
                    );
                    self.notify(ToastKind::Error, text);
                }
                Task::none()
            }
            import_dialog::Message::CloseSummary => {
                if matches!(self.dialog, Some(Dialog::ImportSummary(_))) {
                    self.dialog = None;
                }
                Task::none()
            }
            message => {
                let (task, notices, request) = self.import.update(message, &self.localizer);
                self.show_notices(notices);
                let task = task.map(Message::Import);
                let Some(request) = request else {
                    return task;
                };
                let Ok(library) = &self.library else {
                    tracing::error!(file = %request.file.display(), "no library to import into");
                    self.import.finished(false);
                    return task;
                };
                let import =
                    import_dialog::run(library.clone(), request, self.localizer.language());
                Task::batch([
                    task,
                    Task::perform(import, |result| Message::Imported(Handoff::new(result))),
                ])
            }
        }
    }

    /// Opens the tree an import created and shows the summary, or says why
    /// the import failed.
    fn imported(&mut self, result: Result<ImportOutcome, ImportError>) -> Task<Message> {
        self.import.finished(result.is_ok());
        match result {
            Ok(ImportOutcome { imported, left_out }) => {
                let summary = ImportSummary::new(
                    &imported.opened.tree,
                    imported.pictures,
                    left_out,
                    imported.report,
                );
                let task = self.tree_opened(Opening::Existing, Ok(imported.opened));
                self.dialog = Some(Dialog::ImportSummary(summary));
                task
            }
            Err(error) => {
                tracing::error!(%error, "import failed");
                let text = self.localizer.format(
                    msg::NOTIFY_IMPORT_FAILED,
                    &[("error", errors::import(&self.localizer, &error).into())],
                );
                self.notify(ToastKind::Error, text);
                Task::none()
            }
        }
    }

    fn update_change_root(&mut self, message: change_root::Message) -> Task<Message> {
        let (Some(Dialog::ChangeRoot(dialog)), TreeState::Open(workspace)) =
            (&mut self.dialog, &self.tree)
        else {
            return Task::none();
        };
        let tree = workspace.document.tree();
        let view = &workspace.view;
        let candidate = |person| person != tree.root() && !view.is_outside(person);
        let action = dialog.update(message, tree, view.name_index(), candidate, &self.localizer);
        match action {
            change_root::Action::None => Task::none(),
            change_root::Action::Change(person) => self.change_root(person),
            change_root::Action::ShowPerson(person) => {
                self.dialog = None;
                self.show_person(person)
            }
            change_root::Action::Close => {
                self.dialog = None;
                Task::none()
            }
        }
    }

    /// Makes `person` the root person of the open tree, then shows them,
    /// selected, in the family tree, under the summary of the change.
    fn change_root(&mut self, person: PersonId) -> Task<Message> {
        let TreeState::Open(workspace) = &mut self.tree else {
            return Task::none();
        };
        match workspace.document.change_root(person) {
            Ok((applied, left)) => {
                let save = workspace.persist(&applied);
                let tree = workspace.document.tree();
                workspace
                    .view
                    .tree_changed(tree, &applied.operations, &self.localizer);
                if let Some(Dialog::ChangeRoot(dialog)) = &mut self.dialog {
                    dialog.done(tree, left);
                }
                let shown = self.handle(Message::Navigate(Page::FamilyTree));
                Task::batch([save, shown])
            }
            Err(error) => {
                if let Some(Dialog::ChangeRoot(dialog)) = &mut self.dialog {
                    dialog.failed(errors::edit(&self.localizer, &error));
                }
                Task::none()
            }
        }
    }

    /// Shows a person from another page: in the family tree, or in their
    /// section for an outside person.
    fn show_person(&mut self, person: PersonId) -> Task<Message> {
        let outside = match &self.tree {
            TreeState::Open(workspace) => workspace.view.is_outside(person),
            _ => false,
        };
        let (page, message) = if outside {
            (
                Page::OutsidePersons,
                tree_page::Message::ShowOutside(person),
            )
        } else {
            (Page::FamilyTree, tree_page::Message::Select(person))
        };
        let shown = self.handle(Message::Navigate(page));
        Task::batch([shown, self.handle(Message::Tree(message))])
    }

    fn tree_opened(
        &mut self,
        opening: Opening,
        result: Result<OpenedTree, StorageError>,
    ) -> Task<Message> {
        match result {
            Ok(opened) => {
                let name = opened.tree.name().to_owned();
                let export = ExportView::new(opened.pictures_dir.clone());
                let view = TreeView::new(
                    &opened.tree,
                    opened.settings.tree_view,
                    opened.pictures_dir,
                    self.settings.warning_checks(clock::current_day()),
                    self.settings.completeness_checks(),
                    self.settings.card_display,
                );
                let mut timeline_settings = opened.settings.timeline;
                // Identifiers of removed custom types may be reused by now.
                let pruned = timeline_settings.retain_existing(&opened.tree);
                let workspace = Workspace {
                    id: opened.id,
                    document: Document::new(opened.tree, self.settings.undo_history_size()),
                    view,
                    timeline: TimelineView::new(timeline_settings),
                    statistics: StatisticsView::default(),
                    kinship: KinshipView::default(),
                    notes: NotesView::default(),
                    export,
                    autosaver: opened.autosaver,
                    next_save: 0,
                    failed_save: None,
                };
                let save = if pruned {
                    workspace.save_view_settings()
                } else {
                    Task::none()
                };
                self.tree = TreeState::Open(Box::new(workspace));
                self.close_warned = false;
                self.page = Page::FamilyTree;
                let notice = match opening {
                    Opening::Existing => None,
                    Opening::Created => {
                        self.dialog = None;
                        Some(msg::NOTIFY_TREE_CREATED)
                    }
                    Opening::Copy => Some(msg::NOTIFY_COPY_SAVED),
                };
                if let Some(notice) = notice {
                    let text = self.localizer.format(notice, &[("name", name.into())]);
                    self.notify(ToastKind::Info, text);
                }
                let recent = match &self.library {
                    Ok(library) => list_recent(library.clone()),
                    Err(_) => Task::none(),
                };
                Task::batch([save, recent])
            }
            Err(error) => {
                let error = Arc::new(error);
                if opening == Opening::Created {
                    if let Some(Dialog::NewTree(form)) = &mut self.dialog {
                        form.creation_failed();
                    }
                    self.notify_error(msg::NOTIFY_CREATE_FAILED, &error);
                    Task::none()
                } else {
                    self.notify_error(msg::NOTIFY_OPEN_FAILED, &error);
                    if matches!(self.tree, TreeState::Loading) {
                        self.tree = TreeState::Closed { has_trees: false };
                    }
                    match &self.library {
                        Ok(library) => list_trees(library.clone()),
                        Err(_) => Task::none(),
                    }
                }
            }
        }
    }

    /// Saves the edits made on the family tree page, shows its notices and
    /// runs its task.
    fn tree_outcome(&mut self, outcome: tree_page::Outcome) -> Task<Message> {
        if let Some(section) = outcome.section {
            self.page = match section {
                tree_page::Section::Tree => Page::FamilyTree,
                tree_page::Section::Outside => Page::OutsidePersons,
            };
        }
        let mut tasks = vec![outcome.task.map(Message::Tree)];
        if let TreeState::Open(workspace) = &mut self.tree {
            for applied in &outcome.applied {
                tasks.push(workspace.persist(applied));
            }
        }
        self.show_notices(outcome.notices);
        Task::batch(tasks)
    }

    /// Saves the changes of the notes page, shows its notices and runs its
    /// task.
    fn notes_outcome(&mut self, outcome: notes_page::Outcome) -> Task<Message> {
        let mut tasks = vec![outcome.task.map(Message::Notes)];
        if let TreeState::Open(workspace) = &mut self.tree {
            for applied in &outcome.applied {
                tasks.push(workspace.persist(applied));
            }
        }
        self.show_notices(outcome.notices);
        Task::batch(tasks)
    }

    /// Saves the note being edited and closes its dialog.
    fn close_note(&mut self) -> Task<Message> {
        let TreeState::Open(workspace) = &mut self.tree else {
            return Task::none();
        };
        let outcome = workspace.notes.close_editor(
            &mut workspace.document,
            &self.localizer,
            clock::current_time(),
        );
        self.notes_outcome(outcome)
    }

    fn show_notices(&mut self, notices: Vec<Notice>) {
        for notice in notices {
            match notice {
                Notice::Info(text) => self.notify(ToastKind::Info, text),
                Notice::Error(text) => self.notify(ToastKind::Error, text),
            }
        }
    }

    /// Closes the dialog (Escape, its ×, a click outside it), unless it is
    /// copying the tree, which cannot be stopped.
    fn close_dialog(&mut self) {
        if !matches!(&self.dialog, Some(Dialog::SaveAs(form)) if form.is_busy()) {
            self.dialog = None;
        }
    }

    fn shortcut(&mut self, shortcut: Shortcut) -> Task<Message> {
        match shortcut {
            Shortcut::Escape => {
                if self.menu.is_some() {
                    return self.open_menu(None);
                }
                let results_closed = match &mut self.dialog {
                    Some(Dialog::ChangeRoot(dialog)) => dialog.escape(),
                    Some(Dialog::Import) => self.import.escape(),
                    _ => false,
                };
                if results_closed {
                    return Task::none();
                }
                if self.dialog.is_some() {
                    self.close_dialog();
                    return Task::none();
                }
                let (closed, outcome) = match &mut self.tree {
                    TreeState::Open(workspace) => match self.page {
                        Page::FamilyTree | Page::OutsidePersons => {
                            let (closed, outcome) = workspace
                                .view
                                .escape(&mut workspace.document, &self.localizer);
                            (closed, Some(outcome))
                        }
                        Page::Timeline => (workspace.timeline.escape(), None),
                        Page::Relationship => (workspace.kinship.escape(), None),
                        Page::Statistics => (false, None),
                        Page::Notes if workspace.notes.has_editor() => {
                            return self.close_note();
                        }
                        Page::Notes => (workspace.notes.escape(), None),
                    },
                    TreeState::Loading | TreeState::Closed { .. } => (false, None),
                };
                // The converter closes once the page has nothing left open.
                if !closed {
                    self.converter = None;
                }
                outcome.map_or_else(Task::none, |outcome| self.tree_outcome(outcome))
            }
            Shortcut::AddParent => match self.tree_page_workspace() {
                Some(workspace) if !workspace.view.has_dialog() => {
                    let person = workspace.view.selected_person();
                    self.update(Message::Tree(tree_page::Message::AddParent(person)))
                }
                _ => Task::none(),
            },
            Shortcut::Arrow {
                direction,
                captured,
            } => {
                match &mut self.dialog {
                    Some(Dialog::ChangeRoot(dialog)) => {
                        dialog.move_highlight(direction);
                        return Task::none();
                    }
                    Some(Dialog::Import) => {
                        self.import.move_highlight(direction);
                        return Task::none();
                    }
                    _ => {}
                }
                let localizer = &self.localizer;
                let workspace = match &mut self.tree {
                    TreeState::Open(workspace) if self.dialog.is_none() && self.menu.is_none() => {
                        workspace
                    }
                    _ => return Task::none(),
                };
                if self.page == Page::Timeline {
                    if workspace.timeline.move_highlight(direction) {
                        return Task::none();
                    }
                    if !captured {
                        workspace
                            .timeline
                            .step(direction, workspace.document.tree(), localizer);
                    }
                    return Task::none();
                }
                if self.page == Page::Relationship {
                    workspace.kinship.move_highlight(direction);
                    return Task::none();
                }
                if !self.page.shows_tree_view() {
                    return Task::none();
                }
                if !workspace
                    .view
                    .move_highlight(direction, workspace.document.tree())
                    && !captured
                    && self.page == Page::FamilyTree
                {
                    workspace
                        .view
                        .step(direction, workspace.document.tree(), localizer);
                }
                Task::none()
            }
            Shortcut::FocusNext | Shortcut::FocusPrevious => {
                // The field being left is saved first.
                let saved = match &mut self.tree {
                    TreeState::Open(workspace) if self.page.shows_tree_view() => {
                        let outcome = workspace
                            .view
                            .commit_pending(&mut workspace.document, &self.localizer);
                        self.tree_outcome(outcome)
                    }
                    _ => Task::none(),
                };
                let focus = if shortcut == Shortcut::FocusNext {
                    widget::operation::focus_next()
                } else {
                    widget::operation::focus_previous()
                };
                Task::batch([saved, focus])
            }
            Shortcut::Save => match &self.tree {
                TreeState::Open(workspace) => {
                    let tree = workspace.id.clone();
                    Task::perform(workspace.autosaver.flush(), move |result| {
                        Message::Flushed {
                            tree: tree.clone(),
                            result: result.map_err(Arc::new),
                        }
                    })
                }
                _ => Task::none(),
            },
            Shortcut::Undo | Shortcut::Redo => {
                if self.dialog.is_some() {
                    return Task::none();
                }
                let TreeState::Open(workspace) = &mut self.tree else {
                    return Task::none();
                };
                let undo = shortcut == Shortcut::Undo;
                let nothing = if undo {
                    msg::NOTIFY_NOTHING_TO_UNDO
                } else {
                    msg::NOTIFY_NOTHING_TO_REDO
                };
                // The typing in the field being typed is the newest part of
                // the history: it becomes one action when the field is saved.
                // While a note is open, only its typing is undone.
                if self.page == Page::Notes
                    && let Some(stepped) = workspace.notes.step_typing(!undo)
                {
                    if !stepped {
                        self.notify(ToastKind::Info, self.localizer.text(nothing));
                    }
                    return Task::none();
                }
                if self.page.shows_tree_view() {
                    let (step, task) = workspace.view.step_typing(!undo, &workspace.document);
                    match step {
                        TypingStep::Done(_) => return task.map(Message::Tree),
                        TypingStep::Exhausted => {
                            self.notify(ToastKind::Info, self.localizer.text(nothing));
                            return Task::none();
                        }
                        TypingStep::Tree => {}
                    }
                }
                if workspace.view.has_dialog() {
                    return Task::none();
                }
                let result = if undo {
                    workspace.document.undo()
                } else {
                    workspace.document.redo()
                };
                match result {
                    Ok(Some(applied)) => {
                        let task = workspace.persist(&applied);
                        workspace.view.tree_changed(
                            workspace.document.tree(),
                            &applied.operations,
                            &self.localizer,
                        );
                        let action = self.localizer.command(applied.kind);
                        let id = if undo {
                            msg::NOTIFY_UNDO
                        } else {
                            msg::NOTIFY_REDO
                        };
                        let text = self.localizer.format(id, &[("action", action.into())]);
                        self.notify(ToastKind::Info, text);
                        task
                    }
                    Ok(None) => {
                        self.notify(ToastKind::Info, self.localizer.text(nothing));
                        Task::none()
                    }
                    Err(error) => {
                        tracing::error!(%error, "undo or redo failed");
                        self.notify(
                            ToastKind::Error,
                            self.localizer.text(msg::NOTIFY_EDIT_FAILED),
                        );
                        Task::none()
                    }
                }
            }
        }
    }

    /// Opens `menu`, or closes the open one, with no submenu open. The File
    /// menu lists the recent trees again, the Edit menu asks what it can
    /// cut, copy and paste.
    fn open_menu(&mut self, menu: Option<Menu>) -> Task<Message> {
        self.menu = menu;
        self.submenu = None;
        match (menu, &self.library) {
            (Some(Menu::File), Ok(library)) => list_recent(library.clone()),
            (Some(Menu::Edit), _) => {
                self.clipboard.targets = Targets::default();
                self.ask_clipboard(clipboard::Task::Targets);
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// Hands a task to the clipboard scope, which does it on the next event.
    fn ask_clipboard(&mut self, task: clipboard::Task) {
        self.clipboard.serial += 1;
        self.clipboard.request = Some(clipboard::Request {
            serial: self.clipboard.serial,
            task,
        });
    }

    fn menu_action(&mut self, action: menu::Action) -> Task<Message> {
        use menu::Action;
        match action {
            Action::Save => return self.shortcut(Shortcut::Save),
            Action::Undo => return self.shortcut(Shortcut::Undo),
            Action::Redo => return self.shortcut(Shortcut::Redo),
            // The field being typed keeps its focus and its selection.
            Action::Cut => {
                self.ask_clipboard(clipboard::Task::Run(clipboard::Action::Cut));
                return Task::none();
            }
            Action::Copy => {
                self.ask_clipboard(clipboard::Task::Run(clipboard::Action::Copy));
                return Task::none();
            }
            Action::Paste => {
                self.ask_clipboard(clipboard::Task::Run(clipboard::Action::Paste));
                return Task::none();
            }
            Action::Quit => return self.close(),
            // Saves the field being typed itself.
            Action::ChangeRoot => return self.handle(Message::ShowChangeRoot),
            Action::CheckForUpdates => return self.check_for_updates_now(),
            Action::NewTree
            | Action::Open
            | Action::OpenRecent(_)
            | Action::SaveAs
            | Action::Export
            | Action::Import
            | Action::Settings
            | Action::Find
            | Action::Converter(_)
            | Action::About => {}
        }
        // The other actions leave the field being typed: it is saved first,
        // and loses the focus that the menu bar left it, so that the keys go
        // to what the action shows (or to nothing).
        let saved = self.commit_typing();
        let task = match action {
            Action::NewTree => self.handle(Message::ShowNewTree),
            Action::Open => self.handle(Message::ShowOpenTree),
            Action::OpenRecent(id) => self.handle(Message::OpenTree(id)),
            Action::SaveAs => self.show_save_as(),
            Action::Export => {
                if self.tree_ready() {
                    self.dialog = Some(Dialog::Export);
                }
                Task::none()
            }
            Action::Import => {
                if self.library.is_ok() {
                    self.dialog = Some(Dialog::Import);
                }
                Task::none()
            }
            Action::Settings => {
                self.dialog = Some(Dialog::Settings);
                Task::none()
            }
            Action::Find => self.find(),
            Action::Converter(calendar) => {
                // Choosing the converter shown closes it; the other replaces it.
                if self.converter.as_ref().map(Converter::calendar) == Some(calendar) {
                    self.converter = None;
                    return Task::none();
                }
                let converter = self.converter.insert(Converter::new(calendar));
                converter
                    .first_input()
                    .map_or_else(Task::none, widget::operation::focus)
            }
            Action::About => self.handle(Message::ShowAbout),
            Action::Save
            | Action::Undo
            | Action::Redo
            | Action::Cut
            | Action::Copy
            | Action::Paste
            | Action::Quit
            | Action::ChangeRoot
            | Action::CheckForUpdates => Task::none(),
        };
        Task::batch([saved, widget::operation::focus(NO_FOCUS).chain(task)])
    }

    /// Saves the field being typed on the family tree page, or the note
    /// being edited, before an action that leaves it or shows something
    /// over it.
    fn commit_typing(&mut self) -> Task<Message> {
        match &mut self.tree {
            TreeState::Open(workspace) if self.page.shows_tree_view() => {
                let outcome = workspace
                    .view
                    .commit_pending(&mut workspace.document, &self.localizer);
                self.tree_outcome(outcome)
            }
            TreeState::Open(workspace) if self.page == Page::Notes => {
                let outcome = workspace.notes.commit(
                    &mut workspace.document,
                    &self.localizer,
                    clock::current_time(),
                );
                self.notes_outcome(outcome)
            }
            _ => Task::none(),
        }
    }

    /// Puts the cursor in the search of the outside persons in their
    /// section, else in the search of the family tree, shown first.
    fn find(&mut self) -> Task<Message> {
        if !self.tree_ready() {
            return Task::none();
        }
        if self.page == Page::OutsidePersons {
            return widget::operation::focus(tree_page::OUTSIDE_SEARCH_INPUT);
        }
        let shown = if self.page == Page::FamilyTree {
            Task::none()
        } else {
            self.handle(Message::Navigate(Page::FamilyTree))
        };
        Task::batch([shown, widget::operation::focus(tree_page::SEARCH_INPUT)])
    }

    fn show_save_as(&mut self) -> Task<Message> {
        if !self.tree_ready() {
            return Task::none();
        }
        let Some(workspace) = self.workspace() else {
            return Task::none();
        };
        let form = save_as::Form::new(&self.localizer, workspace.document.tree().name());
        self.dialog = Some(Dialog::SaveAs(form));
        widget::operation::focus(save_as::NAME_INPUT)
            .chain(widget::operation::select_all(save_as::NAME_INPUT))
    }

    fn update_save_as(&mut self, message: save_as::Message) -> Task<Message> {
        let Some(Dialog::SaveAs(form)) = &mut self.dialog else {
            return Task::none();
        };
        match form.update(message) {
            save_as::Action::None => Task::none(),
            save_as::Action::Cancel => {
                self.dialog = None;
                Task::none()
            }
            save_as::Action::Save(name) => {
                let (TreeState::Open(workspace), Ok(library)) = (&self.tree, &self.library) else {
                    return Task::none();
                };
                // Every change is written first, then the file is copied.
                let library = library.clone();
                let source = workspace.id.clone();
                Task::perform(workspace.autosaver.flush(), |result| result).then(move |flushed| {
                    let name = name.clone();
                    match flushed {
                        Ok(()) => {
                            let library = library.clone();
                            let source = source.clone();
                            let copied = name.clone();
                            Task::perform(
                                background::run(move || library.copy_tree(&source, &copied)),
                                move |result| Message::TreeCopied {
                                    name: name.clone(),
                                    result: result.map_err(Arc::new),
                                },
                            )
                        }
                        Err(error) => Task::done(Message::TreeCopied {
                            name,
                            result: Err(Arc::new(error)),
                        }),
                    }
                })
            }
        }
    }

    /// Checks for a newer version at once, whatever the settings, and says
    /// what it found.
    fn check_for_updates_now(&mut self) -> Task<Message> {
        let Ok(library) = self.library.as_ref().map(Library::clone) else {
            return Task::none();
        };
        if self.checking_updates {
            return Task::none();
        }
        self.checking_updates = true;
        self.notify(
            ToastKind::Info,
            self.localizer.text(msg::NOTIFY_UPDATE_CHECKING),
        );
        check_for_update(library, true)
    }

    /// Writes every change, then quits. Closing the window and the Quit
    /// entry of the File menu both end here.
    fn close(&mut self) -> Task<Message> {
        let saved = self.commit_typing();
        let closed = match &self.tree {
            TreeState::Open(workspace) => Task::perform(workspace.autosaver.flush(), |result| {
                Message::ReadyToClose(result.map_err(Arc::new))
            }),
            _ => Task::done(Message::ReadyToClose(Ok(()))),
        };
        saved.chain(closed)
    }

    /// The open tree, when its family tree page is shown without a dialog
    /// or menu over it.
    fn tree_page_workspace(&mut self) -> Option<&mut Workspace> {
        if self.page != Page::FamilyTree || self.dialog.is_some() || self.menu.is_some() {
            return None;
        }
        match &mut self.tree {
            TreeState::Open(workspace) => Some(workspace),
            _ => None,
        }
    }

    /// Outcome of a background save (`save`) or of a flush (`None`).
    fn saved(&mut self, tree: &TreeId, save: Option<u64>, result: Result<(), Arc<StorageError>>) {
        let TreeState::Open(workspace) = &mut self.tree else {
            return;
        };
        if workspace.id != *tree {
            // A late result for a tree that was closed since.
            return;
        }
        workspace.saved(save, result.is_ok());
        match result {
            Ok(()) if save.is_none() => {
                self.notify(ToastKind::Info, self.localizer.text(msg::NOTIFY_SAVED));
            }
            Ok(()) => {}
            Err(error) => self.notify_error(msg::NOTIFY_SAVE_FAILED, &error),
        }
    }

    fn refresh_theme(&mut self) {
        self.theme = theme::theme(self.effective_theme());
    }

    /// Checks the data warnings of the open tree again after the kinds
    /// turned on or the parent ages changed. The statistics follow when
    /// they are shown.
    fn warning_checks_changed(&mut self) {
        if let TreeState::Open(workspace) = &mut self.tree {
            workspace.view.set_warning_checks(
                workspace.document.tree(),
                self.settings.warning_checks(clock::current_day()),
            );
        }
    }

    fn completeness_checks_changed(&mut self) {
        if let TreeState::Open(workspace) = &mut self.tree {
            workspace.view.set_completeness_checks(
                workspace.document.tree(),
                self.settings.completeness_checks(),
            );
        }
    }

    /// Changes what the cards show; the open tree's cards follow at once.
    fn set_card_display(&mut self, display: CardDisplay) -> Task<Message> {
        if display == self.settings.card_display {
            return Task::none();
        }
        self.settings.card_display = display;
        if let TreeState::Open(workspace) = &mut self.tree {
            workspace
                .view
                .set_card_display(workspace.document.tree(), &self.localizer, display);
        }
        self.save_settings()
    }

    fn save_settings(&mut self) -> Task<Message> {
        let Ok(library) = &self.library else {
            return Task::none();
        };
        let library = library.clone();
        let settings = self.settings;
        self.settings_saves.latest += 1;
        let generation = self.settings_saves.latest;
        let saved = Arc::clone(&self.settings_saves.saved);
        let job = move || {
            let mut saved = saved
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if *saved > generation {
                return Ok(());
            }
            library.save_settings(&settings)?;
            *saved = generation;
            Ok(())
        };
        Task::perform(background::run(job), |result| {
            Message::SettingsSaved(result.map_err(Arc::new))
        })
    }

    fn notify(&mut self, kind: ToastKind, text: String) {
        self.toasts.push(kind, text, Instant::now());
    }

    /// Opens a web page in the browser, or says that it could not.
    fn open_page(&mut self, url: &str) {
        if let Err(error) = crate::opener::open_url(url) {
            tracing::error!(url, %error, "cannot open the page");
            self.notify(
                ToastKind::Error,
                self.localizer.text(msg::NOTIFY_PAGE_NOT_OPENED),
            );
        }
    }

    fn notify_error(&mut self, id: MessageId, error: &StorageError) {
        let error = errors::describe(&self.localizer, error);
        let text = self.localizer.format(id, &[("error", Arg::from(error))]);
        self.notify(ToastKind::Error, text);
    }
}

/// Environment variable that overrides the library location, for example to
/// keep a separate library for testing.
const LIBRARY_ENV: &str = "GENEICED_LIBRARY";

pub fn library_root() -> Result<std::path::PathBuf, StorageError> {
    match std::env::var_os(LIBRARY_ENV) {
        Some(path) if !path.is_empty() => Ok(path.into()),
        _ => Library::default_root(),
    }
}

/// The language of the operating system, English when it is not supported.
pub fn system_language() -> Language {
    sys_locale::get_locale()
        .map(|locale| Language::from_locale(&locale))
        .unwrap_or_default()
}

fn on_event(event: iced::Event, status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            shortcut(&key, modifiers, status == event::Status::Captured).map(Message::Shortcut)
        }
        // Whether captured or not: a press may move the focus out of a field.
        iced::Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::PointerPressed),
        _ => None,
    }
}

fn open_tree(library: Library, id: TreeId, opening: Opening) -> Task<Message> {
    Task::perform(
        background::run(move || library.open_tree(&id)),
        move |result| Message::TreeOpened {
            opening,
            result: Handoff::new(result),
        },
    )
}

/// Asks GitHub for the latest release in the background, and keeps it if
/// it is newer than the running version and, unless the check was asked
/// (`manual`), than the version skipped.
fn check_for_update(library: Library, manual: bool) -> Task<Message> {
    let check = move || {
        let skipped = if manual {
            None
        } else {
            match library.skipped_version() {
                Ok(skipped) => skipped.and_then(|text| Version::parse(&text).ok()),
                Err(error) => {
                    tracing::warn!(%error, "cannot read the skipped version");
                    None
                }
            }
        };
        let latest = Checker::new(GENEICED).latest_release()?;
        let current = geneiced_update::current_version();
        Ok(latest
            .filter(|latest| geneiced_update::is_announced(latest, &current, skipped.as_ref())))
    };
    Task::perform(background::run(check), move |result| {
        let result = result.map_err(Arc::new);
        if manual {
            Message::ManualUpdateChecked(result)
        } else {
            Message::UpdateChecked(result)
        }
    })
}

fn list_recent(library: Library) -> Task<Message> {
    Task::perform(background::run(move || library.recent_trees()), |result| {
        Message::RecentTreesListed(result.map_err(Arc::new))
    })
}

fn list_trees(library: Library) -> Task<Message> {
    Task::perform(background::run(move || library.trees()), |result| {
        Message::TreesListed(result.map_err(Arc::new))
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use geneiced_core::families::parent_link_operations;
    use geneiced_core::{
        Change, Command, CommandKind, Date, Event, EventKind, EventRef, Operation, ParentSlot,
        PartialDate, Participants, Person, PersonId, Sex,
    };
    use iced_test::core::renderer::Headless;
    use iced_test::runtime::{UserInterface, user_interface};
    use iced_test::simulator;

    use super::*;
    use crate::view::view;

    fn start(dir: &Path) -> (App, Library) {
        let library = Library::open(dir.join("library")).unwrap();
        let (app, _) = App::start(Ok(library.clone()), Settings::new(Language::English));
        (app, library)
    }

    /// Clicks the widget showing `label` and returns the produced messages.
    /// The window is tall enough for a whole dialog, as only what is in view
    /// can be clicked.
    fn click(app: &App, label: &str) -> Vec<Message> {
        let mut ui =
            iced_test::Simulator::with_size(iced::Settings::default(), (1024.0, 2000.0), view(app));
        if let Err(error) = ui.click(label) {
            panic!("cannot click {label:?}: {error}");
        }
        ui.into_messages().collect()
    }

    fn shows(app: &App, label: &str) -> bool {
        simulator(view(app)).find(label).is_ok()
    }

    /// Clicks the close button (×) of the dialog and returns the produced
    /// messages.
    fn click_cross(app: &App) -> Vec<Message> {
        let mut ui = simulator(view(app));
        if let Err(error) = ui.click(iced_test::selector::id(crate::modal::CLOSE_BUTTON)) {
            panic!("cannot click the close button: {error}");
        }
        ui.into_messages().collect()
    }

    /// Presses and releases the left button at `position` and returns the
    /// produced messages.
    fn press_at(app: &App, position: iced::Point) -> Vec<Message> {
        let mut ui = simulator(view(app));
        ui.point_at(position);
        ui.simulate([
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);
        ui.into_messages().collect()
    }

    fn open_new_tree(app: &mut App, library: &Library) {
        let root = Person {
            first_names: vec!["Aube".into()],
            last_name: "Valbrume".into(),
            sex: Sex::Female,
            ..Person::new(PersonId::from_raw(1))
        };
        let opened = library.create_tree("Valbrume", root).unwrap();
        let _ = app.update(Message::TreeOpened {
            opening: Opening::Created,
            result: Handoff::new(Ok(opened)),
        });
    }

    /// Lets the clipboard scope answer its request, as the next frame does.
    fn settle(app: &mut App) {
        let messages: Vec<Message> = {
            let mut ui = simulator(view(app));
            ui.simulate([iced::Event::Window(window::Event::RedrawRequested(
                Instant::now(),
            ))]);
            ui.into_messages().collect()
        };
        for message in messages {
            let _ = app.update(message);
        }
    }

    /// The window of the application, whose widgets keep their state from a
    /// frame to the next.
    struct Window {
        cache: user_interface::Cache,
        renderer: iced::Renderer,
    }

    impl Window {
        fn new() -> Self {
            let renderer =
                <iced::Renderer as Headless>::new(iced::Font::DEFAULT, 16.0.into(), None);
            Self {
                cache: user_interface::Cache::default(),
                renderer: iced::futures::executor::block_on(renderer).unwrap(),
            }
        }

        /// Shows the next frame and handles the messages it produces.
        fn redraw(&mut self, app: &mut App) {
            let mut messages = Vec::new();
            let mut ui = UserInterface::build(
                view(app),
                iced::Size::new(1024.0, 768.0),
                std::mem::take(&mut self.cache),
                &mut self.renderer,
            );
            let _ = ui.update(
                &[iced::Event::Window(window::Event::RedrawRequested(
                    Instant::now(),
                ))],
                mouse::Cursor::Unavailable,
                &mut self.renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            self.cache = ui.into_cache();
            for message in messages {
                let _ = app.update(message);
            }
        }
    }

    /// Opens `menu` as a click on its button does.
    fn open_menu(app: &mut App, menu: Menu) {
        let _ = app.update(Message::ToggleMenu(menu));
        settle(app);
        assert_eq!(app.menu(), Some(menu));
    }

    #[test]
    fn first_start_offers_to_create_a_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        assert!(shows(&app, "Welcome to Geneiced"));

        let messages = click(&app, "Create a new tree");
        assert!(matches!(messages.as_slice(), [Message::ShowNewTree]));
        let _ = app.update(Message::ShowNewTree);
        assert!(matches!(app.dialog(), Some(Dialog::NewTree(_))));
        assert!(shows(&app, "Root person"));
        // The × replaces the Cancel button.
        assert!(!shows(&app, "Cancel"));

        let messages = click_cross(&app);
        for message in messages {
            let _ = app.update(message);
        }
        assert!(app.dialog().is_none());
    }

    #[test]
    fn a_created_tree_opens_on_the_family_tree_page() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        open_new_tree(&mut app, &library);

        assert_eq!(app.page(), Page::FamilyTree);
        assert_eq!(app.title(), "Valbrume — Geneiced");
        assert!(shows(&app, "Root person"));
        assert!(shows(&app, "Generations"));
        assert!(shows(&app, "The tree “Valbrume” was created."));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(library.last_tree().unwrap(), Some(workspace.id.clone()));
    }

    #[test]
    fn the_cards_of_a_tree_replacing_another_have_their_texts() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        let mut window = Window::new();
        let root_has_texts = |app: &App| {
            let workspace = app.workspace().unwrap();
            let root = workspace.document.tree().root();
            workspace.view.has_card_texts(root)
        };
        for tree in ["first", "second"] {
            open_new_tree(&mut app, &library);
            assert!(!root_has_texts(&app), "{tree}");
            window.redraw(&mut app);
            assert!(root_has_texts(&app), "{tree}");
        }
    }

    #[test]
    fn the_search_selects_a_person_of_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Tree(tree_page::Message::SearchChanged(
            "valb".into(),
        )));
        assert!(shows(&app, "Aube Valbrume"));
        assert!(shows(&app, "Birth: Unknown"));
        let messages = click(&app, "Aube Valbrume");
        assert!(matches!(
            messages.as_slice(),
            [Message::Tree(tree_page::Message::Select(_))]
        ));
        for message in messages {
            let _ = app.update(message);
        }
        assert!(!shows(&app, "Birth: Unknown"));

        let _ = app.update(Message::Tree(tree_page::Message::SearchChanged(
            "nobody".into(),
        )));
        assert!(shows(&app, "No person found."));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(!shows(&app, "No person found."));
    }

    #[test]
    fn outside_persons_have_a_page_of_their_own() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Navigate(Page::OutsidePersons));
        let _ = app.update(Message::Tree(tree_page::Message::NewOutsidePerson));
        let _ = app.update(Message::Tree(tree_page::Message::Editor(
            tree_page::EditorMessage::Input(tree_page::Field::FirstNames, "Rozenn".into()),
        )));
        let _ = app.update(Message::Tree(tree_page::Message::SaveForm));
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        let rozenn = workspace
            .document
            .tree()
            .persons()
            .find(|person| person.first_names == ["Rozenn"])
            .unwrap()
            .id;
        assert!(workspace.view.is_outside(rozenn));

        // From another page, a link to an outside person opens their card
        // in their section.
        let _ = app.update(Message::Navigate(Page::Timeline));
        let _ = app.update(Message::Kinship(kinship_page::Message::ShowPerson(rozenn)));
        assert_eq!(app.page(), Page::OutsidePersons);
        // The gallery is drawn on a canvas: the texts found are the full
        // card's.
        assert!(shows(&app, "Rozenn"));
        assert!(shows(&app, "Notes"));
        // And back to the family tree.
        let _ = app.update(Message::Navigate(Page::FamilyTree));
        assert!(!shows(&app, "Rozenn"));
    }

    #[test]
    fn the_generation_limit_is_kept_with_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Tree(tree_page::Message::GenerationsSelected(
            Some(4),
        )));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        // Saving it is covered by the storage tests; the pick list draws
        // its own label, which the simulator cannot find.
        assert_eq!(workspace.view.settings().max_generations(), Some(4));
    }

    #[test]
    fn parent_ages_accept_only_valid_pairs() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(shows(&app, "Ages of parents"));
        assert_eq!(app.parent_age_drafts(), ("14", "75"));
        let age = |app: &mut App, oldest: bool, draft: &str| {
            let _ = app.update(Message::ParentAgeChanged {
                oldest,
                draft: draft.into(),
            });
        };
        age(&mut app, true, "9x5");
        assert_eq!(app.parent_age_drafts(), ("14", "95"));
        assert_eq!(app.settings().parent_ages, ParentAges::new(14, 95).unwrap());
        age(&mut app, false, "0");
        age(&mut app, true, "150");
        assert_eq!(app.settings().parent_ages, ParentAges::new(0, 150).unwrap());
        // The settings keep the last valid pair while the typed text stays.
        age(&mut app, false, "150");
        assert_eq!(app.parent_age_drafts(), ("150", "150"));
        assert_eq!(app.settings().parent_ages, ParentAges::new(0, 150).unwrap());
        age(&mut app, false, "16");
        age(&mut app, true, "60");
        assert_eq!(app.settings().parent_ages, ParentAges::new(16, 60).unwrap());
    }

    #[test]
    fn invalid_parent_ages_are_explained() {
        const MISSING: &str = "Enter both ages. Until then, 14 and 75 stay in use.";
        const ORDER: &str = "The youngest age must be lower than the oldest. \
                             Until then, 14 and 75 stay in use.";
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(!shows(&app, MISSING) && !shows(&app, ORDER));
        for (oldest, draft, missing, order) in [
            (false, "", true, false),
            (false, "75", false, true),
            (false, "76", false, true),
            (true, "", true, false),
            (true, "75", false, true),
            (false, "14", false, false),
        ] {
            let _ = app.update(Message::ParentAgeChanged {
                oldest,
                draft: draft.into(),
            });
            assert_eq!(shows(&app, MISSING), missing, "{oldest} {draft:?}");
            assert_eq!(shows(&app, ORDER), order, "{oldest} {draft:?}");
            assert_eq!(app.settings().parent_ages, ParentAges::default());
        }
    }

    #[test]
    fn warning_kinds_are_turned_off_in_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let TreeState::Open(workspace) = &mut app.tree else {
            panic!("the tree should be open");
        };
        // The root person died before their birth.
        let root = workspace.document.tree().root();
        for (target, year) in [(EventRef::Birth, 1900), (EventRef::Death, 1850)] {
            let date = Date::On(PartialDate::year_only(year).unwrap());
            let (applied, _) = workspace
                .document
                .edit(root, Change::Date(target, date))
                .unwrap()
                .unwrap();
            workspace.view.tree_changed(
                workspace.document.tree(),
                &applied.operations,
                &app.localizer,
            );
        }
        // Whether the card is flagged, and the statistics count.
        let flagged = |app: &mut App| {
            let _ = app.update(Message::Navigate(Page::Statistics));
            let TreeState::Open(workspace) = app.tree() else {
                panic!("the tree should be open");
            };
            let statistics = workspace.statistics.statistics().unwrap();
            (
                workspace.view.has_warnings(root),
                statistics.quality.with_warnings,
            )
        };
        assert_eq!(flagged(&mut app), (true, 1));

        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(shows(&app, "Warnings"));
        assert!(shows(&app, "Parent too old at the birth of their child"));
        let messages = click(&app, "Death before birth");
        assert!(matches!(
            messages.as_slice(),
            [Message::WarningToggled(
                WarningKind::DeathBeforeBirth,
                false
            )]
        ));
        let _ = app.update(Message::WarningToggled(
            WarningKind::DeathBeforeBirth,
            false,
        ));
        assert!(
            !app.settings()
                .warning_kinds
                .contains(WarningKind::DeathBeforeBirth)
        );
        assert_eq!(flagged(&mut app), (false, 0));

        let _ = app.update(Message::WarningToggled(WarningKind::DeathBeforeBirth, true));
        assert_eq!(flagged(&mut app), (true, 1));

        // Every kind at once; a button doing nothing is disabled.
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(click(&app, "Tick all").is_empty());
        let messages = click(&app, "Untick all");
        assert!(matches!(
            messages.as_slice(),
            [Message::AllWarningsToggled(false)]
        ));
        let _ = app.update(Message::AllWarningsToggled(false));
        assert_eq!(app.settings().warning_kinds, WarningKinds::NONE);
        assert!(click(&app, "Untick all").is_empty());
        assert_eq!(flagged(&mut app), (false, 0));
        let _ = app.update(Message::AllWarningsToggled(true));
        assert_eq!(app.settings().warning_kinds, WarningKinds::ALL);
        assert_eq!(flagged(&mut app), (true, 1));
    }

    #[test]
    fn settings_change_the_language_immediately() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        open_menu(&mut app, Menu::File);
        let messages = click(&app, "Settings…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::Settings)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert_eq!(app.menu(), None);
        assert!(matches!(app.dialog(), Some(Dialog::Settings)));

        assert!(shows(&app, "Undo history size"));
        // Radio labels are drawn by the radio itself and cannot be selected
        // by the simulator: send the message the radio produces.
        let _ = app.update(Message::LanguageSelected(Language::French));
        assert!(shows(&app, "Paramètres"));
        assert_eq!(app.settings().language, Language::French);
        let messages = click_cross(&app);
        assert!(matches!(messages.as_slice(), [Message::CloseDialog]));
    }

    #[test]
    fn dialogs_close_with_their_cross_or_a_click_outside() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(matches!(app.dialog(), Some(Dialog::Settings)));
        // No button closes it at the bottom any more.
        assert!(!shows(&app, "Close"));

        // A press on the dialog keeps it open.
        let title = simulator(view(&app)).find("Settings").unwrap().bounds();
        assert!(press_at(&app, title.center()).is_empty());
        // A press around it closes it, as its × does.
        let messages = press_at(&app, iced::Point::new(4.0, 400.0));
        assert!(matches!(messages.as_slice(), [Message::CloseDialog]));
        assert!(matches!(
            click_cross(&app).as_slice(),
            [Message::CloseDialog]
        ));
        let _ = app.update(Message::CloseDialog);
        assert!(app.dialog().is_none());
    }

    #[test]
    fn a_newer_version_is_announced_until_it_is_closed() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let announcement = format!(
            "Geneiced 9.0.0 is available. You are using version {}.",
            geneiced_update::CURRENT
        );
        let _ = app.update(Message::UpdateChecked(Ok(Some(Version::new(9, 0, 0)))));
        assert!(shows(&app, &announcement));
        // It does not expire like the other notifications.
        let _ = app.update(Message::Tick(Instant::now() + Duration::from_secs(3600)));
        assert!(shows(&app, &announcement));

        // Download opens the browser: only the message is checked.
        let messages = click(&app, "Download");
        assert!(matches!(messages.as_slice(), [Message::DownloadUpdate]));
        let messages = click(&app, "Skip this version");
        assert!(matches!(messages.as_slice(), [Message::SkipUpdate]));
        let _ = app.update(Message::SkipUpdate);
        assert!(!shows(&app, &announcement));
        assert_eq!(app.available_update(), None);

        // Nothing to announce, or a failed check: nothing is shown.
        let _ = app.update(Message::UpdateChecked(Ok(None)));
        let _ = app.update(Message::UpdateChecked(Err(Arc::new(
            UpdateError::Interrupted,
        ))));
        assert_eq!(app.available_update(), None);
        assert!(app.toasts().is_empty());

        // Closed, it comes back at the next start only.
        let _ = app.update(Message::UpdateChecked(Ok(Some(Version::new(9, 0, 1)))));
        let _ = app.update(Message::DismissUpdate);
        assert_eq!(app.available_update(), None);
    }

    #[test]
    fn notifications_are_at_the_bottom_centre_of_the_page_area() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::UpdateChecked(Ok(Some(Version::new(9, 0, 0)))));
        app.notify(ToastKind::Info, "A short notification".to_owned());
        let announcement = format!(
            "Geneiced 9.0.0 is available. You are using version {}.",
            geneiced_update::CURRENT
        );
        // The size of the simulator's window.
        let screen = window::Settings::default().size;
        // Where the texts start: inside the column centred in the area right
        // of the navigation bar, expanded or reduced.
        let check = |app: &App, area_left: f32| {
            let mut ui = simulator(view(app));
            let update = ui.find(announcement.as_str()).unwrap().bounds();
            let toast = ui.find("A short notification").unwrap().bounds();
            let left =
                area_left + (screen.width - area_left - crate::view::NOTIFICATION_WIDTH) / 2.0;
            assert!(update.x > left && update.x < left + 20.0, "{update:?}");
            assert!((toast.x - update.x).abs() < 0.5, "{toast:?}");
            // The announcement first, the notification under it, at the
            // bottom.
            assert!(toast.y > update.y + update.height);
            let bottom = screen.height - crate::view::NOTIFICATION_MARGIN;
            let gap = bottom - (toast.y + toast.height);
            assert!(gap > 0.0 && gap < 30.0, "{toast:?}");
        };

        assert!(app.settings().navigation_expanded);
        check(&app, crate::view::NAV_WIDTH);
        let _ = app.update(Message::ToggleNavigation);
        check(&app, crate::view::NAV_REDUCED_WIDTH);
    }

    #[test]
    fn the_navigation_bar_is_expanded_or_reduced_and_remembered() {
        use crate::view::{NAV_REDUCED_WIDTH, NAV_WIDTH, navigation_id};

        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let entry = |app: &App, page: Page| {
            simulator(view(app))
                .find(iced_test::selector::id(navigation_id(page)))
                .unwrap()
                .bounds()
        };

        // Expanded: each page's icon and name.
        assert!(app.settings().navigation_expanded);
        assert!(shows(&app, "Timeline"));
        let expanded = entry(&app, Page::Timeline);
        assert!((2.0 * expanded.x + expanded.width - NAV_WIDTH).abs() < 0.01);
        assert!(matches!(
            click(&app, "Timeline").as_slice(),
            [Message::Navigate(Page::Timeline)]
        ));

        // Reduced: the icons alone, where they were, still leading to their
        // pages.
        let _ = app.update(Message::ToggleNavigation);
        assert!(!app.settings().navigation_expanded);
        assert!(!shows(&app, "Timeline"));
        let reduced = entry(&app, Page::Timeline);
        assert!((2.0 * reduced.x + reduced.width - NAV_REDUCED_WIDTH).abs() < 0.01);
        assert_eq!((reduced.x, reduced.y), (expanded.x, expanded.y));
        let mut ui = simulator(view(&app));
        ui.click(iced_test::selector::id(navigation_id(Page::Statistics)))
            .unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(
            messages.as_slice(),
            [Message::Navigate(Page::Statistics)]
        ));

        // Saved with the settings (tests do not run the save task), it is
        // reduced at the next start, and the same button expands it again.
        library.save_settings(app.settings()).unwrap();
        let (mut app, _) = start(dir.path());
        assert!(!app.settings().navigation_expanded);
        let _ = app.update(Message::ToggleNavigation);
        assert!(app.settings().navigation_expanded);
    }

    #[test]
    fn strict_completion_is_turned_on_in_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        assert!(!app.settings().strict_completion);
        open_new_tree(&mut app, &library);
        let TreeState::Open(workspace) = &mut app.tree else {
            panic!("the tree should be open");
        };
        // The root person was born about 1990, and is alive.
        let root = workspace.document.tree().root();
        let (alive, _) = workspace
            .document
            .edit(root, Change::Alive(true))
            .unwrap()
            .unwrap();
        workspace
            .view
            .tree_changed(workspace.document.tree(), &alive.operations, &app.localizer);
        let (applied, _) = workspace
            .document
            .edit(
                root,
                Change::Date(EventRef::Birth, "ABT 1990".parse().unwrap()),
            )
            .unwrap()
            .unwrap();
        workspace.view.tree_changed(
            workspace.document.tree(),
            &applied.operations,
            &app.localizer,
        );
        // Whether the card is complete, and the statistics count.
        let complete = |app: &mut App| {
            let _ = app.update(Message::Navigate(Page::Statistics));
            let TreeState::Open(workspace) = app.tree() else {
                panic!("the tree should be open");
            };
            let statistics = workspace.statistics.statistics().unwrap();
            (
                workspace.view.is_complete(root),
                statistics.incomplete.cards.len(),
            )
        };
        assert_eq!(complete(&mut app), (true, 0));

        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(shows(&app, "Strict completion"));
        let _ = app.update(Message::StrictCompletionToggled(true));
        assert!(app.settings().strict_completion);
        assert_eq!(complete(&mut app), (false, 1));

        let _ = app.update(Message::StrictCompletionToggled(false));
        assert!(!app.settings().strict_completion);
        assert_eq!(complete(&mut app), (true, 0));
    }

    #[test]
    fn the_update_check_can_be_turned_off() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        assert!(app.settings().check_for_updates);
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(shows(&app, "Check for a new version when Geneiced starts"));
        let _ = app.update(Message::CheckForUpdatesToggled(false));
        assert!(!app.settings().check_for_updates);
        // A check that was running when it was turned off is ignored.
        let _ = app.update(Message::UpdateChecked(Ok(Some(Version::new(9, 0, 0)))));
        assert_eq!(app.available_update(), None);
    }

    #[test]
    fn what_the_cards_show_is_chosen_in_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        assert_eq!(app.settings().card_display, CardDisplay::default());
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(shows(&app, "Cards"));
        let messages = click(&app, "Show the married name");
        assert!(matches!(
            messages.as_slice(),
            [Message::MarriedNameToggled(false)]
        ));
        let _ = app.update(Message::MarriedNameToggled(false));
        let messages = click(&app, "Hide “Is alive” for persons older than 120");
        assert!(matches!(
            messages.as_slice(),
            [Message::HideAliveToggled(false)]
        ));
        let _ = app.update(Message::HideAliveToggled(false));
        let messages = click(&app, "Show every first name on the cards");
        assert!(matches!(
            messages.as_slice(),
            [Message::AllFirstNamesToggled(true)]
        ));
        let _ = app.update(Message::AllFirstNamesToggled(true));
        let chosen = CardDisplay {
            married_name: false,
            all_first_names: true,
            hide_alive_when_too_old: false,
            ..CardDisplay::default()
        };
        assert_eq!(app.settings().card_display, chosen);
        // The cards of the open tree follow.
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.view.card_display(), chosen);
        // The ticks show the settings.
        let messages = click(&app, "Show the married name");
        assert!(matches!(
            messages.as_slice(),
            [Message::MarriedNameToggled(true)]
        ));
        // With every first name, how they fit is chosen too (radio labels
        // cannot be found by text): the card grows by default.
        let choice = "When the first names do not fit on one line:";
        assert!(shows(&app, choice));
        let _ = app.update(Message::LongNamesSelected(LongNames::ShrinkText));
        assert_eq!(
            app.settings().card_display.long_names,
            LongNames::ShrinkText
        );
        let _ = app.update(Message::AllFirstNamesToggled(false));
        assert!(!shows(&app, choice));
        // Which name comes first: the last name by default (radio labels
        // cannot be found by text).
        assert!(shows(&app, "Order of the names on the cards:"));
        let _ = app.update(Message::NameOrderSelected(NameOrder::FirstNamesFirst));
        let order = app.settings().card_display.name_order;
        assert_eq!(order, NameOrder::FirstNamesFirst);
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.view.card_display().name_order, order);
    }

    #[test]
    fn the_help_menu_shows_the_about_dialog() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let messages = click(&app, "Help");
        assert!(matches!(
            messages.as_slice(),
            [Message::ToggleMenu(Menu::Help)]
        ));
        let _ = app.update(Message::ToggleMenu(Menu::Help));
        let messages = click(&app, "About Geneiced…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::About)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::About));
        assert_eq!(app.menu(), None);

        assert!(shows(
            &app,
            &format!("Version {}", geneiced_update::CURRENT)
        ));
        assert!(shows(&app, "Distributed under the MIT licence."));
        // Beside a test program, the licences are not installed.
        assert!(shows(
            &app,
            "The third-party licences are installed with the program."
        ));
        let messages = click(&app, "Project page");
        assert!(matches!(
            messages.as_slice(),
            [Message::OpenPage(url)] if url == "https://github.com/LangArthur/geneiced"
        ));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.dialog().is_none());
    }

    #[test]
    fn undo_history_size_accepts_only_valid_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::UndoHistorySizeChanged("4x2".into()));
        assert_eq!(app.undo_history_size_draft(), "42");
        assert_eq!(app.settings().undo_history_size(), 42);
        let _ = app.update(Message::UndoHistorySizeChanged("0".into()));
        assert_eq!(app.settings().undo_history_size(), 42);
        let _ = app.update(Message::UndoHistorySizeChanged("501".into()));
        assert_eq!(app.settings().undo_history_size(), 42);
    }

    #[test]
    fn undo_and_redo_are_notified() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "Nothing to undo."));

        let TreeState::Open(workspace) = &mut app.tree else {
            panic!("the tree should be open");
        };
        workspace
            .document
            .execute(Command::new(
                CommandKind::RenameTree,
                vec![Operation::RenameTree {
                    old: "Valbrume".into(),
                    new: "Valbrume and Corbel".into(),
                }],
            ))
            .unwrap();

        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert_eq!(app.title(), "Valbrume — Geneiced");
        assert!(shows(&app, "Undo: tree rename"));
        let _ = app.update(Message::Shortcut(Shortcut::Redo));
        assert_eq!(app.title(), "Valbrume and Corbel — Geneiced");
        assert!(shows(&app, "Redo: tree rename"));
    }

    #[test]
    fn ctrl_z_undoes_the_typing_before_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Navigate(Page::OutsidePersons));
        let _ = app.update(Message::Tree(tree_page::Message::NewOutsidePerson));
        let _ = app.update(Message::Tree(tree_page::Message::Editor(
            tree_page::EditorMessage::Input(tree_page::Field::FirstNames, "Rozenn".into()),
        )));
        let _ = app.update(Message::Tree(tree_page::Message::SaveForm));
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        let rozenn = workspace
            .document
            .tree()
            .persons()
            .find(|person| person.first_names == ["Rozenn"])
            .unwrap()
            .id;
        let _ = app.update(Message::Kinship(kinship_page::Message::ShowPerson(rozenn)));
        assert_eq!(app.page(), Page::OutsidePersons);
        let clear_notifications = |app: &mut App| {
            let _ = app.update(Message::Tick(Instant::now() + Duration::from_secs(3600)));
        };
        clear_notifications(&mut app);

        let _ = app.update(Message::Tree(tree_page::Message::Editor(
            tree_page::EditorMessage::Input(tree_page::Field::Professions, "Miller".into()),
        )));
        let _ = app.update(Message::Shortcut(Shortcut::Redo));
        assert!(shows(&app, "Nothing to redo."));
        clear_notifications(&mut app);
        // The typing is undone, not the addition of Rozenn.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(app.toasts().is_empty());
        let profession = |app: &App| {
            let TreeState::Open(workspace) = &app.tree else {
                panic!("the tree should be open");
            };
            workspace
                .document
                .tree()
                .person(rozenn)
                .map(|person| person.professions.join(", "))
        };
        assert_eq!(profession(&app).as_deref(), Some(""));
        // With nothing left in the field, the undo is for the tree.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "Undo: outside person addition"));
        assert_eq!(profession(&app), None);
        let _ = app.update(Message::Shortcut(Shortcut::Redo));
        assert_eq!(profession(&app).as_deref(), Some(""), "never saved");
    }

    /// Clicks the Undo or Redo button of the menu bar and applies what it
    /// sends. Returns whether it was enabled, checked against
    /// [`App::can_step`].
    fn press_history_button(app: &mut App, redo: bool) -> bool {
        let id = if redo {
            menu::REDO_BUTTON
        } else {
            menu::UNDO_BUTTON
        };
        let messages: Vec<Message> = {
            let mut ui = simulator(view(app));
            if let Err(error) = ui.click(iced_test::selector::id(id)) {
                panic!("cannot click {id}: {error}");
            }
            ui.into_messages().collect()
        };
        assert_eq!(!messages.is_empty(), app.can_step(redo), "{id}");
        let enabled = !messages.is_empty();
        for message in messages {
            let _ = app.update(message);
        }
        enabled
    }

    #[test]
    fn the_history_buttons_follow_the_typing_then_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        assert!(!press_history_button(&mut app, false), "no tree");
        open_new_tree(&mut app, &library);
        assert!(!press_history_button(&mut app, false));
        assert!(!press_history_button(&mut app, true));

        let _ = app.update(Message::Navigate(Page::OutsidePersons));
        let _ = app.update(Message::Tree(tree_page::Message::NewOutsidePerson));
        assert!(!press_history_button(&mut app, false), "an empty form");
        let _ = app.update(Message::Tree(tree_page::Message::Editor(
            tree_page::EditorMessage::Input(tree_page::Field::FirstNames, "Rozenn".into()),
        )));
        // The typing in the form.
        assert!(press_history_button(&mut app, false));
        assert!(press_history_button(&mut app, true));
        let _ = app.update(Message::Tree(tree_page::Message::SaveForm));

        // Then the tree, from any page, but not under a dialog.
        let persons = |app: &App| match &app.tree {
            TreeState::Open(workspace) => workspace.document.tree().persons().count(),
            _ => 0,
        };
        assert_eq!(persons(&app), 2);
        let _ = app.update(Message::Navigate(Page::Statistics));
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert!(!app.can_step(false));
        let _ = app.update(Message::CloseDialog);
        assert!(press_history_button(&mut app, false));
        assert_eq!(persons(&app), 1);
        assert!(!press_history_button(&mut app, false));
        assert!(press_history_button(&mut app, true));
        assert_eq!(persons(&app), 2);
        assert!(!press_history_button(&mut app, true));
    }

    #[test]
    fn the_history_buttons_never_undo_the_tree_under_a_note() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Navigate(Page::Notes));
        write_note(&mut app, "Ask the archives");
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.can_step(false), "the note added");
        let _ = app.update(Message::Notes(notes_page::Message::New));
        assert!(!press_history_button(&mut app, false));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(press_history_button(&mut app, false));
        assert!(note_texts(&app).is_empty());
    }

    #[test]
    fn ctrl_n_adds_a_parent_to_the_selected_person() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Shortcut(Shortcut::AddParent));
        assert!(shows(&app, "New parent of Aube Valbrume"));
        // Undo is not available while the form is open.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(!shows(&app, "Nothing to undo."));

        let _ = app.update(Message::Tree(tree_page::Message::Editor(
            tree_page::EditorMessage::Input(tree_page::Field::FirstNames, "Odon".into()),
        )));
        let messages = click(&app, "Add the parent");
        assert!(matches!(
            messages.as_slice(),
            [Message::Tree(tree_page::Message::SaveForm)]
        ));
        for message in messages {
            let _ = app.update(message);
        }
        assert!(shows(&app, "The parent was added."));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.document.tree().person_count(), 2);
        assert_eq!(workspace.next_save, 1, "the edit is saved");

        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "Undo: parent addition"));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.document.tree().person_count(), 1);
    }

    #[test]
    fn the_timeline_follows_edits_and_links_to_the_family_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let messages = click(&app, "Timeline");
        assert!(matches!(
            messages.as_slice(),
            [Message::Navigate(Page::Timeline)]
        ));
        let _ = app.update(Message::Navigate(Page::Timeline));
        assert!(shows(&app, "No event has an exact date yet."));

        // A parent with an exact birth date, added elsewhere.
        let TreeState::Open(workspace) = &mut app.tree else {
            panic!("the tree should be open");
        };
        let root = workspace.document.tree().root();
        let parent = workspace.document.new_person_id();
        let mut birth = Event::new(
            workspace.document.new_event_id(),
            EventKind::Birth,
            Participants::single(parent),
        );
        birth.date = Date::exact(1820, 3, 2).unwrap();
        let mut operations = vec![
            Operation::InsertPerson(Person {
                first_names: vec!["Odon".into()],
                last_name: "Valbrume".into(),
                sex: Sex::Male,
                ..Person::new(parent)
            }),
            Operation::InsertEvent(birth),
        ];
        let links = workspace.document.with_ids(|tree, ids| {
            parent_link_operations(tree, ids, &[(root, ParentSlot::First, parent)])
        });
        operations.splice(1..1, links);
        workspace
            .document
            .execute(Command::new(CommandKind::AddParent, operations.clone()))
            .unwrap();
        workspace
            .view
            .tree_changed(workspace.document.tree(), &operations, &app.localizer);
        let _ = app.update(Message::Tick(Instant::now()));
        assert!(!shows(&app, "No event has an exact date yet."));

        let _ = app.update(Message::Timeline(timeline_page::Message::ShowPerson(
            parent,
        )));
        assert_eq!(app.page(), Page::FamilyTree);
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.view.selected_person(), parent);

        // Undone while the timeline is shown: it follows.
        let _ = app.update(Message::Navigate(Page::Timeline));
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "No event has an exact date yet."));
    }

    /// Adds a father to the root person of the open tree, as an edit made
    /// on another page would.
    fn add_father(app: &mut App) -> PersonId {
        let TreeState::Open(workspace) = &mut app.tree else {
            panic!("the tree should be open");
        };
        let root = workspace.document.tree().root();
        let father = workspace.document.new_person_id();
        let mut operations = vec![Operation::InsertPerson(Person {
            first_names: vec!["Odon".into()],
            last_name: "Valbrume".into(),
            sex: Sex::Male,
            ..Person::new(father)
        })];
        operations.extend(workspace.document.with_ids(|tree, ids| {
            parent_link_operations(tree, ids, &[(root, ParentSlot::First, father)])
        }));
        workspace
            .document
            .execute(Command::new(CommandKind::AddParent, operations.clone()))
            .unwrap();
        workspace
            .view
            .tree_changed(workspace.document.tree(), &operations, &app.localizer);
        father
    }

    #[test]
    fn the_statistics_page_follows_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let messages = click(&app, "Statistics");
        assert!(matches!(
            messages.as_slice(),
            [Message::Navigate(Page::Statistics)]
        ));
        let _ = app.update(Message::Navigate(Page::Statistics));
        assert!(shows(&app, "Ancestors by generation"));
        assert!(shows(&app, "The root person has no known parent yet."));

        let father = add_father(&mut app);
        let _ = app.update(Message::Tick(Instant::now()));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        let statistics = workspace.statistics.statistics().unwrap();
        assert_eq!(statistics.overview.persons, 2);
        assert!(shows(&app, "1 distinct ancestor"));
        assert!(shows(&app, "Valbrume"));

        // Neither has a date: both cards are to complete, and a name shows
        // the person in the family tree.
        assert!(shows(&app, "Cards to complete"));
        assert!(shows(&app, "2 cards to complete"));
        let _ = app.update(Message::Statistics(
            statistics_page::Message::ToggleIncomplete,
        ));
        assert!(shows(&app, "Missing: birth date, death date"));
        assert!(shows(&app, "2 of 2 shown"));
        // The list is below the visible part of the window: the message of
        // the link is sent directly.
        let _ = app.update(Message::Statistics(statistics_page::Message::ShowPerson(
            father,
        )));
        assert_eq!(app.page(), Page::FamilyTree);
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.view.selected_person(), father);
    }

    #[test]
    fn import_warnings_are_dismissed_from_the_statistics_page() {
        use geneiced_core::{ImportIssue, ImportSubject, ImportWarning, ImportWarningId};

        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let TreeState::Open(workspace) = &mut app.tree else {
            panic!("the tree should be open");
        };
        let warning = ImportWarning {
            id: ImportWarningId::from_raw(1),
            subject: ImportSubject::Picture(workspace.document.tree().root()),
            issue: ImportIssue::PictureNotImported,
            original: "C:/Photos/root.jpg".into(),
        };
        let applied = workspace
            .document
            .execute(Command::new(
                CommandKind::EditPerson,
                vec![Operation::InsertImportWarning(warning.clone())],
            ))
            .unwrap();
        let _ = workspace.persist(&applied);
        workspace.view.tree_changed(
            workspace.document.tree(),
            &applied.operations,
            &app.localizer,
        );
        let _ = app.update(Message::Navigate(Page::Statistics));
        let _ = app.update(Message::Statistics(
            statistics_page::Message::ToggleImportWarnings,
        ));
        let text = "The picture could not be imported: C:/Photos/root.jpg";
        assert!(shows(&app, text));

        let _ = app.update(Message::Statistics(
            statistics_page::Message::DismissImportWarning(warning.id),
        ));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.document.tree().import_warning_count(), 0);
        assert!(!shows(&app, "Import warnings"));

        // Undoable like the Dismiss button of the full card.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, text));
    }

    #[test]
    fn the_export_dialog_follows_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        open_menu(&mut app, Menu::File);
        let messages = click(&app, "Export…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::Export)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::Export));
        assert!(matches!(app.dialog(), Some(Dialog::Export)));
        assert!(shows(&app, "What the export holds"));
        assert!(shows(
            &app,
            "The standard format read by most genealogy software. The pictures are not exported, only the text."
        ));

        add_father(&mut app);
        let _ = app.update(Message::Tick(Instant::now()));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        let contents = workspace.export.contents().unwrap();
        assert_eq!((contents.persons, contents.families), (2, 1));

        // Choosing the destination is the system dialog's work; once chosen,
        // the button waits for the export to finish.
        let messages = click(&app, "Export…");
        assert!(matches!(
            messages.as_slice(),
            [Message::Export(export_dialog::Message::Export)]
        ));
        let _ = app.update(Message::Export(export_dialog::Message::Export));
        // In a missing folder, so that the export started in the background
        // fails without writing anything.
        let destination = dir.path().join("missing").join("family.ged");
        let _ = app.update(Message::Export(export_dialog::Message::DestinationChosen(
            Some(destination),
        )));
        assert!(shows(&app, "Exporting…"));
        // Closed, the export goes on.
        let _ = app.update(Message::CloseDialog);
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert!(workspace.export.is_busy());
    }

    #[test]
    fn the_relationship_calculator_links_to_the_family_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let father = add_father(&mut app);
        let messages = click(&app, "Relationship calculator");
        assert!(matches!(
            messages.as_slice(),
            [Message::Navigate(Page::Relationship)]
        ));
        let _ = app.update(Message::Navigate(Page::Relationship));
        // The root person, selected in the tree, is the first person.
        assert!(shows(
            &app,
            "Choose two persons of the tree to see how they are related."
        ));
        let _ = app.update(Message::Kinship(kinship_page::Message::Search(
            kinship_page::Side::Second,
            "odon".into(),
        )));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        let _ = app.update(Message::Kinship(kinship_page::Message::Choose(
            kinship_page::Side::Second,
            father,
        )));
        assert!(shows(&app, "Odon Valbrume is the father of Aube Valbrume."));

        // Undone while the calculator is shown: it follows.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(
            &app,
            "Choose two persons of the tree to see how they are related."
        ));
        let _ = app.update(Message::Shortcut(Shortcut::Redo));
        let _ = app.update(Message::Kinship(kinship_page::Message::Choose(
            kinship_page::Side::Second,
            father,
        )));
        let _ = app.update(Message::Kinship(kinship_page::Message::ShowPerson(father)));
        assert_eq!(app.page(), Page::FamilyTree);
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.view.selected_person(), father);
    }

    #[test]
    fn an_older_save_success_does_not_hide_a_newer_failure() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        let tree = workspace.id.clone();
        let failure = || Err(Arc::new(StorageError::Interrupted));
        let _ = app.update(Message::Persisted {
            tree: tree.clone(),
            save: 1,
            result: failure(),
        });
        let _ = app.update(Message::Persisted {
            tree: tree.clone(),
            save: 0,
            result: Ok(()),
        });
        assert!(app.unsaved_changes());
        assert!(shows(
            &app,
            "Some changes are not saved yet. Press Ctrl+S to try again."
        ));
        let _ = app.update(Message::Flushed {
            tree,
            result: Ok(()),
        });
        assert!(!app.unsaved_changes());
    }

    #[test]
    fn closing_with_unsaved_changes_warns_once() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::ReadyToClose(Err(Arc::new(
            StorageError::Interrupted,
        ))));
        assert!(matches!(app.tree(), TreeState::Open(_)));
        assert!(app.unsaved_changes());
        let _ = app.update(Message::ReadyToClose(Err(Arc::new(
            StorageError::Interrupted,
        ))));
        assert!(matches!(app.tree(), TreeState::Closed { .. }));
    }

    #[test]
    fn a_failed_open_keeps_the_current_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let missing = TreeId::parse("67e55044-10b1-426f-9247-bb680e5fe0c8").unwrap();
        let _ = app.update(Message::OpenTree(missing.clone()));
        assert!(matches!(app.tree(), TreeState::Open(_)));
        let _ = app.update(Message::TreeOpened {
            opening: Opening::Existing,
            result: Handoff::new(Err(StorageError::TreeNotFound(missing.to_string()))),
        });
        assert!(matches!(app.tree(), TreeState::Open(_)));
        assert_eq!(app.title(), "Valbrume — Geneiced");
    }

    #[test]
    fn escape_closes_the_menu_then_the_dialog() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::ShowNewTree);
        let _ = app.update(Message::ToggleMenu(Menu::File));
        assert_eq!(app.menu(), Some(Menu::File));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert_eq!(app.menu(), None);
        assert!(app.dialog().is_some());
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.dialog().is_none());
    }

    #[test]
    fn the_file_menu_offers_new_and_open() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let messages = click(&app, "File");
        assert!(matches!(
            messages.as_slice(),
            [Message::ToggleMenu(Menu::File)]
        ));
        let _ = app.update(Message::ToggleMenu(Menu::File));
        let messages = click(&app, "Open…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::Open)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::Open));
        assert_eq!(app.menu(), None);
        assert!(matches!(app.dialog(), Some(Dialog::OpenTree(None))));
        let _ = app.update(Message::TreesListed(Ok(Vec::new())));
        assert!(shows(&app, "The library has no tree yet."));
    }

    #[test]
    fn the_edit_menu_needs_an_open_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let messages = click(&app, "Edit");
        assert!(matches!(
            messages.as_slice(),
            [Message::ToggleMenu(Menu::Edit)]
        ));
        open_menu(&mut app, Menu::Edit);
        // Shown, but disabled.
        for entry in [
            "Undo",
            "Redo",
            "Cut",
            "Copy",
            "Paste",
            "Find",
            "Change the root person…",
        ] {
            assert!(click(&app, entry).is_empty(), "{entry} should be disabled");
        }
        let _ = app.update(Message::ShowChangeRoot);
        assert!(app.dialog().is_none());
        // The other menu replaces it.
        let _ = app.update(Message::ToggleMenu(Menu::File));
        assert_eq!(app.menu(), Some(Menu::File));
    }

    #[test]
    fn the_tree_menu_changes_the_root_person() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let father = add_father(&mut app);
        let _ = app.update(Message::Navigate(Page::OutsidePersons));
        open_menu(&mut app, Menu::Edit);
        let messages = click(&app, "Change the root person…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::ChangeRoot)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::ChangeRoot));
        assert_eq!(app.menu(), None);
        assert!(shows(&app, "Current root person: Aube Valbrume"));
        // The selected person is the root person: nobody is proposed.
        assert!(click(&app, "Change").is_empty());

        // The root person is not offered.
        let search = |app: &mut App, query: &str| {
            let _ = app.update(Message::ChangeRoot(change_root::Message::Search(
                query.into(),
            )));
        };
        search(&mut app, "aube");
        assert!(shows(&app, "No person found."));
        search(&mut app, "odon");
        let messages = click(&app, "Odon Valbrume");
        assert!(matches!(
            messages.as_slice(),
            [Message::ChangeRoot(change_root::Message::Choose(_))]
        ));
        for message in messages {
            let _ = app.update(message);
        }
        assert!(shows(&app, "Nobody will leave the family tree."));
        assert!(shows(
            &app,
            "This change cannot be undone, and it clears the undo history."
        ));
        let messages = click(&app, "Change");
        assert!(matches!(
            messages.as_slice(),
            [Message::ChangeRoot(change_root::Message::Confirm)]
        ));
        for message in messages {
            let _ = app.update(message);
        }

        // The new root person is shown, selected, in the family tree, under
        // the summary.
        assert_eq!(app.page(), Page::FamilyTree);
        assert!(shows(&app, "The root person was changed"));
        assert!(shows(&app, "Odon Valbrume is now the root person."));
        assert!(shows(&app, "Nobody left the family tree."));
        assert!(!shows(&app, "Show the list"));
        let TreeState::Open(workspace) = app.tree() else {
            panic!("the tree should be open");
        };
        assert_eq!(workspace.document.tree().root(), father);
        assert_eq!(workspace.view.selected_person(), father);
        assert_eq!(workspace.next_save, 1, "the change is saved");
        let _ = app.update(Message::ChangeRoot(change_root::Message::Close));
        assert!(app.dialog().is_none());
        // The addition of the father can no longer be undone.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "Nothing to undo."));
    }

    #[test]
    fn escape_closes_the_search_of_the_new_root_person_first() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        add_father(&mut app);
        let _ = app.update(Message::ShowChangeRoot);
        let _ = app.update(Message::ChangeRoot(change_root::Message::Search(
            "valb".into(),
        )));
        assert!(shows(&app, "Odon Valbrume"));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.dialog().is_some());
        assert!(!shows(&app, "Odon Valbrume"));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.dialog().is_none());
    }

    #[test]
    fn a_library_failure_is_explained() {
        let failure = LibraryFailure {
            location: "C:/nowhere".into(),
            error: StorageError::NoDataDirectory,
        };
        let (mut app, _) = App::start(Err(failure), Settings::new(Language::English));
        assert!(shows(&app, "The library cannot be opened"));
        let _ = app.update(Message::ToggleMenu(Menu::File));
        assert_eq!(app.menu(), None);
        let _ = app.update(Message::ShowNewTree);
        assert!(app.dialog().is_none());
    }

    #[test]
    fn an_import_from_the_import_dialog_opens_the_tree_and_its_summary() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        // The dialog is there without an open tree.
        open_menu(&mut app, Menu::File);
        let messages = click(&app, "Import…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::Import)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::Import));
        assert!(matches!(app.dialog(), Some(Dialog::Import)));
        assert!(shows(&app, "Choose a file…"));

        let (file, connection) =
            geneiced_heredis::fixture::heredis_file(dir.path(), "Morel.heredis").unwrap();
        connection
            .execute_batch(
                "INSERT INTO Noms VALUES (1, 'MOREL');
                 INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms)
                     VALUES (1, 102, 1, 'Jeanne');",
            )
            .unwrap();
        drop(connection);
        let request = import_dialog::ImportRequest {
            file,
            name: "Morel".into(),
            source: import_dialog::Source::Heredis,
        };
        let result = iced::futures::executor::block_on(import_dialog::run(
            library,
            request,
            Language::English,
        ));
        let _ = app.update(Message::Imported(Handoff::new(result)));
        match app.tree() {
            TreeState::Open(workspace) => assert_eq!(workspace.document.tree().name(), "Morel"),
            _ => panic!("the imported tree is not open"),
        }
        assert_eq!(app.page(), Page::FamilyTree);
        assert!(matches!(app.dialog(), Some(Dialog::ImportSummary(_))));
        assert!(shows(&app, "Import finished"));
        let _ = app.update(Message::Import(import_dialog::Message::CloseSummary));
        assert!(app.dialog().is_none());
    }

    #[test]
    fn the_keyboard_drives_the_search_of_the_imported_root_person() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let _ = app.update(Message::MenuAction(menu::Action::Import));
        let path = dir.path().join("Morel.ged");
        let _ = app.update(Message::Import(import_dialog::Message::Choose));
        let _ = app.update(Message::Import(import_dialog::Message::Chosen(Some(
            path.clone(),
        ))));
        std::fs::write(
            &path,
            "0 HEAD\n0 @A@ INDI\n1 NAME Jeanne /Morel/\n0 @B@ INDI\n1 NAME Ode /Morel/\n0 TRLR",
        )
        .unwrap();
        let result = import_dialog::check(&path, Language::English).map_err(Arc::new);
        let _ = app.update(Message::Import(import_dialog::Message::Checked {
            path,
            result,
        }));
        assert!(shows(&app, "Root person"));

        let search = import_dialog::Message::SearchRoot("morel".into());
        let _ = app.update(Message::Import(search));
        assert!(shows(&app, "Ode Morel"));
        let _ = app.update(Message::Shortcut(Shortcut::Arrow {
            direction: crate::shortcuts::Direction::Down,
            captured: true,
        }));
        let _ = app.update(Message::Import(import_dialog::Message::SubmitRoot));
        assert!(!shows(&app, "Jeanne Morel"));

        let search = import_dialog::Message::SearchRoot("morel".into());
        let _ = app.update(Message::Import(search));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(matches!(app.dialog(), Some(Dialog::Import)));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.dialog().is_none());
    }

    #[test]
    fn a_failed_import_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let error = ImportError::Interrupted;
        let _ = app.update(Message::Imported(Handoff::new(Err(error))));
        assert!(matches!(app.tree(), TreeState::Closed { .. }));
        assert!(app.dialog().is_none());
        assert!(
            app.toasts()
                .iter()
                .any(|toast| toast.text.starts_with("The import failed"))
        );
    }

    #[test]
    fn settings_export_and_import_left_the_navigation_bar() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_menu(&mut app, Menu::File);
        // Settings and imports need no tree; exports, copies and saves do.
        assert!(click(&app, "Export…").is_empty());
        assert!(click(&app, "Save as…").is_empty());
        assert!(click(&app, "Save").is_empty());
        assert!(!click(&app, "Settings…").is_empty());
        assert!(!click(&app, "Quit").is_empty());

        let _ = app.update(Message::CloseMenu);
        open_new_tree(&mut app, &library);
        for page in ["Settings", "Export", "Import"] {
            assert!(!shows(&app, page), "{page} should not be a page");
        }
        assert!(shows(&app, "Statistics"));
    }

    #[test]
    fn menus_switch_when_another_button_is_pointed_at() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        // Nothing opens while no menu is open.
        let _ = app.update(Message::MenuHovered(Menu::Help));
        assert_eq!(app.menu(), None);
        open_menu(&mut app, Menu::File);
        let _ = app.update(Message::MenuHovered(Menu::Tools));
        assert_eq!(app.menu(), Some(Menu::Tools));
        assert!(shows(&app, "Julian calendar converter"));
        let _ = app.update(Message::MenuHovered(Menu::Tools));
        assert_eq!(app.menu(), Some(Menu::Tools));
        let _ = app.update(Message::CloseMenu);
        assert_eq!(app.menu(), None);
    }

    #[test]
    fn open_recent_lists_the_other_trees_opened_before() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        let other = library
            .create_tree("Corbel", Person::new(PersonId::from_raw(1)))
            .unwrap()
            .id;
        let _ = library.open_tree(&other).unwrap();
        open_new_tree(&mut app, &library);
        let _ = library
            .open_tree(&app.workspace().unwrap().id.clone())
            .unwrap();

        // Listed in the background when a tree opens or the menu opens.
        let _ = app.update(Message::RecentTreesListed(
            library.recent_trees().map_err(Arc::new),
        ));
        let names: Vec<&str> = app
            .recent_trees()
            .iter()
            .map(|tree| tree.name.as_str())
            .collect();
        assert_eq!(names, ["Corbel"]);

        open_menu(&mut app, Menu::File);
        assert!(!shows(&app, "Corbel"));
        let messages = click(&app, "Open recent");
        assert!(matches!(
            messages.as_slice(),
            [Message::SubmenuHovered(Some(Submenu::OpenRecent))]
        ));
        let _ = app.update(Message::SubmenuHovered(Some(Submenu::OpenRecent)));
        let messages = click(&app, "Corbel");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::OpenRecent(id))] if *id == other
        ));
        // Pointing at another entry closes the submenu.
        let _ = app.update(Message::SubmenuHovered(None));
        assert!(!shows(&app, "Corbel"));
    }

    #[test]
    fn open_recent_is_disabled_without_another_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::RecentTreesListed(
            library.recent_trees().map_err(Arc::new),
        ));
        assert!(app.recent_trees().is_empty());
        open_menu(&mut app, Menu::File);
        assert!(click(&app, "Open recent").is_empty());
    }

    #[test]
    fn save_as_opens_a_copy_of_the_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let original = app.workspace().unwrap().id.clone();
        open_menu(&mut app, Menu::File);
        let messages = click(&app, "Save as…");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::SaveAs)]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::SaveAs));
        let Some(Dialog::SaveAs(_)) = app.dialog() else {
            panic!("the Save as dialog should be open");
        };
        let _ = app.update(Message::SaveAs(save_as::Message::Name(
            "  Valbrume 1900 ".into(),
        )));
        let _ = app.update(Message::SaveAs(save_as::Message::Save));
        assert!(shows(&app, "Saving…"));
        // Not cancelled while the copy is written: neither Escape nor a
        // click outside closes it, and its × is disabled.
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(matches!(app.dialog(), Some(Dialog::SaveAs(_))));
        let _ = app.update(Message::CloseDialog);
        assert!(matches!(app.dialog(), Some(Dialog::SaveAs(_))));
        assert!(click_cross(&app).is_empty());

        // What the background tasks do.
        let copy = library.copy_tree(&original, "Valbrume 1900").unwrap();
        let _ = app.update(Message::TreeCopied {
            name: "Valbrume 1900".into(),
            result: Ok(copy.clone()),
        });
        assert!(app.dialog().is_none());
        let _ = app.update(Message::TreeOpened {
            opening: Opening::Copy,
            result: Handoff::new(library.open_tree(&copy)),
        });
        assert_eq!(app.title(), "Valbrume 1900 — Geneiced");
        assert!(shows(
            &app,
            "The copy “Valbrume 1900” was saved and opened."
        ));
        assert_eq!(library.trees().unwrap().len(), 2);
    }

    #[test]
    fn a_failed_copy_is_reported_and_can_be_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::MenuAction(menu::Action::SaveAs));
        let _ = app.update(Message::SaveAs(save_as::Message::Save));
        let missing = TreeId::parse("67e55044-10b1-426f-9247-bb680e5fe0c8").unwrap();
        let _ = app.update(Message::TreeCopied {
            name: "Valbrume (copy)".into(),
            result: Err(Arc::new(StorageError::TreeNotFound(missing.to_string()))),
        });
        assert!(matches!(app.dialog(), Some(Dialog::SaveAs(_))));
        assert!(shows(&app, "Save"));
        assert!(!shows(&app, "Saving…"));
        assert_eq!(app.title(), "Valbrume — Geneiced");
        assert_eq!(app.toasts().iter().count(), 2);
    }

    #[test]
    fn find_shows_the_search_of_the_family_tree() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Navigate(Page::Statistics));
        let _ = app.update(Message::MenuAction(menu::Action::Find));
        assert_eq!(app.page(), Page::FamilyTree);
        // In the outside persons section, their own search.
        let _ = app.update(Message::Navigate(Page::OutsidePersons));
        let _ = app.update(Message::MenuAction(menu::Action::Find));
        assert_eq!(app.page(), Page::OutsidePersons);
    }

    #[test]
    fn a_converter_opens_in_a_band_until_escape() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        // Available without a tree.
        let _ = app.update(Message::MenuAction(menu::Action::Converter(
            converter::Calendar::Republican,
        )));
        assert!(shows(&app, "Republican calendar"));
        assert!(shows(&app, "Gregorian calendar"));
        assert_eq!(app.converter().unwrap().gregorian(), "22/09/1792");

        open_new_tree(&mut app, &library);
        open_menu(&mut app, Menu::Tools);
        let messages = click(&app, "Julian calendar converter");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::Converter(
                converter::Calendar::Julian
            ))]
        ));
        let _ = app.update(Message::MenuAction(menu::Action::Converter(
            converter::Calendar::Julian,
        )));
        assert!(shows(&app, "Root person"));
        assert!(shows(&app, "Julian calendar"));
        let _ = app.update(Message::Converter(converter::Message::Julian(
            "25/10/1917".into(),
        )));
        assert_eq!(app.converter().unwrap().gregorian(), "07/11/1917");
        // The converter stays on every page.
        for page in Page::ALL {
            let _ = app.update(Message::Navigate(page));
            assert!(shows(&app, "Julian calendar"), "{page:?}");
        }
        let _ = app.update(Message::Navigate(Page::FamilyTree));
        // The search results close first, then the converter.
        let _ = app.update(Message::Tree(tree_page::Message::SearchChanged(
            "Val".into(),
        )));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.converter().is_some());
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.converter().is_none());

        // Its close button is an icon, named by a tooltip.
        let _ = app.update(Message::MenuAction(menu::Action::Converter(
            converter::Calendar::Julian,
        )));
        let _ = app.update(Message::Converter(converter::Message::Close));
        assert!(app.converter().is_none());
    }

    #[test]
    fn the_notes_are_right_beneath_the_timeline_in_the_navigation_bar() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = start(dir.path());
        let mut ui = simulator(view(&app));
        let mut top = |page: Page| {
            let id = crate::view::navigation_id(page);
            match ui.find(iced_test::selector::id(id)) {
                Ok(entry) => entry.bounds().y,
                Err(error) => panic!("cannot find {id}: {error}"),
            }
        };
        let timeline = top(Page::Timeline);
        let next = Page::ALL
            .into_iter()
            .map(|page| (page, top(page)))
            .filter(|(_, top)| *top > timeline)
            .min_by(|(_, a), (_, b)| a.total_cmp(b));
        assert_eq!(next.map(|(page, _)| page), Some(Page::Notes));
    }

    #[test]
    fn choosing_the_converter_shown_closes_it() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        let ticks = |app: &App| -> Vec<Option<bool>> {
            menu::sections(app, Menu::Tools)
                .into_iter()
                .flatten()
                .map(|entry| entry.checked)
                .collect()
        };
        let choose = |app: &mut App, calendar| {
            let _ = app.update(Message::MenuAction(menu::Action::Converter(calendar)));
        };
        assert_eq!(ticks(&app), [Some(false), Some(false)]);

        choose(&mut app, converter::Calendar::Republican);
        assert_eq!(ticks(&app), [Some(true), Some(false)]);
        // The other converter replaces it.
        choose(&mut app, converter::Calendar::Julian);
        assert_eq!(
            app.converter().map(Converter::calendar),
            Some(converter::Calendar::Julian)
        );
        assert_eq!(ticks(&app), [Some(false), Some(true)]);
        // Choosing it again closes it.
        choose(&mut app, converter::Calendar::Julian);
        assert!(app.converter().is_none());
        assert_eq!(ticks(&app), [Some(false), Some(false)]);
        // The menu draws the tick of the converter shown.
        choose(&mut app, converter::Calendar::Republican);
        open_menu(&mut app, Menu::Tools);
        let messages = click(&app, "Republican calendar converter");
        assert!(matches!(
            messages.as_slice(),
            [Message::MenuAction(menu::Action::Converter(
                converter::Calendar::Republican
            ))]
        ));
    }

    #[test]
    fn check_for_updates_tells_what_it_found() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start(dir.path());
        // Asked, even with the automatic check turned off.
        let _ = app.update(Message::CheckForUpdatesToggled(false));
        let _ = app.update(Message::MenuAction(menu::Action::CheckForUpdates));
        assert!(app.checking_for_updates());
        assert!(shows(&app, "Checking for updates…"));
        open_menu(&mut app, Menu::Help);
        assert!(click(&app, "Check for updates").is_empty());
        let _ = app.update(Message::CloseMenu);

        let _ = app.update(Message::ManualUpdateChecked(Ok(None)));
        assert!(!app.checking_for_updates());
        assert!(shows(
            &app,
            &format!(
                "You are using the latest version of Geneiced ({}).",
                geneiced_update::CURRENT
            )
        ));

        let _ = app.update(Message::MenuAction(menu::Action::CheckForUpdates));
        let _ = app.update(Message::ManualUpdateChecked(Err(Arc::new(
            UpdateError::Interrupted,
        ))));
        assert!(shows(
            &app,
            "The update check failed. Check the internet connection, then try again."
        ));

        let _ = app.update(Message::MenuAction(menu::Action::CheckForUpdates));
        let _ = app.update(Message::ManualUpdateChecked(Ok(Some(Version::new(
            9, 0, 0,
        )))));
        assert_eq!(app.available_update(), Some(&Version::new(9, 0, 0)));
    }

    /// Opens a new note and types `text` in it.
    fn write_note(app: &mut App, text: &str) {
        let _ = app.update(Message::Notes(notes_page::Message::New));
        let _ = app.update(Message::Notes(notes_page::Message::Editor(
            notes_page::editor::Message::Edit(widget::text_editor::Action::Edit(
                widget::text_editor::Edit::Paste(Arc::new(text.to_owned())),
            )),
        )));
    }

    fn note_texts(app: &App) -> Vec<String> {
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        workspace
            .document
            .tree()
            .notes()
            .map(|note| note.text.clone())
            .collect()
    }

    fn note_open(app: &App) -> bool {
        matches!(&app.tree, TreeState::Open(workspace) if workspace.notes.has_editor())
    }

    #[test]
    fn notes_are_saved_when_closed_and_undone_after_their_typing() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        assert!(matches!(
            click(&app, "Notes").as_slice(),
            [Message::Navigate(Page::Notes)]
        ));
        let _ = app.update(Message::Navigate(Page::Notes));
        assert!(shows(&app, "New note"));
        // Escape closes the list of the filter first.
        let _ = app.update(Message::Notes(notes_page::Message::ToggleFilterList));
        assert!(shows(&app, "No tags yet: give a note its first one."));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(!shows(&app, "No tags yet: give a note its first one."));

        write_note(&mut app, "Ask the archives");
        // Ctrl+Z goes through the typing of the open note, never the tree.
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "Nothing to undo."));
        let _ = app.update(Message::Shortcut(Shortcut::Redo));
        assert!(note_texts(&app).is_empty());

        // Escape closes the note, saving it.
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(!note_open(&app));
        assert_eq!(note_texts(&app), ["Ask the archives"]);
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert!(shows(&app, "Undo: note addition"));
        assert!(note_texts(&app).is_empty());
    }

    #[test]
    fn the_open_note_is_saved_before_leaving_it() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, library) = start(dir.path());
        open_new_tree(&mut app, &library);
        let _ = app.update(Message::Navigate(Page::Notes));

        // An action of the menu saves it, and leaves it open.
        write_note(&mut app, "Saved first");
        let _ = app.update(Message::MenuAction(menu::Action::Settings));
        assert_eq!(note_texts(&app), ["Saved first"]);
        assert!(note_open(&app));
        let _ = app.update(Message::CloseDialog);

        // Another page saves and closes it.
        let _ = app.update(Message::Navigate(Page::Timeline));
        assert!(!note_open(&app));
        assert_eq!(note_texts(&app), ["Saved first"]);

        // The bin deletes a note at once; the undo brings it back.
        let _ = app.update(Message::Navigate(Page::Notes));
        let TreeState::Open(workspace) = &app.tree else {
            panic!("the tree should be open");
        };
        let note = workspace.document.tree().notes().next().unwrap().id;
        let _ = app.update(Message::Notes(notes_page::Message::Delete(note)));
        assert!(shows(&app, "The note was deleted."));
        assert!(note_texts(&app).is_empty());
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        assert_eq!(note_texts(&app), ["Saved first"]);
    }
}
