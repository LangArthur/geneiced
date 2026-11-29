//! Reading the records of a Heredis file.
//!
//! The file is opened read-only, its version checked, then every table the
//! import uses is read into plain records keyed by Heredis identifiers
//! (`CodeID`). Notes, names, subdivisions, repositories and thumbnails are
//! resolved on the way. Nothing is interpreted here: see `docs/heredis-format.md`
//! for what the columns hold.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, Row};

use crate::error::HeredisError;

/// The only Heredis database version the import reads (Heredis PC 20.2).
pub const SUPPORTED_VERSION: &str = "713";

/// A Heredis identifier (`CodeID`).
pub type Code = i64;

/// Everything the import reads from a Heredis file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeredisFile {
    /// The Heredis version that last wrote the file (`VersionText`).
    pub version_text: String,
    /// The root person (de cujus), when the file names one.
    pub root: Option<Code>,
    pub individuals: Vec<Individual>,
    pub alternate_names: Vec<AlternateName>,
    pub unions: Vec<Union>,
    pub events: Vec<HeredisEvent>,
    pub event_links: Vec<EventLink>,
    pub person_links: Vec<PersonLink>,
    pub places: Vec<HeredisPlace>,
    pub sources: Vec<Source>,
    pub citations: Vec<Citation>,
    pub media: Vec<Media>,
    pub media_links: Vec<MediaLink>,
}

/// A person (`Individus`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Individual {
    pub code: Code,
    /// `Sexe`: a character code (`m`, `f`, `?`).
    pub sex: i64,
    pub father: Option<Code>,
    pub mother: Option<Code>,
    /// The union of the parents (`XrefUnionParents`).
    pub parents_union: Option<Code>,
    pub last_name: String,
    /// The first names as displayed, separated by spaces.
    pub first_names: String,
    pub nicknames: String,
    pub title: String,
    pub prefix: String,
    pub suffix: String,
    pub profession: String,
    pub note: String,
    pub flags: IndividualFlags,
}

/// Flags of a person that Geneiced does not keep.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IndividualFlags {
    pub no_descendants: bool,
    pub no_union: bool,
    pub signature: i64,
    pub filiation: i64,
    pub father_not_found: bool,
    pub mother_not_found: bool,
    pub confidential: bool,
}

/// Another name of a person (`AlternateNames`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlternateName {
    pub person: Code,
    pub kind: i64,
    pub last_name: String,
    pub first_names: String,
    pub nickname: String,
}

/// A couple (`Unions`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Union {
    pub code: Code,
    pub first: Option<Code>,
    pub second: Option<Code>,
    pub kind: i64,
    /// The name of the kind (`TypeUnionUCD`, such as `MARIAGE`).
    pub kind_name: String,
    pub note: String,
}

/// Who an event belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Person(Code),
    Union(Code),
}

/// An event (`Evenements`).
#[derive(Debug, Clone, PartialEq)]
pub struct HeredisEvent {
    pub code: Code,
    pub kind: i64,
    /// The name of the kind (`TriTypeUCD`: uppercase, without accents).
    pub kind_name: String,
    pub owner: Owner,
    pub shared: bool,
    /// GEDCOM 5.5.1 date text (`DateGed`).
    pub date: String,
    pub time: String,
    pub place: Option<Code>,
    /// The title of the precise place (`Subdivisions`).
    pub subdivision: String,
    pub title: String,
    pub cause: String,
    pub age: String,
    pub husband_age: String,
    pub wife_age: String,
    pub note: String,
    pub private: bool,
    /// The record is still to be searched for (`RechercheActe`).
    pub to_search: bool,
}

/// A person linked to an event (`LienIndividuEvenement`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventLink {
    pub event: Code,
    pub person: Code,
    pub role: i64,
    pub comment: String,
    pub age: String,
    pub title: String,
}

/// A link between two persons (`LienIndividuIndividu`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonLink {
    pub from: Code,
    pub to: Code,
    pub kind: i64,
    pub comment: String,
}

/// A place (`Lieux`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeredisPlace {
    pub code: Code,
    pub city: String,
    pub place_code: String,
    pub department: String,
    pub region: String,
    pub country: String,
    /// `None` when unknown.
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub note: String,
}

/// A source (`Sources`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Source {
    pub code: Code,
    pub title: String,
    pub document: String,
    pub reference: String,
    pub archive: String,
    pub url: String,
    pub date: String,
    pub repository: String,
    pub note: String,
    pub transcription: String,
}

