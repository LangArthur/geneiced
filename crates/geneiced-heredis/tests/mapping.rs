//! Building trees from fictional Heredis files.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use geneiced_core::{
    Ceremony, Date, Event, EventKind, EventPlace, FamilyTree, ImportIssue, ImportSubject, Language,
    Membership, ParentSlot, PartialDate, PersonId, Sex,
};
use geneiced_heredis::report::{OtherLeftover, PersonLeftover};
use geneiced_heredis::{ImportedTree, PictureCandidate, ReportHeader, build_tree, reader, report};
use geneiced_i18n::Localizer;

/// The Valbrume family: Aubin (1) and Ilda (2), parents of Léon (3, the root
/// person) and Rose (4); Marc Fabre (5), a godfather and notary; Jeanne
/// Morel (6), Aubin's second partner; Paul Fabre (7), a priest; a godparent
/// whose name is not known (8).
const FAMILY: &str = r#"
INSERT INTO Informations VALUES ('Num1Sosa', '3');
INSERT INTO Notes VALUES (1, 'Born at home.'), (2, 'Weaver.'), (3, 'Contract at the notary.'),
    (4, 'Second union.'), (5, 'Small town.'), (6, 'Seen at the archives.'),
    (7, 'Full text of the act.');
INSERT INTO Noms VALUES (1, 'VALBRUME'), (2, 'CORBEL'), (3, 'FABRE'), (4, 'MOREL'),
    (5, 'CORBELLE');
INSERT INTO Subdivisions VALUES (1, 'Saint-Ours church');
INSERT INTO Repositories VALUES (1, 'County archives');

INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms, Surnom, Titre, Prefixe, XrefNote, Signature)
    VALUES (1, 109, 1, 'Aubin Léon', 'le Grand, Bibi', 'Seigneur de Brume', 'Maître', 2, 2);
INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (2, 102, 2, 'Ilda');
INSERT INTO Individus (CodeID, Sexe, XrefPere, XrefMere, XrefUnionParents, XrefNom, Prenoms)
    VALUES (3, 109, 1, 2, 10, 1, 'Léon');
INSERT INTO Individus (CodeID, Sexe, XrefPere, XrefMere, XrefUnionParents, XrefNom, Prenoms)
    VALUES (4, 102, 1, 2, 10, 1, 'Rose');
INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (5, 109, 3, 'Marc');
INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (6, 102, 4, 'Jeanne');
INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (7, 109, 3, 'Paul');
INSERT INTO Individus (CodeID, Sexe) VALUES (8, 63);
INSERT INTO AlternateNames (XrefIndividu, XrefNom, Type, Prenoms) VALUES (2, 1, 4, 'Ilda');
INSERT INTO AlternateNames (XrefIndividu, XrefNom, Type, Prenoms) VALUES (2, 5, 0, 'Hilda');

INSERT INTO Unions (CodeID, XrefEpoux, XrefEpouse, XrefNote) VALUES (10, 1, 2, 3);
INSERT INTO Unions (CodeID, XrefEpoux, XrefEpouse, TypeUnion, TypeUnionUCD, XrefNote)
    VALUES (11, 1, 6, 4, 'AUTRE UNION OFFICIELLE', 4);

INSERT INTO Lieux (CodeID, Ville, CodeLieu, Departement, Region, Pays, Latitude, Longitude, XrefNote)
    VALUES (100, 'Brumeval', '99001', 'Haute-Brume', 'Brumes', 'France', 45.5, 4.25, 5);
INSERT INTO Lieux (CodeID, Region) VALUES (101, 'Brumes');
INSERT INTO Lieux (CodeID, Ville) VALUES (102, 'Corbières-les-Bois');

INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed, TimeGed,
                        XrefLieu, XrefSubdivision, Cause, XrefNote)
    VALUES (201, 4, 'NAISSANCE', 3, '2 FEB 1850', '10:30', 100, 1, 'Act 12', 1);
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed)
    VALUES (202, 8, 'BAPTEME', 3, '3 FEB 1850');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed)
    VALUES (203, 12, 'DECES', 1, '(during the great frost)');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed)
    VALUES (204, 12, 'DECES', 1, '1890');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, Shared, DateGed,
                        XrefLieu)
    VALUES (205, 30, 'DOMICILE', 1, 1, 'FROM 1850 TO 1860', 101);
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed, Private,
                        RechercheActe)
    VALUES (206, 7, 'RECENSEMENT', 2, '@#DFRENCH R@ 18 BRUM 8', 1, 1);
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed)
    VALUES (207, 4, 'NAISSANCE', 999, '1800');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, DateGed)
    VALUES (208, 99, 'SERVICE CIVIQUE', 4, '1870/71');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefUnionProprio, DateGed, XrefLieu,
                        AgeLui, AgeElle)
    VALUES (209, 61, 'MARIAGE', 10, '14 NOV 1849', 100, '25', '22');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefUnionProprio, DateGed)
    VALUES (210, 68, 'MARIAGE RELIGIEUX', 10, '@#DJULIAN@ 3 NOV 1849');
INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefUnionProprio, DateGed)
    VALUES (211, 59, 'CONTRAT DE MARIAGE', 10, 'CAL 1849');

INSERT INTO LienIndividuEvenement (XrefEvenement, XrefIndividuOrig, TypeLienIndividu,
                                   Commentaire, Age)
    VALUES (201, 1, 101, 'his father', '30');
INSERT INTO LienIndividuEvenement (XrefEvenement, XrefIndividuOrig, TypeLienIndividu)
    VALUES (202, 5, 104), (202, 8, 104), (202, 7, 103), (211, 5, 108),
           (205, 1, 114), (205, 2, 114), (205, 3, 124);
INSERT INTO LienIndividuEvenement (XrefEvenement, XrefIndividuOrig, TypeLienIndividu, Titre)
    VALUES (205, 4, 107, 'Fille');
INSERT INTO LienIndividuIndividu (XrefIndividuOrig, XrefIndividuDest, TypeLienIndividu,
                                  Commentaire)
    VALUES (3, 5, 8, 'godfather');

INSERT INTO Sources (CodeID, Titre, Document, Cote, Archivage, Url, DateGED, XrefRepository,
                     XrefNote, XrefNoteTranscription)
    VALUES (1, 'Parish register', 'Births (1840 - 1860)', '3E 12', 'page 4',
            'https://archives.example/12', '1850', 1, 6, 7);
INSERT INTO Sources (CodeID, Titre) VALUES (2, 'Unused census');
INSERT INTO LiensSourceEvenement (XrefSource, XrefEvenement) VALUES (1, 201);

INSERT INTO Medias (CodeID, FilePath, FileName) VALUES
    (1, 'C:/Photos/aubin.jpg', 'aubin.jpg'), (2, 'C:/Photos/aubin-old.png', 'aubin-old.png'),
    (3, 'C:/Scans/birth.pdf', 'birth.pdf'), (4, 'C:/Photos/brumeval.jpg', 'brumeval.jpg'),
    (5, 'C:/Scans/register.jpg', 'register.jpg'), (6, 'C:/Photos/wedding.jpg', 'wedding.jpg'),
    (7, 'C:/Scans/ilda.pdf', 'ilda.pdf');
INSERT INTO MediasVignette VALUES (1, X'FFD8FFE0');
INSERT INTO LiensMediaIndividu (XrefMedia, XrefIndividu, MediaPrincipal, Ordre)
    VALUES (2, 1, 0, 0), (1, 1, 1, 1), (7, 2, 0, 0);
INSERT INTO LiensMediaEvenement (XrefMedia, XrefEvenement) VALUES (3, 201);
INSERT INTO LiensMediaLieu (XrefMedia, XrefLieu) VALUES (4, 100);
INSERT INTO LiensMediaSource (XrefMedia, XrefSource) VALUES (5, 1);
INSERT INTO LiensMediaUnion (XrefMedia, XrefUnion) VALUES (6, 10);
"#;

