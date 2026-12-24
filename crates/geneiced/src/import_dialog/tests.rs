use geneiced_core::{ImportIssue, ImportSubject, ParentSlot, Person, PictureFile};
use geneiced_heredis::fixture::heredis_file;
use iced_test::simulator;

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
            result: Ok(CheckedFile::Heredis),
        },
        &l,
    );
    assert!(notices.is_empty());
    let _ = page.update(
        Message::Checked {
            path: file.clone(),
            result: Ok(CheckedFile::Heredis),
        },
        &l,
    );
    assert_eq!(page.file(), Some(file.as_path()));
    assert_eq!(page.name(), "Corbel family");

    let _ = page.update(Message::NameChanged("   ".into()), &l);
    let (_, _, request) = page.update(Message::Import, &l);
    assert!(request.is_none());
    let _ = page.update(Message::NameChanged(" Corbel ".into()), &l);
    let (_, _, request) = page.update(Message::Import, &l);
    let request = request.unwrap();
    assert_eq!(request.file, file);
    assert_eq!(request.name, "Corbel");
    assert!(matches!(request.source, Source::Heredis));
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
        source: Source::Heredis,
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
        source: Source::Heredis,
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

const GEDCOM: &str = "0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Aubin /Corbel/
1 SEX M
1 OBJE
2 FILE aubin.jpg
1 _ODD Thing
0 @I2@ INDI
1 NAME Ilda /Corbel/
1 SEX F
1 BIRT
2 DATE 1850
1 OBJE
2 FILE gone.jpg
0 @F1@ FAM
1 HUSB @I1@
1 CHIL @I2@
0 TRLR
";

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

/// The dialog once `path` was chosen and checked.
fn checked(path: &Path, l: &Localizer) -> ImportView {
    let mut page = ImportView::default();
    let _ = page.update(Message::Choose, l);
    let _ = page.update(Message::Chosen(Some(path.to_owned())), l);
    let result = check(path, Language::English).map_err(Arc::new);
    let (_, notices, _) = page.update(
        Message::Checked {
            path: path.to_owned(),
            result,
        },
        l,
    );
    assert_eq!(notices, []);
    page
}

fn chosen_root(page: &ImportView) -> Option<PersonId> {
    match page.request()?.source {
        Source::Gedcom { root, .. } => Some(root),
        Source::Heredis => None,
    }
}

fn imported(page: &mut ImportView, library: &Library) -> ImportOutcome {
    let (_, _, request) = page.update(Message::Import, &localizer());
    let import = run(library.clone(), request.unwrap(), Language::English);
    iced::futures::executor::block_on(import).unwrap()
}

#[test]
fn the_root_person_of_a_gedcom_file_is_chosen_in_the_dialog() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Corbel family.GED");
    std::fs::write(&path, GEDCOM).unwrap();
    let l = localizer();
    let mut page = checked(&path, &l);
    assert_eq!(page.name(), "Corbel family");
    assert_eq!(chosen_root(&page), Some(id(1)));

    let _ = page.update(Message::SearchRoot("corbel".into()), &l);
    assert!(page.request().is_none(), "no root person is chosen");
    page.move_highlight(Direction::Down);
    page.move_highlight(Direction::Up);
    assert!(page.escape());
    assert!(!page.escape());

    let _ = page.update(Message::SearchRoot("ilda".into()), &l);
    let messages: Vec<Message> = {
        let mut ui = simulator(view(&page, &l, |message| message, Message::CloseSummary));
        ui.click("Ilda Corbel").unwrap();
        ui.into_messages().collect()
    };
    assert!(matches!(messages[..], [Message::ChooseRoot(person)] if person == id(2)));
    let _ = page.update(Message::SubmitRoot, &l);
    assert_eq!(chosen_root(&page), Some(id(2)));
    {
        let mut ui = simulator(view(&page, &l, |message| message, Message::CloseSummary));
        assert!(ui.find("Birth: 1850").is_ok());
    }

    // Nothing changes while the import runs.
    let _ = page.update(Message::Import, &l);
    let _ = page.update(Message::ChooseRoot(id(1)), &l);
    page.finished(false);
    assert_eq!(chosen_root(&page), Some(id(2)));
}

