//! Fictional trees and a structural check of data streams, for tests.

use std::collections::HashSet;

use geneiced_core::{
    Ceremony, CustomEventType, Date, Event, EventId, EventKind, EventPlace, EventTypeId,
    FamilyTree, ParentSlot, PartialDate, Participants, Person, PersonId, PictureFile, Place,
    PlaceId, Sex, TreeParts,
};

pub(crate) fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

pub(crate) fn person(raw: i64, first: &str, last: &str, sex: Sex) -> Person {
    Person {
        first_names: first.split_whitespace().map(str::to_owned).collect(),
        last_name: last.to_owned(),
        sex,
        ..Person::new(id(raw))
    }
}

pub(crate) fn event(raw: i64, kind: EventKind, participants: Participants) -> Event {
    Event::new(EventId::from_raw(raw), kind, participants)
}

pub(crate) fn year(year: i32) -> PartialDate {
    PartialDate::year_only(year).expect("a valid year")
}

/// Jean Pierre Martin (the root person), his parents Louis Martin and Marie
/// Dupont, and Louis's father, whose names are unknown, present at the
/// marriage and at the baptism.
pub(crate) fn sample_tree() -> FamilyTree {
    let root = Person {
        nicknames: vec!["Pierrot".into()],
        professions: vec!["Baker".into()],
        notes: "Line one\nLine two".into(),
        alive: true,
        picture: Some(PictureFile::new("a.png").expect("a valid file name")),
        ..person(1, "Jean Pierre", "Martin", Sex::Male)
    };
    let mother = Person {
        married_name: Some("Martin".into()),
        noble_title: Some("Dame de Brumeval".into()),
        ..person(3, "Marie", "Dupont", Sex::Female)
    };
    let service = EventTypeId::from_raw(1);

    let birth = Event {
        date: Date::exact(1950, 3, 14).expect("a valid date"),
        place: Some(EventPlace::Record(PlaceId::from_raw(1))),
        source: "Civil register".into(),
        ..event(1, EventKind::Birth, Participants::single(id(1)))
    };
    let marriage = Event {
        date: Date::Qualified(geneiced_core::Qualifier::About, year(1945)),
        source: "Civil register".into(),
        ceremony: Some(Ceremony::Civil),
        associates: vec![id(4)],
        ..event(2, EventKind::Marriage, Participants::couple(id(3), id(2)))
    };
    let military = Event {
        place: Some(EventPlace::FreeText("at sea".into())),
        description: "@sea".into(),
        ..event(3, EventKind::Custom(service), Participants::single(id(2)))
    };
    let death = Event {
        source: "Parish book".into(),
        ..event(4, EventKind::Death, Participants::single(id(3)))
    };
    let first_marriage = Event {
        date: Date::Qualified(geneiced_core::Qualifier::Before, year(1940)),
        ceremony: Some(Ceremony::Religious),
        ..event(5, EventKind::Marriage, Participants::single(id(2)))
    };
    let baptism = Event {
        associates: vec![id(4), id(3)],
        ..event(6, EventKind::Baptism, Participants::single(id(1)))
    };

    let mut parts = TreeParts {
        name: "Martin family".into(),
        root: Some(id(1)),
        persons: vec![
            root,
            person(2, "Louis", "Martin", Sex::Male),
            mother,
            Person::new(id(4)),
        ],
        events: vec![birth, marriage, military, death, first_marriage, baptism],
        places: vec![Place {
            id: PlaceId::from_raw(1),
            name: "Lyon, Rhône, France".into(),
        }],
        event_types: vec![CustomEventType {
            id: service,
            name: "Military service".into(),
        }],
        ..TreeParts::default()
    };
    parts.set_parent_links([
        (id(1), ParentSlot::First, id(2)),
        (id(1), ParentSlot::Second, id(3)),
        (id(2), ParentSlot::First, id(4)),
    ]);
    FamilyTree::from_parts(parts).expect("a valid tree")
}

/// Checks the structure of a data stream: a byte-order mark, CRLF line
/// endings, `HEAD` first and `TRLR` last, levels going down one at a time,
/// unique record identifiers, pointers to existing records, no structure
/// without payload nor substructure, and the `FAMC`/`FAMS` links matching
/// the families. Returns the number of records of each kind
/// (individuals, families, sources, multimedia).
pub(crate) fn check_structure(stream: &str) -> [usize; 4] {
    let body = stream.strip_prefix('\u{FEFF}').expect("a byte-order mark");
    let body = body.strip_suffix("\r\n").expect("a final line terminator");
    let lines: Vec<(usize, Option<&str>, &str, &str)> = body
        .split("\r\n")
        .map(|line| {
            assert!(!line.contains(['\r', '\n']), "line break in {line:?}");
            let (level, rest) = line.split_once(' ').expect("a level and a tag");
            let level: usize = level.parse().expect("a numeric level");
            let (xref, rest) = match rest.strip_prefix('@') {
                Some(rest) => {
                    let (xref, rest) = rest.split_once("@ ").expect("a record identifier");
                    (Some(xref), rest)
                }
                None => (None, rest),
            };
            let (tag, payload) = rest.split_once(' ').unwrap_or((rest, ""));
            assert!(!tag.is_empty() && tag.bytes().all(|b| b.is_ascii_uppercase()));
            (level, xref, tag, payload)
        })
        .collect();

    assert_eq!(lines.first().map(|line| line.2), Some("HEAD"));
    assert_eq!(lines.last().map(|line| (line.0, line.2)), Some((0, "TRLR")));

    let mut defined = HashSet::new();
    let mut counts = [0; 4];
    let mut links = HashSet::new();
    let mut family_members = HashSet::new();
    let mut record = "";
    let mut record_tag = "";
    for (index, (level, xref, tag, payload)) in lines.iter().enumerate() {
        let next_level = lines.get(index + 1).map_or(0, |line| line.0);
        assert!(next_level <= level + 1, "level jump after line {index}");
        if *tag != "TRLR" && *tag != "CONT" {
            assert!(
                !payload.is_empty() || next_level == level + 1,
                "empty {tag} at line {index}"
            );
        }
        if *level == 0 {
            if let Some(xref) = xref {
                assert!(defined.insert(*xref), "{xref} defined twice");
                let kind = match *tag {
                    "INDI" => 0,
                    "FAM" => 1,
                    "SOUR" => 2,
                    "OBJE" => 3,
                    other => panic!("unexpected record {other}"),
                };
                counts[kind] += 1;
                record = xref;
            }
            record_tag = tag;
        }
        if let Some(target) = payload.strip_prefix('@').and_then(|p| p.strip_suffix('@'))
            && !target.starts_with('@')
        {
            match (record_tag, *tag) {
                ("INDI", "FAMC" | "FAMS") => {
                    links.insert((record.to_owned(), *tag, target.to_owned()));
                }
                ("FAM", "HUSB" | "WIFE") => {
                    family_members.insert((target.to_owned(), "FAMS", record.to_owned()));
                }
                ("FAM", "CHIL") => {
                    family_members.insert((target.to_owned(), "FAMC", record.to_owned()));
                }
                _ => {}
            }
        }
    }
    for line in &lines {
        if let Some(target) = line.3.strip_prefix('@').and_then(|p| p.strip_suffix('@'))
            && !target.starts_with('@')
        {
            assert!(defined.contains(target), "pointer to missing {target}");
        }
    }
    assert_eq!(links, family_members, "FAMC/FAMS do not match the families");
    counts
}
