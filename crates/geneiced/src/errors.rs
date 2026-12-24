//! User-facing descriptions of errors, in the selected language.
//!
//! Technical details (SQLite messages, operating system errors) are written
//! to the log where the error happens; the interface only names the problem.

use geneiced_core::{EditError, ModelError};
use geneiced_gedcom::ExportError;
use geneiced_gedcom::import::GedcomError;
use geneiced_heredis::HeredisError;
use geneiced_i18n::{Localizer, msg};
use geneiced_storage::{StorageError, UnavailableReason};

pub fn describe(l: &Localizer, error: &StorageError) -> String {
    let path = |path: &std::path::Path| [("path", path.display().to_string().into())];
    match error {
        StorageError::Sqlite(_) => l.text(msg::ERROR_DATABASE),
        StorageError::Io { path: p, .. } => l.format(msg::ERROR_IO, &path(p)),
        StorageError::WrongFileType(p) => l.format(msg::ERROR_WRONG_FILE_TYPE, &path(p)),
        StorageError::NewerFormat { .. } => l.text(msg::ERROR_NEWER_FORMAT),
        StorageError::Corrupted(_) => l.text(msg::ERROR_CORRUPTED),
        StorageError::Model(_) => l.text(msg::ERROR_INVALID_CONTENT),
        StorageError::NoDataDirectory => l.text(msg::ERROR_NO_DATA_DIRECTORY),
        StorageError::InvalidTreeId(_) | StorageError::TreeNotFound(_) => {
            l.text(msg::ERROR_TREE_NOT_FOUND)
        }
        StorageError::SaveFailed(_) => l.text(msg::ERROR_SAVE_FAILED),
        StorageError::WorkerStopped | StorageError::Interrupted => l.text(msg::ERROR_INTERRUPTED),
        StorageError::UnsupportedPicture(p) => l.format(msg::ERROR_UNSUPPORTED_PICTURE, &path(p)),
        StorageError::PictureTooLarge(p) => l.format(msg::ERROR_PICTURE_TOO_LARGE, &path(p)),
    }
}

/// Why a Heredis file cannot be imported.
pub fn heredis(l: &Localizer, error: &HeredisError) -> String {
    match error {
        HeredisError::NotHeredis(path) => l.format(
            msg::ERROR_HEREDIS_NOT_HEREDIS,
            &[("path", path.display().to_string().into())],
        ),
        HeredisError::UnsupportedVersion { found, .. } => l.format(
            msg::ERROR_HEREDIS_VERSION,
            &[("version", found.as_str().into())],
        ),
        HeredisError::Open(..) | HeredisError::Read(_) => l.text(msg::ERROR_HEREDIS_READ),
        HeredisError::NoPerson => l.text(msg::ERROR_HEREDIS_EMPTY),
        HeredisError::Inconsistent(_) => l.text(msg::ERROR_HEREDIS_INCONSISTENT),
    }
}

/// Why a GEDCOM file or a GEDZIP archive cannot be imported.
pub fn gedcom(l: &Localizer, error: &GedcomError) -> String {
    let path = |path: &std::path::Path| [("path", path.display().to_string().into())];
    match error {
        GedcomError::Read(p, _) => l.format(msg::ERROR_GEDCOM_READ, &path(p)),
        GedcomError::TooLarge(p) => l.format(msg::ERROR_GEDCOM_TOO_LARGE, &path(p)),
        GedcomError::NotGedcom(p) => l.format(msg::ERROR_GEDCOM_NOT_GEDCOM, &path(p)),
        GedcomError::UnsupportedVersion(version) => l.format(
            msg::ERROR_GEDCOM_VERSION,
            &[("version", version.as_str().into())],
        ),
        GedcomError::NoPerson => l.text(msg::ERROR_GEDCOM_EMPTY),
        GedcomError::Inconsistent(_) => l.text(msg::ERROR_GEDCOM_INCONSISTENT),
    }
}

/// Why an import failed.
pub fn import(l: &Localizer, error: &crate::import_dialog::ImportError) -> String {
    use crate::import_dialog::ImportError;
    match error {
        ImportError::Heredis(error) => heredis(l, error),
        ImportError::Gedcom(error) => gedcom(l, error),
        ImportError::Storage(error) => describe(l, error),
        ImportError::Interrupted => l.text(msg::ERROR_INTERRUPTED),
    }
}

