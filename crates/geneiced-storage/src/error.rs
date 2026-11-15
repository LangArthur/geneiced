use std::path::PathBuf;

use geneiced_core::ModelError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("cannot access {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{0} is not a Geneiced file")]
    WrongFileType(PathBuf),
    #[error(
        "{path} was written by a newer version of Geneiced (format {found}, this version supports up to {supported})"
    )]
    NewerFormat {
        path: PathBuf,
        found: i64,
        supported: i64,
    },
    #[error("corrupted data: {0}")]
    Corrupted(String),
    #[error("invalid tree content: {0}")]
    Model(#[from] ModelError),
    #[error("the user data directory cannot be determined")]
    NoDataDirectory,
    #[error("invalid tree identifier {0:?}")]
    InvalidTreeId(String),
    #[error("the tree {0} does not exist")]
    TreeNotFound(String),
    #[error("changes could not be saved: {0}")]
    SaveFailed(String),
    #[error("the background save worker has stopped")]
    WorkerStopped,
    #[error("the operation was interrupted before it completed")]
    Interrupted,
    #[error("{0} is not a PNG or JPEG picture")]
    UnsupportedPicture(PathBuf),
    #[error("{0} is too large for a profile picture")]
    PictureTooLarge(PathBuf),
}

impl StorageError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

pub type Result<T, E = StorageError> = std::result::Result<T, E>;
