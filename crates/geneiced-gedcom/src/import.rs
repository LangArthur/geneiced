//! Import of GEDCOM files and GEDZIP archives into a new tree.
//!
//! GEDCOM 7 and 5.5.x are read. [`GedcomFile::read`] reads the records of a
//! file, [`build_tree`] builds the tree (see [`mapping`] for how each part
//! is imported) and [`report`](report::report) lists what was left out.

mod encoding;
mod file;
mod labels;
pub mod mapping;
mod names;
pub mod report;
mod structure;

use std::io;
use std::path::PathBuf;

use thiserror::Error;

pub use file::GedcomFile;
pub use mapping::{ImportedTree, PictureCandidate, build_tree};
pub use report::Leftovers;

/// Why a GEDCOM file or a GEDZIP archive could not be read.
#[derive(Debug, Error)]
pub enum GedcomError {
    #[error("{0} cannot be read: {1}")]
    Read(PathBuf, #[source] io::Error),
    #[error("{0} is larger than what can be imported")]
    TooLarge(PathBuf),
    /// Neither a GEDCOM file nor an archive holding one.
    #[error("{0} is not a GEDCOM file")]
    NotGedcom(PathBuf),
    #[error("GEDCOM version {0} is not supported (only 7 and 5.5)")]
    UnsupportedVersion(String),
    #[error("the GEDCOM file has no person")]
    NoPerson,
    /// The file holds data that contradicts its own structure.
    #[error("the GEDCOM file is inconsistent: {0}")]
    Inconsistent(String),
}
