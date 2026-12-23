//! The library of a user: their trees, settings and last opened tree.
//!
//! Layout on disk, in the operating system's per-user data directory:
//!
//! ```text
//! library.sqlite              settings and the trees opened last
//! trees/<id>/tree.sqlite      one database per tree
//! trees/<id>/pictures/        pictures copied into the tree
//! trees/<id>/import/          the imported file and the import report
//! ```
//!
//! A tree is first written into `trees/<id>.partial/` and renamed once
//! complete, so that a crash during creation never leaves a broken tree.

use std::fmt;
use std::path::{Path, PathBuf};

use geneiced_core::{
    FamilyTree, Language, LongNames, NameOrder, ParentAges, Person, Settings, ThemePreference,
    TreeSettings, WarningKind, WarningKinds,
};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::autosave::Autosaver;
use crate::error::{Result, StorageError};
use crate::{pictures, schema, tree_file};

#[cfg(windows)]
const APPLICATION_DIR: &str = "Geneiced";
#[cfg(not(windows))]
const APPLICATION_DIR: &str = "geneiced";
const LIBRARY_FILE: &str = "library.sqlite";
const TREES_DIR: &str = "trees";
pub(crate) const TREE_FILE: &str = "tree.sqlite";
pub(crate) const PICTURES_DIR: &str = "pictures";
pub(crate) const PARTIAL_SUFFIX: &str = ".partial";

const KEY_LANGUAGE: &str = "language";
const KEY_THEME: &str = "theme";
const KEY_UNDO_HISTORY_SIZE: &str = "undo_history_size";
const KEY_PARENT_AGE_YOUNGEST: &str = "parent_age_youngest";
const KEY_PARENT_AGE_OLDEST: &str = "parent_age_oldest";
const KEY_CHECK_FOR_UPDATES: &str = "check_for_updates";
/// Whether a complete card needs exact dates (`true`) or vague ones count.
const KEY_STRICT_COMPLETION: &str = "strict_completion";
const KEY_SHOW_MARRIED_NAME: &str = "show_married_name";
const KEY_SHOW_ALL_FIRST_NAMES: &str = "show_all_first_names";
/// How every first name fits on a summary card: [`LongNames::code`].
const KEY_LONG_FIRST_NAMES: &str = "long_first_names";
/// Which name comes first on a summary card: [`NameOrder::code`].
const KEY_CARD_NAME_ORDER: &str = "card_name_order";
/// Whether a person too old to be alive cannot be marked as alive.
const KEY_HIDE_ALIVE_WHEN_TOO_OLD: &str = "hide_alive_when_too_old";
/// Whether the navigation bar shows the pages' names (`true`) or only their
/// icons (`false`).
const KEY_NAVIGATION_EXPANDED: &str = "navigation_expanded";
/// The kinds of data warnings turned off, separated by commas: kinds added
/// by later versions are on.
const KEY_DISABLED_WARNINGS: &str = "disabled_warnings";
const KEY_LAST_TREE: &str = "last_tree";
/// The trees opened most recently, most recent first, separated by commas.
const KEY_RECENT_TREES: &str = "recent_trees";
/// How many recently opened trees are remembered: more than are shown, so
/// that trees removed since leave others to show.
const RECENT_TREES_KEPT: usize = 20;
/// The version the user chose not to be told about again.
const KEY_SKIPPED_VERSION: &str = "skipped_version";

/// Identifies a tree of the library. It is also the name of its folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TreeId(String);

impl TreeId {
    pub(crate) fn generate() -> Self {
        Self(Uuid::new_v4().hyphenated().to_string())
    }

