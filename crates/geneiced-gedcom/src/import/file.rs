//! Opening GEDCOM files (`.ged`) and GEDZIP archives (`.gdz`), and finding
//! the pictures they name.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::result::ZipError;

use crate::GEDZIP_DATASET;
use crate::import::GedcomError;
use crate::import::encoding::decode;
use crate::import::mapping::PictureCandidate;
use crate::import::structure::{self, Node};

/// The largest data stream read: several million persons.
const MAX_TEXT_BYTES: u64 = 512 * 1024 * 1024;
/// How a zip archive starts.
const ZIP_MAGIC: [u8; 4] = *b"PK\x03\x04";
/// The version of the files that do not name theirs.
const DEFAULT_VERSION: &str = "5.5";

/// The records of a GEDCOM file or of a GEDZIP archive.
#[derive(Debug, Clone)]
pub struct GedcomFile {
    path: PathBuf,
    is_archive: bool,
    version: String,
    pub(super) records: Vec<Node>,
    /// Lines that could not be read.
    pub(super) stray: Vec<String>,
    /// The encoding the file names, when it could not be followed.
    pub(super) unsure_encoding: Option<String>,
}

impl GedcomFile {
    /// Reads a file, which is never changed. An archive is recognised by its
    /// contents, whatever its extension.
    pub fn read(path: &Path) -> Result<Self, GedcomError> {
        let read_error = |error| GedcomError::Read(path.to_owned(), error);
        let mut file = File::open(path).map_err(read_error)?;
        let is_archive = starts_like_zip(&mut file).map_err(read_error)?;
        let bytes = if is_archive {
            let mut archive = open_archive(file, path)?;
            let entry = archive.by_name(GEDZIP_DATASET).map_err(|error| {
                tracing::warn!(path = %path.display(), %error, "no data stream in the archive");
                archive_error(path, error)
            })?;
            read_limited(entry, path)?
        } else {
            read_limited(file, path)?
        };
        Self::parse(path, is_archive, &bytes)
    }

    fn parse(path: &Path, is_archive: bool, bytes: &[u8]) -> Result<Self, GedcomError> {
        let decoded = decode(bytes);
        if !structure::is_gedcom(&decoded.text) {
            return Err(GedcomError::NotGedcom(path.to_owned()));
        }
        let version = match structure::version(&decoded.text) {
            "" => DEFAULT_VERSION,
            version => version,
        };
        if !is_supported(version) {
            return Err(GedcomError::UnsupportedVersion(version.to_owned()));
        }
        let structure = structure::parse(&decoded.text);
        Ok(Self {
            path: path.to_owned(),
            is_archive,
            version: version.to_owned(),
            records: structure.records,
            stray: structure.stray,
            unsure_encoding: decoded.unsure,
        })
    }

    #[cfg(test)]
    pub(super) fn from_text(path: &Path, text: &str) -> Result<Self, GedcomError> {
        Self::parse(path, false, text.as_bytes())
    }

    pub(super) fn header(&self) -> Option<&Node> {
        self.records.first()
    }

    /// The version of the format and the software that wrote the file, such
    /// as "GEDCOM 5.5.1, Geneiced 0.3.0".
    pub fn version_text(&self) -> String {
        let mut text = format!("GEDCOM {}", self.version);
        if let Some(source) = self.header().and_then(|header| header.child("SOUR")) {
            let name = match source.child_text("NAME") {
                "" => source.text(),
                name => name,
            };
            for part in [name, source.child_text("VERS")] {
                if !part.is_empty() {
                    text.push_str(if part == name { ", " } else { " " });
                    text.push_str(part);
                }
            }
        }
        text
    }

    /// The name of the tree, which only the exports of Geneiced hold (as
    /// the note of the header).
    pub fn tree_name(&self) -> Option<&str> {
        self.header()
            .filter(|_| self.is_from_geneiced())
            .map(|header| header.child_text("NOTE"))
            .filter(|name| !name.is_empty())
    }

    pub(super) fn is_from_geneiced(&self) -> bool {
        self.header()
            .is_some_and(|header| header.child_text("SOUR") == crate::PRODUCT)
    }