fn person(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn import(language: Language) -> ImportedTree {
    let dir = tempfile::tempdir().unwrap();
    let (path, connection) = common::heredis_file(dir.path(), "Valbrume.heredis").unwrap();
    connection.execute_batch(FAMILY).unwrap();
    drop(connection);
    let file = reader::read(&path).unwrap();
    build_tree(&file, " Valbrume family ", &Localizer::new(language)).unwrap()
}

/// The events of `person` of a custom type named `name`.
fn custom<'a>(tree: &'a FamilyTree, person: PersonId, name: &str) -> Vec<&'a Event> {
    tree.events_of(person)
        .into_iter()
        .filter(|event| match event.kind {
            EventKind::Custom(id) => tree.event_type(id).is_some_and(|t| t.name == name),
            _ => false,
        })
        .collect()
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

#[test]
fn persons_names_and_families() {
    let ImportedTree { tree, .. } = import(Language::English);
    assert_eq!(tree.name(), "Valbrume family");
    assert_eq!(tree.root(), person(3));
    assert_eq!(tree.person_count(), 8);

    let aubin = tree.person(person(1)).unwrap();
    assert_eq!(aubin.first_names, ["Aubin", "Léon"]);
    assert_eq!(aubin.last_name, "VALBRUME");
    assert_eq!(aubin.nicknames, ["le Grand", "Bibi"]);
    assert_eq!(aubin.title(), Some("Seigneur de Brume"));
    assert_eq!(aubin.notes, "Name prefix: Maître\nWeaver.");
    assert_eq!(aubin.sex, Sex::Male);
    let ilda = tree.person(person(2)).unwrap();
    assert_eq!(ilda.married_name.as_deref(), Some("VALBRUME"));
    assert_eq!(ilda.nicknames, ["Hilda CORBELLE"]);
    assert_eq!(tree.person(person(8)).unwrap().sex, Sex::Unknown);

    // Léon and Rose share one family, the father in the first slot.
    for child in [3, 4] {
        let parents = tree.parents(person(child));
        assert_eq!(parents.get(ParentSlot::First), Some(person(1)));
        assert_eq!(parents.get(ParentSlot::Second), Some(person(2)));
    }
    assert_eq!(tree.family_of(person(3)), tree.family_of(person(4)));

    // The second partner, the witnesses and the priest are outside persons.
    let membership = Membership::new(&tree);
    let outside: Vec<PersonId> = membership.outside_persons(&tree);
    assert_eq!(outside.len(), 4);
    for raw in [5, 6, 7, 8] {
        assert!(outside.contains(&person(raw)), "{raw}");
    }
}

