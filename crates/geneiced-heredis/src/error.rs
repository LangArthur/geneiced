use std::path::PathBuf;

use thiserror::Error;

/// Why a Heredis file could not be read.
#[derive(Debug, Error)]
pub enum HeredisError {
    #[error("{0} cannot be opened")]
    Open(PathBuf, #[source] rusqlite::Error),
    /// The file is not a SQLite database, or has no Heredis information.
    #[error("{0} is not a Heredis file")]
    NotHeredis(PathBuf),
    /// A Heredis file of another version than the one the import reads.
    #[error("Heredis database version {found} is not supported (only {supported})")]
    UnsupportedVersion {
        found: String,
        supported: &'static str,
    },
    #[error("the Heredis file cannot be read: {0}")]
    Read(#[from] rusqlite::Error),
    #[error("the Heredis file has no person")]
    NoPerson,
    /// The file holds data that contradicts its own structure.
    #[error("the Heredis file is inconsistent: {0}")]
    Inconsistent(String),
}
