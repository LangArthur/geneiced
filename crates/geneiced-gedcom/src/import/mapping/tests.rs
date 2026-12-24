use std::path::{Path, PathBuf};

use geneiced_core::settings::Language;
use geneiced_core::{Ceremony, ParentSlot, Qualifier};
use geneiced_import::ReportHeader;

use super::*;
use crate::import::report::report;
use crate::testing::sample_tree;
use crate::{ExportRequest, Format, Timestamp, export};

fn read(records: &str) -> GedcomFile {
    versioned("7.0", records)
}

fn versioned(version: &str, records: &str) -> GedcomFile {
    let text = format!(
        "0 HEAD\n1 GEDC\n2 VERS {version}\n1 CHAR UTF-8\n1 DATE 5 MAY 2020\n{records}\n0 TRLR"
    );
    GedcomFile::from_text(Path::new("corbel.ged"), &text).unwrap()
}

fn build(file: &GedcomFile) -> ImportedTree {
    build_tree(file, " Corbel ", None, &Localizer::new(Language::English)).unwrap()
}

fn import(records: &str) -> ImportedTree {
    build(&read(records))
}

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn events_of(tree: &FamilyTree) -> Vec<&Event> {
    let mut events: Vec<&Event> = tree.events().collect();
    events.sort_by_key(|event| event.id);
    events
}

/// The name, date, description, participants and associates of an event.
type EventTexts = (String, String, String, Vec<i64>, Vec<i64>);

fn events(imported: &ImportedTree) -> Vec<EventTexts> {
    let l = Localizer::new(Language::English);
    let raw = |persons: &[PersonId]| persons.iter().map(|person| person.raw()).collect();
    events_of(&imported.tree)
        .into_iter()
        .map(|event| {
            (
                geneiced_import::report::event_name(&l, &imported.tree, event.id),
                l.date(&event.date),
                event.description.clone(),
                raw(event.participants.as_slice()),
                raw(&event.associates),
            )
        })
        .collect()
}

fn names(imported: &ImportedTree) -> Vec<String> {
    events(imported).into_iter().map(|event| event.0).collect()
}

fn notes(imported: &ImportedTree, person: i64) -> &str {
    &imported.tree.person(id(person)).unwrap().notes
}

/// The leftovers of a person, as the report describes them.
fn report_of(imported: &ImportedTree) -> String {
    report(
        &Localizer::new(Language::English),
        &imported.tree,
        &imported.leftovers,
        &ReportHeader {
            file_name: "corbel.ged".into(),
            version: "GEDCOM 7.0".into(),
            imported_on: None,
        },
    )
}

#[track_caller]
fn assert_reported(imported: &ImportedTree, text: &str) {
    let report = report_of(imported);
    assert!(report.contains(text), "{text:?} is not in:\n{report}");
}

#[test]
fn persons_get_their_names_sex_and_title() {
    let imported = import(
        "0 @A@ INDI
1 NAME Ilda Rose /Corbel/
2 NICK Lili
2 NPFX Dr
1 NAME Ilda /Tavernay/
2 TYPE MARRIED
1 NAME La Rosette
2 TYPE AKA
1 SEX F
1 TITL Dame de Brumeval
1 OCCU Baker, Miller",
    );
    let person = imported.tree.person(id(1)).unwrap();
    assert_eq!(imported.tree.name(), "Corbel");
    assert_eq!(person.first_names, ["Ilda", "Rose"]);
    assert_eq!(person.last_name, "Corbel");
    assert_eq!(person.nicknames, ["Lili", "La Rosette"]);
    assert_eq!(person.married_name.as_deref(), Some("Tavernay"));
    assert_eq!(person.sex, Sex::Female);
    assert_eq!(person.noble_title.as_deref(), Some("Dame de Brumeval"));
    assert_eq!(person.professions.len(), 2);
    assert_eq!(person.notes, "Name prefix: Dr");
    assert!(!person.alive);
    assert!(imported.leftovers.is_empty(), "{:?}", imported.leftovers);
    assert_eq!(imported.tree.event_types().count(), 0);
}

