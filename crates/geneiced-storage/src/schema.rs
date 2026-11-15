//! Versioned schemas and their migrations.
//!
//! The schema version is stored in `PRAGMA user_version` and the file type in
//! `PRAGMA application_id`. Migrations run in order, each in its own
//! transaction. Before an existing file is migrated, a backup copy is written
//! next to it, so that a migration can never lose data.

use std::path::Path;

use rusqlite::Connection;

use crate::error::{Result, StorageError};

/// A kind of Geneiced database file and the migrations that build its schema.
#[derive(Debug)]
pub(crate) struct Schema {
    pub(crate) application_id: i32,
    /// `migrations[n]` upgrades a file from version `n` to version `n + 1`.
    pub(crate) migrations: &'static [&'static str],
}

impl Schema {
    pub(crate) fn version(&self) -> i64 {
        i64::try_from(self.migrations.len()).unwrap_or(i64::MAX)
    }
}

/// "GENT": a Geneiced tree.
pub(crate) const TREE: Schema = Schema {
    application_id: 0x4745_4E54,
    migrations: &[TREE_V1, TREE_V2, TREE_V3, TREE_V4],
};

/// "GENL": the library of a user (settings and last opened tree).
pub(crate) const LIBRARY: Schema = Schema {
    application_id: 0x4745_4E4C,
    migrations: &[LIBRARY_V1],
};

const TREE_V1: &str = r#"
CREATE TABLE person (
    id INTEGER PRIMARY KEY,
    last_name TEXT NOT NULL,
    married_name TEXT,
    sex TEXT NOT NULL CHECK (sex IN ('M', 'F', 'U')),
    profession TEXT NOT NULL,
    picture TEXT,
    notes TEXT NOT NULL
) STRICT;

