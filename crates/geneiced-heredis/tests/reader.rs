//! Reading fictional Heredis files.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use geneiced_heredis::HeredisError;
use geneiced_heredis::reader::{
    AlternateName, Citation, EventLink, MediaLink, MediaOwner, Owner, PersonLink, check, read,
};

#[test]
fn files_of_another_kind_or_version_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("notes.heredis");
    std::fs::write(&text, "not a database at all, just some text").unwrap();
    assert!(matches!(read(&text), Err(HeredisError::NotHeredis(_))));

    let other = dir.path().join("other.heredis");
    rusqlite::Connection::open(&other)
        .unwrap()
        .execute_batch("CREATE TABLE Something (Id INTEGER);")
        .unwrap();
    assert!(matches!(check(&other), Err(HeredisError::NotHeredis(_))));

    let (newer, connection) = common::heredis_file(dir.path(), "newer.heredis").unwrap();
    connection
        .execute(
            "UPDATE Informations SET Value = '2703' WHERE Key = 'DatabaseVersion'",
            [],
        )
        .unwrap();
    drop(connection);
    match read(&newer) {
        Err(HeredisError::UnsupportedVersion { found, supported }) => {
            assert_eq!(found, "2703");
            assert_eq!(supported, "713");
        }
        other => panic!("unexpected {other:?}"),
    }

    let missing = dir.path().join("missing.heredis");
    assert!(matches!(read(&missing), Err(HeredisError::Open(..))));
}