#[test]
fn the_root_person_is_the_first_unless_another_is_chosen() {
    let file = read("0 @A@ INDI\n1 NAME Aubin //\n0 @B@ INDI\n1 NAME Ilda //");
    let l = Localizer::new(Language::English);
    let root = |chosen| build_tree(&file, "a", chosen, &l).unwrap().tree.root();
    assert_eq!(root(None), id(1));
    assert_eq!(root(Some(id(2))), id(2));
    assert_eq!(root(Some(id(9))), id(1));
}

#[test]
fn a_file_without_persons_cannot_be_imported() {
    let l = Localizer::new(Language::English);
    assert!(matches!(
        build_tree(&read("0 @N@ SNOTE Nobody"), "a", None, &l),
        Err(GedcomError::NoPerson)
    ));
}

#[test]
fn events_get_their_date_place_source_and_description() {
    let imported = import(
        "0 @A@ INDI
1 NAME Aubin /Corbel/
1 BIRT
2 DATE 3 MAR 1850
3 PHRASE The day of the fair
3 TIME 05:30
2 PLAC Brumeval, , Rhône
3 MAP
4 LATI N45.1
4 LONG E4.2
2 CAUS None
2 NOTE Born at the mill
2 SOUR @S@
3 PAGE 12
1 DEAT Y
2 AGNC Town hall
2 _ODD Thing
0 @S@ SOUR
1 TITL Parish book
1 AUTH Abbot
1 REPO @R@
2 CALN 4E12
0 @R@ REPO
1 NAME Archives of Brumeval",
    );
    let birth = imported.tree.unique_event(id(1), EventKind::Birth).unwrap();
    assert_eq!(birth.date, Date::exact(1850, 3, 3).unwrap());
    let Some(EventPlace::Record(place)) = birth.place else {
        panic!("{:?}", birth.place);
    };
    assert_eq!(imported.tree.place(place).unwrap().name, "Brumeval, Rhône");
    assert_eq!(
        birth.description,
        "Date as written: The day of the fair\nTime: 05:30\nCause: None\n\nBorn at the mill"
    );
    assert_eq!(
        birth.source,
        "Parish book\nAuthor: Abbot\nRepository: Archives of Brumeval\nReference: 4E12\nPage: 12"
    );
    let death = imported.tree.unique_event(id(1), EventKind::Death).unwrap();
    assert_eq!(death.description, "Agency: Town hall");
    assert_eq!(imported.tree.import_warning_count(), 0);
    assert_eq!(imported.leftovers.len(), 2, "{:?}", imported.leftovers);
    assert_reported(&imported, "Detail of “Death” not imported: _ODD Thing");
    assert_reported(&imported, "Brumeval, Rhône: coordinates N45.1, E4.2");
}

#[test]
fn dates_that_are_not_understood_get_a_warning() {
    let imported = import(
        "0 @A@ INDI
1 BIRT
2 DATE the year of the flood
1 BAPM
2 DATE
3 PHRASE At Easter",
    );
    let mut originals: Vec<&str> = imported
        .tree
        .import_warnings()
        .map(|warning| warning.original.as_str())
        .collect();
    originals.sort_unstable();
    assert_eq!(originals, ["At Easter", "the year of the flood"]);
}

#[test]
fn facts_are_events_when_dated_and_notes_otherwise() {
    let imported = import(
        "0 @A@ INDI
1 RELI Reformed
1 RESI
2 DATE 1901
2 PLAC Brumeval
1 RESI
2 PLAC Tavernay
2 NOTE Above the bakery
1 FACT Tall
2 TYPE Height
1 BURI Y
1 CENS
2 DATE 1906
1 OCCU Miller
2 DATE 1910
1 OCCU Miller
1 NATI
1 EVEN
2 TYPE Military service
1 NOTE Kept the mill.",
    );
    assert_eq!(
        names(&imported),
        ["Residence", "Census", "Occupation", "Military service"]
    );
    assert_eq!(events(&imported)[2].2, "Miller");
    assert_eq!(
        notes(&imported, 1),
        "Religion: Reformed\nResidence: Tavernay\nAbove the bakery\nHeight: Tall\nBurial\n\n\
         Kept the mill."
    );
    let person = imported.tree.person(id(1)).unwrap();
    assert_eq!(person.professions.len(), 1);
    assert!(imported.leftovers.is_empty(), "{:?}", imported.leftovers);
}