CREATE TABLE person_name (
    person_id INTEGER NOT NULL REFERENCES person (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('first', 'nickname')),
    position INTEGER NOT NULL CHECK (position >= 0),
    value TEXT NOT NULL,
    PRIMARY KEY (person_id, kind, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE tree (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL,
    root_person_id INTEGER NOT NULL
        REFERENCES person (id) DEFERRABLE INITIALLY DEFERRED
) STRICT;

CREATE TABLE parent_link (
    child_id INTEGER NOT NULL REFERENCES person (id),
    slot INTEGER NOT NULL CHECK (slot IN (1, 2)),
    parent_id INTEGER NOT NULL REFERENCES person (id),
    PRIMARY KEY (child_id, slot),
    CHECK (child_id <> parent_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX parent_link_by_parent ON parent_link (parent_id);

CREATE TABLE place (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE custom_event_type (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE event (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL
        CHECK (kind IN ('birth', 'baptism', 'marriage', 'death', 'custom')),
    custom_type_id INTEGER REFERENCES custom_event_type (id),
    date TEXT NOT NULL,
    date_sort INTEGER,
    place_id INTEGER REFERENCES place (id),
    place_text TEXT,
    description TEXT NOT NULL,
    source TEXT NOT NULL,
    person_id INTEGER NOT NULL REFERENCES person (id),
    partner_id INTEGER REFERENCES person (id),
    CHECK ((kind = 'custom') = (custom_type_id IS NOT NULL)),
    CHECK (place_id IS NULL OR place_text IS NULL),
    CHECK (partner_id IS NULL OR partner_id <> person_id)
) STRICT;

CREATE INDEX event_by_person ON event (person_id);
CREATE INDEX event_by_partner ON event (partner_id) WHERE partner_id IS NOT NULL;
CREATE INDEX event_by_date ON event (date_sort);
"#;

/// View options of the tree (for example the generation limit of the tree
/// view), as key-value pairs.
const TREE_V2: &str = r#"
CREATE TABLE tree_setting (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
"#;

/// Pairs of persons the user marked as not being the same person, so that
/// they are no longer suspected duplicates. `person_a` is the smaller
/// identifier.
const TREE_V3: &str = r#"
CREATE TABLE distinct_pair (
    person_a INTEGER NOT NULL REFERENCES person (id),
    person_b INTEGER NOT NULL REFERENCES person (id),
    PRIMARY KEY (person_a, person_b),
    CHECK (person_a < person_b)
) STRICT, WITHOUT ROWID;

CREATE INDEX distinct_pair_by_b ON distinct_pair (person_b);
"#;

/// The title of nobility of a person: `NULL` when they are not noble, else
/// the title (empty when unknown).
///
/// Couples of parents made of a man and a woman have the man in the first
/// slot from now on: the couples saved the other way round are swapped.
const TREE_V4: &str = r#"
ALTER TABLE person ADD COLUMN noble_title TEXT;

CREATE TEMP TABLE reversed_couple AS
SELECT first.child_id AS child_id, first.parent_id AS woman_id, second.parent_id AS man_id
FROM parent_link AS first
JOIN parent_link AS second ON second.child_id = first.child_id AND second.slot = 2
JOIN person AS woman ON woman.id = first.parent_id
JOIN person AS man ON man.id = second.parent_id
WHERE first.slot = 1 AND woman.sex = 'F' AND man.sex = 'M';

DELETE FROM parent_link WHERE child_id IN (SELECT child_id FROM reversed_couple);
INSERT INTO parent_link (child_id, slot, parent_id)
    SELECT child_id, 1, man_id FROM reversed_couple;
INSERT INTO parent_link (child_id, slot, parent_id)
    SELECT child_id, 2, woman_id FROM reversed_couple;

DROP TABLE reversed_couple;
"#;

const LIBRARY_V1: &str = r#"
CREATE TABLE setting (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
"#;

/// Brings the database at `path`, opened as `connection`, to the latest
/// version of `schema`.
pub(crate) fn migrate(connection: &mut Connection, schema: &Schema, path: &Path) -> Result<()> {
    let application_id: i32 =
        connection.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let latest = schema.version();

    if application_id != schema.application_id {
        let is_empty = application_id == 0 && version == 0 && is_empty(connection)?;
        if !is_empty {
            return Err(StorageError::WrongFileType(path.to_owned()));
        }
    }
    if version > latest {
        return Err(StorageError::NewerFormat {
            path: path.to_owned(),
            found: version,
            supported: latest,
        });
    }
    if version == latest {
        return Ok(());
    }
    if version > 0 {
        backup_before_migration(connection, path, version)?;
    }

    let applied = usize::try_from(version)
        .map_err(|_| StorageError::Corrupted(format!("invalid schema version {version}")))?;
    for (target, migration) in (version + 1..).zip(&schema.migrations[applied..]) {
        tracing::info!(path = %path.display(), target, "migrating database");
        let transaction = connection.transaction()?;
        transaction.execute_batch(migration)?;
        transaction.pragma_update(None, "application_id", schema.application_id)?;
        transaction.pragma_update(None, "user_version", target)?;
        transaction.commit()?;
    }
    Ok(())
}

fn is_empty(connection: &Connection) -> Result<bool> {
    let objects: i64 =
        connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    Ok(objects == 0)
}

/// Writes a consistent copy of the database next to it, named after the
/// version it holds, for example `tree.sqlite.v1.bak`.
fn backup_before_migration(connection: &Connection, path: &Path, version: i64) -> Result<()> {
    let mut file_name = path.file_name().unwrap_or_default().to_os_string();
    file_name.push(format!(".v{version}.bak"));
    let backup = path.with_file_name(file_name);
    if backup.exists() {
        std::fs::remove_file(&backup).map_err(|source| StorageError::io(&backup, source))?;
    }
    let target = backup
        .to_str()
        .ok_or_else(|| StorageError::Corrupted(format!("non UTF-8 path {}", backup.display())))?;
    connection.execute("VACUUM INTO ?1", [target])?;
    tracing::info!(backup = %backup.display(), "backup written before migration");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_V1: &str = "CREATE TABLE item (id INTEGER PRIMARY KEY, label TEXT NOT NULL) STRICT;";
    const TEST_V2: &str = "ALTER TABLE item ADD COLUMN note TEXT NOT NULL DEFAULT '';";
    const TEST_SCHEMA_V1: Schema = Schema {
        application_id: 0x7465_7374,
        migrations: &[TEST_V1],
    };
    const TEST_SCHEMA_V2: Schema = Schema {
        application_id: 0x7465_7374,
        migrations: &[TEST_V1, TEST_V2],
    };

    fn version(connection: &Connection) -> i64 {
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn migrations_upgrade_and_keep_data_with_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TEST_SCHEMA_V1, &path).unwrap();
        assert_eq!(version(&connection), 1);
        connection
            .execute("INSERT INTO item (label) VALUES ('kept')", [])
            .unwrap();

        migrate(&mut connection, &TEST_SCHEMA_V2, &path).unwrap();
        assert_eq!(version(&connection), 2);
        let (label, note): (String, String) = connection
            .query_row("SELECT label, note FROM item", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!((label.as_str(), note.as_str()), ("kept", ""));

        let backup = Connection::open(dir.path().join("test.sqlite.v1.bak")).unwrap();
        assert_eq!(version(&backup), 1);
        let label: String = backup
            .query_row("SELECT label FROM item", [], |row| row.get(0))
            .unwrap();
        assert_eq!(label, "kept");

        // Already up to date: nothing happens.
        migrate(&mut connection, &TEST_SCHEMA_V2, &path).unwrap();
        assert_eq!(version(&connection), 2);
    }

    #[test]
    fn refuses_newer_and_foreign_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TEST_SCHEMA_V2, &path).unwrap();
        assert!(matches!(
            migrate(&mut connection, &TEST_SCHEMA_V1, &path),
            Err(StorageError::NewerFormat {
                found: 2,
                supported: 1,
                ..
            })
        ));

        let foreign_path = dir.path().join("foreign.sqlite");
        let mut foreign = Connection::open(&foreign_path).unwrap();
        foreign
            .execute_batch("CREATE TABLE other (x INTEGER);")
            .unwrap();
        assert!(matches!(
            migrate(&mut foreign, &TEST_SCHEMA_V1, &foreign_path),
            Err(StorageError::WrongFileType(_))
        ));
    }

    #[test]
    fn a_failing_migration_changes_nothing() {
        const BROKEN: Schema = Schema {
            application_id: 0x7465_7374,
            migrations: &[TEST_V1, "CREATE TABLE ok (x INTEGER); THIS IS NOT SQL;"],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        assert!(migrate(&mut connection, &BROKEN, &path).is_err());
        assert_eq!(version(&connection), 1);
        let has_ok: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name = 'ok'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(has_ok, 0);
    }

    #[test]
    fn version_1_trees_are_upgraded_with_a_backup() {
        const TREE_AS_V1: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[TREE_V1],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V1, &path).unwrap();
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes)
                 VALUES (1, 'Corbel', 'F', '', '');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let name: String = connection
            .query_row("SELECT name FROM tree", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "Kept");
        connection
            .execute(
                "INSERT INTO tree_setting (key, value) VALUES ('max_generations', '5')",
                [],
            )
            .unwrap();
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes)
                 VALUES (2, 'Corbel', 'F', '', '');
                 INSERT INTO distinct_pair (person_a, person_b) VALUES (1, 2);",
            )
            .unwrap();
        let backup = Connection::open(dir.path().join("tree.sqlite.v1.bak")).unwrap();
        assert_eq!(version(&backup), 1);
    }

    #[test]
    fn version_3_trees_get_titles_and_the_man_on_the_left() {
        const TREE_AS_V3: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[TREE_V1, TREE_V2, TREE_V3],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V3, &path).unwrap();
        // Child 1: a woman on the left of a man (swapped). Child 2: a woman
        // and a person of unknown sex (kept). Child 3: a man on the left of
        // a woman (kept).
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes) VALUES
                     (1, 'Child', 'U', '', ''), (2, 'Child', 'U', '', ''),
                     (3, 'Child', 'U', '', ''), (4, 'Woman', 'F', '', ''),
                     (5, 'Man', 'M', '', ''), (6, 'Unknown', 'U', '', '');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);
                 INSERT INTO parent_link (child_id, slot, parent_id) VALUES
                     (1, 1, 4), (1, 2, 5), (2, 1, 4), (2, 2, 6), (3, 1, 5), (3, 2, 4);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let links: Vec<(i64, i64, i64)> = connection
            .prepare("SELECT child_id, slot, parent_id FROM parent_link ORDER BY child_id, slot")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            links,
            [
                (1, 1, 5),
                (1, 2, 4),
                (2, 1, 4),
                (2, 2, 6),
                (3, 1, 5),
                (3, 2, 4)
            ]
        );
        let titles: i64 = connection
            .query_row(
                "SELECT count(*) FROM person WHERE noble_title IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(titles, 0);
        let backup = Connection::open(dir.path().join("tree.sqlite.v3.bak")).unwrap();
        assert_eq!(version(&backup), 3);
    }

    #[test]
    fn real_schemas_apply_cleanly() {
        for schema in [&TREE, &LIBRARY] {
            let mut connection = Connection::open_in_memory().unwrap();
            migrate(&mut connection, schema, Path::new(":memory:")).unwrap();
            assert_eq!(version(&connection), schema.version());
        }
    }
}
