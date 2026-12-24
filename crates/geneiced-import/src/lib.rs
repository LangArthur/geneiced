//! What the imports of family trees have in common, whatever the format of
//! the file: reading GEDCOM dates (Heredis writes them too), and the layout
//! of the import report.
//!
//! Each format has its own crate, which reads its files, builds the tree and
//! says what it left out.

pub mod dates;
pub mod report;

pub use dates::{ReadDate, read_date};
pub use report::{LeftOut, ReportHeader};
