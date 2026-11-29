//! Import of Heredis family trees into Geneiced.
//!
//! Heredis keeps a tree in a SQLite database (a `.heredis` file). Only the
//! schema of Heredis PC 20.2 (database version 713) is read; the format, as
//! far as it is known, is described in `docs/heredis-format.md`. The file is
//! opened read-only and never changed.
//!
//! [`reader`] reads the records the import needs, [`dates`] turns Heredis
//! (GEDCOM 5.5.1) dates into Geneiced dates and says what had to change.

pub mod dates;
mod error;
pub mod reader;

pub use error::HeredisError;
