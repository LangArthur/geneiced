//! Import of Heredis family trees into Geneiced.
//!
//! Heredis keeps a tree in a SQLite database (a `.heredis` file). Only the
//! schema of Heredis PC 20.2 (database version 713) is read; the format, as
//! far as it is known, is described in `docs/heredis-format.md`. The file is
//! opened read-only and never changed.
//!
//! [`reader`] reads the records the import needs, [`dates`] turns Heredis
//! (GEDCOM 5.5.1) dates into Geneiced dates and says what had to change,
//! [`mapping`] builds the tree, and [`report`] lists what was left out.

pub mod dates;
mod error;
#[cfg(any(test, feature = "test-support"))]
pub mod fixture;
pub mod mapping;
mod names;
pub mod reader;
pub mod report;

pub use error::HeredisError;
pub use mapping::{ImportedTree, PictureCandidate, build_tree};
pub use report::{Leftovers, ReportHeader, report};