#[test]
fn texts_are_written_in_the_language_of_the_app() {
    let file = read("0 @A@ INDI\n1 RELI Reformed\n1 BURI\n2 DATE 1901");
    let imported = build_tree(&file, "a", None, &Localizer::new(Language::French)).unwrap();
    assert_eq!(notes(&imported, 1), "Religion : Reformed");
    assert_eq!(names(&imported), ["Inhumation"]);
}

#[test]
fn sources_of_a_person_or_of_their_name_go_in_the_notes() {
    let imported = import(
        "0 @A@ INDI
1 NAME Aubin /Corbel/
2 SOUR @S@
1 SOUR @S@
1 SOUR @T@
2 DATA
3 TEXT Aubin, son of Ode
1 SOUR @VOID@
2 PAGE Family Bible
1 SOUR @GONE@
0 @S@ SOUR
1 TITL Parish book
0 @T@ SOUR
1 ABBR Census
0 @U@ SOUR
1 TITL Never cited",
    );
    assert_eq!(
        notes(&imported, 1),
        "Source: Parish book\nSource: Census\nCitation: Aubin, son of Ode\n\
         Source: Page: Family Bible"
    );
    assert_reported(&imported, "Not imported: SOUR @GONE@");
    assert_reported(&imported, "Source cited by no imported event: Never cited");
    assert_eq!(imported.leftovers.len(), 2);
}

#[test]
fn a_second_birth_is_a_custom_event() {
    let imported = import("0 @A@ INDI\n1 BIRT\n2 DATE 1850\n1 BIRT\n2 DATE 1852\n1 BIRT\n1 DEAT N");
    assert_eq!(names(&imported), ["Birth", "Birth"]);
    assert_eq!(imported.tree.event_types().count(), 1);
    assert_reported(&imported, "Another “Birth” was imported");
    assert_reported(&imported, "Not imported: DEAT N");
}

#[test]
fn a_person_said_not_to_have_died_is_alive() {
    let alive = |facts: &str| {
        let imported = import(&format!("0 @A@ INDI\n{facts}"));
        imported.tree.person(id(1)).unwrap().alive
    };
    assert!(alive("1 NO DEAT"));
    assert!(alive("1 NO DEAT\n2 DATE TO 5 MAY 2020"));
    assert!(!alive("1 NO DEAT\n2 DATE TO 1900"));
    assert!(!alive("1 NO DEAT\n1 DEAT Y"));
    assert!(!alive("1 NO MARR"));
}

#[test]
fn other_persons_of_an_event_are_linked_with_their_role() {
    let imported = import(
        "0 @A@ INDI
1 NAME Aubin /Corbel/
1 BAPM
2 ASSO @B@
3 ROLE GODP
2 ASSO @C@
2 ASSO @VOID@
3 PHRASE Father Ode
3 ROLE CLERGY
1 ASSO @C@
2 ROLE OTHER
3 PHRASE Neighbour
0 @B@ INDI
1 NAME Ilda /Tavernay/
1 SEX F
0 @C@ INDI
1 NAME Ode /Corbel/",
    );
    let baptism = &events(&imported)[0];
    assert_eq!(
        baptism.2,
        "Godmother: Ilda Tavernay\nMember of the clergy: Father Ode"
    );
    assert_eq!((&baptism.3, &baptism.4), (&vec![1], &vec![2, 3]));
    assert_eq!(notes(&imported, 1), "Neighbour: Ode Corbel");
    assert!(imported.leftovers.is_empty(), "{:?}", imported.leftovers);
}

