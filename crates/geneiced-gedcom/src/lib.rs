//! GEDCOM export and import of Geneiced trees.
//!
//! The whole tree is exported, with no filtering, either as a GEDCOM 7 data
//! stream (`.ged`) or as a FamilySearch GEDZIP archive (`.gdz`) that also
//! holds the profile pictures. See [`dataset`] for how each part of a tree
//! is written, and [`import`] for how files of GEDCOM 7 and 5.5.x are read.

mod dataset;
mod date;
mod error;
mod export;
pub mod import;
mod lines;
mod media;
mod plan;
#[cfg(test)]
mod testing;

/// Name of the data stream in a GEDZIP archive.
const GEDZIP_DATASET: &str = "gedcom.ged";
/// Product identifier written in the header.
const PRODUCT: &str = "GENEICED";
/// Stands for a slash inside a name, which GEDCOM has no way to write.
const SLASH_IN_NAME: &str = "\u{2215}";

pub use date::Timestamp;
pub use error::ExportError;
pub use export::{Contents, ExportReport, ExportRequest, Format, export, to_gedcom};
