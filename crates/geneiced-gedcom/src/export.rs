//! Exporting a tree to a file: plain GEDCOM 7, or GEDZIP with the pictures.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Seek, Write};
use std::path::{Path, PathBuf};

use geneiced_core::{FamilyTree, PictureFile};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::dataset;
use crate::date::Timestamp;
use crate::error::ExportError;
use crate::media;
use crate::plan::Plan;

/// Name of the data stream in a GEDZIP archive.
const GEDZIP_DATASET: &str = "gedcom.ged";
/// Suffix of the file written before it replaces the destination.
const PARTIAL_SUFFIX: &str = ".partial";
/// Base of the suggested file name of a tree without a usable name.
const FALLBACK_FILE_STEM: &str = "geneiced";

/// The file format of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// A GEDCOM 7 data stream (`.ged`), without the pictures.
    #[default]
    Gedcom,
    /// A FamilySearch GEDZIP archive (`.gdz`): the GEDCOM 7 data stream and
    /// the profile pictures in one zip file.
    Gedzip,
}

impl Format {
    pub const ALL: [Format; 2] = [Format::Gedcom, Format::Gedzip];

    /// The file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Gedcom => "ged",
            Format::Gedzip => "gdz",
        }
    }

    /// A file name for exporting the tree `tree_name` in this format, with
    /// the characters file systems refuse replaced.
    pub fn suggested_file_name(self, tree_name: &str) -> String {
        let stem: String = tree_name
            .chars()
            .map(|c| {
                if c.is_control()
                    || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        // Windows drops trailing dots and spaces from file names.
        let stem = stem.trim().trim_end_matches(['.', ' ']);
        let stem = if stem.is_empty() {
            FALLBACK_FILE_STEM
        } else {
            stem
        };
        format!("{stem}.{}", self.extension())
    }
}

/// What an export of a tree holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contents {
    pub persons: usize,
    pub families: usize,
    pub events: usize,
    /// Distinct source texts, each one source record.
    pub sources: usize,
    /// Distinct profile pictures, only exported in GEDZIP archives.
    pub pictures: usize,
}

impl Contents {
    pub fn of(tree: &FamilyTree) -> Self {
        Self::of_plan(&Plan::new(tree))
    }

    fn of_plan(plan: &Plan<'_>) -> Self {
        Self {
            persons: plan.persons.len(),
            families: plan.families.len(),
            events: plan.tree.events().count(),
            sources: plan.source_count(),
            pictures: plan.pictures().len(),
        }
    }
}

/// Where and how to export a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRequest {
    pub format: Format,
    /// The file to write; an existing file is replaced.
    pub destination: PathBuf,
    /// The folder holding the tree's pictures, read for GEDZIP archives.
    pub pictures_dir: PathBuf,
    /// When the export is made, written in the header.
    pub created: Option<Timestamp>,
}

/// The outcome of a successful export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportReport {
    pub contents: Contents,
    /// Pictures of a GEDZIP export whose file was not found: they are left
    /// out of the archive.
    pub missing_pictures: usize,
}

/// The GEDCOM 7 data stream of the whole tree, without pictures.
pub fn to_gedcom(tree: &FamilyTree, created: Option<Timestamp>) -> String {
    dataset::write(&Plan::new(tree), created, &[])
}

/// Exports the whole tree to a file. The file is written beside the
/// destination first, then moved in place, so that a failed export never
/// leaves a truncated file behind.
pub fn export(tree: &FamilyTree, request: &ExportRequest) -> Result<ExportReport, ExportError> {
    let plan = Plan::new(tree);
    let contents = Contents::of_plan(&plan);
    let destination = &request.destination;
    let missing_pictures = match request.format {
        Format::Gedcom => {
            let text = dataset::write(&plan, request.created, &[]);
            write_atomically(destination, |mut file| {
                file.write_all(text.as_bytes())
                    .map_err(|source| ExportError::write(destination, source))?;
                Ok(file)
            })?;
            0
        }
        Format::Gedzip => {
            let (present, missing): (Vec<&PictureFile>, Vec<&PictureFile>) = plan
                .pictures()
                .into_iter()
                .partition(|picture| request.pictures_dir.join(picture.as_str()).is_file());
            for picture in &missing {
                tracing::warn!(
                    picture = picture.as_str(),
                    "picture file not found, not exported"
                );
            }
            let text = dataset::write(&plan, request.created, &present);
            let entries: Vec<MediaEntry> = present
                .iter()
                .map(|picture| MediaEntry {
                    name: media::archive_name(picture),
                    source: request.pictures_dir.join(picture.as_str()),
                })
                .collect();
            write_atomically(destination, |file| {
                write_gedzip(file, destination, &text, &entries, request.created)
            })?;
            missing.len()
        }
    };
    tracing::info!(
        path = %destination.display(),
        format = ?request.format,
        persons = contents.persons,
        "tree exported"
    );
    Ok(ExportReport {
        contents,
        missing_pictures,
    })
}