#[test]
fn an_event_shared_by_several_persons_is_imported_once() {
    let imported = import(
        "0 @A@ INDI
1 EVEN
2 TYPE Journey
2 DATE sometime
2 _ODD Thing
2 ASSO @B@
2 ASSO @C@
0 @B@ INDI
1 EVEN
2 TYPE Journey
2 DATE sometime
2 _ODD Thing
2 ASSO @A@
2 ASSO @C@
0 @C@ INDI
1 EVEN
2 TYPE Journey
2 DATE 1901
2 ASSO @A@
2 ASSO @B@",
    );
    let events = events(&imported);
    assert_eq!(events.len(), 2);
    assert_eq!((&events[0].3, &events[0].4), (&vec![1, 2], &vec![3]));
    assert_eq!((&events[1].3, &events[1].4), (&vec![3], &vec![1, 2]));
    assert_eq!(imported.tree.import_warning_count(), 1);
    assert_reported(&imported, "Detail of “Journey” not imported: _ODD Thing");
}

const FAMILY: &str = "0 @A@ INDI
1 NAME Aubin /Corbel/
1 SEX M
0 @B@ INDI
1 NAME Ilda /Tavernay/
1 SEX F
0 @C@ INDI
1 NAME Ode /Corbel/
0 @D@ INDI
1 NAME Remi /Corbel/
";

#[test]
fn families_link_children_to_their_parents_in_order() {
    let imported = import(&format!(
        "{FAMILY}0 @F@ FAM\n1 WIFE @A@\n1 HUSB @B@\n1 CHIL @D@\n1 CHIL @C@\n1 CHIL @GONE@"
    ));
    let tree = &imported.tree;
    let parents = tree.parents(id(3));
    assert_eq!(parents.get(ParentSlot::First), Some(id(1)));
    assert_eq!(parents.get(ParentSlot::Second), Some(id(2)));
    assert_eq!(tree.family_count(), 1);
    let family = tree.family_of(id(3)).unwrap();
    assert_eq!(tree.family_children(family), [id(4), id(3)]);
    assert_eq!(tree.events().count(), 0);
    assert_reported(
        &imported,
        "Detail of the union with Ilda Tavernay not imported: CHIL @GONE@",
    );
    assert_eq!(imported.leftovers.len(), 1);
}

#[test]
fn a_lone_parent_takes_the_slot_of_their_sex() {
    let imported = import(&format!("{FAMILY}0 @F@ FAM\n1 HUSB @B@\n1 CHIL @C@"));
    let parents = imported.tree.parents(id(3));
    assert_eq!((parents.first, parents.second), (None, Some(id(2))));
}

#[test]
fn partners_of_the_same_sex_keep_the_order_of_their_tags() {
    let imported = import(
        "0 @A@ INDI\n1 SEX F\n0 @B@ INDI\n1 SEX F\n0 @C@ INDI
0 @F@ FAM\n1 HUSB @B@\n1 HUSB @A@\n1 WIFE @C@\n1 CHIL @C@",
    );
    let parents = imported.tree.parents(id(3));
    assert_eq!((parents.first, parents.second), (Some(id(2)), Some(id(1))));
    assert_reported(&imported, "not imported: WIFE Unknown");
}

#[test]
fn the_birth_family_comes_before_the_adoptive_one() {
    let imported = import(
        "0 @A@ INDI\n1 NAME Aubin //\n0 @B@ INDI\n1 NAME Bette //
0 @C@ INDI\n1 NAME Ode //\n1 FAMC @F@\n2 PEDI ADOPTED\n1 FAMC @G@\n2 PEDI BIRTH
0 @D@ INDI\n1 NAME Remi //\n1 FAMC @F@\n2 PEDI foster
0 @F@ FAM\n1 HUSB @A@\n1 CHIL @C@\n1 CHIL @D@
0 @G@ FAM\n1 WIFE @B@\n1 CHIL @C@",
    );
    assert_eq!(imported.tree.parents(id(3)).iter().count(), 1);
    assert!(imported.tree.parents(id(3)).contains(id(2)));
    assert!(imported.tree.parents(id(4)).contains(id(1)));
    assert_reported(&imported, "Other parents not imported: Aubin (adopted)");
    assert_reported(&imported, "without their kind of link: fostered");
    assert_eq!(imported.leftovers.len(), 2);
}

