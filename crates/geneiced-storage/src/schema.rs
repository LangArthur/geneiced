//! Versioned schemas and their migrations.
//!
//! The schema version is stored in `PRAGMA user_version` and the file type in
//! `PRAGMA application_id`. Migrations run in order, each in its own
//! transaction. Before an existing file is migrated, a backup copy is written
//! next to it, so that a migration can never lose data.

use std::path::Path;

use geneiced_core::person::normalize_profession;
use rusqlite::{Connection, params};

use crate::error::{Result, StorageError};

/// A step upgrading a database file by one version.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Migration {
    Sql(&'static str),
    /// For what SQL cannot do, such as changing the case of letters beyond
    /// ASCII.
    Code(fn(&Connection) -> rusqlite::Result<()>),
}

/// A kind of Geneiced database file and the migrations that build its schema.
#[derive(Debug)]
pub(crate) struct Schema {
    pub(crate) application_id: i32,
    /// `migrations[n]` upgrades a file from version `n` to version `n + 1`.
    pub(crate) migrations: &'static [Migration],
}

impl Schema {
    pub(crate) fn version(&self) -> i64 {
        i64::try_from(self.migrations.len()).unwrap_or(i64::MAX)
    }
}

/// "GENT": a Geneiced tree.
pub(crate) const TREE: Schema = Schema {
    application_id: 0x4745_4E54,
    migrations: &[
        TREE_V1, TREE_V2, TREE_V3, TREE_V4, TREE_V5, TREE_V6, TREE_V7, TREE_V8, TREE_V9, TREE_V10,
        TREE_V11,
    ],
};

/// "GENL": the library of a user (settings and last opened tree).
pub(crate) const LIBRARY: Schema = Schema {
    application_id: 0x4745_4E4C,
    migrations: &[LIBRARY_V1],
};

const TREE_V1: Migration = Migration::Sql(
    r#"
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
"#,
);

