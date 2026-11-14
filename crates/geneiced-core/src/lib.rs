//! Data model and domain logic of Geneiced: persons, relationships, events,
//! dates, the reversible operations that change a tree, and the undo history.
//!
//! This crate has no user interface and no storage, so that all of its logic
//! can be unit-tested.

pub mod date;
pub mod document;
pub mod event;
#[cfg(any(test, feature = "test-support"))]
pub mod generator;
pub mod history;
pub mod id;
pub mod operation;
pub mod person;
pub mod relationship;
pub mod settings;
pub mod tree;

pub use date::{Date, DateError, PartialDate, Precision, Qualifier};
pub use document::{Applied, Document};
pub use event::{CustomEventType, Event, EventKind, EventPlace, Participants, Place};
pub use history::{Command, CommandKind, History};
pub use id::{EventId, EventTypeId, PersonId, PlaceId};
pub use operation::Operation;
pub use person::{Person, PictureFile, Sex};
pub use relationship::{ParentSlot, Parents};
pub use settings::{Language, Settings, ThemePreference};
pub use tree::{FamilyTree, ModelError, TreeParts};