#[test]
fn records_of_the_same_couple_are_one_family() {
    let imported = import(&format!(
        "{FAMILY}0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 CHIL @C@
0 @G@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 CHIL @D@"
    ));
    assert_eq!(imported.tree.family_count(), 1);
    assert_eq!(
        imported.tree.family_of(id(3)),
        imported.tree.family_of(id(4))
    );
    assert_eq!(imported.tree.events().count(), 0);
}

#[test]
fn siblings_are_kept_without_parents_but_not_a_lone_child() {
    let siblings = import(&format!(
        "{FAMILY}0 @F@ FAM\n1 CHIL @C@\n1 CHIL @D@\n1 MARR\n2 DATE 1901"
    ));
    assert_eq!(siblings.tree.siblings(id(3)).len(), 1);
    assert_reported(&siblings, "Not imported: MARR\n");
    let alone = import(&format!("{FAMILY}0 @F@ FAM\n1 CHIL @C@"));
    assert_eq!(alone.tree.family_count(), 0);
}

#[test]
fn nobody_becomes_their_own_ancestor() {
    let imported = import(&format!(
        "{FAMILY}0 @F@ FAM\n1 HUSB @A@\n1 CHIL @C@\n0 @G@ FAM\n1 HUSB @C@\n1 CHIL @D@
0 @H@ FAM\n1 HUSB @D@\n1 CHIL @A@\n0 @I@ FAM\n1 WIFE @B@\n1 CHIL @B@"
    ));
    let tree = &imported.tree;
    let linked = (1..=4).filter(|raw| tree.family_of(id(*raw)).is_some());
    assert_eq!(linked.count(), 2);
    assert_reported(&imported, "would be their own ancestor");
    assert_eq!(imported.leftovers.len(), 2);
}

/// Pseudo-random numbers (xorshift), the same at each run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }
}

#[test]
fn any_links_between_records_give_a_valid_tree() {
    let l = Localizer::new(Language::English);
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    for _ in 0..500 {
        let persons = 1 + numbers.below(8);
        let families = numbers.below(8);
        let mut records = String::new();
        for person in 0..persons {
            records.push_str(&format!("0 @I{person}@ INDI\n1 SEX "));
            records.push_str(["M\n", "F\n", "U\n"][numbers.below(3) as usize]);
            for _ in 0..numbers.below(6) {
                let other = numbers.below(persons + 1);
                let family = numbers.below(families + 1);
                records.push_str(&match numbers.below(6) {
                    0 => format!("1 FAMC @F{family}@\n2 PEDI BIRTH\n"),
                    1 => format!("1 FAMC @F{family}@\n"),
                    2 => format!("1 FAMS @F{family}@\n"),
                    3 => format!("1 BIRT\n2 ASSO @I{other}@\n"),
                    4 => format!("1 EVEN\n2 TYPE Journey\n2 ASSO @I{other}@\n"),
                    _ => format!("1 DEAT\n2 DATE {other}\n"),
                });
            }
        }
        for family in 0..families {
            records.push_str(&format!("0 @F{family}@ FAM\n"));
            for _ in 0..numbers.below(7) {
                let person = numbers.below(persons + 1);
                records.push_str(&match numbers.below(5) {
                    0 => format!("1 HUSB @I{person}@\n"),
                    1 => format!("1 WIFE @I{person}@\n"),
                    2 => format!("1 MARR\n2 ASSO @I{person}@\n"),
                    3 => format!("1 DIV\n2 ASSO @I{person}@\n"),
                    _ => format!("1 CHIL @I{person}@\n"),
                });
            }
        }
        let file = read(&records);
        let imported = match build_tree(&file, "a", None, &l) {
            Ok(imported) => imported,
            Err(error) => panic!("{error} in:\n{records}"),
        };
        assert_eq!(imported.tree.person_count() as u64, persons);
        assert!(!report_of(&imported).is_empty());
    }
}