    /// Where each picture may be, in the order of `pictures`; nowhere for
    /// those on the web, which are never downloaded. The pictures of an
    /// archive are first copied into `folder`, those over `limit` bytes cut
    /// just after it.
    pub fn locate_pictures(
        &self,
        pictures: &[PictureCandidate],
        folder: &Path,
        limit: u64,
    ) -> Result<Vec<Vec<PathBuf>>, GedcomError> {
        if !self.is_archive {
            let beside = self.path.parent().unwrap_or(Path::new(""));
            return Ok(pictures
                .iter()
                .map(|picture| locations(&picture.file, beside))
                .collect());
        }
        let file =
            File::open(&self.path).map_err(|error| GedcomError::Read(self.path.clone(), error))?;
        let mut archive = open_archive(file, &self.path)?;
        Ok(pictures
            .iter()
            .enumerate()
            .map(|(index, picture)| {
                // Never named after the entry, which could lead elsewhere.
                let copy = folder.join(format!("picture-{index}"));
                match extract(&mut archive, &picture.file, &copy, limit) {
                    Ok(()) => vec![copy],
                    Err(error) => {
                        tracing::warn!(picture = %picture.file, %error, "picture not in the archive");
                        Vec::new()
                    }
                }
            })
            .collect())
    }
}

fn is_supported(version: &str) -> bool {
    let is = |supported: &str| {
        version
            .strip_prefix(supported)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ' ']))
    };
    is("7") || is("5.5")
}

fn starts_like_zip(file: &mut File) -> io::Result<bool> {
    let mut start = Vec::with_capacity(ZIP_MAGIC.len());
    file.by_ref()
        .take(ZIP_MAGIC.len() as u64)
        .read_to_end(&mut start)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(start == ZIP_MAGIC)
}

fn open_archive(file: File, path: &Path) -> Result<ZipArchive<File>, GedcomError> {
    ZipArchive::new(file).map_err(|error| archive_error(path, error))
}

fn archive_error(path: &Path, error: ZipError) -> GedcomError {
    match error {
        ZipError::Io(error) => GedcomError::Read(path.to_owned(), error),
        _ => GedcomError::NotGedcom(path.to_owned()),
    }
}

fn read_limited(source: impl Read, path: &Path) -> Result<Vec<u8>, GedcomError> {
    let mut bytes = Vec::new();
    source
        .take(MAX_TEXT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| GedcomError::Read(path.to_owned(), error))?;
    if bytes.len() as u64 > MAX_TEXT_BYTES {
        return Err(GedcomError::TooLarge(path.to_owned()));
    }
    Ok(bytes)
}

/// Copies the picture `name` of an archive to `copy`. The name is a relative
/// URL; some software forgets to encode it.
fn extract(
    archive: &mut ZipArchive<File>,
    name: &str,
    copy: &Path,
    limit: u64,
) -> Result<(), ZipError> {
    let decoded = percent_decoded(name);
    let index = [decoded.as_str(), name]
        .into_iter()
        .find_map(|name| archive.index_for_name(name))
        .ok_or(ZipError::FileNotFound)?;
    let entry = archive.by_index(index)?;
    let mut out = File::create(copy)?;
    if let Err(error) = io::copy(&mut entry.take(limit.saturating_add(1)), &mut out) {
        drop(out);
        let _ = fs::remove_file(copy);
        return Err(error.into());
    }
    Ok(())
}

/// Where the picture `file` of a GEDCOM file may be: the path as it is, then
/// beside the GEDCOM file. GEDCOM 7 has URLs, older versions paths of the
/// computer that wrote the file.
fn locations(file: &str, beside: &Path) -> Vec<PathBuf> {
    let mut names = Vec::new();
    if let Some(url) = strip_prefix_ignoring_case(file, "file://") {
        let path = percent_decoded(url.strip_prefix("localhost").unwrap_or(url));
        // `file:///C:/photos/a.jpg` is `C:/photos/a.jpg`.
        let bytes = path.as_bytes();
        let is_drive = bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':';
        names.push(if is_drive { path[1..].to_owned() } else { path });
    } else if file.contains("://") {
        return Vec::new();
    } else {
        names.push(file.to_owned());
        let decoded = percent_decoded(file);
        if decoded != file {
            names.push(decoded);
        }
    }
    let mut locations: Vec<PathBuf> = Vec::new();
    let mut add = |path: PathBuf| {
        if !locations.contains(&path) {
            locations.push(path);
        }
    };
    for name in names.iter().filter(|name| !is_on_network(name)) {
        // An absolute path replaces the folder.
        add(beside.join(name));
    }
    // The tree may have moved from one computer to another with its pictures.
    for name in &names {
        if let Some(name) = name.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()) {
            for folder in ["", "media", "Media"] {
                add(beside.join(folder).join(name));
            }
        }
    }
    locations
}

