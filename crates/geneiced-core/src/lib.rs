//! Data model and domain logic of Geneiced: persons, families, events,
//! dates, the reversible operations that change a tree, the edits planned
//! from the interface (changes, parents added, removed or replaced,
//! deletions, merges, a new root person), the undo history, data warnings,
//! suspected duplicates, Sosa-Stradonitz numbering, the name search,
//! statistics, the relationship calculator and the notes.
//!
//! This crate has no user interface and no storage, so that all of its logic
//! can be unit-tested.

pub mod calendar;
pub mod completeness;
mod couple;
pub mod date;
pub mod date_input;
pub mod delete;
pub mod document;
pub mod duplicates;
pub mod edit;
pub mod event;
pub mod families;
#[cfg(any(test, feature = "test-support"))]
pub mod generator;
pub mod history;
pub mod id;
pub mod import_warning;
pub mod kinship;
pub mod membership;
pub mod merge;
pub mod note;
pub mod operation;
pub mod parent_change;
pub mod person;
pub mod relationship;
pub mod root;
pub mod search;
pub mod settings;
pub mod sosa;
pub mod statistics;
pub mod tree;
pub mod warnings;

pub use calendar::{CalendarError, JulianDate, RepublicanDate};
pub use completeness::{CompletenessChecks, CompletenessIndex};
pub use date::{Date, DateError, PartialDate, Precision, Qualifier};
pub use date_input::{DateInputError, DateMode};
pub use document::{Applied, Document};
pub use duplicates::DuplicateIndex;
pub use edit::{
    Change, ChangeEffect, EditError, EventRef, KindInput, LifeEntry, PersonDraft, PersonRecord,
    PlaceInput,
};
pub use event::{Ceremony, CustomEventType, Event, EventKind, EventPlace, Participants, Place};
pub use history::{Command, CommandKind, History};
pub use id::{
    EventId, EventTypeId, FamilyId, Ids, ImportWarningId, NoteId, PersonId, PlaceId, TagId,
};
pub use import_warning::{ImportIssue, ImportSubject, ImportWarning};
pub use membership::Membership;
pub use note::{Note, NoteDraft, Tag};
pub use operation::{DistinctPair, Operation};
pub use person::{Person, PictureFile, Sex};
pub use relationship::{Family, ParentSlot, Parents};
pub use search::{NameIndex, SearchResults};
pub use settings::{
    CardDisplay, Language, LongNames, NameOrder, Settings, ThemePreference, TimelineSettings,
    TreeSettings, TreeViewSettings,
};
pub use sosa::Sosa;
pub use tree::{FamilyTree, ModelError, Sibling, TreeParts};
pub use warnings::{ParentAges, Warning, WarningChecks, WarningIndex, WarningKind, WarningKinds};