#[test]
fn unions_give_marriages_and_shared_events() {
    let imported = import(&format!(
        "{FAMILY}0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 MARR\n2 TYPE Civil\n2 DATE 1901
2 HUSB\n3 AGE 30y\n1 MARR\n2 TYPE Religious\n2 DATE 1902\n1 DIV Y\n1 ENGA\n2 DATE 1900
1 RESI\n2 PLAC Brumeval\n1 EVEN\n2 TYPE Separation\n1 NOTE A quiet couple\n1 SOUR @S@
1 OBJE\n2 FILE wedding.jpg\n0 @S@ SOUR\n1 TITL Family book"
    ));
    let marriages: Vec<&Event> = events_of(&imported.tree)
        .into_iter()
        .filter(|event| event.kind == EventKind::Marriage)
        .collect();
    assert_eq!(marriages.len(), 2);
    assert_eq!(marriages[0].ceremony, Some(Ceremony::Civil));
    assert_eq!(marriages[1].ceremony, Some(Ceremony::Religious));
    assert_eq!(marriages[0].participants.as_slice(), [id(1), id(2)]);
    assert_eq!(
        marriages[0].description,
        "Husband’s age on the record: 30y\n\nA quiet couple"
    );
    assert_eq!(marriages[0].source, "Family book");
    assert_eq!(
        names(&imported)[2..],
        ["Divorce", "Engagement", "Separation"]
    );
    assert_eq!(events(&imported)[2].3, [1, 2]);
    for person in [1, 2] {
        assert_eq!(notes(&imported, person), "Residence: Brumeval");
    }
    assert_reported(
        &imported,
        "Media of the union with Ilda Tavernay not imported: wedding.jpg",
    );
    assert_eq!(imported.leftovers.len(), 1);
}

#[test]
fn a_couple_without_child_nor_marriage_gets_an_undated_marriage() {
    let couple = format!("{FAMILY}0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 NOTE Met in 1901");
    let imported = import(&couple);
    assert_eq!(events(&imported).len(), 1);
    assert_eq!(events(&imported)[0].1, "Unknown");
    assert_eq!(events(&imported)[0].2, "Met in 1901");

    let unmarried = import(&format!("{couple}\n1 NO MARR\n1 SOUR A letter"));
    assert_eq!(unmarried.tree.events().count(), 0);
    assert_eq!(notes(&unmarried, 2), "Source: A letter");
    assert_reported(
        &unmarried,
        "Note of the union with Ilda Tavernay: Met in 1901",
    );
}

#[test]
fn the_main_picture_is_the_profile_picture() {
    let imported = import(
        "0 @A@ INDI
1 OBJE
2 FILE will.pdf
3 FORM application/pdf
1 OBJE @M@
1 OBJE
2 FILE ilda.png
2 _PRIM Y
0 @M@ OBJE
1 FILE aubin.jpg
2 TITL Aubin at the mill
0 @N@ OBJE
1 FILE unused.jpg",
    );
    assert_eq!(
        imported.pictures,
        [PictureCandidate {
            person: id(1),
            file: "ilda.png".into()
        }]
    );
    assert_reported(&imported, "Media not imported: will.pdf");
    assert_reported(
        &imported,
        "Media not imported: aubin.jpg (Aubin at the mill)",
    );
    assert_reported(&imported, "Media not imported: unused.jpg");
}

#[test]
fn older_files_are_read_too() {
    let file = versioned(
        "5.5.1",
        "0 @A@ INDI
1 NAME Aubin /Corbel/
2 _MARNM Tavernay
1 BIRT
2 DATE BEF 1850
2 PLAC Brumeval
1 DEAT
1 ADDR 3 Mill Lane
2 CONT Brumeval
1 PHON 0102
1 NOTE @N@
1 ASSO @B@
2 RELA Godfather
1 CHAN
2 DATE 1 JAN 2000
0 @B@ INDI
1 NAME Ode /Corbel/
0 @N@ NOTE A long
1 CONC  note
1 CONT on two lines
0 @O@ NOTE Lost",
    );
    let imported = build(&file);
    assert_eq!(names(&imported), ["Birth", "Death"]);
    let birth = imported.tree.unique_event(id(1), EventKind::Birth).unwrap();
    assert!(matches!(birth.date, Date::Qualified(Qualifier::Before, _)));
    assert_eq!(
        notes(&imported, 1),
        "Address: 3 Mill Lane, Brumeval\nContact: 0102\nGodfather: Ode Corbel\n\n\
         A long note\non two lines"
    );
    assert_reported(&imported, "Note used by nothing imported: Lost");
    assert_eq!(imported.leftovers.len(), 1);
}