#[test]
fn events_with_their_fields_roles_and_sources() {
    let ImportedTree { tree, .. } = import(Language::English);
    let birth = tree.unique_event(person(3), EventKind::Birth).unwrap();
    assert_eq!(birth.date, date("1850-02-02"));
    let Some(EventPlace::Record(place)) = birth.place else {
        panic!("no place");
    };
    assert_eq!(
        tree.place(place).unwrap().name,
        "Brumeval, Haute-Brume, France"
    );
    assert_eq!(
        birth.description,
        "Time: 10:30\nPrecise place: Saint-Ours church\nCause: Act 12\n\
         Declarant: Aubin Léon VALBRUME (his father, age 30)\n\nBorn at home."
    );
    assert_eq!(
        birth.source,
        "Parish register\nBirths (1840 - 1860)\nReference: 3E 12\nLocation in the archive: page 4\n\
         Repository: County archives\nDate: 1850\nhttps://archives.example/12\n\
         Seen at the archives.\nTranscription: Full text of the act."
    );
    assert_eq!(birth.associates, [person(1)]);

    let baptism = tree.unique_event(person(3), EventKind::Baptism).unwrap();
    assert_eq!(baptism.associates, [person(5), person(8), person(7)]);
    assert_eq!(
        baptism.description,
        "Godfather: Marc FABRE\nGodparent: Unknown\nOfficiant: Paul FABRE"
    );

    // The shared residence is part of the life of the household; the link
    // to its own person is dropped.
    let residence = custom(&tree, person(1), "Domicile");
    assert_eq!(residence.len(), 1);
    let residence = residence[0];
    assert_eq!(
        residence.participants.as_slice(),
        [person(1), person(2), person(3), person(4)]
    );
    assert!(residence.associates.is_empty());
    assert_eq!(residence.date, date("BET 1850 AND 1860"));
    assert_eq!(
        residence.description,
        "Child of the head of household: Léon VALBRUME\nFille: Rose VALBRUME"
    );
    let Some(EventPlace::Record(place)) = residence.place else {
        panic!("no place");
    };
    assert_eq!(tree.place(place).unwrap().name, "Brumes");

    let census = custom(&tree, person(2), "Recensement");
    assert_eq!(census[0].date, date("1799-11-09"));
    assert_eq!(
        census[0].description,
        "Record still to be found\nPrivate in Heredis"
    );
    let service = custom(&tree, person(4), "Service civique");
    assert_eq!(service[0].date, date("1871"));

    // A second death is a custom event of that name.
    let death = tree.unique_event(person(1), EventKind::Death).unwrap();
    assert_eq!(death.date, Date::Unknown);
    assert_eq!(custom(&tree, person(1), "Décès")[0].date, date("1890"));
}

#[test]
fn unions_marriages_and_their_events() {
    let ImportedTree { tree, .. } = import(Language::English);
    let marriages: Vec<&Event> = tree
        .events_of(person(1))
        .into_iter()
        .filter(|event| event.kind == EventKind::Marriage)
        .collect();
    assert_eq!(marriages.len(), 3);
    let civil = marriages
        .iter()
        .find(|event| event.ceremony == Some(Ceremony::Civil))
        .unwrap();
    assert_eq!(civil.participants.as_slice(), [person(1), person(2)]);
    assert_eq!(civil.date, date("1849-11-14"));
    // The union's note goes to its first marriage.
    assert_eq!(
        civil.description,
        "Husband’s age on the record: 25\nWife’s age on the record: 22\n\n\
         Contract at the notary."
    );
    let religious = marriages
        .iter()
        .find(|event| event.ceremony == Some(Ceremony::Religious))
        .unwrap();
    assert_eq!(religious.date, date("1849-11-15"));
    // The second union has no child and no marriage: an undated one.
    let second = marriages
        .iter()
        .find(|event| event.participants.contains(person(6)))
        .unwrap();
    assert_eq!(second.date, Date::Unknown);
    assert_eq!(second.ceremony, None);
    assert_eq!(
        second.description,
        "Union: Autre union officielle\n\nSecond union."
    );
    assert!(tree.partners(person(1)).contains(&person(6)));

    // A union event other than a marriage is shared by both partners.
    let contract = custom(&tree, person(2), "Contrat de mariage");
    assert_eq!(contract[0].participants.as_slice(), [person(1), person(2)]);
    assert_eq!(contract[0].associates, [person(5)]);
    assert_eq!(contract[0].description, "Notary: Marc FABRE");
    assert_eq!(contract[0].date, date("ABT 1849"));
}

