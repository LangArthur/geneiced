use std::io::Read;

use geneiced_core::{Operation, Person, PersonId};

use super::*;
use crate::testing::sample_tree;

fn request(format: Format, destination: PathBuf, pictures_dir: PathBuf) -> ExportRequest {
    ExportRequest {
        format,
        destination,
        pictures_dir,
        created: Timestamp::from_unix_seconds(1_794_751_389),
    }
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("a readable folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn gedcom_files_hold_the_data_stream() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let destination = dir.path().join("family.ged");
    fs::write(&destination, "an older export").expect("an existing file");

    let tree = sample_tree();
    let request = request(Format::Gedcom, destination.clone(), dir.path().into());
    let report = export(&tree, &request).expect("a successful export");

    let written = fs::read_to_string(&destination).expect("the exported file");
    assert_eq!(written, to_gedcom(&tree, request.created));
    assert_eq!(report.missing_pictures, 0);
    assert_eq!(
        report.contents,
        Contents {
            persons: 4,
            families: 3,
            events: 6,
            sources: 2,
            pictures: 1,
        }
    );
    assert_eq!(report.contents, Contents::of(&tree));
    assert_eq!(entries(dir.path()), ["family.ged"]);
}

#[test]
fn gedzip_archives_hold_the_data_stream_and_the_pictures() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let pictures_dir = dir.path().join("pictures");
    fs::create_dir(&pictures_dir).expect("a picture folder");
    fs::write(pictures_dir.join("a.png"), b"picture bytes").expect("a picture");

    // Person 4's picture file is missing.
    let mut tree = sample_tree();
    let old = tree
        .person(PersonId::from_raw(4))
        .cloned()
        .expect("person 4");
    let new = Person {
        picture: Some(PictureFile::new("gone.jpg").expect("a valid name")),
        ..old.clone()
    };
    tree.apply(&Operation::UpdatePerson { old, new })
        .expect("an update");

    let destination = dir.path().join("family.gdz");
    let request = request(Format::Gedzip, destination.clone(), pictures_dir);
    let report = export(&tree, &request).expect("a successful export");
    assert_eq!(report.missing_pictures, 1);
    assert_eq!(report.contents.pictures, 2);

    let mut archive =
        zip::ZipArchive::new(File::open(&destination).expect("the archive")).expect("a zip");
    let mut names: Vec<String> = archive
        .file_names()
        .map(|name| name.expect("a UTF-8 name").into_owned())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["gedcom.ged", "media/a.png"]);

    let mut stream = String::new();
    archive
        .by_name("gedcom.ged")
        .expect("the data stream")
        .read_to_string(&mut stream)
        .expect("UTF-8 text");
    assert!(stream.contains("1 OBJE @O1@\r\n"));
    assert!(stream.contains("0 @O1@ OBJE\r\n1 FILE media/a.png\r\n2 FORM image/png\r\n"));
    assert!(!stream.contains("gone.jpg"));

    let mut picture = Vec::new();
    archive
        .by_name("media/a.png")
        .expect("the picture")
        .read_to_end(&mut picture)
        .expect("the picture bytes");
    assert_eq!(picture, b"picture bytes");
    assert_eq!(entries(dir.path()), ["family.gdz", "pictures"]);
}

#[test]
fn a_failed_export_leaves_nothing_behind() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let tree = sample_tree();

    let destination = dir.path().join("missing folder").join("family.ged");
    let error = export(
        &tree,
        &request(Format::Gedcom, destination, dir.path().into()),
    )
    .expect_err("no such folder");
    assert!(matches!(error, ExportError::Write { .. }), "{error}");

    // The destination is a folder that is not empty: the partial file is
    // written, the rename fails and the partial file is removed.
    let folder = dir.path().join("taken");
    fs::create_dir_all(folder.join("inner")).expect("a folder");
    let error = export(
        &tree,
        &request(Format::Gedcom, folder.clone(), dir.path().into()),
    )
    .expect_err("a folder cannot be replaced by a file");
    assert!(matches!(error, ExportError::Write { .. }), "{error}");
    assert_eq!(entries(dir.path()), ["taken"]);
    assert!(folder.join("inner").is_dir());
}

#[test]
fn suggested_file_names_are_safe() {
    assert_eq!(
        Format::Gedcom.suggested_file_name("Martin family"),
        "Martin family.ged"
    );
    assert_eq!(Format::Gedzip.suggested_file_name("A/B: C?"), "A_B_ C_.gdz");
    assert_eq!(
        Format::Gedcom.suggested_file_name("  Trailing dots... "),
        "Trailing dots.ged"
    );
    assert_eq!(Format::Gedzip.suggested_file_name(" .. "), "geneiced.gdz");
    assert_eq!(
        Format::Gedcom.suggested_file_name("Tab\there"),
        "Tab_here.ged"
    );
}

#[test]
fn zip_times_cover_only_the_zip_years() {
    let time = Timestamp::from_unix_seconds(1_794_751_389).expect("in range");
    assert!(zip_time(time).is_some());
    let old = Timestamp::from_unix_seconds(0).expect("in range");
    assert!(zip_time(old).is_none());
}