/// View options of the tree (for example the generation limit of the tree
/// view), as key-value pairs.
const TREE_V2: Migration = Migration::Sql(
    r#"
CREATE TABLE tree_setting (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
"#,
);

/// Pairs of persons the user marked as not being the same person, so that
/// they are no longer suspected duplicates. `person_a` is the smaller
/// identifier.
const TREE_V3: Migration = Migration::Sql(
    r#"
CREATE TABLE distinct_pair (
    person_a INTEGER NOT NULL REFERENCES person (id),
    person_b INTEGER NOT NULL REFERENCES person (id),
    PRIMARY KEY (person_a, person_b),
    CHECK (person_a < person_b)
) STRICT, WITHOUT ROWID;

CREATE INDEX distinct_pair_by_b ON distinct_pair (person_b);
"#,
);

/// The title of nobility of a person: `NULL` when they are not noble, else
/// the title (empty when unknown).
///
/// Couples of parents made of a man and a woman have the man in the first
/// slot from now on: the couples saved the other way round are swapped.
const TREE_V4: Migration = Migration::Sql(
    r#"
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
"#,
);

/// Families: a child belongs to at most one family, a couple of zero, one or
/// two known parents. The parent links become families: the children of the
/// same parents (a single known parent included) share one, whose slots
/// follow its child with the smallest identifier.
///
/// The persons of an event move to their own table, so that an event can
/// involve any number of persons; the event table is rebuilt without its
/// person columns.
const TREE_V5: Migration = Migration::Sql(
    r#"
CREATE TABLE family (
    id INTEGER PRIMARY KEY,
    first_parent_id INTEGER REFERENCES person (id),
    second_parent_id INTEGER REFERENCES person (id),
    CHECK (first_parent_id IS NULL OR second_parent_id IS NULL
           OR first_parent_id <> second_parent_id)
) STRICT;

CREATE INDEX family_by_first_parent ON family (first_parent_id)
    WHERE first_parent_id IS NOT NULL;
CREATE INDEX family_by_second_parent ON family (second_parent_id)
    WHERE second_parent_id IS NOT NULL;

CREATE TABLE family_child (
    child_id INTEGER PRIMARY KEY REFERENCES person (id),
    family_id INTEGER NOT NULL REFERENCES family (id)
) STRICT;

CREATE INDEX family_child_by_family ON family_child (family_id);

CREATE TEMP TABLE child_parents AS
SELECT child_id, first_id, second_id,
       CASE WHEN first_id IS NULL THEN second_id
            WHEN second_id IS NULL OR first_id < second_id THEN first_id
            ELSE second_id END AS low_id,
       CASE WHEN first_id IS NULL OR second_id IS NULL THEN NULL
            WHEN first_id < second_id THEN second_id
            ELSE first_id END AS high_id
FROM (SELECT child_id,
             max(CASE WHEN slot = 1 THEN parent_id END) AS first_id,
             max(CASE WHEN slot = 2 THEN parent_id END) AS second_id
      FROM parent_link
      GROUP BY child_id);

CREATE TEMP TABLE couple AS
SELECT row_number() OVER (ORDER BY min(child_id)) AS family_id,
       low_id, high_id, min(child_id) AS first_child_id
FROM child_parents
GROUP BY low_id, high_id;

INSERT INTO family (id, first_parent_id, second_parent_id)
SELECT couple.family_id, child_parents.first_id, child_parents.second_id
FROM couple
JOIN child_parents ON child_parents.child_id = couple.first_child_id;

INSERT INTO family_child (child_id, family_id)
SELECT child_parents.child_id, couple.family_id
FROM child_parents
JOIN couple ON couple.low_id = child_parents.low_id
           AND couple.high_id IS child_parents.high_id;

DROP TABLE couple;
DROP TABLE child_parents;
DROP INDEX parent_link_by_parent;
DROP TABLE parent_link;

CREATE TEMP TABLE old_event_person AS
SELECT id AS event_id, 0 AS position, person_id FROM event
UNION ALL
SELECT id, 1, partner_id FROM event WHERE partner_id IS NOT NULL;

CREATE TABLE new_event (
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
    CHECK ((kind = 'custom') = (custom_type_id IS NOT NULL)),
    CHECK (place_id IS NULL OR place_text IS NULL)
) STRICT;

INSERT INTO new_event (id, kind, custom_type_id, date, date_sort, place_id, place_text,
                       description, source)
SELECT id, kind, custom_type_id, date, date_sort, place_id, place_text, description, source
FROM event;

DROP INDEX event_by_person;
DROP INDEX event_by_partner;
DROP INDEX event_by_date;
DROP TABLE event;
ALTER TABLE new_event RENAME TO event;
CREATE INDEX event_by_date ON event (date_sort);

CREATE TABLE event_person (
    event_id INTEGER NOT NULL REFERENCES event (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    person_id INTEGER NOT NULL REFERENCES person (id),
    PRIMARY KEY (event_id, position),
    UNIQUE (event_id, person_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX event_person_by_person ON event_person (person_id);

INSERT INTO event_person (event_id, position, person_id)
SELECT event_id, position, person_id FROM old_event_person;

DROP TABLE old_event_person;
"#,
);

/// The other persons of an event (those present, such as witnesses or
/// godparents), who are not the persons it is about. A custom event is now
/// about one person: the persons after the first one become its other
/// persons, in order.
const TREE_V6: Migration = Migration::Sql(
    r#"
CREATE TABLE event_associate (
    event_id INTEGER NOT NULL REFERENCES event (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    person_id INTEGER NOT NULL REFERENCES person (id),
    PRIMARY KEY (event_id, position),
    UNIQUE (event_id, person_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX event_associate_by_person ON event_associate (person_id);

INSERT INTO event_associate (event_id, position, person_id)
SELECT event_person.event_id,
       row_number() OVER (PARTITION BY event_person.event_id
                          ORDER BY event_person.position) - 1,
       event_person.person_id
FROM event_person
JOIN event ON event.id = event_person.event_id
WHERE event.kind = 'custom' AND event_person.position > 0;

DELETE FROM event_person
WHERE position > 0
  AND event_id IN (SELECT id FROM event WHERE kind = 'custom');
"#,
);

/// Whether a marriage was civil or religious; `NULL` when unknown, and for
/// the other kinds of events. Existing marriages are not specified.
const TREE_V7: Migration = Migration::Sql(
    r#"
ALTER TABLE event ADD COLUMN ceremony TEXT
    CHECK (ceremony IS NULL OR (kind = 'marriage' AND ceremony IN ('civil', 'religious')));
"#,
);

/// Warnings an import left on the values it could not read or had to
/// change: about the date of an event or the picture of a person, with the
/// value as it was in the imported file. The references are checked at the
/// end of a transaction, because an updated event is deleted and inserted
/// again.
const TREE_V8: Migration = Migration::Sql(
    r#"
CREATE TABLE import_warning (
    id INTEGER PRIMARY KEY,
    issue TEXT NOT NULL CHECK (issue IN (
        'date_not_understood', 'julian_date_converted', 'julian_date_kept',
        'republican_date_converted', 'date_qualifier_changed',
        'picture_from_thumbnail', 'picture_not_imported'
    )),
    original TEXT NOT NULL,
    event_id INTEGER REFERENCES event (id) DEFERRABLE INITIALLY DEFERRED,
    person_id INTEGER REFERENCES person (id) DEFERRABLE INITIALLY DEFERRED,
    CHECK ((event_id IS NULL) <> (person_id IS NULL))
) STRICT;

CREATE INDEX import_warning_by_event ON import_warning (event_id);
CREATE INDEX import_warning_by_person ON import_warning (person_id);
"#,
);

/// Notes: Markdown texts with the time they were created (seconds since
/// 1970-01-01 UTC), and their tags, which stay when no note has them.
const TREE_V9: Migration = Migration::Sql(
    r#"
CREATE TABLE tag (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE note (
    id INTEGER PRIMARY KEY,
    created INTEGER NOT NULL,
    text TEXT NOT NULL
) STRICT;

CREATE TABLE note_tag (
    note_id INTEGER NOT NULL REFERENCES note (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    tag_id INTEGER NOT NULL REFERENCES tag (id),
    PRIMARY KEY (note_id, position),
    UNIQUE (note_id, tag_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX note_tag_by_tag ON note_tag (tag_id);
"#,
);

const LIBRARY_V1: Migration = Migration::Sql(
    r#"
CREATE TABLE setting (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
"#,
);

/// Professions are stored in lowercase from now on.
const TREE_V10: Migration = Migration::Code(lowercase_professions);

/// Whether a person was marked as alive: nobody is in the trees saved before.
const TREE_V11: Migration = Migration::Sql(
    "ALTER TABLE person ADD COLUMN alive INTEGER NOT NULL DEFAULT 0 CHECK (alive IN (0, 1));",
);

fn lowercase_professions(connection: &Connection) -> rusqlite::Result<()> {
    let persons: Vec<(i64, String)> = connection
        .prepare("SELECT id, profession FROM person")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut update = connection.prepare("UPDATE person SET profession = ?2 WHERE id = ?1")?;
    for (id, profession) in persons {
        let lowercase = normalize_profession(&profession);
        if lowercase != profession {
            update.execute(params![id, lowercase])?;
        }
    }
    Ok(())
}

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
        match migration {
            Migration::Sql(sql) => transaction.execute_batch(sql)?,
            Migration::Code(step) => step(&transaction)?,
        }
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

    const TEST_V1: Migration =
        Migration::Sql("CREATE TABLE item (id INTEGER PRIMARY KEY, label TEXT NOT NULL) STRICT;");
    const TEST_V2: Migration =
        Migration::Sql("ALTER TABLE item ADD COLUMN note TEXT NOT NULL DEFAULT '';");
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
            migrations: &[
                TEST_V1,
                Migration::Sql("CREATE TABLE ok (x INTEGER); THIS IS NOT SQL;"),
            ],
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
        const TREE_AS_V4: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[TREE_V1, TREE_V2, TREE_V3, TREE_V4],
        };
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

        migrate(&mut connection, &TREE_AS_V4, &path).unwrap();
        assert_eq!(version(&connection), 4);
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
    fn version_4_trees_get_families_and_persons_of_events() {
        const TREE_AS_V4: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[TREE_V1, TREE_V2, TREE_V3, TREE_V4],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V4, &path).unwrap();
        // Children 1, 2 and 3 of the couple 5 and 4 (3 with the slots the
        // other way round); children 6 and 7 of 4 alone, in either slot; 8
        // without parents.
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes)
                     WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM n WHERE value < 8)
                     SELECT value, 'Person', 'U', '', '' FROM n;
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);
                 INSERT INTO parent_link (child_id, slot, parent_id) VALUES
                     (1, 1, 5), (1, 2, 4), (2, 1, 5), (2, 2, 4), (3, 1, 4), (3, 2, 5),
                     (6, 2, 4), (7, 1, 4);
                 INSERT INTO event (id, kind, date, description, source, person_id, partner_id)
                 VALUES (1, 'birth', '', '', '', 1, NULL),
                        (2, 'marriage', '1850', 'Church', '', 5, 4);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let rows = |sql: &str| -> Vec<(i64, Option<i64>, Option<i64>)> {
            connection
                .prepare(sql)
                .unwrap()
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        assert_eq!(
            rows("SELECT id, first_parent_id, second_parent_id FROM family ORDER BY id"),
            [(1, Some(5), Some(4)), (2, None, Some(4))]
        );
        assert_eq!(
            rows("SELECT child_id, family_id, NULL FROM family_child ORDER BY child_id"),
            [
                (1, Some(1), None),
                (2, Some(1), None),
                (3, Some(1), None),
                (6, Some(2), None),
                (7, Some(2), None)
            ]
        );
        assert_eq!(
            rows(
                "SELECT event_id, position, person_id FROM event_person ORDER BY event_id, position"
            ),
            [
                (1, Some(0), Some(1)),
                (2, Some(0), Some(5)),
                (2, Some(1), Some(4))
            ]
        );
        let description: String = connection
            .query_row("SELECT description FROM event WHERE id = 2", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(description, "Church");
        let backup = Connection::open(dir.path().join("tree.sqlite.v4.bak")).unwrap();
        assert_eq!(version(&backup), 4);
    }

    #[test]
    fn version_5_trees_get_the_other_persons_of_custom_events() {
        const TREE_AS_V5: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[TREE_V1, TREE_V2, TREE_V3, TREE_V4, TREE_V5],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V5, &path).unwrap();
        // A census of 3 with 1 and 2, a census of 1 alone, a marriage of 1
        // and 2.
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes) VALUES
                     (1, 'Person', 'U', '', ''), (2, 'Person', 'U', '', ''),
                     (3, 'Person', 'U', '', '');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);
                 INSERT INTO custom_event_type (id, name) VALUES (1, 'Census');
                 INSERT INTO event (id, kind, custom_type_id, date, description, source) VALUES
                     (1, 'custom', 1, '', 'Kept', ''), (2, 'custom', 1, '', '', ''),
                     (3, 'marriage', NULL, '', '', '');
                 INSERT INTO event_person (event_id, position, person_id) VALUES
                     (1, 0, 3), (1, 1, 1), (1, 2, 2), (2, 0, 1), (3, 0, 1), (3, 1, 2);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let rows = |sql: &str| -> Vec<(i64, i64, i64)> {
            connection
                .prepare(sql)
                .unwrap()
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        assert_eq!(
            rows(
                "SELECT event_id, position, person_id FROM event_person ORDER BY event_id, position"
            ),
            [(1, 0, 3), (2, 0, 1), (3, 0, 1), (3, 1, 2)]
        );
        assert_eq!(
            rows(
                "SELECT event_id, position, person_id FROM event_associate
                 ORDER BY event_id, position"
            ),
            [(1, 0, 1), (1, 1, 2)]
        );
        let description: String = connection
            .query_row("SELECT description FROM event WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(description, "Kept");
        let backup = Connection::open(dir.path().join("tree.sqlite.v5.bak")).unwrap();
        assert_eq!(version(&backup), 5);
    }

    #[test]
    fn version_6_marriages_have_no_ceremony() {
        const TREE_AS_V6: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[TREE_V1, TREE_V2, TREE_V3, TREE_V4, TREE_V5, TREE_V6],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V6, &path).unwrap();
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes) VALUES
                     (1, 'Person', 'U', '', ''), (2, 'Person', 'U', '', '');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);
                 INSERT INTO event (id, kind, date, description, source) VALUES
                     (1, 'marriage', '', 'Kept', ''), (2, 'baptism', '', '', '');
                 INSERT INTO event_person (event_id, position, person_id) VALUES
                     (1, 0, 1), (1, 1, 2), (2, 0, 1);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let ceremonies: Vec<Option<String>> = connection
            .prepare("SELECT ceremony FROM event ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(ceremonies, [None, None]);
        let set = |id: i64, ceremony: &str| {
            connection.execute(
                "UPDATE event SET ceremony = ?2 WHERE id = ?1",
                rusqlite::params![id, ceremony],
            )
        };
        set(1, "religious").unwrap();
        // Only a marriage has a ceremony, and only a known one.
        assert!(set(1, "secret").is_err());
        assert!(set(2, "civil").is_err());
        let backup = Connection::open(dir.path().join("tree.sqlite.v6.bak")).unwrap();
        assert_eq!(version(&backup), 6);
    }

    #[test]
    fn version_8_trees_get_notes_and_tags() {
        const TREE_AS_V8: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[
                TREE_V1, TREE_V2, TREE_V3, TREE_V4, TREE_V5, TREE_V6, TREE_V7, TREE_V8,
            ],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V8, &path).unwrap();
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes) VALUES
                     (1, 'Person', 'U', '', 'Kept');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let notes: String = connection
            .query_row("SELECT notes FROM person WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(notes, "Kept");
        connection
            .execute_batch(
                "INSERT INTO tag (id, name) VALUES (1, 'Sources');
                 INSERT INTO note (id, created, text) VALUES (1, 0, 'Text');
                 INSERT INTO note_tag (note_id, position, tag_id) VALUES (1, 0, 1);",
            )
            .unwrap();
        // A tag is given once to a note, and leaves with it.
        assert!(
            connection
                .execute(
                    "INSERT INTO note_tag (note_id, position, tag_id) VALUES (1, 1, 1)",
                    [],
                )
                .is_err()
        );
        connection
            .execute("DELETE FROM note WHERE id = 1", [])
            .unwrap();
        let links: i64 = connection
            .query_row("SELECT count(*) FROM note_tag", [], |row| row.get(0))
            .unwrap();
        assert_eq!(links, 0);
        let backup = Connection::open(dir.path().join("tree.sqlite.v8.bak")).unwrap();
        assert_eq!(version(&backup), 8);
    }

    #[test]
    fn version_9_professions_become_lowercase() {
        const TREE_AS_V9: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[
                TREE_V1, TREE_V2, TREE_V3, TREE_V4, TREE_V5, TREE_V6, TREE_V7, TREE_V8, TREE_V9,
            ],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V9, &path).unwrap();
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes) VALUES
                     (1, 'Corbel', 'U', 'Écuyer du Roi, LABOUREUR', 'Kept'),
                     (2, 'Corbel', 'U', 'tisserand', ''),
                     (3, 'Corbel', 'U', '', '');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let persons: Vec<(String, String)> = connection
            .prepare("SELECT profession, notes FROM person ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            persons,
            [
                ("écuyer du roi, laboureur".to_owned(), "Kept".to_owned()),
                ("tisserand".to_owned(), String::new()),
                (String::new(), String::new()),
            ]
        );
        let backup = Connection::open(dir.path().join("tree.sqlite.v9.bak")).unwrap();
        let kept: String = backup
            .query_row("SELECT profession FROM person WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kept, "Écuyer du Roi, LABOUREUR");
    }

    #[test]
    fn version_10_persons_are_not_marked_as_alive() {
        const TREE_AS_V10: Schema = Schema {
            application_id: TREE.application_id,
            migrations: &[
                TREE_V1, TREE_V2, TREE_V3, TREE_V4, TREE_V5, TREE_V6, TREE_V7, TREE_V8, TREE_V9,
                TREE_V10,
            ],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.sqlite");
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &TREE_AS_V10, &path).unwrap();
        connection
            .execute_batch(
                "INSERT INTO person (id, last_name, sex, profession, notes) VALUES
                     (1, 'Corbel', 'U', '', 'Kept');
                 INSERT INTO tree (id, name, root_person_id) VALUES (1, 'Kept', 1);",
            )
            .unwrap();

        migrate(&mut connection, &TREE, &path).unwrap();
        assert_eq!(version(&connection), TREE.version());
        let person: (String, bool) = connection
            .query_row("SELECT notes, alive FROM person", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(person, ("Kept".to_owned(), false));
        let backup = Connection::open(dir.path().join("tree.sqlite.v10.bak")).unwrap();
        assert_eq!(version(&backup), 10);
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