/// A source cited by an event (`LiensSourceEvenement`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Citation {
    pub event: Code,
    pub source: Code,
    pub text: String,
}

/// A media file (`Medias`), with its thumbnail (`MediasVignette`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Media {
    pub code: Code,
    pub path: String,
    pub file_name: String,
    pub note: String,
    pub thumbnail: Option<Vec<u8>>,
}

/// What a media is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaOwner {
    Person(Code),
    Event(Code),
    Union(Code),
    Source(Code),
    Place(Code),
}

/// A media attached to a record (`LiensMedia…`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaLink {
    pub media: Code,
    pub owner: MediaOwner,
    /// The main media of its record (`MediaPrincipal`).
    pub main: bool,
    pub order: i64,
}

/// A table linking media to records: its name, the column of the record,
/// and the kind of record.
type MediaTable = (&'static str, &'static str, fn(Code) -> MediaOwner);

const MEDIA_TABLES: [MediaTable; 5] = [
    ("LiensMediaIndividu", "XrefIndividu", MediaOwner::Person),
    ("LiensMediaEvenement", "XrefEvenement", MediaOwner::Event),
    ("LiensMediaUnion", "XrefUnion", MediaOwner::Union),
    ("LiensMediaSource", "XrefSource", MediaOwner::Source),
    ("LiensMediaLieu", "XrefLieu", MediaOwner::Place),
];

/// Heredis' value for an unknown latitude or longitude.
const NO_COORDINATE: f64 = 2_000_000.0;

/// Opens a Heredis file read-only and reads it.
pub fn read(path: &Path) -> Result<HeredisFile, HeredisError> {
    let (connection, information) = open(path)?;
    let file = read_records(&connection, &information)?;
    tracing::info!(
        individuals = file.individuals.len(),
        events = file.events.len(),
        "Heredis file read"
    );
    Ok(file)
}

fn information(connection: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut statement = connection.prepare("SELECT Key, Value FROM Informations")?;
    let rows = statement.query_map([], |row| Ok((text(row, 0)?, text(row, 1)?)))?;
    rows.collect()
}

