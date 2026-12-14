//! Creating a tree from an import: the tree, its pictures, a copy of the
//! imported file and the import report, written at once.
//!
//! Like a new tree, an imported one is written into `trees/<id>.partial/`
//! and renamed once complete, so that a failed or interrupted import leaves
//! nothing behind. The imported file and the report go to
//! `trees/<id>/import/`.

use std::fs;
use std::path::{Path, PathBuf};

use geneiced_core::{
    FamilyTree, ImportIssue, ImportSubject, ImportWarning, ImportWarningId, Operation, PersonId,
    PictureFile,
};

use crate::error::{Result, StorageError};
use crate::library::{Library, OpenedTree, PARTIAL_SUFFIX, PICTURES_DIR, TREE_FILE, TreeId};
use crate::{pictures, tree_file};

/// The folder of a tree holding the imported file and the import report.
pub(crate) const IMPORT_DIR: &str = "import";
const REPORT_FILE: &str = "import-report.txt";
/// The thumbnail of a picture, written while it is imported.
const THUMBNAIL_FILE: &str = "thumbnail.partial";

/// A tree to create from an import.
#[derive(Debug, Clone)]
pub struct TreeImport {
    /// The tree, its persons without pictures yet.
    pub tree: FamilyTree,
    pub pictures: Vec<PictureImport>,
    /// The imported file, copied with the tree.
    pub original: PathBuf,
}

/// The picture an import gives a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureImport {
    pub person: PersonId,
    /// Where the picture file may be, tried in order.
    pub locations: Vec<PathBuf>,
    /// A small copy of the picture, used when no file can be imported.
    pub thumbnail: Option<Vec<u8>>,
    /// The picture as the imported file names it, kept in the import
    /// warnings.
    pub original: String,
}

/// A tree created from an import, open.
#[derive(Debug)]
pub struct ImportedTree {
    pub opened: OpenedTree,
    /// The import report, beside the copy of the imported file.
    pub report: PathBuf,
    /// The pictures copied from their file or their small copy.
    pub pictures: usize,
}

/// How a picture was imported.
enum Picture {
    File(PictureFile),
    Thumbnail(PictureFile),
    Missing,
}

impl Library {
    /// Creates a tree from an import and opens it. The pictures are copied
    /// first: those that could not be read from their file get an import
    /// warning. `report` then writes the import report from the tree as it
    /// will be saved.
    pub fn import_tree(
        &self,
        import: TreeImport,
        report: impl FnOnce(&FamilyTree) -> String,
    ) -> Result<ImportedTree> {
        let id = TreeId::generate();
        let partial = self.trees_dir().join(format!("{id}{PARTIAL_SUFFIX}"));
        let result = write_import(&partial, import, report).and_then(|pictures| {
            let target = self.tree_dir(&id);
            fs::rename(&partial, &target).map_err(|source| StorageError::io(&target, source))?;
            Ok(pictures)
        });
        let pictures = match result {
            Ok(pictures) => pictures,
            Err(error) => {
                if let Err(cleanup) = fs::remove_dir_all(&partial) {
                    tracing::warn!(path = %partial.display(), %cleanup, "cannot remove partial import");
                }
                return Err(error);
            }
        };
        tracing::info!(%id, pictures, "tree imported");
        let report = self.tree_dir(&id).join(IMPORT_DIR).join(REPORT_FILE);
        let opened = self.open_tree(&id)?;
        Ok(ImportedTree {
            opened,
            report,
            pictures,
        })
    }
}

/// Writes the imported tree into `dir`. Returns the number of pictures
/// copied.
fn write_import(
    dir: &Path,
    import: TreeImport,
    report: impl FnOnce(&FamilyTree) -> String,
) -> Result<usize> {
    let pictures_dir = dir.join(PICTURES_DIR);
    let import_dir = dir.join(IMPORT_DIR);
    for folder in [&pictures_dir, &import_dir] {
        fs::create_dir_all(folder).map_err(|source| StorageError::io(folder, source))?;
    }

    let mut tree = import.tree;
    let mut next_warning = tree
        .import_warnings()
        .map(|warning| warning.id.raw())
        .max()
        .unwrap_or(0);
    let mut operations = Vec::new();
    let mut copied = 0;
    for picture in &import.pictures {
        let Some(person) = tree.person(picture.person) else {
            continue;
        };
        let (file, issue) = match copy_picture(&pictures_dir, &import_dir, picture) {
            Picture::File(file) => (Some(file), None),
            Picture::Thumbnail(file) => (Some(file), Some(ImportIssue::PictureFromThumbnail)),
            Picture::Missing => (None, Some(ImportIssue::PictureNotImported)),
        };
        if let Some(file) = file {
            copied += 1;
            let mut new = person.clone();
            new.picture = Some(file);
            operations.push(Operation::UpdatePerson {
                old: person.clone(),
                new,
            });
        }
        if let Some(issue) = issue {
            next_warning += 1;
            operations.push(Operation::InsertImportWarning(ImportWarning {
                id: ImportWarningId::from_raw(next_warning),
                subject: ImportSubject::Picture(picture.person),
                issue,
                original: picture.original.clone(),
            }));
        }
    }
    tree.apply_all(&operations)?;

    let name = import.original.file_name().ok_or_else(|| {
        StorageError::io(&import.original, std::io::ErrorKind::InvalidInput.into())
    })?;
    let copy = import_dir.join(name);
    fs::copy(&import.original, &copy)
        .map_err(|source| StorageError::io(&import.original, source))?;
    let report_path = import_dir.join(REPORT_FILE);
    fs::write(&report_path, report(&tree))
        .map_err(|source| StorageError::io(&report_path, source))?;

    let mut connection = tree_file::open(&dir.join(TREE_FILE))?;
    tree_file::write_new(&mut connection, &tree)?;
    tree_file::checkpoint(&connection)?;
    connection.close().map_err(|(_, error)| error)?;
    Ok(copied)
}

/// Copies the first picture file that can be read, else the small copy.
fn copy_picture(pictures_dir: &Path, import_dir: &Path, picture: &PictureImport) -> Picture {
    for location in &picture.locations {
        if !location.is_file() {
            continue;
        }
        match pictures::import_picture(pictures_dir, location) {
            Ok(file) => return Picture::File(file),
            Err(error) => {
                tracing::warn!(path = %location.display(), %error, "picture cannot be imported");
            }
        }
    }
    let Some(bytes) = &picture.thumbnail else {
        return Picture::Missing;
    };
    let path = import_dir.join(THUMBNAIL_FILE);
    let imported = fs::write(&path, bytes)
        .map_err(|source| StorageError::io(&path, source))
        .and_then(|()| pictures::import_picture(pictures_dir, &path));
    if let Err(error) = fs::remove_file(&path) {
        tracing::warn!(path = %path.display(), %error, "cannot remove a thumbnail copy");
    }
    match imported {
        Ok(file) => Picture::Thumbnail(file),
        Err(error) => {
            tracing::warn!(%error, "the thumbnail of a picture cannot be imported");
            Picture::Missing
        }
    }
}
