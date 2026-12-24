//! Reading and writing one tree database file.

use std::path::Path;

use std::collections::HashMap;

use geneiced_core::{
    Ceremony, CustomEventType, Date, DistinctPair, Event, EventId, EventKind, EventPlace,
    EventTypeId, Family, FamilyId, FamilyTree, ImportIssue, ImportSubject, ImportWarning,
    ImportWarningId, Note, NoteId, Operation, ParentSlot, Parents, Participants, Person, PersonId,
    PictureFile, Place, PlaceId, Sex, Tag, TagId, TreeParts, TreeSettings,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};

use crate::error::{Result, StorageError};
use crate::schema;

/// Opens (or creates) a tree file for reading and writing, migrating it to
/// the latest schema.
pub(crate) fn open(path: &Path) -> Result<Connection> {
    let mut connection = Connection::open(path)?;
    configure(&connection)?;
    schema::migrate(&mut connection, &schema::TREE, path)?;
    Ok(connection)
}

/// Opens an existing tree file read-only, without migrating it.
pub(crate) fn open_read_only(path: &Path) -> Result<Connection> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    let application_id: i32 =
        connection.pragma_query_value(None, "application_id", |row| row.get(0))?;
    if application_id != schema::TREE.application_id {
        return Err(StorageError::WrongFileType(path.to_owned()));
    }
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > schema::TREE.version() {
        return Err(StorageError::NewerFormat {
            path: path.to_owned(),
            found: version,
            supported: schema::TREE.version(),
        });
    }
    Ok(connection)
}