/// Why an export failed.
pub fn export(l: &Localizer, error: &ExportError) -> String {
    let path = |path: &std::path::Path| [("path", path.display().to_string().into())];
    match error {
        ExportError::Write { path: p, .. } => l.format(msg::ERROR_IO, &path(p)),
        ExportError::Picture { path: p, .. } => l.format(msg::ERROR_EXPORT_PICTURE, &path(p)),
        ExportError::Archive(_) => l.text(msg::ERROR_EXPORT_ARCHIVE),
        ExportError::Interrupted => l.text(msg::ERROR_INTERRUPTED),
    }
}

/// Why an edit was refused.
pub fn edit(l: &Localizer, error: &EditError) -> String {
    match error {
        EditError::BothParentsKnown => l.text(msg::EDIT_ERROR_BOTH_PARENTS),
        EditError::AlreadyParent => l.text(msg::EDIT_ERROR_ALREADY_PARENT),
        EditError::NotParent => l.text(msg::EDIT_ERROR_NOT_PARENT),
        EditError::SameParent => l.text(msg::EDIT_ERROR_SAME_PARENT),
        EditError::Cycle | EditError::Model(ModelError::Cycle { .. }) => {
            l.text(msg::EDIT_ERROR_CYCLE)
        }
        EditError::UniqueEvent(kind) => l.format(
            msg::EDIT_ERROR_UNIQUE_EVENT,
            &[("event", l.event_kind(*kind, None).into())],
        ),
        EditError::EmptyTypeName => l.text(msg::EDIT_ERROR_EMPTY_TYPE),
        EditError::PartnerNotAllowed => l.text(msg::EDIT_ERROR_PARTNER),
        EditError::AlreadyInEvent => l.text(msg::EDIT_ERROR_ALREADY_IN_EVENT),
        EditError::LinkNotAllowed => l.text(msg::EDIT_ERROR_LINK),
        EditError::NotInEvent => l.text(msg::EDIT_ERROR_NOT_IN_EVENT),
        EditError::ParentsDiffer => l.text(msg::EDIT_ERROR_PARENTS_DIFFER),
        EditError::SharedChild => l.text(msg::EDIT_ERROR_SHARED_CHILD),
        EditError::SamePerson => l.text(msg::EDIT_ERROR_SAME_PERSON),
        EditError::RootPerson => l.text(msg::EDIT_ERROR_ROOT),
        EditError::AlreadyRoot => l.text(msg::EDIT_ERROR_ALREADY_ROOT),
        EditError::OutsideRoot => l.text(msg::EDIT_ERROR_OUTSIDE_ROOT),
        EditError::Model(ModelError::DuplicateUniqueEvent { kind, .. }) => l.format(
            msg::EDIT_ERROR_UNIQUE_EVENT,
            &[("event", l.event_kind(*kind, None).into())],
        ),
        EditError::Model(error) => {
            // The interface only offers valid edits: this is a bug, or the
            // tree changed in between.
            tracing::error!(%error, "edit refused by the model");
            l.text(msg::NOTIFY_EDIT_FAILED)
        }
    }
}

pub fn unavailable(l: &Localizer, reason: UnavailableReason) -> String {
    l.text(match reason {
        UnavailableReason::NewerFormat => msg::TREE_UNAVAILABLE_NEWER_FORMAT,
        UnavailableReason::WrongFileType => msg::TREE_UNAVAILABLE_WRONG_FILE_TYPE,
        UnavailableReason::Unreadable => msg::TREE_UNAVAILABLE_UNREADABLE,
    })
}

#[cfg(test)]
mod tests {
    use geneiced_core::Language;

    use super::*;

    #[test]
    fn errors_are_described_in_the_selected_language() {
        let fr = Localizer::new(Language::French);
        let error = StorageError::NewerFormat {
            path: "tree.sqlite".into(),
            found: 9,
            supported: 1,
        };
        assert_eq!(
            describe(&fr, &error),
            "il a été créé par une version plus récente de Geneiced"
        );
        let en = Localizer::new(Language::English);
        let error = StorageError::WrongFileType("notes.txt".into());
        assert_eq!(describe(&en, &error), "notes.txt is not a Geneiced file");
        assert_eq!(
            unavailable(&en, UnavailableReason::Unreadable),
            "the file cannot be read"
        );
    }
}