/// Whether Windows would look for a path on another computer, or read it as a
/// device: the import stays offline whatever the file names.
fn is_on_network(path: &str) -> bool {
    let path = path.replace('\\', "/");
    path.starts_with("//") || path.starts_with("/??/")
}

fn strip_prefix_ignoring_case<'t>(text: &'t str, prefix: &str) -> Option<&'t str> {
    text.get(..prefix.len())
        .filter(|start| start.eq_ignore_ascii_case(prefix))
        .map(|_| &text[prefix.len()..])
}

/// A URL path with its `%XX` replaced, or as it is when they are not valid.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let code = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .filter(|code| code.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        match code {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use geneiced_core::PersonId;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    const STREAM: &str = "0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n0 TRLR";

    fn archive(path: &Path, entries: &[(&str, &[u8])]) {
        let mut writer = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn candidate(file: &str) -> PictureCandidate {
        PictureCandidate {
            person: PersonId::from_raw(1),
            file: file.into(),
        }
    }

    #[test]
    fn files_and_archives_are_recognised_by_their_contents() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain.gdz");
        fs::write(&plain, STREAM).unwrap();
        let file = GedcomFile::read(&plain).unwrap();
        assert!(!file.is_archive);
        assert_eq!(file.records.len(), 3);

        let zipped = dir.path().join("zipped.ged");
        archive(&zipped, &[("gedcom.ged", STREAM.as_bytes())]);
        let file = GedcomFile::read(&zipped).unwrap();
        assert!(file.is_archive);
        assert_eq!(file.records.len(), 3);
        assert_eq!(file.version_text(), "GEDCOM 7.0");
    }

    #[test]
    fn other_files_are_refused_with_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.ged");
        for text in ["Dear Ilda,", ""] {
            fs::write(&path, text).unwrap();
            assert!(matches!(
                GedcomFile::read(&path),
                Err(GedcomError::NotGedcom(_))
            ));
        }
        archive(&path, &[("notes.txt", b"Dear Ilda,")]);
        assert!(matches!(
            GedcomFile::read(&path),
            Err(GedcomError::NotGedcom(_))
        ));
        fs::write(&path, b"PK\x03\x04 a damaged archive").unwrap();
        assert!(matches!(
            GedcomFile::read(&path),
            Err(GedcomError::NotGedcom(_))
        ));
        assert!(matches!(
            GedcomFile::read(&dir.path().join("missing.ged")),
            Err(GedcomError::Read(..))
        ));
    }

    #[test]
    fn only_versions_7_and_5_5_are_supported() {
        for version in ["7", "7.0", "7.0.14", "5.5", "5.5.1", "5.5.5", "5.5 EL"] {
            assert!(is_supported(version), "{version}");
        }
        for version in ["8.0", "4.0", "5.3", "5.6", "70", "5.51"] {
            assert!(!is_supported(version), "{version}");
        }
        let text = "0 HEAD\n1 GEDC\n2 VERS 4.0\n0 TRLR";
        assert!(matches!(
            GedcomFile::from_text(Path::new("old.ged"), text),
            Err(GedcomError::UnsupportedVersion(version)) if version == "4.0"
        ));
        let unnamed = GedcomFile::from_text(Path::new("a.ged"), "0 HEAD\n0 TRLR").unwrap();
        assert_eq!(unnamed.version_text(), "GEDCOM 5.5");
    }

    #[test]
    fn the_header_names_the_software_and_the_tree() {
        let file = GedcomFile::from_text(
            Path::new("a.ged"),
            "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 SOUR ARBRE\n2 VERS 3\n2 NAME Mon Arbre\n1 NOTE Hello",
        )
        .unwrap();
        assert_eq!(file.version_text(), "GEDCOM 5.5.1, Mon Arbre 3");
        assert_eq!(file.tree_name(), None);
        let own = GedcomFile::from_text(
            Path::new("a.ged"),
            "0 HEAD\n1 GEDC\n2 VERS 7.0\n1 SOUR GENEICED\n1 NOTE Corbel family",
        )
        .unwrap();
        assert_eq!(own.version_text(), "GEDCOM 7.0, GENEICED");
        assert_eq!(own.tree_name(), Some("Corbel family"));
    }

    #[test]
    fn pictures_of_a_file_are_looked_for_as_named_then_beside_it() {
        let beside = Path::new("trees");
        assert_eq!(
            locations("photos/aubin%201.jpg", beside),
            [
                beside.join("photos/aubin%201.jpg"),
                beside.join("photos/aubin 1.jpg"),
                beside.join("aubin%201.jpg"),
                beside.join("media").join("aubin%201.jpg"),
                beside.join("Media").join("aubin%201.jpg"),
                beside.join("aubin 1.jpg"),
                beside.join("media").join("aubin 1.jpg"),
                beside.join("Media").join("aubin 1.jpg"),
            ]
        );
        let windows = locations(r"C:\Photos\ilda.png", beside);
        assert!(windows.contains(&beside.join("ilda.png")), "{windows:?}");
        let url = locations("file:///C:/Photos/L%C3%A9a.png", beside);
        assert_eq!(url[0], beside.join("C:/Photos/Léa.png"));
        let unix = locations("FILE://localhost/home/ilda/a.png", beside);
        assert_eq!(unix[0], Path::new("/home/ilda/a.png"));
        assert!(locations("https://photos.example/a.png", beside).is_empty());
        for shared in [
            r"\\server.example\photos\a.png",
            "//server.example/photos/a.png",
            "file:////server.example/photos/a.png",
            r"\??\UNC\server.example\photos\a.png",
        ] {
            let paths = locations(shared, beside);
            assert_eq!(paths[0], beside.join("a.png"), "{shared}");
            assert!(paths.iter().all(|path| path.starts_with(beside)));
        }
    }

    #[test]
    fn pictures_of_an_archive_are_copied_out_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.gdz");
        archive(
            &path,
            &[
                ("gedcom.ged", STREAM.as_bytes()),
                ("media/été 1.jpg", b"one"),
                ("media/50%.jpg", b"two"),
                ("../outside.jpg", b"three"),
                ("media/large.jpg", &[0; 100]),
            ],
        );
        let folder = dir.path().join("copies");
        fs::create_dir(&folder).unwrap();
        let found = GedcomFile::read(&path)
            .unwrap()
            .locate_pictures(
                &[
                    candidate("media/%C3%A9t%C3%A9%201.jpg"),
                    candidate("media/50%.jpg"),
                    candidate("media/missing.jpg"),
                    candidate("../outside.jpg"),
                    candidate("media/large.jpg"),
                ],
                &folder,
                10,
            )
            .unwrap();
        let contents: Vec<Option<Vec<u8>>> = found
            .iter()
            .map(|paths| paths.first().map(|path| fs::read(path).unwrap()))
            .collect();
        assert_eq!(contents[0].as_deref(), Some(&b"one"[..]));
        assert_eq!(contents[1].as_deref(), Some(&b"two"[..]));
        assert_eq!(contents[2], None);
        assert_eq!(contents[3].as_deref(), Some(&b"three"[..]));
        // Over the limit, so that it is refused as too large.
        assert_eq!(contents[4].as_ref().map(Vec::len), Some(11));
        assert!(!dir.path().join("outside.jpg").exists());
        assert!(found.iter().flatten().all(|path| path.starts_with(&folder)));
    }

    #[test]
    fn percent_codes_are_decoded_when_valid() {
        assert_eq!(percent_decoded("a%20b%2Fc"), "a b/c");
        assert_eq!(percent_decoded("100%"), "100%");
        assert_eq!(percent_decoded("%+1%zz"), "%+1%zz");
        assert_eq!(percent_decoded("%E9"), "%E9");
        assert_eq!(percent_decoded("é%C3%A9"), "éé");
    }
}