fn read_records(
    connection: &Connection,
    information: &HashMap<String, String>,
) -> Result<HeredisFile, HeredisError> {
    let notes = lookup(connection, "SELECT CodeID, Note FROM Notes")?;
    let names = lookup(connection, "SELECT CodeID, Nom FROM Noms")?;
    let subdivisions = lookup(connection, "SELECT CodeID, Titre FROM Subdivisions")?;
    let repositories = lookup(connection, "SELECT CodeID, Titre FROM Repositories")?;
    let note = |code: Option<Code>| resolve(&notes, code);
    let root = information
        .get("Num1Sosa")
        .and_then(|value| value.trim().parse().ok());

    let individuals = collect(
        connection,
        "SELECT CodeID, Sexe, XrefPere, XrefMere, XrefUnionParents, XrefNom, Prenoms, Surnom,
                Titre, Prefixe, Suffixe, Profession, XrefNote, SansPosterite, SansAlliance,
                Signature, Filiation, PereIntrouvable, MereIntrouvable, Confidentiel
         FROM Individus ORDER BY CodeID",
        |row| {
            Ok(Individual {
                code: row.get(0)?,
                sex: integer(row, 1)?,
                father: row.get(2)?,
                mother: row.get(3)?,
                parents_union: row.get(4)?,
                last_name: resolve(&names, row.get(5)?),
                first_names: text(row, 6)?,
                nicknames: text(row, 7)?,
                title: text(row, 8)?,
                prefix: text(row, 9)?,
                suffix: text(row, 10)?,
                profession: text(row, 11)?,
                note: note(row.get(12)?),
                flags: IndividualFlags {
                    no_descendants: integer(row, 13)? != 0,
                    no_union: integer(row, 14)? != 0,
                    signature: integer(row, 15)?,
                    filiation: integer(row, 16)?,
                    father_not_found: integer(row, 17)? != 0,
                    mother_not_found: integer(row, 18)? != 0,
                    confidential: integer(row, 19)? != 0,
                },
            })
        },
    )?;

    let alternate_names = collect(
        connection,
        "SELECT XrefIndividu, XrefNom, Type, Prenoms, Surnom
         FROM AlternateNames WHERE XrefIndividu IS NOT NULL ORDER BY CodeID",
        |row| {
            Ok(AlternateName {
                person: row.get(0)?,
                last_name: resolve(&names, row.get(1)?),
                kind: integer(row, 2)?,
                first_names: text(row, 3)?,
                nickname: text(row, 4)?,
            })
        },
    )?;

    let unions = collect(
        connection,
        "SELECT CodeID, XrefEpoux, XrefEpouse, TypeUnion, TypeUnionUCD, XrefNote
         FROM Unions ORDER BY CodeID",
        |row| {
            Ok(Union {
                code: row.get(0)?,
                first: row.get(1)?,
                second: row.get(2)?,
                kind: integer(row, 3)?,
                kind_name: text(row, 4)?,
                note: note(row.get(5)?),
            })
        },
    )?;

    let mut events = Vec::new();
    for event in collect(
        connection,
        "SELECT CodeID, EventType, TriTypeUCD, XrefIndividuProprio, XrefUnionProprio, Shared,
                DateGed, TimeGed, XrefLieu, XrefSubdivision, Titre, Cause, AgeSurActe, AgeLui,
                AgeElle, XrefNote, Private, RechercheActe
         FROM Evenements ORDER BY CodeID",
        |row| {
            let code: Code = row.get(0)?;
            // Heredis checks that an event belongs to a person or a union.
            let owner = match (
                row.get::<_, Option<Code>>(3)?,
                row.get::<_, Option<Code>>(4)?,
            ) {
                (Some(person), _) => Owner::Person(person),
                (None, Some(union)) => Owner::Union(union),
                (None, None) => return Ok(Err(code)),
            };
            Ok(Ok(HeredisEvent {
                code,
                kind: integer(row, 1)?,
                kind_name: text(row, 2)?,
                owner,
                shared: integer(row, 5)? != 0,
                date: text(row, 6)?,
                time: text(row, 7)?,
                place: row.get(8)?,
                subdivision: resolve(&subdivisions, row.get(9)?),
                title: text(row, 10)?,
                cause: text(row, 11)?,
                age: text(row, 12)?,
                husband_age: text(row, 13)?,
                wife_age: text(row, 14)?,
                note: note(row.get(15)?),
                private: integer(row, 16)? != 0,
                to_search: integer(row, 17)? != 0,
            }))
        },
    )? {
        let event = event.map_err(|code| {
            HeredisError::Inconsistent(format!("event {code} belongs to nobody"))
        })?;
        events.push(event);
    }

    let event_links = collect(
        connection,
        "SELECT XrefEvenement, XrefIndividuOrig, TypeLienIndividu, Commentaire, Age, Titre
         FROM LienIndividuEvenement ORDER BY CodeID",
        |row| {
            Ok(EventLink {
                event: row.get(0)?,
                person: row.get(1)?,
                role: integer(row, 2)?,
                comment: text(row, 3)?,
                age: text(row, 4)?,
                title: text(row, 5)?,
            })
        },
    )?;

    let person_links = collect(
        connection,
        "SELECT XrefIndividuOrig, XrefIndividuDest, TypeLienIndividu, Commentaire
         FROM LienIndividuIndividu ORDER BY CodeID",
        |row| {
            Ok(PersonLink {
                from: row.get(0)?,
                to: row.get(1)?,
                kind: integer(row, 2)?,
                comment: text(row, 3)?,
            })
        },
    )?;

    let places = collect(
        connection,
        "SELECT CodeID, Ville, CodeLieu, Departement, Region, Pays, Latitude, Longitude, XrefNote
         FROM Lieux ORDER BY CodeID",
        |row| {
            Ok(HeredisPlace {
                code: row.get(0)?,
                city: text(row, 1)?,
                place_code: text(row, 2)?,
                department: text(row, 3)?,
                region: text(row, 4)?,
                country: text(row, 5)?,
                latitude: coordinate(row, 6)?,
                longitude: coordinate(row, 7)?,
                note: note(row.get(8)?),
            })
        },
    )?;

    let sources = collect(
        connection,
        "SELECT CodeID, Titre, Document, Cote, Archivage, Url, DateGED, XrefRepository,
                XrefNote, XrefNoteTranscription
         FROM Sources ORDER BY CodeID",
        |row| {
            Ok(Source {
                code: row.get(0)?,
                title: text(row, 1)?,
                document: text(row, 2)?,
                reference: text(row, 3)?,
                archive: text(row, 4)?,
                url: text(row, 5)?,
                date: text(row, 6)?,
                repository: resolve(&repositories, row.get(7)?),
                note: note(row.get(8)?),
                transcription: note(row.get(9)?),
            })
        },
    )?;

    let citations = collect(
        connection,
        "SELECT XrefEvenement, XrefSource, Citation FROM LiensSourceEvenement ORDER BY CodeID",
        |row| {
            Ok(Citation {
                event: row.get(0)?,
                source: row.get(1)?,
                text: text(row, 2)?,
            })
        },
    )?;

    let mut thumbnails: HashMap<Code, Vec<u8>> = collect(
        connection,
        "SELECT XrefMedia, Vignette FROM MediasVignette",
        |row| Ok((row.get(0)?, row.get::<_, Option<Vec<u8>>>(1)?)),
    )?
    .into_iter()
    .filter_map(|(media, blob)| Some((media, blob?)))
    .collect();
    let media = collect(
        connection,
        "SELECT CodeID, FilePath, FileName, XrefNote FROM Medias ORDER BY CodeID",
        |row| {
            Ok(Media {
                code: row.get(0)?,
                path: text(row, 1)?,
                file_name: text(row, 2)?,
                note: note(row.get(3)?),
                thumbnail: None,
            })
        },
    )?
    .into_iter()
    .map(|media| Media {
        thumbnail: thumbnails.remove(&media.code),
        ..media
    })
    .collect();

    let mut media_links = Vec::new();
    for (table, column, owner) in MEDIA_TABLES {
        media_links.extend(collect(
            connection,
            &format!(
                "SELECT XrefMedia, {column}, MediaPrincipal, Ordre FROM {table} ORDER BY CodeID"
            ),
            |row| {
                Ok(MediaLink {
                    media: row.get(0)?,
                    owner: owner(row.get(1)?),
                    main: integer(row, 2)? != 0,
                    order: integer(row, 3)?,
                })
            },
        )?);
    }

    Ok(HeredisFile {
        version_text: information.get("VersionText").cloned().unwrap_or_default(),
        root,
        individuals,
        alternate_names,
        unions,
        events,
        event_links,
        person_links,
        places,
        sources,
        citations,
        media,
        media_links,
    })
}