    /// Accepts only the canonical form produced by the library, so that an
    /// identifier can never designate a path outside the library.
    pub fn parse(text: &str) -> Result<Self> {
        match Uuid::try_parse(text) {
            Ok(uuid) if uuid.hyphenated().to_string() == text => Ok(Self(text.to_owned())),
            _ => Err(StorageError::InvalidTreeId(text.to_owned())),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TreeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why a tree of the library cannot be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnavailableReason {
    /// Written by a newer version of Geneiced.
    NewerFormat,
    /// The file is not a Geneiced tree.
    WrongFileType,
    /// The file cannot be read (damaged, locked, inaccessible...).
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeState {
    Available {
        name: String,
    },
    /// The tree exists but cannot be opened.
    Unavailable {
        reason: UnavailableReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeSummary {
    pub id: TreeId,
    pub state: TreeState,
}

/// A tree opened recently that can still be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentTree {
    pub id: TreeId,
    pub name: String,
}

/// A tree loaded in memory, with the worker that saves its changes.
#[derive(Debug)]
pub struct OpenedTree {
    pub id: TreeId,
    pub tree: FamilyTree,
    /// View options saved with the tree.
    pub settings: TreeSettings,
    pub autosaver: Autosaver,
    pub pictures_dir: PathBuf,
}

/// The library of the current user. Cheap to clone: it only holds paths and
/// opens its database for each operation, so it can be used from any thread.
#[derive(Debug, Clone)]
pub struct Library {
    root: PathBuf,
}

impl Library {
    /// The library location in the operating system's per-user data directory.
    pub fn default_root() -> Result<PathBuf> {
        user_data_dir(|name| std::env::var_os(name))
            .map(|dir| dir.join(APPLICATION_DIR))
            .ok_or(StorageError::NoDataDirectory)
    }

    /// Opens the library at `root`, creating it if needed.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let library = Self { root: root.into() };
        let trees = library.trees_dir();
        std::fs::create_dir_all(&trees).map_err(|source| StorageError::io(&trees, source))?;
        library.connect()?;
        Ok(library)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn trees_dir(&self) -> PathBuf {
        self.root.join(TREES_DIR)
    }

    pub(crate) fn tree_dir(&self, id: &TreeId) -> PathBuf {
        self.trees_dir().join(id.as_str())
    }

    fn connect(&self) -> Result<Connection> {
        let path = self.root.join(LIBRARY_FILE);
        let mut connection = Connection::open(&path)?;
        tree_file::configure(&connection)?;
        schema::migrate(&mut connection, &schema::LIBRARY, &path)?;
        Ok(connection)
    }

    /// The trees of the library, sorted by name.
    pub fn trees(&self) -> Result<Vec<TreeSummary>> {
        let dir = self.trees_dir();
        let entries = std::fs::read_dir(&dir).map_err(|source| StorageError::io(&dir, source))?;
        let mut trees = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    tracing::warn!(%error, "skipping an unreadable library entry");
                    continue;
                }
            };
            let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(id) = TreeId::parse(&file_name) else {
                if !file_name.ends_with(PARTIAL_SUFFIX) {
                    tracing::debug!(file_name, "ignoring unexpected entry in the library");
                }
                continue;
            };
            let Some(state) = self.tree_state(&id) else {
                tracing::warn!(%id, "tree folder without database");
                continue;
            };
            trees.push(TreeSummary { id, state });
        }
        trees.sort_by_cached_key(|summary| {
            let name = match &summary.state {
                TreeState::Available { name } => name.to_lowercase(),
                TreeState::Unavailable { .. } => String::new(),
            };
            (name, summary.id.clone())
        });
        Ok(trees)
    }

    /// Whether a tree can be opened, with its name; `None` when it has no
    /// database file.
    fn tree_state(&self, id: &TreeId) -> Option<TreeState> {
        let path = self.tree_dir(id).join(TREE_FILE);
        if !path.is_file() {
            return None;
        }
        let state = match tree_file::open_read_only(&path).and_then(|c| tree_file::read_name(&c)) {
            Ok(name) => TreeState::Available { name },
            Err(error) => {
                tracing::warn!(%id, %error, "tree cannot be read");
                let reason = match error {
                    StorageError::NewerFormat { .. } => UnavailableReason::NewerFormat,
                    StorageError::WrongFileType(_) => UnavailableReason::WrongFileType,
                    _ => UnavailableReason::Unreadable,
                };
                TreeState::Unavailable { reason }
            }
        };
        Some(state)
    }

    /// Creates a tree holding only its root person, and opens it.
    pub fn create_tree(&self, name: &str, root_person: Person) -> Result<OpenedTree> {
        let id = TreeId::generate();
        let partial = self.trees_dir().join(format!("{id}{PARTIAL_SUFFIX}"));
        let result = self.write_partial_tree(&partial, name, root_person);
        let result = result.and_then(|()| {
            let target = self.tree_dir(&id);
            std::fs::rename(&partial, &target).map_err(|source| StorageError::io(&target, source))
        });
        if let Err(error) = result {
            if let Err(cleanup) = std::fs::remove_dir_all(&partial) {
                tracing::warn!(path = %partial.display(), %cleanup, "cannot remove partial tree");
            }
            return Err(error);
        }
        tracing::info!(%id, "tree created");
        self.open_tree(&id)
    }

    fn write_partial_tree(&self, dir: &Path, name: &str, root_person: Person) -> Result<()> {
        let pictures = dir.join(PICTURES_DIR);
        std::fs::create_dir_all(&pictures).map_err(|source| StorageError::io(&pictures, source))?;
        let tree = FamilyTree::new(name.trim(), root_person.normalized());
        let mut connection = tree_file::open(&dir.join(TREE_FILE))?;
        tree_file::write_new(&mut connection, &tree)?;
        tree_file::checkpoint(&connection)?;
        connection.close().map_err(|(_, error)| error)?;
        Ok(())
    }

    /// Loads a tree, migrating it if needed, and remembers it as the last
    /// opened tree, first of the trees opened recently.
    pub fn open_tree(&self, id: &TreeId) -> Result<OpenedTree> {
        let dir = self.tree_dir(id);
        let path = dir.join(TREE_FILE);
        if !path.is_file() {
            return Err(StorageError::TreeNotFound(id.to_string()));
        }
        let connection = tree_file::open(&path)?;
        let tree = tree_file::load(&connection)?;
        let settings = tree_file::load_settings(&connection)?;
        let pictures_dir = dir.join(PICTURES_DIR);
        std::fs::create_dir_all(&pictures_dir)
            .map_err(|source| StorageError::io(&pictures_dir, source))?;
        pictures::tidy(&pictures_dir, &tree);
        let autosaver = Autosaver::spawn(connection, path)?;
        if let Err(error) = self.remember_opened(id) {
            tracing::warn!(%error, "cannot remember the last opened tree");
        }
        tracing::info!(%id, persons = tree.person_count(), "tree opened");
        Ok(OpenedTree {
            id: id.clone(),
            tree,
            settings,
            autosaver,
            pictures_dir,
        })
    }

    /// The last opened tree, if it still exists.
    pub fn last_tree(&self) -> Result<Option<TreeId>> {
        let connection = self.connect()?;
        let Some(value) = get_setting(&connection, KEY_LAST_TREE)? else {
            return Ok(None);
        };
        match TreeId::parse(&value) {
            Ok(id) if self.tree_dir(&id).join(TREE_FILE).is_file() => Ok(Some(id)),
            Ok(_) => Ok(None),
            Err(error) => {
                tracing::warn!(%error, "ignoring invalid last tree");
                Ok(None)
            }
        }
    }

    pub fn set_last_tree(&self, id: Option<&TreeId>) -> Result<()> {
        let connection = self.connect()?;
        match id {
            Some(id) => set_setting(&connection, KEY_LAST_TREE, id.as_str()),
            None => {
                connection.execute("DELETE FROM setting WHERE key = ?1", [KEY_LAST_TREE])?;
                Ok(())
            }
        }
    }

    /// Records `id` as the last opened tree, first of the trees opened
    /// recently.
    fn remember_opened(&self, id: &TreeId) -> Result<()> {
        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        let mut recent = recent_ids(get_setting(&transaction, KEY_RECENT_TREES)?.as_deref());
        recent.retain(|other| other != id);
        recent.insert(0, id.clone());
        recent.truncate(RECENT_TREES_KEPT);
        let recent: Vec<&str> = recent.iter().map(TreeId::as_str).collect();
        set_setting(&transaction, KEY_LAST_TREE, id.as_str())?;
        set_setting(&transaction, KEY_RECENT_TREES, &recent.join(","))?;
        transaction.commit()?;
        Ok(())
    }

    /// The trees opened most recently that can still be opened, most
    /// recent first, with their names: trees removed since or unreadable
    /// are left out.
    pub fn recent_trees(&self) -> Result<Vec<RecentTree>> {
        let connection = self.connect()?;
        let mut recent = recent_ids(get_setting(&connection, KEY_RECENT_TREES)?.as_deref());
        // A library written before the list was kept knows its last tree.
        if recent.is_empty()
            && let Some(last) = get_setting(&connection, KEY_LAST_TREE)?
            && let Ok(id) = TreeId::parse(&last)
        {
            recent.push(id);
        }
        drop(connection);
        Ok(recent
            .into_iter()
            .filter_map(|id| match self.tree_state(&id)? {
                TreeState::Available { name } => Some(RecentTree { id, name }),
                TreeState::Unavailable { .. } => None,
            })
            .collect())
    }

    /// Stored settings. Missing or invalid values fall back to `defaults`.
    pub fn load_settings(&self, defaults: Settings) -> Result<Settings> {
        let connection = self.connect()?;
        let mut settings = defaults;
        if let Some(code) = get_setting(&connection, KEY_LANGUAGE)? {
            match Language::from_code(&code) {
                Some(language) => settings.language = language,
                None => tracing::warn!(code, "ignoring unknown language"),
            }
        }
        if let Some(theme) = get_setting(&connection, KEY_THEME)? {
            settings.theme = match theme.as_str() {
                "light" => Some(ThemePreference::Light),
                "dark" => Some(ThemePreference::Dark),
                "system" => None,
                other => {
                    tracing::warn!(theme = other, "ignoring unknown theme");
                    settings.theme
                }
            };
        }
        if let Some(size) = get_setting(&connection, KEY_UNDO_HISTORY_SIZE)? {
            match size.parse() {
                Ok(size) => settings.set_undo_history_size(size),
                Err(_) => tracing::warn!(size, "ignoring invalid undo history size"),
            }
        }
        let youngest = get_setting(&connection, KEY_PARENT_AGE_YOUNGEST)?;
        let oldest = get_setting(&connection, KEY_PARENT_AGE_OLDEST)?;
        if youngest.is_some() || oldest.is_some() {
            let parse = |value: Option<String>, default: u32| {
                value.map_or(Some(default), |value| value.parse().ok())
            };
            let ages = parse(youngest, settings.parent_ages.youngest())
                .zip(parse(oldest, settings.parent_ages.oldest()))
                .and_then(|(youngest, oldest)| ParentAges::new(youngest, oldest));
            match ages {
                Some(ages) => settings.parent_ages = ages,
                None => tracing::warn!("ignoring invalid parent ages"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_CHECK_FOR_UPDATES)? {
            match value.parse() {
                Ok(check) => settings.check_for_updates = check,
                Err(_) => tracing::warn!(value, "ignoring invalid update check option"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_STRICT_COMPLETION)? {
            match value.parse() {
                Ok(strict) => settings.strict_completion = strict,
                Err(_) => tracing::warn!(value, "ignoring invalid strict completion option"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_SHOW_MARRIED_NAME)? {
            match value.parse() {
                Ok(shown) => settings.card_display.married_name = shown,
                Err(_) => tracing::warn!(value, "ignoring invalid married name option"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_SHOW_ALL_FIRST_NAMES)? {
            match value.parse() {
                Ok(shown) => settings.card_display.all_first_names = shown,
                Err(_) => tracing::warn!(value, "ignoring invalid first names option"),
            }
        }
        if let Some(code) = get_setting(&connection, KEY_LONG_FIRST_NAMES)? {
            match LongNames::from_code(&code) {
                Some(mode) => settings.card_display.long_names = mode,
                None => tracing::warn!(code, "ignoring unknown long first names option"),
            }
        }
        if let Some(code) = get_setting(&connection, KEY_CARD_NAME_ORDER)? {
            match NameOrder::from_code(&code) {
                Some(order) => settings.card_display.name_order = order,
                None => tracing::warn!(code, "ignoring unknown card name order"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_HIDE_ALIVE_WHEN_TOO_OLD)? {
            match value.parse() {
                Ok(hidden) => settings.card_display.hide_alive_when_too_old = hidden,
                Err(_) => tracing::warn!(value, "ignoring invalid alive option"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_NAVIGATION_EXPANDED)? {
            match value.parse() {
                Ok(expanded) => settings.navigation_expanded = expanded,
                Err(_) => tracing::warn!(value, "ignoring invalid navigation bar option"),
            }
        }
        if let Some(value) = get_setting(&connection, KEY_DISABLED_WARNINGS)? {
            settings.warning_kinds = WarningKinds::ALL;
            for code in value
                .split(',')
                .map(str::trim)
                .filter(|code| !code.is_empty())
            {
                match WarningKind::from_code(code) {
                    Some(kind) => settings.warning_kinds.set(kind, false),
                    None => tracing::warn!(code, "ignoring unknown warning kind"),
                }
            }
        }
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        set_setting(&transaction, KEY_LANGUAGE, settings.language.code())?;
        let theme = match settings.theme {
            Some(ThemePreference::Light) => "light",
            Some(ThemePreference::Dark) => "dark",
            None => "system",
        };
        set_setting(&transaction, KEY_THEME, theme)?;
        set_setting(
            &transaction,
            KEY_UNDO_HISTORY_SIZE,
            &settings.undo_history_size().to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_PARENT_AGE_YOUNGEST,
            &settings.parent_ages.youngest().to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_PARENT_AGE_OLDEST,
            &settings.parent_ages.oldest().to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_CHECK_FOR_UPDATES,
            &settings.check_for_updates.to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_STRICT_COMPLETION,
            &settings.strict_completion.to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_SHOW_MARRIED_NAME,
            &settings.card_display.married_name.to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_SHOW_ALL_FIRST_NAMES,
            &settings.card_display.all_first_names.to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_LONG_FIRST_NAMES,
            settings.card_display.long_names.code(),
        )?;
        set_setting(
            &transaction,
            KEY_CARD_NAME_ORDER,
            settings.card_display.name_order.code(),
        )?;
        set_setting(
            &transaction,
            KEY_HIDE_ALIVE_WHEN_TOO_OLD,
            &settings.card_display.hide_alive_when_too_old.to_string(),
        )?;
        set_setting(
            &transaction,
            KEY_NAVIGATION_EXPANDED,
            &settings.navigation_expanded.to_string(),
        )?;
        let disabled: Vec<&str> = settings
            .warning_kinds
            .disabled()
            .map(WarningKind::code)
            .collect();
        set_setting(&transaction, KEY_DISABLED_WARNINGS, &disabled.join(","))?;
        transaction.commit()?;
        Ok(())
    }

    /// The version of Geneiced the user chose not to be told about again,
    /// as it was saved.
    pub fn skipped_version(&self) -> Result<Option<String>> {
        get_setting(&self.connect()?, KEY_SKIPPED_VERSION)
    }

    pub fn set_skipped_version(&self, version: &str) -> Result<()> {
        set_setting(&self.connect()?, KEY_SKIPPED_VERSION, version)
    }
}

/// The operating system's per-user data directory, read from the environment:
/// `%APPDATA%` on Windows, `$XDG_DATA_HOME` or `~/.local/share` elsewhere.
/// Only absolute paths are accepted.
fn user_data_dir(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let absolute = |value: std::ffi::OsString| {
        let path = PathBuf::from(value);
        path.is_absolute().then_some(path)
    };
    if cfg!(windows) {
        var("APPDATA").and_then(absolute)
    } else {
        var("XDG_DATA_HOME").and_then(absolute).or_else(|| {
            var("HOME")
                .and_then(absolute)
                .map(|home| home.join(".local").join("share"))
        })
    }
}

/// The trees of the recently opened list, invalid entries left out.
fn recent_ids(value: Option<&str>) -> Vec<TreeId> {
    value
        .into_iter()
        .flat_map(|value| value.split(','))
        .filter(|id| !id.is_empty())
        .filter_map(|id| match TreeId::parse(id) {
            Ok(id) => Some(id),
            Err(error) => {
                tracing::warn!(%error, "ignoring an invalid recently opened tree");
                None
            }
        })
        .collect()
}

fn get_setting(connection: &Connection, key: &str) -> Result<Option<String>> {
    Ok(connection
        .query_row("SELECT value FROM setting WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

fn set_setting(connection: &Connection, key: &str, value: &str) -> Result<()> {
    connection.execute(
        "INSERT INTO setting (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_data_directory_comes_from_the_environment() {
        use std::ffi::OsString;

        let root = std::env::temp_dir();
        let env = |pairs: &'static [(&'static str, bool)]| {
            let root = root.clone();
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, absolute)| match absolute {
                        true => OsString::from(root.join(name)),
                        false => OsString::from("relative"),
                    })
            }
        };
        if cfg!(windows) {
            assert_eq!(
                user_data_dir(env(&[("APPDATA", true)])),
                Some(root.join("APPDATA"))
            );
            assert_eq!(user_data_dir(env(&[("APPDATA", false)])), None);
        } else {
            assert_eq!(
                user_data_dir(env(&[("XDG_DATA_HOME", true), ("HOME", true)])),
                Some(root.join("XDG_DATA_HOME"))
            );
            assert_eq!(
                user_data_dir(env(&[("XDG_DATA_HOME", false), ("HOME", true)])),
                Some(root.join("HOME").join(".local").join("share"))
            );
        }
        assert_eq!(user_data_dir(env(&[])), None);
    }

    #[test]
    fn tree_ids_are_canonical_uuids() {
        let id = TreeId::generate();
        assert_eq!(TreeId::parse(id.as_str()).unwrap(), id);
        for invalid in [
            "",
            "..",
            "../escape",
            "not-a-uuid",
            "67E55044-10B1-426F-9247-BB680E5FE0C8",
            "67e5504410b1426f9247bb680e5fe0c8",
        ] {
            assert!(TreeId::parse(invalid).is_err(), "{invalid:?}");
        }
    }
}