#[test]
fn a_gedcom_file_is_imported_with_its_pictures_and_report() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Corbel.ged");
    std::fs::write(&path, GEDCOM).unwrap();
    std::fs::write(dir.path().join("aubin.jpg"), jpeg()).unwrap();
    let library = Library::open(dir.path().join("library")).unwrap();
    let mut page = checked(&path, &localizer());
    let _ = page.update(Message::ChooseRoot(id(2)), &localizer());

    let outcome = imported(&mut page, &library);
    let tree = &outcome.imported.opened.tree;
    assert_eq!(tree.name(), "Corbel");
    assert_eq!(tree.root(), id(2));
    assert_eq!(tree.parents(id(2)).get(ParentSlot::First), Some(id(1)));
    assert!(tree.person(id(1)).unwrap().picture.is_some());
    assert_eq!(outcome.imported.pictures, 1);
    assert_eq!(outcome.left_out, 1);
    let warnings: Vec<_> = tree.import_warnings().collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].subject, ImportSubject::Picture(id(2)));
    assert_eq!(warnings[0].issue, ImportIssue::PictureNotImported);
    assert_eq!(warnings[0].original, "gone.jpg");

    let report = std::fs::read_to_string(&outcome.imported.report).unwrap();
    assert!(report.starts_with("GEDCOM import report\n"), "{report}");
    assert!(report.contains("File: Corbel.ged (GEDCOM 5.5.1)"));
    assert!(report.contains("Not imported: _ODD Thing"));
    let copy = outcome.imported.report.with_file_name("Corbel.ged");
    assert_eq!(std::fs::read_to_string(copy).unwrap(), GEDCOM);
}

#[test]
fn an_exported_archive_is_imported_with_its_name_and_pictures() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.jpg"), jpeg()).unwrap();
    let tree = FamilyTree::new(
        "Corbel of Brumeval",
        Person {
            first_names: vec!["Ilda".into()],
            picture: Some(PictureFile::new("a.jpg").unwrap()),
            ..Person::new(id(1))
        },
    );
    let path = dir.path().join("export.gdz");
    geneiced_gedcom::export(
        &tree,
        &geneiced_gedcom::ExportRequest {
            format: geneiced_gedcom::Format::Gedzip,
            destination: path.clone(),
            pictures_dir: dir.path().to_owned(),
            created: None,
        },
    )
    .unwrap();

    let library = Library::open(dir.path().join("library")).unwrap();
    let mut page = checked(&path, &localizer());
    assert_eq!(page.name(), "Corbel of Brumeval");
    let outcome = imported(&mut page, &library);
    let tree = &outcome.imported.opened.tree;
    assert_eq!(outcome.imported.pictures, 1);
    assert_eq!(tree.import_warning_count(), 0);
    assert_eq!(outcome.left_out, 0);
}

#[test]
fn files_that_are_not_gedcom_are_refused_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let l = localizer();
    let refused = |name: &str, content: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        errors::import(&l, &check(&path, Language::English).unwrap_err())
    };
    assert!(refused("notes.txt", "some notes").ends_with("is not a GEDCOM file"));
    assert!(refused("a.gdz", "PK\x03\x04 broken").ends_with("is not a GEDCOM file"));
    assert!(refused("old.ged", "0 HEAD\n1 GEDC\n2 VERS 4.0\n0 TRLR").contains("version 4.0"));
    assert_eq!(
        refused("empty.ged", "0 HEAD\n0 TRLR"),
        "the GEDCOM file has no person"
    );
    assert!(refused("notes.HEREDIS", "some notes").ends_with("is not a Heredis file"));
    let missing = check(&dir.path().join("missing.ged"), Language::English).unwrap_err();
    assert!(errors::import(&l, &missing).ends_with("missing.ged cannot be read"));
}
