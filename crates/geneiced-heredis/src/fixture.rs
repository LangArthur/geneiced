//! Fictional Heredis files for tests, here and in other crates (feature
//! `test-support`).
//!
//! The tables hold only the columns the import reads, with the names and
//! meanings described in `docs/heredis-format.md`. They are written for the
//! tests: they are not a copy of the Heredis schema.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

const TABLES: &str = r#"
CREATE TABLE Informations (Key TEXT PRIMARY KEY, Value TEXT);
CREATE TABLE Notes (CodeID INTEGER PRIMARY KEY, Note TEXT DEFAULT '');
CREATE TABLE Noms (CodeID INTEGER PRIMARY KEY, Nom TEXT DEFAULT '');
CREATE TABLE Subdivisions (CodeID INTEGER PRIMARY KEY, Titre TEXT DEFAULT '');
CREATE TABLE Repositories (CodeID INTEGER PRIMARY KEY, Titre TEXT DEFAULT '');
CREATE TABLE Individus (
    CodeID INTEGER PRIMARY KEY, Sexe INTEGER DEFAULT 0,
    XrefPere INTEGER, XrefMere INTEGER, XrefUnionParents INTEGER, XrefNom INTEGER,
    Prenoms TEXT DEFAULT '', Surnom TEXT DEFAULT '', Titre TEXT DEFAULT '',
    Prefixe TEXT DEFAULT '', Suffixe TEXT DEFAULT '', Profession TEXT DEFAULT '',
    XrefNote INTEGER, SansPosterite INTEGER DEFAULT 0, SansAlliance INTEGER DEFAULT 0,
    Signature INTEGER DEFAULT 0, Filiation INTEGER DEFAULT 0,
    PereIntrouvable INTEGER DEFAULT 0, MereIntrouvable INTEGER DEFAULT 0,
    Confidentiel INTEGER DEFAULT 0
);
CREATE TABLE AlternateNames (
    CodeID INTEGER PRIMARY KEY, XrefIndividu INTEGER, XrefNom INTEGER,
    Type INTEGER DEFAULT 0, Prenoms TEXT DEFAULT '', Surnom TEXT DEFAULT ''
);
CREATE TABLE Unions (
    CodeID INTEGER PRIMARY KEY, XrefEpoux INTEGER, XrefEpouse INTEGER,
    TypeUnion INTEGER DEFAULT 0, TypeUnionUCD TEXT DEFAULT 'MARIAGE', XrefNote INTEGER
);
CREATE TABLE Evenements (
    CodeID INTEGER PRIMARY KEY, EventType INTEGER DEFAULT 0, TriTypeUCD TEXT DEFAULT '',
    XrefIndividuProprio INTEGER, XrefUnionProprio INTEGER, Shared INTEGER DEFAULT 0,
    DateGed TEXT DEFAULT '', TimeGed TEXT DEFAULT '', XrefLieu INTEGER,
    XrefSubdivision INTEGER, Titre TEXT DEFAULT '', Cause TEXT DEFAULT '',
    AgeSurActe TEXT DEFAULT '', AgeLui TEXT DEFAULT '', AgeElle TEXT DEFAULT '',
    XrefNote INTEGER, Private INTEGER DEFAULT 0, RechercheActe INTEGER DEFAULT 0
);
CREATE TABLE LienIndividuEvenement (
    CodeID INTEGER PRIMARY KEY, XrefEvenement INTEGER, XrefIndividuOrig INTEGER,
    TypeLienIndividu INTEGER DEFAULT 0, Commentaire TEXT DEFAULT '', Age TEXT DEFAULT '',
    Titre TEXT DEFAULT ''
);
CREATE TABLE LienIndividuIndividu (
    CodeID INTEGER PRIMARY KEY, XrefIndividuOrig INTEGER, XrefIndividuDest INTEGER,
    TypeLienIndividu INTEGER DEFAULT 0, Commentaire TEXT DEFAULT ''
);
CREATE TABLE Lieux (
    CodeID INTEGER PRIMARY KEY, Ville TEXT DEFAULT '', CodeLieu TEXT DEFAULT '',
    Departement TEXT DEFAULT '', Region TEXT DEFAULT '', Pays TEXT DEFAULT '',
    Latitude REAL DEFAULT 2000000.0, Longitude REAL DEFAULT 2000000.0, XrefNote INTEGER
);
CREATE TABLE Sources (
    CodeID INTEGER PRIMARY KEY, Titre TEXT DEFAULT '', Document TEXT DEFAULT '',
    Cote TEXT DEFAULT '', Archivage TEXT DEFAULT '', Url TEXT DEFAULT '',
    DateGED TEXT DEFAULT '', XrefRepository INTEGER, XrefNote INTEGER,
    XrefNoteTranscription INTEGER
);
CREATE TABLE LiensSourceEvenement (
    CodeID INTEGER PRIMARY KEY, XrefSource INTEGER, XrefEvenement INTEGER,
    Citation TEXT DEFAULT ''
);
CREATE TABLE Medias (
    CodeID INTEGER PRIMARY KEY, FilePath TEXT DEFAULT '', FileName TEXT DEFAULT '',
    XrefNote INTEGER
);
CREATE TABLE MediasVignette (XrefMedia INTEGER PRIMARY KEY, Vignette BLOB);
CREATE TABLE LiensMediaIndividu (
    CodeID INTEGER PRIMARY KEY, XrefMedia INTEGER, XrefIndividu INTEGER,
    MediaPrincipal INTEGER DEFAULT 0, Ordre INTEGER DEFAULT 0
);
CREATE TABLE LiensMediaEvenement (
    CodeID INTEGER PRIMARY KEY, XrefMedia INTEGER, XrefEvenement INTEGER,
    MediaPrincipal INTEGER DEFAULT 0, Ordre INTEGER DEFAULT 0
);
CREATE TABLE LiensMediaUnion (
    CodeID INTEGER PRIMARY KEY, XrefMedia INTEGER, XrefUnion INTEGER,
    MediaPrincipal INTEGER DEFAULT 0, Ordre INTEGER DEFAULT 0
);
CREATE TABLE LiensMediaSource (
    CodeID INTEGER PRIMARY KEY, XrefMedia INTEGER, XrefSource INTEGER,
    MediaPrincipal INTEGER DEFAULT 0, Ordre INTEGER DEFAULT 0
);
CREATE TABLE LiensMediaLieu (
    CodeID INTEGER PRIMARY KEY, XrefMedia INTEGER, XrefLieu INTEGER,
    MediaPrincipal INTEGER DEFAULT 0, Ordre INTEGER DEFAULT 0
);
"#;

/// Creates a fictional Heredis file of the supported version in `dir`,
/// empty but for its information entries, and returns it with a connection
/// to fill it.
pub fn heredis_file(dir: &Path, name: &str) -> rusqlite::Result<(PathBuf, Connection)> {
    let path = dir.join(name);
    let connection = Connection::open(&path)?;
    connection.execute_batch(TABLES)?;
    connection.execute_batch(
        "INSERT INTO Informations VALUES ('DatabaseVersion', '713');
         INSERT INTO Informations VALUES ('VersionText', 'HEREDIS_PC 20.2');",
    )?;
    Ok((path, connection))
}
