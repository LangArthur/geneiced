//! SQLite storage of Geneiced: the library of trees, versioned schemas with
//! automatic migrations, the autosave worker, and the profile pictures copied
//! into each tree.
//!
//! Each tree is one SQLite database file, written in write-ahead-log mode
//! with full synchronisation: every change is committed in its own
//! transaction, so a crash can never corrupt a tree.

mod autosave;
mod copy;
mod error;
mod import;
mod library;
pub mod pictures;
mod schema;
mod tree_file;

pub use autosave::Autosaver;
pub use error::{Result, StorageError};
pub use import::{ImportedTree, PictureImport, TreeImport};
pub use library::{
    Library, OpenedTree, RecentTree, TreeId, TreeState, TreeSummary, UnavailableReason,
};
