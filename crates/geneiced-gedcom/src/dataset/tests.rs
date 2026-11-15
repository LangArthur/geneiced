use geneiced_core::generator::{GeneratorConfig, generate};
use geneiced_core::{
    CustomEventType, Date, EventTypeId, FamilyTree, ParentSlot, Participants, Qualifier, TreeParts,
};

use super::*;
use crate::testing::{check_structure, event, id, person, sample_tree, year};

fn created() -> Option<Timestamp> {
    // 2026-11-15 14:03:09 UTC.
    Timestamp::from_unix_seconds(1_794_751_389)
}

/// The stream without its byte-order mark, with `\n` line endings.
fn readable(stream: &str) -> String {
    stream.trim_start_matches('\u{FEFF}').replace("\r\n", "\n")
}

#[test]
fn a_tree_is_written_whole() {
    let tree = sample_tree();
    let stream = write(&Plan::new(&tree), created(), &[]);
    let expected = format!(
        "\
0 HEAD
1 GEDC
2 VERS 7.0
1 SOUR GENEICED
2 VERS {version}
2 NAME Geneiced
1 DATE 15 NOV 2026
2 TIME 14:03:09Z
1 NOTE Martin family
0 @I1@ INDI
1 NAME Jean Pierre /Martin/
2 GIVN Jean Pierre
2 SURN Martin
2 NICK Pierrot
1 SEX M
1 OCCU Baker
1 BIRT
2 DATE 14 MAR 1950
2 PLAC Lyon, Rhône, France
2 SOUR @S1@
1 BAPM Y
1 FAMC @F1@
1 NOTE Line one
2 CONT Line two
0 @I2@ INDI
1 NAME Louis /Martin/
2 GIVN Louis
2 SURN Martin
1 SEX M
1 EVEN
2 TYPE Military service
2 PLAC at sea
2 NOTE @@sea
1 FAMC @F2@
1 FAMS @F1@
1 FAMS @F3@
0 @I3@ INDI
1 NAME Marie /Dupont/
2 GIVN Marie
2 SURN Dupont
1 NAME Marie /Martin/
2 TYPE MARRIED
2 GIVN Marie
2 SURN Martin
1 SEX F
1 TITL Dame de Brumeval
1 DEAT Y
2 SOUR @S2@
1 FAMS @F1@
0 @I4@ INDI
1 SEX U
1 FAMS @F2@
0 @F1@ FAM
1 HUSB @I2@
1 WIFE @I3@
1 CHIL @I1@
1 MARR
2 DATE ABT 1945
2 SOUR @S1@
0 @F2@ FAM
1 HUSB @I4@
1 CHIL @I2@
0 @F3@ FAM
1 HUSB @I2@
1 MARR
2 DATE BEF 1940
0 @S1@ SOUR
1 TITL Civil register
0 @S2@ SOUR
1 TITL Parish book
0 TRLR
",
        version = env!("CARGO_PKG_VERSION")
    );
    assert_eq!(readable(&stream), expected);
    assert_eq!(check_structure(&stream), [4, 3, 2, 0]);
}

#[test]
fn pictures_are_written_only_when_archived() {
    let tree = sample_tree();
    let plan = Plan::new(&tree);
    let pictures = plan.pictures();
    assert_eq!(pictures.len(), 1);

    let stream = readable(&write(&plan, None, &pictures));
    assert!(stream.contains("2 CONT Line two\n1 OBJE @O1@\n0 @I2@ INDI\n"));
    assert!(stream.contains("\n0 @O1@ OBJE\n1 FILE media/a.png\n2 FORM image/png\n0 @S1@ SOUR\n"));
    assert!(!stream.contains("1 DATE"), "no creation date was given");

    let without = readable(&write(&plan, None, &[]));
    assert!(!without.contains("OBJE"));
}