#[test]
fn what_is_not_a_person_or_a_family_is_reported() {
    let text = "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n1 NOTE From my aunt
0 @A@ INDI\n1 _COLOR 3\n1 FAMC @GONE@\n0 _PLACES\n1 NAME Brumeval\n0 TRLR";
    let file = GedcomFile::from_text(Path::new("a.ged"), text).unwrap();
    let imported = build(&file);
    assert_reported(&imported, "Not imported: _COLOR 3");
    assert_reported(&imported, "Not imported: FAMC @GONE@");
    assert_reported(&imported, "Not imported: _PLACES");
    assert_reported(&imported, "Note of the file: From my aunt");
}

#[test]
fn an_exported_tree_is_imported_as_it_was() {
    let tree = sample_tree();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.png"), b"picture").unwrap();
    for format in [Format::Gedcom, Format::Gedzip] {
        let path = dir.path().join(format!("a.{}", format.extension()));
        let request = ExportRequest {
            format,
            destination: path.clone(),
            pictures_dir: dir.path().to_owned(),
            created: Timestamp::from_unix_seconds(1_794_751_389),
        };
        export(&tree, &request).unwrap();
        let file = GedcomFile::read(&path).unwrap();
        assert_eq!(file.tree_name(), Some("Martin family"));
        let imported =
            build_tree(&file, tree.name(), None, &Localizer::new(Language::English)).unwrap();
        assert!(imported.leftovers.is_empty(), "{:?}", imported.leftovers);
        assert_eq!(imported.tree.import_warning_count(), 0);

        for person in tree.persons() {
            let expected = Person {
                picture: None,
                ..person.clone().normalized()
            };
            assert_eq!(imported.tree.person(person.id), Some(&expected));
            assert_eq!(
                imported.tree.parents(person.id),
                tree.parents(person.id),
                "{format:?}"
            );
        }
        assert_eq!(comparable(&imported.tree), comparable(&tree));

        if format == Format::Gedcom {
            assert!(imported.pictures.is_empty());
            continue;
        }
        let folder = tempfile::tempdir().unwrap();
        let located: Vec<Vec<PathBuf>> = file
            .locate_pictures(&imported.pictures, folder.path(), 1024)
            .unwrap();
        let contents: Vec<Vec<u8>> = located
            .iter()
            .filter_map(|paths| paths.iter().find_map(|path| std::fs::read(path).ok()))
            .collect();
        assert_eq!(contents, [b"picture"]);
        assert_eq!(imported.pictures[0].person, id(1));
    }
}

/// The events of a tree without their identifiers, whose order the export
/// does not keep, the places and types by their names.
fn comparable(tree: &FamilyTree) -> Vec<String> {
    let mut events: Vec<String> = tree
        .events()
        .map(|event| {
            let place = event.place.as_ref().map(|place| match place {
                EventPlace::Record(place) => tree.place(*place).unwrap().name.clone(),
                EventPlace::FreeText(text) => text.clone(),
            });
            let kind = match event.kind {
                EventKind::Custom(kind) => tree.event_type(kind).unwrap().name.clone(),
                kind => format!("{kind:?}"),
            };
            let mut persons: Vec<PersonId> = event.participants.iter().collect();
            persons.sort();
            let mut associates = event.associates.clone();
            associates.sort();
            format!(
                "{kind} {:?} {place:?} {persons:?} {associates:?} {:?} {:?} {:?}",
                event.date, event.ceremony, event.description, event.source
            )
        })
        .collect();
    events.sort();
    events
}
