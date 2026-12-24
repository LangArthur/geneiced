//! Copying a tree under a new name ("Save as").
//!
//! The copy holds the tree as last committed, its pictures and its import
//! folder (the imported file and the import report), under a new
//! identifier. Like a new tree, it is written into `trees/<id>.partial/` and
//! renamed once complete, so that a failed copy leaves nothing behind.

use std::fs;
use std::path::Path;

use crate::error::{Result, StorageError};
use crate::import::IMPORT_DIR;
use crate::library::{Library, PARTIAL_SUFFIX, PICTURES_DIR, TREE_FILE, TreeId};
use crate::tree_file;

impl Library {
    /// Writes a copy of the tree `source` named `name` into the library and
    /// returns its identifier. The copy holds what is committed to the
    /// tree's file: changes still waiting to be written are not in it, so
    /// the caller flushes them first.
    pub fn copy_tree(&self, source: &TreeId, name: &str) -> Result<TreeId> {
        let from = self.tree_dir(source);
        if !from.join(TREE_FILE).is_file() {
            return Err(StorageError::TreeNotFound(source.to_string()));
        }
        let id = TreeId::generate();
        let partial = self.trees_dir().join(format!("{id}{PARTIAL_SUFFIX}"));
        let result = write_copy(&from, &partial, name).and_then(|()| {
            let target = self.tree_dir(&id);
            fs::rename(&partial, &target).map_err(|source| StorageError::io(&target, source))
        });
        if let Err(error) = result {
            if partial.exists()
                && let Err(cleanup) = fs::remove_dir_all(&partial)
            {
                tracing::warn!(path = %partial.display(), %cleanup, "cannot remove partial copy");
            }
            return Err(error);
        }
        tracing::info!(%source, %id, "tree copied");
        Ok(id)
    }
}

fn write_copy(from: &Path, to: &Path, name: &str) -> Result<()> {
    fs::create_dir_all(to).map_err(|source| StorageError::io(to, source))?;
    let target = to.join(TREE_FILE);
    {
        // A consistent snapshot of what is committed, even while the
        // tree's writer adds changes.
        let source = tree_file::open_read_only(&from.join(TREE_FILE))?;
        let target_name = target
            .to_str()
            .ok_or_else(|| StorageError::io(&target, std::io::ErrorKind::InvalidFilename.into()))?;
        source.execute("VACUUM INTO ?1", [target_name])?;
    }
    let copy = tree_file::open(&target)?;
    copy.execute("UPDATE tree SET name = ?1 WHERE id = 1", [name.trim()])?;
    tree_file::checkpoint(&copy)?;
    copy.close().map_err(|(_, error)| error)?;

    for folder in [PICTURES_DIR, IMPORT_DIR] {
        let source = from.join(folder);
        if source.is_dir() {
            copy_folder(&source, &to.join(folder))?;
        }
    }
    let pictures = to.join(PICTURES_DIR);
    fs::create_dir_all(&pictures).map_err(|source| StorageError::io(&pictures, source))?;
    Ok(())
}

/// Copies a folder with its files and subfolders.
fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).map_err(|source| StorageError::io(to, source))?;
    let entries = fs::read_dir(from).map_err(|source| StorageError::io(from, source))?;
    for entry in entries {
        let entry = entry.map_err(|source| StorageError::io(from, source))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|source| StorageError::io(&path, source))?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_folder(&path, &target)?;
        } else if kind.is_file() {
            fs::copy(&path, &target).map_err(|source| StorageError::io(&path, source))?;
        } else {
            tracing::warn!(path = %path.display(), "not copying an entry that is not a file");
        }
    }
    Ok(())
}