#[test]
fn every_changed_date_gets_a_warning() {
    let ImportedTree { tree, .. } = import(Language::English);
    let mut issues: Vec<(ImportIssue, String)> = tree
        .import_warnings()
        .map(|warning| (warning.issue, warning.original.clone()))
        .collect();
    issues.sort_by_key(|(_, original)| original.clone());
    assert_eq!(
        issues,
        [
            (
                ImportIssue::DateNotUnderstood,
                "(during the great frost)".into()
            ),
            (ImportIssue::DateQualifierChanged, "1870/71".into()),
            (
                ImportIssue::RepublicanDateConverted,
                "@#DFRENCH R@ 18 BRUM 8".into()
            ),
            (
                ImportIssue::JulianDateConverted,
                "@#DJULIAN@ 3 NOV 1849".into()
            ),
            (ImportIssue::DateQualifierChanged, "CAL 1849".into()),
            (
                ImportIssue::DateQualifierChanged,
                "FROM 1850 TO 1860".into()
            ),
        ]
    );
    let death = tree.unique_event(person(1), EventKind::Death).unwrap();
    let warnings = tree.import_warnings_about(ImportSubject::EventDate(death.id));
    assert_eq!(warnings[0].issue, ImportIssue::DateNotUnderstood);
}

#[test]
fn pictures_and_leftovers() {
    let ImportedTree {
        tree,
        pictures,
        leftovers,
    } = import(Language::English);
    // The main picture of Aubin; Ilda has only a scan.
    assert_eq!(
        pictures,
        [PictureCandidate {
            person: person(1),
            path: "C:/Photos/aubin.jpg".into(),
            file_name: "aubin.jpg".into(),
            thumbnail: Some(vec![0xFF, 0xD8, 0xFF, 0xE0]),
        }]
    );
    let birth = tree.unique_event(person(3), EventKind::Birth).unwrap().id;
    let second_death = custom(&tree, person(1), "Décès")[0].id;
    assert_eq!(
        leftovers.persons[&person(1)],
        [
            PersonLeftover::Signature(2),
            PersonLeftover::SecondEvent {
                event: second_death
            },
            PersonLeftover::UnionMedia {
                partner: Some(person(2)),
                path: "C:/Photos/wedding.jpg".into(),
            },
            PersonLeftover::Media {
                path: "C:/Photos/aubin-old.png".into(),
            },
        ]
    );
    assert_eq!(
        leftovers.persons[&person(2)],
        [PersonLeftover::Media {
            path: "C:/Scans/ilda.pdf".into(),
        }]
    );
    assert_eq!(
        leftovers.persons[&person(3)],
        [
            PersonLeftover::EventMedia {
                event: birth,
                path: "C:/Scans/birth.pdf".into(),
            },
            PersonLeftover::Link {
                other: person(5),
                kind: 8,
                comment: "godfather".into(),
            },
        ]
    );
    assert!(!leftovers.root_not_found);
    for expected in [
        OtherLeftover::EventWithoutPerson {
            event: "Naissance".into(),
            date: "1800".into(),
        },
        OtherLeftover::PlaceMedia {
            name: "Brumeval, Haute-Brume, France".into(),
            path: "C:/Photos/brumeval.jpg".into(),
        },
        OtherLeftover::SourceMedia {
            title: "Parish register".into(),
            path: "C:/Scans/register.jpg".into(),
        },
        OtherLeftover::UnusedPlace {
            name: "Corbières-les-Bois".into(),
        },
        OtherLeftover::UnusedSource {
            title: "Unused census".into(),
        },
    ] {
        assert!(leftovers.other.contains(&expected), "{expected:?}");
    }
    assert_eq!(leftovers.other.len(), 5);
    // The place named after its region has nothing else to keep.
    assert_eq!(leftovers.places.len(), 1);
    assert_eq!(leftovers.places[0].region, "Brumes");
    assert_eq!(leftovers.places[0].coordinates, Some((45.5, 4.25)));
}

