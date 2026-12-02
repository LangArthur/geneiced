//! Why an export failed.

use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot read the picture {path}: {source}")]
    Picture {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot build the GEDZIP archive: {0}")]
    Archive(String),
    #[error("the export was interrupted before it completed")]
    Interrupted,
}

impl ExportError {
    pub(crate) fn write(path: impl AsRef<Path>, source: io::Error) -> Self {
        Self::Write {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }
}
