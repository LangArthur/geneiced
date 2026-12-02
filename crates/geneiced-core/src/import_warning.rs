//! Warnings an import leaves on the values it could not read or had to
//! change, so that the user can check them one by one.
//!
//! An import warning is about a subject (the date of an event, the picture
//! of a person) and keeps the value as it was in the imported file. It is
//! shown on the card of every person the subject belongs to. It goes away,
//! in the same command, when its subject is removed or its value changes
//! (the user fixed it), or when the user dismisses it.

use std::collections::HashSet;

use crate::history::{Command, CommandKind};
use crate::id::{EventId, ImportWarningId, PersonId};
use crate::operation::Operation;
use crate::search::fold;
use crate::statistics::distances_from_root;
use crate::tree::FamilyTree;

/// What an import warning is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ImportSubject {
    /// The date of an event, shown on the card of each person the event is
    /// about.
    EventDate(EventId),
    /// The profile picture of a person.
    Picture(PersonId),
}

/// What the import could not read, or had to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportIssue {
    /// The date could not be read: the event has no date.
    DateNotUnderstood,
    /// A date of the Julian calendar, converted to the Gregorian calendar.
    JulianDateConverted,
    /// A date of the Julian calendar known to the month or the year only,
    /// kept as it is: it may be off by a few days.
    JulianDateKept,
    /// A date of the French republican calendar, converted to the Gregorian
    /// calendar.
    RepublicanDateConverted,
    /// A qualifier with no equivalent (calculated, estimated, interpreted)
    /// or a period ("from … to …"), changed into the closest kind of date.
    DateQualifierChanged,
    /// The picture file was not found: the small copy stored in the
    /// imported file is used instead.
    PictureFromThumbnail,
    /// The picture could not be imported: the person has no picture.
    PictureNotImported,
}

impl ImportIssue {
    pub const ALL: [ImportIssue; 7] = [
        ImportIssue::DateNotUnderstood,
        ImportIssue::JulianDateConverted,
        ImportIssue::JulianDateKept,
        ImportIssue::RepublicanDateConverted,
        ImportIssue::DateQualifierChanged,
        ImportIssue::PictureFromThumbnail,
        ImportIssue::PictureNotImported,
    ];
}

/// A value an import could not read or had to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportWarning {
    pub id: ImportWarningId,
    pub subject: ImportSubject,
    pub issue: ImportIssue,
    /// The value as it was in the imported file.
    pub original: String,
}

impl ImportWarning {
    /// The persons whose card shows the warning: the persons the event is
    /// about, or the person whose picture it is.
    pub fn persons(&self, tree: &FamilyTree) -> Vec<PersonId> {
        match self.subject {
            ImportSubject::EventDate(event) => tree
                .event(event)
                .map(|event| event.participants.iter().collect())
                .unwrap_or_default(),
            ImportSubject::Picture(person) => vec![person],
        }
    }
}

/// The operations removing the import warnings that `operations` make
/// stale: those about an event they remove or whose date they change, and
/// those about a person they remove or whose picture they change. They are
/// meant to run before `operations`, so that no warning is ever left about a
/// removed record. Warnings the operations already remove are left out.
pub(crate) fn stale_import_warnings(tree: &FamilyTree, operations: &[Operation]) -> Vec<Operation> {
    if tree.import_warning_count() == 0 {
        return Vec::new();
    }
    let mut subjects = HashSet::new();
    let mut removed = HashSet::new();
    for operation in operations {
        match operation {
            Operation::RemoveEvent(event) => {
                subjects.insert(ImportSubject::EventDate(event.id));
            }
            Operation::UpdateEvent { old, new } if old.date != new.date => {
                subjects.insert(ImportSubject::EventDate(old.id));
            }
            Operation::RemovePerson(person) => {
                subjects.insert(ImportSubject::Picture(person.id));
            }
            Operation::UpdatePerson { old, new } if old.picture != new.picture => {
                subjects.insert(ImportSubject::Picture(old.id));
            }
            Operation::RemoveImportWarning(warning) => {
                removed.insert(warning.id);
            }
            _ => {}
        }
    }
    let mut stale: Vec<&ImportWarning> = subjects
        .into_iter()
        .flat_map(|subject| tree.import_warnings_about(subject))
        .filter(|warning| !removed.contains(&warning.id))
        .collect();
    stale.sort_by_key(|warning| warning.id);
    stale
        .into_iter()
        .map(|warning| Operation::RemoveImportWarning(warning.clone()))
        .collect()
}

/// An import warning in the list of all of them, under the person whose
/// card shows it first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedWarning {
    pub person: PersonId,
    pub warning: ImportWarningId,
}

/// Every import warning, under the first person of its subject: closest to
/// the root person first (by parent or child links; outside persons last),
/// then by last name and first names, like the incomplete cards.
pub fn listed(tree: &FamilyTree) -> Vec<ListedWarning> {
    if tree.import_warning_count() == 0 {
        return Vec::new();
    }
    let distances = distances_from_root(tree);
    let mut listed: Vec<ListedWarning> = tree
        .import_warnings()
        .filter_map(|warning| {
            let person = *warning.persons(tree).first()?;
            Some(ListedWarning {
                person,
                warning: warning.id,
            })
        })
        .collect();
    listed.sort_by_cached_key(|entry| {
        let (last, first) = tree
            .person(entry.person)
            .map_or_else(Default::default, |person| {
                (fold(&person.last_name), fold(&person.first_names.join(" ")))
            });
        let distance = distances.get(&entry.person).copied().unwrap_or(u32::MAX);
        (distance, last, first, entry.person, entry.warning)
    });
    listed
}

/// The command dismissing an import warning, or `None` when the tree has no
/// such warning.
pub fn plan_dismiss(tree: &FamilyTree, id: ImportWarningId) -> Option<Command> {
    let warning = tree.import_warning(id)?;
    Some(Command::new(
        CommandKind::DismissImportWarning,
        vec![Operation::RemoveImportWarning(warning.clone())],
    ))
}

#[cfg(test)]
mod tests;
