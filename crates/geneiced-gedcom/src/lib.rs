//! GEDCOM 7 export of Geneiced trees.
//!
//! The whole tree is exported, with no filtering, either as a GEDCOM 7 data
//! stream (`.ged`) or as a FamilySearch GEDZIP archive (`.gdz`) that also
//! holds the profile pictures. See [`dataset`] for how each part of a tree
//! is written.

mod dataset;
mod date;
mod error;
mod export;
mod lines;
mod media;
mod plan;
#[cfg(test)]
mod testing;

pub use date::Timestamp;
pub use error::ExportError;
pub use export::{Contents, ExportReport, ExportRequest, Format, export, to_gedcom};
