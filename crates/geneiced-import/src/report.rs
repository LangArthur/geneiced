//! The plain-text report of an import: every value the import changed or
//! could not read, then everything it left out, so that nothing is lost.
//! The report is written in the language of the application.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use geneiced_core::search::fold;
use geneiced_core::{Date, EventId, EventKind, FamilyTree, PartialDate, PersonId};
use geneiced_i18n::{Localizer, MessageId, msg};

/// What the report says about the import itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportHeader {
    pub file_name: String,
    /// The format of the file and the software that wrote it.
    pub version: String,
    pub imported_on: Option<PartialDate>,
}

/// What an import left out, described in the language of the report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub persons: BTreeMap<PersonId, Vec<String>>,
    /// The details of places that their name does not hold.
    pub places: Vec<String>,
    /// What belongs to no person.
    pub other: Vec<String>,
}

/// The report of the import that built `tree`.
pub fn report(
    l: &Localizer,
    tree: &FamilyTree,
    title: MessageId,
    header: &ReportHeader,
    left_out: &LeftOut,
) -> String {
    let mut out = String::new();
    let title = l.text(title);
    line(&mut out, &title);
    line(&mut out, &"=".repeat(title.chars().count()));
    line(
        &mut out,
        &l.format(
            msg::IMPORT_REPORT_FILE,
            &[
                ("name", header.file_name.as_str().into()),
                ("version", header.version.as_str().into()),
            ],
        ),
    );
    line(
        &mut out,
        &l.format(msg::IMPORT_REPORT_TREE, &[("name", tree.name().into())]),
    );
    if let Some(day) = header.imported_on {
        let date = l.date(&Date::On(day));
        line(
            &mut out,
            &l.format(msg::IMPORT_REPORT_DATE, &[("date", date.into())]),
        );
    }
    out.push('\n');
    line(&mut out, &l.text(msg::IMPORT_REPORT_INTRO));
    out.push('\n');
    line(
        &mut out,
        &l.format(
            msg::IMPORT_REPORT_COUNTS,
            &[
                ("persons", l.integer(tree.person_count() as u128).into()),
                ("events", l.integer(tree.events().count() as u128).into()),
                ("places", l.integer(tree.places().count() as u128).into()),
                (
                    "warnings",
                    l.integer(tree.import_warning_count() as u128).into(),
                ),
            ],
        ),
    );

    // Warnings, under the first person of their subject.
    let mut warnings: BTreeMap<PersonKey, Vec<String>> = BTreeMap::new();
    for warning in tree.import_warnings() {
        if let Some(person) = warning.persons(tree).first() {
            warnings
                .entry(PersonKey::new(tree, *person))
                .or_default()
                .push(l.import_warning(tree, warning));
        }
    }
    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_WARNINGS));
    by_person(&mut out, l, tree, &warnings);

    let persons: BTreeMap<PersonKey, Vec<String>> = left_out
        .persons
        .iter()
        .map(|(person, items)| (PersonKey::new(tree, *person), items.clone()))
        .collect();
    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_PERSONS));
    by_person(&mut out, l, tree, &persons);

    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_PLACES));
    items(&mut out, l, &left_out.places);

    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_OTHER));
    items(&mut out, l, &left_out.other);
    out
}

/// The name of a person of the tree, or "unknown".
pub fn person_name(l: &Localizer, tree: &FamilyTree, person: PersonId) -> String {
    tree.person(person)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
}

/// The name of an event of the tree, or "unknown".
pub fn event_name(l: &Localizer, tree: &FamilyTree, event: EventId) -> String {
    tree.event(event).map_or_else(
        || l.text(msg::UNKNOWN),
        |event| l.tree_event_name(tree, event),
    )
}

/// Persons in the order of their names, then of their identifiers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PersonKey {
    last_name: String,
    first_names: String,
    person: PersonId,
}

impl PersonKey {
    fn new(tree: &FamilyTree, person: PersonId) -> Self {
        let (last_name, first_names) = tree.person(person).map_or_else(Default::default, |p| {
            (fold(&p.last_name), fold(&p.first_names.join(" ")))
        });
        Self {
            last_name,
            first_names,
            person,
        }
    }
}

fn line(out: &mut String, text: &str) {
    out.push_str(text);
    out.push('\n');
}

fn section(out: &mut String, title: &str) {
    out.push('\n');
    line(out, title);
    line(out, &"-".repeat(title.chars().count()));
}

fn items(out: &mut String, l: &Localizer, items: &[String]) {
    if items.is_empty() {
        line(out, &l.text(msg::IMPORT_REPORT_NONE));
    }
    for item in items {
        item_line(out, "- ", item);
    }
}

/// An item of a list; the lines of a text of several lines are indented.
fn item_line(out: &mut String, bullet: &str, text: &str) {
    let indent = " ".repeat(bullet.chars().count());
    for (index, part) in text.lines().enumerate() {
        let _ = writeln!(out, "{}{part}", if index == 0 { bullet } else { &indent });
    }
}

fn by_person(
    out: &mut String,
    l: &Localizer,
    tree: &FamilyTree,
    entries: &BTreeMap<PersonKey, Vec<String>>,
) {
    if entries.is_empty() {
        line(out, &l.text(msg::IMPORT_REPORT_NONE));
    }
    for (key, texts) in entries {
        line(out, &person_label(l, tree, key.person));
        for text in texts {
            item_line(out, "  - ", text);
        }
    }
}

/// A person as the report names them: their name, and the years of their
/// birth and death when known.
fn person_label(l: &Localizer, tree: &FamilyTree, person: PersonId) -> String {
    let name = person_name(l, tree, person);
    let year = |kind| {
        tree.unique_event(person, kind)
            .map(|event| event.date)
            .filter(|date| !date.is_unknown())
            .map(|date| l.short_date(&date))
    };
    match (year(EventKind::Birth), year(EventKind::Death)) {
        (None, None) => name,
        (birth, death) => {
            let dates = format!(
                "{} – {}",
                birth.unwrap_or_else(|| "?".into()),
                death.unwrap_or_else(|| "?".into())
            );
            l.format(
                msg::IMPORT_REPORT_PERSON,
                &[("name", name.into()), ("dates", dates.into())],
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use geneiced_core::{Language, Person};

    use super::*;

    #[test]
    fn sections_without_anything_say_so_and_long_texts_are_indented() {
        let root = PersonId::from_raw(1);
        let tree = FamilyTree::new(
            "Corbel",
            Person {
                first_names: vec!["Ilda".into()],
                last_name: "Corbel".into(),
                ..Person::new(root)
            },
        );
        let header = ReportHeader {
            file_name: "corbel.ged".into(),
            version: "GEDCOM 7.0".into(),
            imported_on: None,
        };
        let l = Localizer::new(Language::English);
        let empty = report(
            &l,
            &tree,
            msg::IMPORT_REPORT_TITLE,
            &header,
            &LeftOut::default(),
        );
        assert_eq!(empty.matches("\nNothing.\n").count(), 4, "{empty}");
        assert!(!empty.contains("Imported on"), "{empty}");

        let left_out = LeftOut {
            persons: BTreeMap::from([(root, vec!["first\nsecond".into()])]),
            places: Vec::new(),
            other: vec!["one\ntwo".into()],
        };
        let text = report(&l, &tree, msg::IMPORT_REPORT_TITLE, &header, &left_out);
        assert!(
            text.contains("Ilda Corbel\n  - first\n    second\n"),
            "{text}"
        );
        assert!(text.contains("- one\n  two\n"), "{text}");
    }
}