/// Runs a query and maps every row.
fn collect<T>(
    connection: &Connection,
    sql: &str,
    map: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, HeredisError> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], map)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A table of texts by identifier (notes, names...).
fn lookup(connection: &Connection, sql: &str) -> Result<HashMap<Code, String>, HeredisError> {
    Ok(
        collect(connection, sql, |row| Ok((row.get(0)?, text(row, 1)?)))?
            .into_iter()
            .collect(),
    )
}

/// The text a reference points to, empty when there is none.
fn resolve(texts: &HashMap<Code, String>, code: Option<Code>) -> String {
    code.and_then(|code| texts.get(&code))
        .cloned()
        .unwrap_or_default()
}

/// A column read as text whatever its storage class: Heredis keeps texts,
/// but a number or a null are read too (as digits, or as an empty text).
fn text(row: &Row<'_>, index: usize) -> rusqlite::Result<String> {
    Ok(match row.get_ref(index)? {
        ValueRef::Null => String::new(),
        ValueRef::Integer(value) => value.to_string(),
        ValueRef::Real(value) => value.to_string(),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
            String::from_utf8_lossy(bytes).into_owned()
        }
    })
}

/// A column read as an integer, 0 when null.
fn integer(row: &Row<'_>, index: usize) -> rusqlite::Result<i64> {
    Ok(row.get::<_, Option<i64>>(index)?.unwrap_or(0))
}

fn coordinate(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<f64>> {
    let value: Option<f64> = row.get(index)?;
    Ok(value.filter(|value| (*value - NO_COORDINATE).abs() > f64::EPSILON))
}

/// Whether the file at `path` is a Heredis database of the supported
/// version, without reading its records.
pub fn check(path: &Path) -> Result<(), HeredisError> {
    open(path).map(|_| ())
}

/// Opens a Heredis file read-only, with its information entries, once its
/// version is checked.
fn open(path: &Path) -> Result<(Connection, HashMap<String, String>), HeredisError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| HeredisError::Open(path.to_owned(), error))?;
    // Not a database, or a database without Heredis' information table.
    let information =
        information(&connection).map_err(|_| HeredisError::NotHeredis(path.to_owned()))?;
    let version = information
        .get("DatabaseVersion")
        .map(|version| version.trim())
        .ok_or_else(|| HeredisError::NotHeredis(path.to_owned()))?;
    if version != SUPPORTED_VERSION {
        return Err(HeredisError::UnsupportedVersion {
            found: version.to_owned(),
            supported: SUPPORTED_VERSION,
        });
    }
    Ok((connection, information))
}