#[test]
fn the_report_lists_changes_and_leftovers() {
    let imported = import(Language::English);
    let header = ReportHeader {
        file_name: "Valbrume.heredis".into(),
        version: "HEREDIS_PC 20.2".into(),
        imported_on: Some(PartialDate::exact(2026, 11, 29).unwrap()),
    };
    let text = report(
        &Localizer::new(Language::English),
        &imported.tree,
        &imported.leftovers,
        &header,
    );
    for expected in [
        "Heredis import report\n=====================\n",
        "File: Valbrume.heredis (HEREDIS_PC 20.2)\n",
        "Tree: Valbrume family\n",
        "Imported on 29 November 2026\n",
        "8 persons, 11 events, 2 places, 6 import warnings.\n",
        "Values changed or not understood\n--------------------------------\n",
        "Aubin Léon VALBRUME\n  - The date of “Death” could not be read at import: (during the great frost)\n",
        "  - Link to Marc FABRE (Heredis link type 8): godfather\n",
        "  - Heredis signature code: 2\n",
        "Brumeval, Haute-Brume, France: region Brumes, code 99001",
        "note: Small town.",
        "- Place used by no event: Corbières-les-Bois\n",
        "- Source cited by no imported event: Unused census\n",
        "- “Naissance” of nobody in the file, not imported (1800)\n",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
    // Léon is named with his birth year.
    assert!(text.contains("Léon VALBRUME (1850 – ?)\n"), "{text}");
}

#[test]
fn texts_follow_the_language_but_types_stay_french() {
    let ImportedTree { tree, .. } = import(Language::French);
    let baptism = tree.unique_event(person(3), EventKind::Baptism).unwrap();
    assert_eq!(
        baptism.description,
        "Parrain : Marc FABRE\nParrain ou marraine : Inconnu\nOfficiant : Paul FABRE"
    );
    assert_eq!(custom(&tree, person(1), "Domicile").len(), 1);
    assert_eq!(
        tree.person(person(1)).unwrap().notes,
        "Préfixe du nom : Maître\nWeaver."
    );
}

#[test]
fn unusual_records_never_break_the_import() {
    let dir = tempfile::tempdir().unwrap();
    let (path, connection) = common::heredis_file(dir.path(), "Odd.heredis").unwrap();
    connection
        .execute_batch(
            r#"
            INSERT INTO Noms VALUES (1, 'ORME');
            INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (1, 109, 1, 'Ivo');
            INSERT INTO Individus (CodeID, Sexe, XrefNom, Prenoms) VALUES (2, 102, 1, 'Ada');
            INSERT INTO Unions (CodeID, XrefEpoux, XrefEpouse) VALUES (10, 1, 2);
            -- A residence listing Ada as a witness, then as sharing it.
            INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefIndividuProprio, Shared)
                VALUES (1, 30, 'DOMICILE', 1, 1);
            INSERT INTO LienIndividuEvenement (XrefEvenement, XrefIndividuOrig, TypeLienIndividu)
                VALUES (1, 2, 106), (1, 2, 114);
            -- A birth of a union would be about two persons.
            INSERT INTO Evenements (CodeID, EventType, TriTypeUCD, XrefUnionProprio, DateGed)
                VALUES (2, 4, 'NAISSANCE', 10, '1900');
            "#,
        )
        .unwrap();
    drop(connection);
    let file = reader::read(&path).unwrap();
    let ImportedTree {
        tree, leftovers, ..
    } = build_tree(&file, "Odd", &Localizer::new(Language::English)).unwrap();

    // No root person in the file: the first person is the root.
    assert_eq!(tree.root(), person(1));
    assert!(leftovers.root_not_found);
    let residence = custom(&tree, person(1), "Domicile")[0];
    assert_eq!(residence.participants.as_slice(), [person(1), person(2)]);
    assert!(residence.associates.is_empty());
    assert_eq!(residence.description, "Witness: Ada ORME");
    let birth = custom(&tree, person(2), "Naissance")[0];
    assert_eq!(birth.participants.as_slice(), [person(1), person(2)]);
    assert_eq!(birth.date, date("1900"));

    let (empty, connection) = common::heredis_file(dir.path(), "Empty.heredis").unwrap();
    drop(connection);
    let file = reader::read(&empty).unwrap();
    assert!(matches!(
        build_tree(&file, "Empty", &Localizer::new(Language::English)),
        Err(geneiced_heredis::HeredisError::NoPerson)
    ));
}