/// Settings that make every committed transaction durable and crash-safe.
pub(crate) fn configure(connection: &Connection) -> Result<()> {
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

/// Moves the content of the write-ahead log into the database file.
pub(crate) fn checkpoint(connection: &Connection) -> Result<()> {
    connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(())
}

pub(crate) fn read_name(connection: &Connection) -> Result<String> {
    connection
        .query_row("SELECT name FROM tree WHERE id = 1", [], |row| row.get(0))
        .optional()?
        .ok_or_else(|| StorageError::Corrupted("the tree has no header row".into()))
}

const KEY_MAX_GENERATIONS: &str = "max_generations";
/// `true` when the tree view shows the selected person's close relatives.
const KEY_CLOSE_RELATIVES: &str = "show_close_relatives";
/// The option before it showed uncles and aunts: the siblings only. Read
/// when the new key is missing, removed when the settings are saved.
const KEY_SHOW_SIBLINGS: &str = "show_siblings";
/// Event types hidden on the timeline, as a comma-separated list of codes
/// (see [`timeline_type_code`]).
const KEY_TIMELINE_HIDDEN: &str = "timeline_hidden_types";
/// `true` when the timeline shows the events of outside persons only.
const KEY_TIMELINE_OUTSIDE: &str = "timeline_include_outside";

/// View options of the tree. Missing or invalid values fall back to the
/// defaults: they are preferences, not data.
pub(crate) fn load_settings(connection: &Connection) -> Result<TreeSettings> {
    let mut settings = TreeSettings::default();
    if let Some(value) = read_setting(connection, KEY_MAX_GENERATIONS)? {
        match value.parse::<u32>() {
            Ok(limit) => settings.tree_view.set_max_generations(Some(limit)),
            Err(_) => tracing::warn!(value, "ignoring invalid generation limit"),
        }
    }
    let close_relatives = match read_setting(connection, KEY_CLOSE_RELATIVES)? {
        Some(value) => Some(value),
        None => read_setting(connection, KEY_SHOW_SIBLINGS)?,
    };
    if let Some(value) = close_relatives {
        match value.parse::<bool>() {
            Ok(shown) => settings.tree_view.set_show_close_relatives(shown),
            Err(_) => tracing::warn!(value, "ignoring invalid close relatives option"),
        }
    }
    if let Some(value) = read_setting(connection, KEY_TIMELINE_OUTSIDE)? {
        match value.parse::<bool>() {
            Ok(included) => settings.timeline.set_include_outside(included),
            Err(_) => tracing::warn!(value, "ignoring invalid timeline option"),
        }
    }
    if let Some(value) = read_setting(connection, KEY_TIMELINE_HIDDEN)? {
        for code in value.split(',').filter(|code| !code.is_empty()) {
            match parse_timeline_type(code) {
                Some(kind) => settings.timeline.set_shown(kind, false),
                None => tracing::warn!(code, "ignoring invalid hidden timeline type"),
            }
        }
    }
    Ok(settings)
}

pub(crate) fn save_settings(connection: &mut Connection, settings: &TreeSettings) -> Result<()> {
    let transaction = connection.transaction()?;
    let max_generations = settings
        .tree_view
        .max_generations()
        .map(|limit| limit.to_string());
    write_setting(&transaction, KEY_MAX_GENERATIONS, max_generations)?;
    write_setting(
        &transaction,
        KEY_CLOSE_RELATIVES,
        settings
            .tree_view
            .show_close_relatives()
            .then(|| "true".to_owned()),
    )?;
    write_setting(&transaction, KEY_SHOW_SIBLINGS, None)?;
    write_setting(
        &transaction,
        KEY_TIMELINE_OUTSIDE,
        settings
            .timeline
            .include_outside()
            .then(|| "true".to_owned()),
    )?;
    let hidden: Vec<String> = settings.timeline.hidden().map(timeline_type_code).collect();
    write_setting(
        &transaction,
        KEY_TIMELINE_HIDDEN,
        (!hidden.is_empty()).then(|| hidden.join(",")),
    )?;
    transaction.commit()?;
    Ok(())
}

fn read_setting(connection: &Connection, key: &str) -> Result<Option<String>> {
    Ok(connection
        .query_row(
            "SELECT value FROM tree_setting WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?)
}

/// Stores `value` under `key`, or removes the key for `None`.
fn write_setting(transaction: &Transaction<'_>, key: &str, value: Option<String>) -> Result<()> {
    match value {
        Some(value) => transaction.execute(
            "INSERT INTO tree_setting (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?,
        None => transaction.execute("DELETE FROM tree_setting WHERE key = ?1", [key])?,
    };
    Ok(())
}

/// Code of an event type in the timeline settings: the code stored in the
/// event table, followed by `:<id>` for custom types.
fn timeline_type_code(kind: EventKind) -> String {
    match event_kind_code(kind) {
        (code, Some(id)) => format!("{code}:{id}"),
        (code, None) => code.to_owned(),
    }
}

fn parse_timeline_type(code: &str) -> Option<EventKind> {
    let (code, custom_type) = match code.split_once(':') {
        Some((code, id)) => (code, Some(id.parse::<i64>().ok()?)),
        None => (code, None),
    };
    parse_event_kind(code, custom_type).ok()
}

/// Writes a whole tree into an empty, migrated database.
pub(crate) fn write_new(connection: &mut Connection, tree: &FamilyTree) -> Result<()> {
    let parts = tree.to_parts();
    let transaction = connection.transaction()?;
    for event_type in &parts.event_types {
        insert_event_type(&transaction, event_type)?;
    }
    for place in &parts.places {
        insert_place(&transaction, place)?;
    }
    for person in &parts.persons {
        insert_person(&transaction, person)?;
    }
    for family in &parts.families {
        insert_family(&transaction, family)?;
    }
    for (child, family) in &parts.family_children {
        set_child_family(&transaction, *child, Some(*family))?;
    }
    for event in &parts.events {
        insert_event(&transaction, event)?;
    }
    for pair in &parts.distinct_pairs {
        insert_distinct_pair(&transaction, *pair)?;
    }
    for warning in &parts.import_warnings {
        insert_import_warning(&transaction, warning)?;
    }
    for tag in &parts.tags {
        insert_tag(&transaction, tag)?;
    }
    for note in &parts.notes {
        insert_note(&transaction, note)?;
    }
    transaction.execute(
        "INSERT INTO tree (id, name, root_person_id) VALUES (1, ?1, ?2)",
        params![parts.name, tree.root().raw()],
    )?;
    transaction.commit()?;
    Ok(())
}

/// Applies operations in a single transaction: all of them, or none.
pub(crate) fn apply(connection: &mut Connection, operations: &[Operation]) -> Result<()> {
    let transaction = connection.transaction()?;
    for operation in operations {
        apply_one(&transaction, operation)?;
    }
    transaction.commit()?;
    Ok(())
}

fn apply_one(tx: &Transaction<'_>, operation: &Operation) -> Result<()> {
    match operation {
        Operation::RenameTree { new, .. } => expect_one(
            tx.execute("UPDATE tree SET name = ?1 WHERE id = 1", [new])?,
            "rename tree",
        ),
        Operation::SetRoot { new, .. } => expect_one(
            tx.execute(
                "UPDATE tree SET root_person_id = ?1 WHERE id = 1",
                [new.raw()],
            )?,
            "set root person",
        ),
        Operation::InsertPerson(person) => insert_person(tx, person),
        Operation::RemovePerson(person) => expect_one(
            tx.execute("DELETE FROM person WHERE id = ?1", [person.id.raw()])?,
            "remove person",
        ),
        Operation::UpdatePerson { new, .. } => update_person(tx, new),
        Operation::InsertFamily(family) => insert_family(tx, family),
        Operation::RemoveFamily(family) => expect_one(
            tx.execute("DELETE FROM family WHERE id = ?1", [family.id.raw()])?,
            "remove family",
        ),
        Operation::SetFamilyParent {
            family, slot, new, ..
        } => {
            let sql = match slot {
                ParentSlot::First => "UPDATE family SET first_parent_id = ?2 WHERE id = ?1",
                ParentSlot::Second => "UPDATE family SET second_parent_id = ?2 WHERE id = ?1",
            };
            expect_one(
                tx.execute(sql, params![family.raw(), new.map(PersonId::raw)])?,
                "set family parent",
            )
        }
        Operation::SetChildFamily { child, new, .. } => set_child_family(tx, *child, *new),
        Operation::InsertEvent(event) => insert_event(tx, event),
        Operation::RemoveEvent(event) => expect_one(
            tx.execute("DELETE FROM event WHERE id = ?1", [event.id.raw()])?,
            "remove event",
        ),
        Operation::UpdateEvent { new, .. } => {
            expect_one(
                tx.execute("DELETE FROM event WHERE id = ?1", [new.id.raw()])?,
                "update event",
            )?;
            insert_event(tx, new)
        }
        Operation::InsertPlace(place) => insert_place(tx, place),
        Operation::RemovePlace(place) => expect_one(
            tx.execute("DELETE FROM place WHERE id = ?1", [place.id.raw()])?,
            "remove place",
        ),
        Operation::UpdatePlace { new, .. } => expect_one(
            tx.execute(
                "UPDATE place SET name = ?2 WHERE id = ?1",
                params![new.id.raw(), new.name],
            )?,
            "update place",
        ),
        Operation::InsertEventType(event_type) => insert_event_type(tx, event_type),
        Operation::RemoveEventType(event_type) => expect_one(
            tx.execute(
                "DELETE FROM custom_event_type WHERE id = ?1",
                [event_type.id.raw()],
            )?,
            "remove event type",
        ),
        Operation::UpdateEventType { new, .. } => expect_one(
            tx.execute(
                "UPDATE custom_event_type SET name = ?2 WHERE id = ?1",
                params![new.id.raw(), new.name],
            )?,
            "update event type",
        ),
        Operation::MarkDistinct(pair) => insert_distinct_pair(tx, *pair),
        Operation::UnmarkDistinct(pair) => expect_one(
            tx.execute(
                "DELETE FROM distinct_pair WHERE person_a = ?1 AND person_b = ?2",
                params![pair.first().raw(), pair.second().raw()],
            )?,
            "unmark distinct persons",
        ),
        Operation::InsertImportWarning(warning) => insert_import_warning(tx, warning),
        Operation::RemoveImportWarning(warning) => expect_one(
            tx.execute(
                "DELETE FROM import_warning WHERE id = ?1",
                [warning.id.raw()],
            )?,
            "remove import warning",
        ),
        Operation::InsertNote(note) => insert_note(tx, note),
        Operation::RemoveNote(note) => expect_one(
            tx.execute("DELETE FROM note WHERE id = ?1", [note.id.raw()])?,
            "remove note",
        ),
        Operation::UpdateNote { new, .. } => {
            expect_one(
                tx.execute(
                    "UPDATE note SET created = ?2, text = ?3 WHERE id = ?1",
                    params![new.id.raw(), new.created, new.text],
                )?,
                "update note",
            )?;
            tx.execute("DELETE FROM note_tag WHERE note_id = ?1", [new.id.raw()])?;
            insert_note_tags(tx, new)
        }
        Operation::InsertTag(tag) => insert_tag(tx, tag),
        Operation::RemoveTag(tag) => expect_one(
            tx.execute("DELETE FROM tag WHERE id = ?1", [tag.id.raw()])?,
            "remove tag",
        ),
    }
}

fn insert_note(tx: &Transaction<'_>, note: &Note) -> Result<()> {
    tx.execute(
        "INSERT INTO note (id, created, text) VALUES (?1, ?2, ?3)",
        params![note.id.raw(), note.created, note.text],
    )?;
    insert_note_tags(tx, note)
}

fn insert_note_tags(tx: &Transaction<'_>, note: &Note) -> Result<()> {
    let mut statement =
        tx.prepare_cached("INSERT INTO note_tag (note_id, position, tag_id) VALUES (?1, ?2, ?3)")?;
    for (position, tag) in (0_i64..).zip(&note.tags) {
        statement.execute(params![note.id.raw(), position, tag.raw()])?;
    }
    Ok(())
}

fn insert_tag(tx: &Transaction<'_>, tag: &Tag) -> Result<()> {
    tx.execute(
        "INSERT INTO tag (id, name) VALUES (?1, ?2)",
        params![tag.id.raw(), tag.name],
    )?;
    Ok(())
}

fn insert_import_warning(tx: &Transaction<'_>, warning: &ImportWarning) -> Result<()> {
    let (event, person) = match warning.subject {
        ImportSubject::EventDate(event) => (Some(event.raw()), None),
        ImportSubject::Picture(person) => (None, Some(person.raw())),
    };
    tx.execute(
        "INSERT INTO import_warning (id, issue, original, event_id, person_id)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            warning.id.raw(),
            issue_code(warning.issue),
            warning.original,
            event,
            person
        ],
    )?;
    Ok(())
}

fn insert_distinct_pair(tx: &Transaction<'_>, pair: DistinctPair) -> Result<()> {
    tx.execute(
        "INSERT INTO distinct_pair (person_a, person_b) VALUES (?1, ?2)",
        params![pair.first().raw(), pair.second().raw()],
    )?;
    Ok(())
}

/// The database must mirror the in-memory tree exactly: a write that does not
/// touch exactly one row means they diverged.
fn expect_one(rows: usize, what: &str) -> Result<()> {
    if rows == 1 {
        Ok(())
    } else {
        Err(StorageError::Corrupted(format!(
            "{what} changed {rows} rows instead of one"
        )))
    }
}

fn insert_person(tx: &Transaction<'_>, person: &Person) -> Result<()> {
    tx.execute(
        "INSERT INTO person
             (id, last_name, married_name, sex, profession, picture, notes, noble_title, alive)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            person.id.raw(),
            person.last_name,
            person.married_name,
            sex_code(person.sex),
            professions_text(person),
            person.picture.as_ref().map(PictureFile::as_str),
            person.notes,
            person.noble_title,
            person.alive,
        ],
    )?;
    insert_names(tx, person)
}

fn update_person(tx: &Transaction<'_>, person: &Person) -> Result<()> {
    expect_one(
        tx.execute(
            "UPDATE person SET last_name = ?2, married_name = ?3, sex = ?4, profession = ?5,
                    picture = ?6, notes = ?7, noble_title = ?8, alive = ?9
             WHERE id = ?1",
            params![
                person.id.raw(),
                person.last_name,
                person.married_name,
                sex_code(person.sex),
                professions_text(person),
                person.picture.as_ref().map(PictureFile::as_str),
                person.notes,
                person.noble_title,
                person.alive,
            ],
        )?,
        "update person",
    )?;
    tx.execute(
        "DELETE FROM person_name WHERE person_id = ?1",
        [person.id.raw()],
    )?;
    insert_names(tx, person)
}

/// The `profession` column holds the professions separated by commas, the
/// separator the user types them with, so that no profession contains one.
fn professions_text(person: &Person) -> String {
    person.professions.join(", ")
}

/// The professions of a `profession` column.
fn professions_of(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|profession| !profession.is_empty())
        .map(str::to_owned)
        .collect()
}

fn insert_names(tx: &Transaction<'_>, person: &Person) -> Result<()> {
    let mut statement = tx.prepare_cached(
        "INSERT INTO person_name (person_id, kind, position, value) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (kind, names) in [
        ("first", &person.first_names),
        ("nickname", &person.nicknames),
    ] {
        for (position, value) in names.iter().enumerate() {
            let position = i64::try_from(position)
                .map_err(|_| StorageError::Corrupted("too many names".into()))?;
            statement.execute(params![person.id.raw(), kind, position, value])?;
        }
    }
    Ok(())
}

fn insert_family(tx: &Transaction<'_>, family: &Family) -> Result<()> {
    tx.execute(
        "INSERT INTO family (id, first_parent_id, second_parent_id) VALUES (?1, ?2, ?3)",
        params![
            family.id.raw(),
            family.parents.first.map(PersonId::raw),
            family.parents.second.map(PersonId::raw),
        ],
    )?;
    Ok(())
}

fn set_child_family(tx: &Transaction<'_>, child: PersonId, family: Option<FamilyId>) -> Result<()> {
    match family {
        Some(family) => {
            tx.execute(
                "INSERT INTO family_child (child_id, family_id) VALUES (?1, ?2)
                 ON CONFLICT (child_id) DO UPDATE SET family_id = excluded.family_id",
                params![child.raw(), family.raw()],
            )?;
            Ok(())
        }
        None => expect_one(
            tx.execute(
                "DELETE FROM family_child WHERE child_id = ?1",
                [child.raw()],
            )?,
            "leave family",
        ),
    }
}

fn insert_event(tx: &Transaction<'_>, event: &Event) -> Result<()> {
    let (kind, custom_type) = event_kind_code(event.kind);
    let (place_id, place_text) = match &event.place {
        None => (None, None),
        Some(EventPlace::Record(id)) => (Some(id.raw()), None),
        Some(EventPlace::FreeText(text)) => (None, Some(text.as_str())),
    };
    tx.prepare_cached(
        "INSERT INTO event (id, kind, custom_type_id, date, date_sort, place_id, place_text,
                            description, source, ceremony)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?
    .execute(params![
        event.id.raw(),
        kind,
        custom_type,
        event.date.encode(),
        event.date.sort_key().map(|key| key.raw()),
        place_id,
        place_text,
        event.description,
        event.source,
        event.ceremony.map(ceremony_code),
    ])?;
    for (sql, persons) in [
        (
            "INSERT INTO event_person (event_id, position, person_id) VALUES (?1, ?2, ?3)",
            event.participants.as_slice(),
        ),
        (
            "INSERT INTO event_associate (event_id, position, person_id) VALUES (?1, ?2, ?3)",
            event.associates.as_slice(),
        ),
    ] {
        let mut statement = tx.prepare_cached(sql)?;
        for (position, person) in persons.iter().enumerate() {
            let position = i64::try_from(position)
                .map_err(|_| StorageError::Corrupted("too many persons in an event".into()))?;
            statement.execute(params![event.id.raw(), position, person.raw()])?;
        }
    }
    Ok(())
}

fn insert_place(tx: &Transaction<'_>, place: &Place) -> Result<()> {
    tx.execute(
        "INSERT INTO place (id, name) VALUES (?1, ?2)",
        params![place.id.raw(), place.name],
    )?;
    Ok(())
}

fn insert_event_type(tx: &Transaction<'_>, event_type: &CustomEventType) -> Result<()> {
    tx.execute(
        "INSERT INTO custom_event_type (id, name) VALUES (?1, ?2)",
        params![event_type.id.raw(), event_type.name],
    )?;
    Ok(())
}

/// Reads a whole tree into memory.
pub(crate) fn load(connection: &Connection) -> Result<FamilyTree> {
    let (name, root): (String, i64) = connection
        .query_row(
            "SELECT name, root_person_id FROM tree WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| StorageError::Corrupted("the tree has no header row".into()))?;
    let mut parts = TreeParts {
        name,
        root: Some(PersonId::from_raw(root)),
        ..TreeParts::default()
    };

    parts.event_types = connection
        .prepare("SELECT id, name FROM custom_event_type")?
        .query_map([], |row| {
            Ok(CustomEventType {
                id: EventTypeId::from_raw(row.get(0)?),
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    parts.places = connection
        .prepare("SELECT id, name FROM place")?
        .query_map([], |row| {
            Ok(Place {
                id: PlaceId::from_raw(row.get(0)?),
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    parts.persons = load_persons(connection)?;

    parts.families = connection
        .prepare("SELECT id, first_parent_id, second_parent_id FROM family")?
        .query_map([], |row| {
            Ok(Family {
                id: FamilyId::from_raw(row.get(0)?),
                parents: Parents {
                    first: row.get::<_, Option<i64>>(1)?.map(PersonId::from_raw),
                    second: row.get::<_, Option<i64>>(2)?.map(PersonId::from_raw),
                },
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    parts.family_children = connection
        .prepare("SELECT child_id, family_id FROM family_child")?
        .query_map([], |row| {
            Ok((
                PersonId::from_raw(row.get(0)?),
                FamilyId::from_raw(row.get(1)?),
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;

    parts.events = load_events(connection)?;

    let mut statement = connection.prepare("SELECT person_a, person_b FROM distinct_pair")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let (a, b) = (
            PersonId::from_raw(row.get(0)?),
            PersonId::from_raw(row.get(1)?),
        );
        let pair = DistinctPair::new(a, b).ok_or_else(|| {
            StorageError::Corrupted(format!("{a} is marked distinct from itself"))
        })?;
        parts.distinct_pairs.push(pair);
    }
    parts.import_warnings = load_import_warnings(connection)?;
    parts.tags = connection
        .prepare("SELECT id, name FROM tag ORDER BY id")?
        .query_map([], |row| {
            Ok(Tag {
                id: TagId::from_raw(row.get(0)?),
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    parts.notes = load_notes(connection)?;
    Ok(FamilyTree::from_parts(parts)?)
}

fn load_notes(connection: &Connection) -> Result<Vec<Note>> {
    let mut tags: HashMap<NoteId, Vec<TagId>> = HashMap::new();
    let mut statement =
        connection.prepare("SELECT note_id, tag_id FROM note_tag ORDER BY note_id, position")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        tags.entry(NoteId::from_raw(row.get(0)?))
            .or_default()
            .push(TagId::from_raw(row.get(1)?));
    }
    connection
        .prepare("SELECT id, created, text FROM note ORDER BY id")?
        .query_map([], |row| {
            let id = NoteId::from_raw(row.get(0)?);
            Ok(Note {
                id,
                created: row.get(1)?,
                text: row.get(2)?,
                tags: tags.remove(&id).unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<_>>()
        .map_err(Into::into)
}

fn load_import_warnings(connection: &Connection) -> Result<Vec<ImportWarning>> {
    let mut statement = connection.prepare(
        "SELECT id, issue, original, event_id, person_id FROM import_warning ORDER BY id",
    )?;
    let mut rows = statement.query([])?;
    let mut warnings = Vec::new();
    while let Some(row) = rows.next()? {
        let id = ImportWarningId::from_raw(row.get(0)?);
        let issue: String = row.get(1)?;
        let subject = match (row.get::<_, Option<i64>>(3)?, row.get::<_, Option<i64>>(4)?) {
            (Some(event), None) => ImportSubject::EventDate(EventId::from_raw(event)),
            (None, Some(person)) => ImportSubject::Picture(PersonId::from_raw(person)),
            _ => {
                return Err(StorageError::Corrupted(format!(
                    "{id} is not about exactly one record"
                )));
            }
        };
        warnings.push(ImportWarning {
            id,
            subject,
            issue: parse_issue(&issue)?,
            original: row.get(2)?,
        });
    }
    Ok(warnings)
}

fn load_persons(connection: &Connection) -> Result<Vec<Person>> {
    let mut persons = HashMap::new();
    let mut statement = connection.prepare(
        "SELECT id, last_name, married_name, sex, profession, picture, notes, noble_title, alive
         FROM person",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let id = PersonId::from_raw(row.get(0)?);
        let sex: String = row.get(3)?;
        let picture = row
            .get::<_, Option<String>>(5)?
            .map(PictureFile::new)
            .transpose()
            .map_err(|error| StorageError::Corrupted(error.to_string()))?;
        persons.insert(
            id,
            Person {
                last_name: row.get(1)?,
                married_name: row.get(2)?,
                sex: parse_sex(&sex)?,
                professions: professions_of(&row.get::<_, String>(4)?),
                picture,
                notes: row.get(6)?,
                noble_title: row.get(7)?,
                alive: row.get(8)?,
                ..Person::new(id)
            },
        );
    }

    let mut statement = connection.prepare(
        "SELECT person_id, kind, value FROM person_name ORDER BY person_id, kind, position",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let id = PersonId::from_raw(row.get(0)?);
        let kind: String = row.get(1)?;
        let value: String = row.get(2)?;
        let person = persons
            .get_mut(&id)
            .ok_or_else(|| StorageError::Corrupted(format!("name of missing {id}")))?;
        match kind.as_str() {
            "first" => person.first_names.push(value),
            "nickname" => person.nicknames.push(value),
            other => {
                return Err(StorageError::Corrupted(format!(
                    "unknown name kind {other:?}"
                )));
            }
        }
    }
    Ok(persons.into_values().collect())
}

/// The persons of each event, in order, read by `sql`: an `(event, person)`
/// query.
fn load_event_persons(
    connection: &Connection,
    sql: &str,
) -> Result<HashMap<EventId, Vec<PersonId>>> {
    let mut persons: HashMap<EventId, Vec<PersonId>> = HashMap::new();
    let mut statement = connection.prepare(sql)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        persons
            .entry(EventId::from_raw(row.get(0)?))
            .or_default()
            .push(PersonId::from_raw(row.get(1)?));
    }
    Ok(persons)
}

fn load_events(connection: &Connection) -> Result<Vec<Event>> {
    let mut persons = load_event_persons(
        connection,
        "SELECT event_id, person_id FROM event_person ORDER BY event_id, position",
    )?;
    let mut associates = load_event_persons(
        connection,
        "SELECT event_id, person_id FROM event_associate ORDER BY event_id, position",
    )?;

    let mut events = Vec::new();
    let mut statement = connection.prepare(
        "SELECT id, kind, custom_type_id, date, place_id, place_text, description, source,
                ceremony
         FROM event",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let id = EventId::from_raw(row.get(0)?);
        let kind: String = row.get(1)?;
        let custom_type: Option<i64> = row.get(2)?;
        let date: String = row.get(3)?;
        let place_id: Option<i64> = row.get(4)?;
        let place_text: Option<String> = row.get(5)?;
        let ceremony: Option<String> = row.get(8)?;
        let participants = persons
            .remove(&id)
            .and_then(Participants::new)
            .ok_or_else(|| StorageError::Corrupted(format!("{id} involves nobody")))?;
        events.push(Event {
            id,
            kind: parse_event_kind(&kind, custom_type)?,
            date: date
                .parse::<Date>()
                .map_err(|error| StorageError::Corrupted(format!("{id}: {error}")))?,
            place: match (place_id, place_text) {
                (Some(place), None) => Some(EventPlace::Record(PlaceId::from_raw(place))),
                (None, Some(text)) => Some(EventPlace::FreeText(text)),
                (None, None) => None,
                (Some(_), Some(_)) => {
                    return Err(StorageError::Corrupted(format!("{id} has two places")));
                }
            },
            description: row.get(6)?,
            source: row.get(7)?,
            ceremony: ceremony.as_deref().map(parse_ceremony).transpose()?,
            participants,
            associates: associates.remove(&id).unwrap_or_default(),
        });
    }
    Ok(events)
}

fn sex_code(sex: Sex) -> &'static str {
    match sex {
        Sex::Male => "M",
        Sex::Female => "F",
        Sex::Unknown => "U",
    }
}

fn parse_sex(code: &str) -> Result<Sex> {
    match code {
        "M" => Ok(Sex::Male),
        "F" => Ok(Sex::Female),
        "U" => Ok(Sex::Unknown),
        other => Err(StorageError::Corrupted(format!("unknown sex {other:?}"))),
    }
}

fn issue_code(issue: ImportIssue) -> &'static str {
    match issue {
        ImportIssue::DateNotUnderstood => "date_not_understood",
        ImportIssue::JulianDateConverted => "julian_date_converted",
        ImportIssue::JulianDateKept => "julian_date_kept",
        ImportIssue::RepublicanDateConverted => "republican_date_converted",
        ImportIssue::DateQualifierChanged => "date_qualifier_changed",
        ImportIssue::PictureFromThumbnail => "picture_from_thumbnail",
        ImportIssue::PictureNotImported => "picture_not_imported",
    }
}

fn parse_issue(code: &str) -> Result<ImportIssue> {
    ImportIssue::ALL
        .into_iter()
        .find(|issue| issue_code(*issue) == code)
        .ok_or_else(|| StorageError::Corrupted(format!("unknown import issue {code:?}")))
}

fn ceremony_code(ceremony: Ceremony) -> &'static str {
    match ceremony {
        Ceremony::Civil => "civil",
        Ceremony::Religious => "religious",
    }
}

fn parse_ceremony(code: &str) -> Result<Ceremony> {
    match code {
        "civil" => Ok(Ceremony::Civil),
        "religious" => Ok(Ceremony::Religious),
        other => Err(StorageError::Corrupted(format!(
            "unknown ceremony {other:?}"
        ))),
    }
}

fn event_kind_code(kind: EventKind) -> (&'static str, Option<i64>) {
    match kind {
        EventKind::Birth => ("birth", None),
        EventKind::Baptism => ("baptism", None),
        EventKind::Marriage => ("marriage", None),
        EventKind::Death => ("death", None),
        EventKind::Custom(id) => ("custom", Some(id.raw())),
    }
}

fn parse_event_kind(code: &str, custom_type: Option<i64>) -> Result<EventKind> {
    match (code, custom_type) {
        ("birth", None) => Ok(EventKind::Birth),
        ("baptism", None) => Ok(EventKind::Baptism),
        ("marriage", None) => Ok(EventKind::Marriage),
        ("death", None) => Ok(EventKind::Death),
        ("custom", Some(id)) => Ok(EventKind::Custom(EventTypeId::from_raw(id))),
        (other, _) => Err(StorageError::Corrupted(format!(
            "invalid event kind {other:?}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        schema::migrate(&mut connection, &schema::TREE, Path::new(":memory:")).unwrap();
        connection
    }

    #[test]
    fn notes_and_tags_are_written_changed_and_read_back() {
        let mut connection = connection();
        let (sources, todo) = (
            Tag {
                id: TagId::from_raw(1),
                name: "Sources".into(),
            },
            Tag {
                id: TagId::from_raw(2),
                name: "To do".into(),
            },
        );
        let note = Note {
            id: NoteId::from_raw(1),
            created: 1_766_400_000,
            text: "# Archives\n\nAsk for the **1850** register.".into(),
            tags: vec![todo.id, sources.id],
        };
        let untagged = Note {
            id: NoteId::from_raw(2),
            created: 1_766_400_060,
            text: String::new(),
            tags: Vec::new(),
        };
        let tree = FamilyTree::from_parts(TreeParts {
            name: "Notes".into(),
            root: Some(PersonId::from_raw(1)),
            persons: vec![Person::new(PersonId::from_raw(1))],
            notes: vec![note.clone(), untagged.clone()],
            tags: vec![sources.clone(), todo.clone()],
            ..TreeParts::default()
        })
        .unwrap();
        write_new(&mut connection, &tree).unwrap();
        let parts = load(&connection).unwrap().to_parts();
        assert_eq!(parts.notes, [note.clone(), untagged.clone()]);
        assert_eq!(parts.tags, [sources.clone(), todo.clone()]);

        // The tags of a note are rewritten in their new order; a tag no
        // note has stays; a removed note takes its tags with it.
        let edited = Note {
            text: "Done.".into(),
            tags: vec![sources.id],
            ..note.clone()
        };
        let tagged = Note {
            tags: vec![sources.id],
            ..untagged.clone()
        };
        apply(
            &mut connection,
            &[
                Operation::UpdateNote {
                    old: note,
                    new: edited.clone(),
                },
                Operation::UpdateNote {
                    old: untagged,
                    new: tagged.clone(),
                },
            ],
        )
        .unwrap();
        let parts = load(&connection).unwrap().to_parts();
        assert_eq!(parts.notes, [edited.clone(), tagged.clone()]);
        assert_eq!(parts.tags.len(), 2);
        apply(
            &mut connection,
            &[Operation::RemoveNote(edited), Operation::RemoveTag(todo)],
        )
        .unwrap();
        let parts = load(&connection).unwrap().to_parts();
        assert_eq!(parts.notes, [tagged]);
        assert_eq!(parts.tags, std::slice::from_ref(&sources));
        // A tag still given to a note cannot be removed.
        assert!(apply(&mut connection, &[Operation::RemoveTag(sources)]).is_err());
    }

    #[test]
    fn import_issue_codes_round_trip_and_pass_the_schema_check() {
        let mut connection = connection();
        let transaction = connection.transaction().unwrap();
        let person = PersonId::from_raw(1);
        insert_person(&transaction, &Person::new(person)).unwrap();
        for (raw, issue) in (1..).zip(ImportIssue::ALL) {
            assert_eq!(parse_issue(issue_code(issue)).unwrap(), issue);
            let warning = ImportWarning {
                id: ImportWarningId::from_raw(raw),
                subject: ImportSubject::Picture(person),
                issue,
                original: String::new(),
            };
            insert_import_warning(&transaction, &warning).unwrap();
        }
        assert!(parse_issue("unknown").is_err());
        assert!(
            transaction
                .execute(
                    "INSERT INTO import_warning (id, issue, original, person_id)
                     VALUES (99, 'unknown', '', 1)",
                    [],
                )
                .is_err()
        );
        // A warning is about exactly one record.
        assert!(
            transaction
                .execute(
                    "INSERT INTO import_warning (id, issue, original)
                     VALUES (98, 'date_not_understood', '')",
                    [],
                )
                .is_err()
        );
    }

    #[test]
    fn import_warnings_are_saved_kept_by_edits_and_removed() {
        let mut connection = connection();
        let (one, two) = (PersonId::from_raw(1), PersonId::from_raw(2));
        let marriage = Event {
            date: "1850".parse().unwrap(),
            ..Event::new(
                EventId::from_raw(1),
                EventKind::Marriage,
                Participants::couple(one, two),
            )
        };
        let date = ImportWarning {
            id: ImportWarningId::from_raw(1),
            subject: ImportSubject::EventDate(marriage.id),
            issue: ImportIssue::JulianDateConverted,
            original: "@#DJULIAN@ 3 MAR 1550".into(),
        };
        let picture = ImportWarning {
            id: ImportWarningId::from_raw(2),
            subject: ImportSubject::Picture(two),
            issue: ImportIssue::PictureNotImported,
            original: "D:/Photos/old.bmp".into(),
        };
        let tree = FamilyTree::from_parts(TreeParts {
            name: "Imported".into(),
            root: Some(one),
            persons: vec![Person::new(one), Person::new(two)],
            events: vec![marriage.clone()],
            import_warnings: vec![date.clone(), picture.clone()],
            ..TreeParts::default()
        })
        .unwrap();
        write_new(&mut connection, &tree).unwrap();
        assert_eq!(
            load(&connection).unwrap().to_parts().import_warnings,
            [date.clone(), picture.clone()]
        );

        // An edit of the event rewrites its row: the warning about it stays.
        let described = Event {
            description: "In the chapel".into(),
            ..marriage.clone()
        };
        apply(
            &mut connection,
            &[Operation::UpdateEvent {
                old: marriage,
                new: described.clone(),
            }],
        )
        .unwrap();
        assert_eq!(load(&connection).unwrap().import_warning_count(), 2);

        // The event cannot go before its warning, which is then removed.
        assert!(
            apply(
                &mut connection,
                &[Operation::RemoveEvent(described.clone())]
            )
            .is_err()
        );
        apply(
            &mut connection,
            &[
                Operation::RemoveImportWarning(date),
                Operation::RemoveEvent(described),
                Operation::RemoveImportWarning(picture.clone()),
            ],
        )
        .unwrap();
        assert_eq!(load(&connection).unwrap().import_warning_count(), 0);
        apply(&mut connection, &[Operation::InsertImportWarning(picture)]).unwrap();
        assert_eq!(load(&connection).unwrap().import_warning_count(), 1);
    }

    #[test]
    fn timeline_type_codes_round_trip() {
        let kinds = [
            EventKind::Birth,
            EventKind::Baptism,
            EventKind::Marriage,
            EventKind::Death,
            EventKind::Custom(EventTypeId::from_raw(42)),
        ];
        for kind in kinds {
            assert_eq!(parse_timeline_type(&timeline_type_code(kind)), Some(kind));
        }
        assert_eq!(timeline_type_code(kinds[4]), "custom:42");
        for invalid in ["", "custom", "custom:x", "birth:3", "burial"] {
            assert_eq!(parse_timeline_type(invalid), None, "{invalid:?}");
        }
    }

    #[test]
    fn invalid_settings_fall_back_to_the_defaults() {
        let connection = connection();
        connection
            .execute_batch(
                "INSERT INTO tree_setting (key, value) VALUES ('max_generations', 'many');
                 INSERT INTO tree_setting (key, value) VALUES ('show_close_relatives', 'often');
                 INSERT INTO tree_setting (key, value)
                 VALUES ('timeline_hidden_types', 'death,,burial,custom:7,custom:x');",
            )
            .unwrap();
        let settings = load_settings(&connection).unwrap();
        assert_eq!(settings.tree_view.max_generations(), None);
        assert!(!settings.tree_view.show_close_relatives());
        assert_eq!(
            settings.timeline.hidden().collect::<Vec<_>>(),
            [
                EventKind::Death,
                EventKind::Custom(EventTypeId::from_raw(7))
            ]
        );
    }

    #[test]
    fn the_former_siblings_option_is_read_then_replaced() {
        let mut connection = connection();
        connection
            .execute(
                "INSERT INTO tree_setting (key, value) VALUES ('show_siblings', 'true')",
                [],
            )
            .unwrap();
        let settings = load_settings(&connection).unwrap();
        assert!(settings.tree_view.show_close_relatives());
        save_settings(&mut connection, &settings).unwrap();
        let keys: Vec<String> = connection
            .prepare("SELECT key FROM tree_setting ORDER BY key")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(keys, ["show_close_relatives"]);
    }

    #[test]
    fn default_settings_leave_no_rows() {
        let mut connection = connection();
        let mut settings = TreeSettings::default();
        settings.tree_view.set_max_generations(Some(3));
        settings.tree_view.set_show_close_relatives(true);
        settings.timeline.set_include_outside(true);
        settings.timeline.set_shown(EventKind::Birth, false);
        save_settings(&mut connection, &settings).unwrap();
        assert_eq!(load_settings(&connection).unwrap(), settings);
        save_settings(&mut connection, &TreeSettings::default()).unwrap();
        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM tree_setting", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }
}