/// A picture to copy into a GEDZIP archive.
#[derive(Debug)]
struct MediaEntry {
    name: String,
    source: PathBuf,
}

/// Writes a GEDZIP archive: the data stream compressed, the pictures stored
/// as they are (already compressed), all readable by any zip tool
/// (ISO/IEC 21320-1).
fn write_gedzip<W: Write + Seek>(
    out: W,
    destination: &Path,
    gedcom: &str,
    media: &[MediaEntry],
    created: Option<Timestamp>,
) -> Result<W, ExportError> {
    let zip_error = |error: ZipError| match error {
        ZipError::Io(source) => ExportError::write(destination, source),
        other => ExportError::Archive(other.to_string()),
    };
    let mut options = SimpleFileOptions::default();
    if let Some(time) = created.and_then(zip_time) {
        options = options.last_modified_time(time);
    }

    let mut zip = ZipWriter::new(out);
    zip.start_file(
        GEDZIP_DATASET,
        options.compression_method(CompressionMethod::Deflated),
    )
    .map_err(zip_error)?;
    zip.write_all(gedcom.as_bytes())
        .map_err(|source| ExportError::write(destination, source))?;

    for entry in media {
        let bytes = fs::read(&entry.source).map_err(|source| ExportError::Picture {
            path: entry.source.clone(),
            source,
        })?;
        let large = u32::try_from(bytes.len()).is_err();
        zip.start_file(
            entry.name.as_str(),
            options
                .compression_method(CompressionMethod::Stored)
                .large_file(large),
        )
        .map_err(zip_error)?;
        zip.write_all(&bytes)
            .map_err(|source| ExportError::write(destination, source))?;
    }
    zip.finish().map_err(zip_error)
}

/// The modification time of the archive entries; zip dates only cover the
/// years 1980 to 2107.
fn zip_time(time: Timestamp) -> Option<zip::DateTime> {
    let date = time.date();
    zip::DateTime::from_date_and_time(
        u16::try_from(date.year()).ok()?,
        date.month()?,
        date.day()?,
        time.hour(),
        time.minute(),
        time.second(),
    )
    .ok()
}

/// Writes `destination` through a partial file beside it, renamed once
/// complete and flushed to disk. The partial file is removed on failure.
fn write_atomically(
    destination: &Path,
    write: impl FnOnce(BufWriter<File>) -> Result<BufWriter<File>, ExportError>,
) -> Result<(), ExportError> {
    let partial = partial_path(destination)?;
    let result = File::create(&partial)
        .map_err(|source| ExportError::write(&partial, source))
        .and_then(|file| write(BufWriter::new(file)))
        .and_then(|writer| {
            let file = writer
                .into_inner()
                .map_err(|error| ExportError::write(&partial, error.into_error()))?;
            file.sync_all()
                .map_err(|source| ExportError::write(&partial, source))
        })
        .and_then(|()| {
            fs::rename(&partial, destination)
                .map_err(|source| ExportError::write(destination, source))
        });
    if result.is_err()
        && let Err(error) = fs::remove_file(&partial)
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(path = %partial.display(), %error, "cannot remove a partial export");
    }
    result
}

fn partial_path(destination: &Path) -> Result<PathBuf, ExportError> {
    let Some(name) = destination.file_name() else {
        return Err(ExportError::write(
            destination,
            io::Error::new(io::ErrorKind::InvalidInput, "not a file path"),
        ));
    };
    let mut partial = OsString::from(name);
    partial.push(PARTIAL_SUFFIX);
    Ok(destination.with_file_name(partial))
}

#[cfg(test)]
mod tests;
