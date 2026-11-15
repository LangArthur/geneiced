//! Reading and writing one tree database file.

use std::path::Path;

use geneiced_core::{
    CustomEventType, Date, DistinctPair, Event, EventId, EventKind, EventPlace, EventTypeId,
    FamilyTree, Operation, ParentSlot, Participants, Person, PersonId, PictureFile, Place, PlaceId,
    Sex, TreeParts, TreeSettings,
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
/// Event types hidden on the timeline, as a comma-separated list of codes
/// (see [`timeline_type_code`]).
const KEY_TIMELINE_HIDDEN: &str = "timeline_hidden_types";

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
    for (child, slot, parent) in &parts.parent_links {
        set_parent(&transaction, *child, *slot, Some(*parent))?;
    }
    for event in &parts.events {
        insert_event(&transaction, event)?;
    }
    for pair in &parts.distinct_pairs {
        insert_distinct_pair(&transaction, *pair)?;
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
        Operation::InsertPerson(person) => insert_person(tx, person),
        Operation::RemovePerson(person) => expect_one(
            tx.execute("DELETE FROM person WHERE id = ?1", [person.id.raw()])?,
            "remove person",
        ),
        Operation::UpdatePerson { new, .. } => update_person(tx, new),
        Operation::SetParent {
            child, slot, new, ..
        } => set_parent(tx, *child, *slot, *new),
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
    }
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
             (id, last_name, married_name, sex, profession, picture, notes, noble_title)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            person.id.raw(),
            person.last_name,
            person.married_name,
            sex_code(person.sex),
            person.profession,
            person.picture.as_ref().map(PictureFile::as_str),
            person.notes,
            person.noble_title,
        ],
    )?;
    insert_names(tx, person)
}

fn update_person(tx: &Transaction<'_>, person: &Person) -> Result<()> {
    expect_one(
        tx.execute(
            "UPDATE person SET last_name = ?2, married_name = ?3, sex = ?4, profession = ?5,
                    picture = ?6, notes = ?7, noble_title = ?8
             WHERE id = ?1",
            params![
                person.id.raw(),
                person.last_name,
                person.married_name,
                sex_code(person.sex),
                person.profession,
                person.picture.as_ref().map(PictureFile::as_str),
                person.notes,
                person.noble_title,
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

fn set_parent(
    tx: &Transaction<'_>,
    child: PersonId,
    slot: ParentSlot,
    parent: Option<PersonId>,
) -> Result<()> {
    match parent {
        Some(parent) => tx.execute(
            "INSERT INTO parent_link (child_id, slot, parent_id) VALUES (?1, ?2, ?3)
             ON CONFLICT (child_id, slot) DO UPDATE SET parent_id = excluded.parent_id",
            params![child.raw(), slot_code(slot), parent.raw()],
        )?,
        None => tx.execute(
            "DELETE FROM parent_link WHERE child_id = ?1 AND slot = ?2",
            params![child.raw(), slot_code(slot)],
        )?,
    };
    Ok(())
}

fn insert_event(tx: &Transaction<'_>, event: &Event) -> Result<()> {
    let (kind, custom_type) = event_kind_code(event.kind);
    let (place_id, place_text) = match &event.place {
        None => (None, None),
        Some(EventPlace::Record(id)) => (Some(id.raw()), None),
        Some(EventPlace::FreeText(text)) => (None, Some(text.as_str())),
    };
    let (person, partner) = match event.participants {
        Participants::Single(person) => (person, None),
        Participants::Couple(person, partner) => (person, Some(partner.raw())),
    };
    tx.prepare_cached(
        "INSERT INTO event (id, kind, custom_type_id, date, date_sort, place_id, place_text,
                            description, source, person_id, partner_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
        person.raw(),
        partner,
    ])?;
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

    let mut statement = connection.prepare("SELECT child_id, slot, parent_id FROM parent_link")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let slot: i64 = row.get(1)?;
        parts.parent_links.push((
            PersonId::from_raw(row.get(0)?),
            parse_slot(slot)?,
            PersonId::from_raw(row.get(2)?),
        ));
    }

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
    Ok(FamilyTree::from_parts(parts)?)
}

fn load_persons(connection: &Connection) -> Result<Vec<Person>> {
    let mut persons = std::collections::HashMap::new();
    let mut statement = connection.prepare(
        "SELECT id, last_name, married_name, sex, profession, picture, notes, noble_title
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
                profession: row.get(4)?,
                picture,
                notes: row.get(6)?,
                noble_title: row.get(7)?,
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

fn load_events(connection: &Connection) -> Result<Vec<Event>> {
    let mut events = Vec::new();
    let mut statement = connection.prepare(
        "SELECT id, kind, custom_type_id, date, place_id, place_text, description, source,
                person_id, partner_id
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
        let person = PersonId::from_raw(row.get(8)?);
        let partner: Option<i64> = row.get(9)?;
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
            participants: match partner {
                Some(partner) => Participants::Couple(person, PersonId::from_raw(partner)),
                None => Participants::Single(person),
            },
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

fn slot_code(slot: ParentSlot) -> i64 {
    match slot {
        ParentSlot::First => 1,
        ParentSlot::Second => 2,
    }
}

fn parse_slot(code: i64) -> Result<ParentSlot> {
    match code {
        1 => Ok(ParentSlot::First),
        2 => Ok(ParentSlot::Second),
        other => Err(StorageError::Corrupted(format!(
            "unknown parent slot {other}"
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
                 INSERT INTO tree_setting (key, value)
                 VALUES ('timeline_hidden_types', 'death,,burial,custom:7,custom:x');",
            )
            .unwrap();
        let settings = load_settings(&connection).unwrap();
        assert_eq!(settings.tree_view.max_generations(), None);
        assert_eq!(
            settings.timeline.hidden().collect::<Vec<_>>(),
            [
                EventKind::Death,
                EventKind::Custom(EventTypeId::from_raw(7))
            ]
        );
    }

    #[test]
    fn default_settings_leave_no_rows() {
        let mut connection = connection();
        let mut settings = TreeSettings::default();
        settings.tree_view.set_max_generations(Some(3));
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
