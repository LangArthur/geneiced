use geneiced_core::{ImportIssue, ImportSubject, PersonId};
use geneiced_heredis::fixture::heredis_file;

use super::*;

fn localizer() -> Localizer {
    Localizer::new(Language::English)
}

fn jpeg() -> Vec<u8> {
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        4,
        4,
        image::Rgb([10, 120, 80]),
    ));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Jpeg)
        .unwrap();
    bytes.into_inner()
}

/// A fictional Heredis file: Ilda (the root person) and her father Aubin,
/// whose picture is only known by its small copy.
fn family(dir: &Path) -> PathBuf {
    let (path, connection) = heredis_file(dir, "Corbel family.heredis").unwrap();
    connection
        .execute_batch(
            "INSERT INTO Informations VALUES ('Num1Sosa', '2');
             INSERT INTO Noms VALUES (1, 'CORBEL');
             INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (1, 109, 1, 'Aubin');
             INSERT INTO Individus (CodeID, Sexe, XrefPere, XrefNom, Prenoms)
                 VALUES (2, 102, 1, 1, 'Ilda');
             INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed)
                 VALUES (1, 4, 'NAISSANCE', 2, 'CAL 1850');
             INSERT INTO Medias (CodeID, FilePath, FileName)
                 VALUES (1, 'Z:/nowhere/aubin.jpg', 'aubin.jpg');
             INSERT INTO LiensMediaIndividu (XrefMedia, XrefIndividu, MediaPrincipal)
                 VALUES (1, 1, 1);",
        )
        .unwrap();
    connection
        .execute("INSERT INTO MediasVignette VALUES (1, ?1)", [jpeg()])
        .unwrap();
    path
}

#[test]
fn the_name_proposed_is_the_file_name() {
    assert_eq!(
        default_name(Path::new("archives/Corbel family.heredis")),
        "Corbel family"
    );
    assert_eq!(default_name(Path::new("")), "");
}

#[test]
fn a_file_is_chosen_checked_then_imported_under_its_name() {
    let l = localizer();
    let mut page = ImportView::default();
    assert!(page.request().is_none());

    let _ = page.update(Message::Choose, &l);
    assert!(page.is_busy());
    // A second click while the dialog is open does nothing.
    let _ = page.update(Message::Choose, &l);
    let _ = page.update(Message::Chosen(None), &l);
    assert!(!page.is_busy());

    let file = PathBuf::from("Corbel family.heredis");
    let _ = page.update(Message::Choose, &l);
    let _ = page.update(Message::Chosen(Some(file.clone())), &l);
    assert!(page.is_busy());
    // A result for another file is ignored.
    let (_, notices, _) = page.update(
        Message::Checked {
            path: PathBuf::from("other.heredis"),
            result: Ok(()),
        },
        &l,
    );
    assert!(notices.is_empty());
    let _ = page.update(
        Message::Checked {
            path: file.clone(),
            result: Ok(()),
        },
        &l,
    );
    assert_eq!(page.file(), Some(file.as_path()));
    assert_eq!(page.name(), "Corbel family");

    let _ = page.update(Message::NameChanged("   ".into()), &l);
    let (_, _, request) = page.update(Message::Import, &l);
    assert_eq!(request, None);
    let _ = page.update(Message::NameChanged(" Corbel ".into()), &l);
    let (_, _, request) = page.update(Message::Import, &l);
    assert_eq!(
        request,
        Some(ImportRequest {
            file,
            name: "Corbel".into(),
        })
    );
    assert!(page.is_busy());
    // The name cannot change while the import runs.
    let _ = page.update(Message::NameChanged("Other".into()), &l);
    assert_eq!(page.name(), " Corbel ");

    page.finished(false);
    assert!(page.file().is_some());
    page.finished(true);
    assert_eq!(page.file(), None);
    assert_eq!(page.name(), "");
}

#[test]
fn a_file_that_cannot_be_imported_is_reported() {
    let l = localizer();
    let mut page = ImportView::default();
    let file = PathBuf::from("notes.heredis");
    let _ = page.update(Message::Choose, &l);
    let _ = page.update(Message::Chosen(Some(file.clone())), &l);
    let (_, notices, _) = page.update(
        Message::Checked {
            path: file.clone(),
            result: Err(Arc::new(ImportError::Heredis(HeredisError::NotHeredis(
                file,
            )))),
        },
        &l,
    );
    assert_eq!(
        notices,
        [Notice::Error(
            "The import failed: notes.heredis is not a Heredis file".into()
        )]
    );
    assert_eq!(page.file(), None);
    assert!(!page.is_busy());
}

#[test]
fn an_import_creates_and_opens_the_tree_with_its_report() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir_all(&source).unwrap();
    let file = family(&source);
    let library = Library::open(dir.path().join("library")).unwrap();
    let request = ImportRequest {
        file: file.clone(),
        name: "Corbel".into(),
    };
    let outcome =
        iced::futures::executor::block_on(run(library.clone(), request, Language::English))
            .unwrap();
    let tree = &outcome.imported.opened.tree;
    assert_eq!(tree.name(), "Corbel");
    assert_eq!(tree.person_count(), 2);
    assert_eq!(tree.root(), PersonId::from_raw(2));
    assert_eq!(outcome.imported.pictures, 1);
    let issues: Vec<(ImportSubject, ImportIssue)> = tree
        .import_warnings()
        .map(|warning| (warning.subject, warning.issue))
        .collect();
    assert_eq!(issues.len(), 2);
    assert_eq!(
        issues[1],
        (
            ImportSubject::Picture(PersonId::from_raw(1)),
            ImportIssue::PictureFromThumbnail
        )
    );
    assert!(
        tree.person(PersonId::from_raw(1))
            .unwrap()
            .picture
            .is_some()
    );

    let report = std::fs::read_to_string(&outcome.imported.report).unwrap();
    assert!(report.starts_with("Heredis import report\n"), "{report}");
    assert!(report.contains("File: Corbel family.heredis (HEREDIS_PC 20.2)"));
    assert!(report.contains("2 import warnings."));
    let copy = outcome
        .imported
        .report
        .with_file_name("Corbel family.heredis");
    assert_eq!(std::fs::read(copy).unwrap(), std::fs::read(&file).unwrap());

    let summary = ImportSummary::new(
        tree,
        outcome.imported.pictures,
        outcome.left_out,
        PathBuf::new(),
    );
    // Both in the family tree, 1 event, no place, 1 picture, 2 warnings,
    // nothing left out.
    assert_eq!(summary.counts(), [2, 0, 1, 0, 1, 2, 0]);
}

#[test]
fn an_import_of_another_file_fails_without_a_tree() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.heredis");
    std::fs::write(&file, "some notes, not a Heredis file").unwrap();
    let library = Library::open(dir.path().join("library")).unwrap();
    let request = ImportRequest {
        file,
        name: "Notes".into(),
    };
    let result =
        iced::futures::executor::block_on(run(library.clone(), request, Language::English));
    let error = result.unwrap_err();
    assert!(matches!(
        error,
        ImportError::Heredis(HeredisError::NotHeredis(_))
    ));
    assert!(errors::import(&localizer(), &error).ends_with("is not a Heredis file"));
    assert!(library.trees().unwrap().is_empty());
}