#[test]
fn names_cover_unknown_parts_and_slashes() {
    assert_eq!(personal_name("Jeanne", "Martin"), "Jeanne /Martin/");
    assert_eq!(personal_name("Jeanne", ""), "Jeanne //");
    assert_eq!(personal_name("", "Martin"), "/Martin/");
    assert_eq!(personal_name("", ""), "//");
    assert_eq!(personal_name("A/B", "C/D"), "A\u{2215}B /C\u{2215}D/");

    let root = Person {
        nicknames: vec!["Nono".into()],
        married_name: Some("Le/Gall".into()),
        ..Person::new(id(1))
    };
    let tree = FamilyTree::new("Names", root);
    let stream = readable(&write(&Plan::new(&tree), None, &[]));
    assert!(stream.contains(
        "0 @I1@ INDI\n1 NAME //\n2 NICK Nono\n1 NAME /Le\u{2215}Gall/\n2 TYPE MARRIED\n2 SURN Le/Gall\n1 SEX U\n"
    ));
}

/// Two siblings (persons 2 and 3) are both parents of the root person: their
/// own parents form one family, whatever the slots, with the elder child
/// first. A shared custom event of two persons without a child together
/// gets a family of its own, the male partner as `HUSB`.
#[test]
fn families_follow_parents_and_shared_events() {
    let custom = EventTypeId::from_raw(1);
    let born = |raw, person, y| Event {
        date: Date::On(year(y)),
        ..event(raw, EventKind::Birth, Participants::Single(id(person)))
    };
    let tree = FamilyTree::from_parts(TreeParts {
        name: "Collapse".into(),
        root: Some(id(1)),
        persons: vec![
            person(1, "Root", "A", Sex::Unknown),
            person(2, "Elder", "A", Sex::Male),
            person(3, "Younger", "A", Sex::Female),
            person(4, "Father", "A", Sex::Male),
            person(5, "Mother", "B", Sex::Female),
            person(6, "Friend", "C", Sex::Male),
        ],
        parent_links: vec![
            (id(1), ParentSlot::First, id(2)),
            (id(1), ParentSlot::Second, id(3)),
            (id(2), ParentSlot::First, id(4)),
            (id(2), ParentSlot::Second, id(5)),
            (id(3), ParentSlot::First, id(5)),
            (id(3), ParentSlot::Second, id(4)),
            (id(4), ParentSlot::First, id(6)),
        ],
        events: vec![
            born(1, 2, 1902),
            born(2, 3, 1900),
            Event {
                date: Date::Qualified(Qualifier::After, year(1950)),
                ..event(
                    3,
                    EventKind::Custom(custom),
                    Participants::Couple(id(5), id(6)),
                )
            },
        ],
        places: Vec::new(),
        event_types: vec![CustomEventType {
            id: custom,
            name: "Business".into(),
        }],
        distinct_pairs: Vec::new(),
    })
    .expect("a valid tree");

    let stream = write(&Plan::new(&tree), None, &[]);
    assert_eq!(check_structure(&stream), [6, 4, 0, 0]);
    let stream = readable(&stream);
    assert!(stream.contains("0 @F2@ FAM\n1 HUSB @I4@\n1 WIFE @I5@\n1 CHIL @I3@\n1 CHIL @I2@\n"));
    assert!(stream.contains(
        "0 @F4@ FAM\n1 HUSB @I6@\n1 WIFE @I5@\n1 EVEN\n2 TYPE Business\n2 DATE AFT 1950\n"
    ));
}

#[test]
fn large_generated_trees_are_well_formed() {
    let tree = generate(GeneratorConfig {
        generations: 10,
        parent_probability: 85,
        seed: 7,
    })
    .expect("a generated tree");
    let plan = Plan::new(&tree);
    let pictures = plan.pictures();
    let stream = write(&plan, created(), &pictures);
    let [persons, families, sources, multimedia] = check_structure(&stream);
    assert_eq!(persons, tree.person_count());
    assert_eq!(families, plan.families.len());
    assert_eq!(sources, plan.source_count());
    assert_eq!(multimedia, pictures.len());
}