#[test]
fn every_record_is_read_with_its_references_resolved() {
    let dir = tempfile::tempdir().unwrap();
    let (path, connection) = common::heredis_file(dir.path(), "Valbrume.heredis").unwrap();
    connection
        .execute_batch(
            r#"
            INSERT INTO Informations VALUES ('Num1Sosa', ' 3 ');
            INSERT INTO Notes VALUES (1, 'Weaver in the lower town.'), (2, 'Read in 1990.'),
                (3, 'Full text of the act.'), (4, 'Seen at the archives.');
            INSERT INTO Noms VALUES (1, 'VALBRUME'), (2, 'CORBEL');
            INSERT INTO Subdivisions VALUES (1, 'Saint-Ours church');
            INSERT INTO Repositories VALUES (1, 'County archives');
            INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms, Surnom, Titre, Profession,
                                   XrefNote, SansPosterite, Signature)
                VALUES (1, 109, 1, 'Aubin Léon', 'le Grand, Bibi', 'Seigneur de Brume',
                        'Weaver', 1, 1, 2);
            INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (2, 102, 2, 'Ilda');
            INSERT INTO Individus (CodeID, Sexe, XrefPere, XrefMere, XrefUnionParents, XrefNom,
                                   Prenoms)
                VALUES (3, 63, 1, 2, 1, 1, '');
            INSERT INTO AlternateNames (XrefIndividu, XrefNom, Type, Prenoms)
                VALUES (2, 1, 4, 'Ilda');
            INSERT INTO AlternateNames (XrefIndividu, XrefNom, Type) VALUES (NULL, 1, 0);
            INSERT INTO Unions (CodeID, XrefEpoux, XrefEpouse, XrefNote) VALUES (1, 1, 2, 2);
            INSERT INTO Lieux (CodeID, Ville, CodeLieu, Departement, Pays, Latitude, Longitude)
                VALUES (1, 'Brumeval', '99001', 'Haute-Brume', 'France', 45.5, 4.25);
            INSERT INTO Lieux (CodeID, Ville) VALUES (2, 'Corbières-les-Bois');
            INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed,
                                    TimeGed, XrefLieu, XrefSubdivision, Cause, AgeSurActe,
                                    XrefNote, RechercheActe)
                VALUES (1, 8, 'BAPTEME', 3, '2 FEB 1850', '10:30', 1, 1, 'Act 12', '1', 3, 1);
            INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefUnionProprio, DateGed,
                                    AgeLui, AgeElle)
                VALUES (2, 61, 'MARIAGE', 1, 'ABT 1849', '25', '22');
            INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, Shared,
                                    Titre, XrefLieu)
                VALUES (3, 30, 'DOMICILE', 1, 1, 'Rue Haute', 2);
            INSERT INTO LienIndividuEvenement (XrefEvenement, XrefIndividuOrig, TypeLienIndividu,
                                               Commentaire, Age)
                VALUES (1, 1, 104, 'his father', '30');
            INSERT INTO LienIndividuEvenement (XrefEvenement, XrefIndividuOrig, TypeLienIndividu,
                                               Titre)
                VALUES (3, 2, 107, 'Épouse');
            INSERT INTO LienIndividuIndividu (XrefIndividuOrig, XrefIndividuDest,
                                              TypeLienIndividu, Commentaire)
                VALUES (3, 2, 8, 'godmother');
            INSERT INTO Sources (CodeID, Titre, Document, Cote, Archivage, Url, DateGED,
                                 XrefRepository, XrefNote, XrefNoteTranscription)
                VALUES (1, 'Parish register', 'Baptisms (1840 - 1860)', '3E 12', 'page 4',
                        'https://archives.example/12', '1850', 1, 4, 3);
            INSERT INTO LiensSourceEvenement (XrefSource, XrefEvenement) VALUES (1, 1);
            INSERT INTO Medias (CodeID, FilePath, FileName, XrefNote)
                VALUES (1, 'C:/Photos/aubin.jpg', 'aubin.jpg', 4), (2, 'D:/Scans/act.pdf', 'act.pdf', NULL);
            INSERT INTO MediasVignette VALUES (1, X'FFD8FFE0');
            INSERT INTO LiensMediaIndividu (XrefMedia, XrefIndividu, MediaPrincipal, Ordre)
                VALUES (1, 1, 1, 0);
            INSERT INTO LiensMediaEvenement (XrefMedia, XrefEvenement) VALUES (2, 1);
            INSERT INTO LiensMediaUnion (XrefMedia, XrefUnion) VALUES (1, 1);
            INSERT INTO LiensMediaSource (XrefMedia, XrefSource) VALUES (2, 1);
            INSERT INTO LiensMediaLieu (XrefMedia, XrefLieu, Ordre) VALUES (1, 2, 3);
            "#,
        )
        .unwrap();
    drop(connection);
    let before = std::fs::read(&path).unwrap();

    let file = read(&path).unwrap();
    assert_eq!(file.version_text, "HEREDIS_PC 20.2");
    assert_eq!(file.root, Some(3));

    let aubin = &file.individuals[0];
    assert_eq!(aubin.code, 1);
    assert_eq!(aubin.sex, 109);
    assert_eq!(aubin.last_name, "VALBRUME");
    assert_eq!(aubin.first_names, "Aubin Léon");
    assert_eq!(aubin.nicknames, "le Grand, Bibi");
    assert_eq!(aubin.title, "Seigneur de Brume");
    assert_eq!(aubin.profession, "Weaver");
    assert_eq!(aubin.note, "Weaver in the lower town.");
    assert!(aubin.flags.no_descendants);
    assert_eq!(aubin.flags.signature, 2);
    let child = &file.individuals[2];
    assert_eq!(
        (child.father, child.mother, child.parents_union),
        (Some(1), Some(2), Some(1))
    );
    assert_eq!(child.note, "");

    // Alternate names without a person are left out.
    assert_eq!(
        file.alternate_names,
        [AlternateName {
            person: 2,
            kind: 4,
            last_name: "VALBRUME".into(),
            first_names: "Ilda".into(),
            nickname: String::new(),
        }]
    );
    assert_eq!(file.unions[0].kind_name, "MARIAGE");
    assert_eq!(file.unions[0].note, "Read in 1990.");

    let baptism = &file.events[0];
    assert_eq!(baptism.owner, Owner::Person(3));
    assert_eq!(baptism.kind_name, "BAPTEME");
    assert_eq!(baptism.date, "2 FEB 1850");
    assert_eq!(baptism.time, "10:30");
    assert_eq!(baptism.place, Some(1));
    assert_eq!(baptism.subdivision, "Saint-Ours church");
    assert_eq!(baptism.cause, "Act 12");
    assert_eq!(baptism.note, "Full text of the act.");
    assert!(baptism.to_search);
    let marriage = &file.events[1];
    assert_eq!(marriage.owner, Owner::Union(1));
    assert_eq!(
        (marriage.husband_age.as_str(), marriage.wife_age.as_str()),
        ("25", "22")
    );
    assert!(file.events[2].shared);
    assert_eq!(file.events[2].title, "Rue Haute");

    assert_eq!(
        file.event_links,
        [
            EventLink {
                event: 1,
                person: 1,
                role: 104,
                comment: "his father".into(),
                age: "30".into(),
                title: String::new(),
            },
            EventLink {
                event: 3,
                person: 2,
                role: 107,
                comment: String::new(),
                age: String::new(),
                title: "Épouse".into(),
            },
        ]
    );
    assert_eq!(
        file.person_links,
        [PersonLink {
            from: 3,
            to: 2,
            kind: 8,
            comment: "godmother".into(),
        }]
    );

    let brumeval = &file.places[0];
    assert_eq!(brumeval.city, "Brumeval");
    assert_eq!(brumeval.place_code, "99001");
    assert_eq!(brumeval.department, "Haute-Brume");
    assert_eq!(
        (brumeval.latitude, brumeval.longitude),
        (Some(45.5), Some(4.25))
    );
    // Heredis' value for an unknown coordinate.
    assert_eq!(file.places[1].latitude, None);

    let register = &file.sources[0];
    assert_eq!(register.reference, "3E 12");
    assert_eq!(register.archive, "page 4");
    assert_eq!(register.repository, "County archives");
    assert_eq!(register.note, "Seen at the archives.");
    assert_eq!(register.transcription, "Full text of the act.");
    assert_eq!(
        file.citations,
        [Citation {
            event: 1,
            source: 1,
            text: String::new(),
        }]
    );

    assert_eq!(
        file.media[0].thumbnail.as_deref(),
        Some(&[0xFF, 0xD8, 0xFF, 0xE0][..])
    );
    assert_eq!(file.media[0].note, "Seen at the archives.");
    assert_eq!(file.media[1].thumbnail, None);
    assert_eq!(
        file.media_links,
        [
            MediaLink {
                media: 1,
                owner: MediaOwner::Person(1),
                main: true,
                order: 0,
            },
            MediaLink {
                media: 2,
                owner: MediaOwner::Event(1),
                main: false,
                order: 0,
            },
            MediaLink {
                media: 1,
                owner: MediaOwner::Union(1),
                main: false,
                order: 0,
            },
            MediaLink {
                media: 2,
                owner: MediaOwner::Source(1),
                main: false,
                order: 0,
            },
            MediaLink {
                media: 1,
                owner: MediaOwner::Place(2),
                main: false,
                order: 3,
            },
        ]
    );

    // The file is read, never written.
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Valbrume.heredis"]);
}
