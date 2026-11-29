//! What an import leaves out, and the plain-text report that lists it with
//! every value the import changed or could not read, so that nothing is
//! lost. The report is written in the language of the application.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use geneiced_core::search::fold;
use geneiced_core::{Date, EventId, EventKind, FamilyTree, PartialDate, PersonId, PlaceId};
use geneiced_i18n::{Localizer, msg};

/// What the import could not put into the tree.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Leftovers {
    /// The root person Heredis names is not in the file: the first person
    /// was taken instead.
    pub root_not_found: bool,
    pub persons: BTreeMap<PersonId, Vec<PersonLeftover>>,
    pub places: Vec<PlaceLeftover>,
    pub other: Vec<OtherLeftover>,
}

impl Leftovers {
    /// How many things were left out.
    pub fn len(&self) -> usize {
        usize::from(self.root_not_found)
            + self.persons.values().map(Vec::len).sum::<usize>()
            + self.places.len()
            + self.other.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn person(&mut self, person: PersonId, leftover: PersonLeftover) {
        self.persons.entry(person).or_default().push(leftover);
    }
}

/// Something of a person's that was not imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonLeftover {
    NoDescendants,
    NoUnion,
    Signature(i64),
    Filiation(i64),
    FatherNotFound,
    MotherNotFound,
    Confidential,
    /// A Heredis link between two persons.
    Link {
        other: PersonId,
        kind: i64,
        comment: String,
    },
    /// A media of the person, other than their picture.
    Media {
        path: String,
    },
    /// A media of one of their events.
    EventMedia {
        event: EventId,
        path: String,
    },
    /// A media of one of their unions.
    UnionMedia {
        partner: Option<PersonId>,
        path: String,
    },
    /// The note of a union that has no marriage to hold it.
    UnionNote {
        partner: Option<PersonId>,
        note: String,
    },
    /// The kind of a union that has no marriage to hold it.
    UnionKind {
        partner: Option<PersonId>,
        kind: String,
    },
    /// A second birth or death, imported as a custom event of that name.
    SecondEvent {
        event: EventId,
    },
}

/// The details of a place that its name does not hold.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceLeftover {
    pub place: PlaceId,
    pub region: String,
    pub code: String,
    pub coordinates: Option<(f64, f64)>,
    pub note: String,
}

impl PlaceLeftover {
    /// Whether the place has no detail left out.
    pub fn is_empty(&self) -> bool {
        self.region.trim().is_empty()
            && self.code.trim().is_empty()
            && self.coordinates.is_none()
            && self.note.trim().is_empty()
    }
}

/// Something not imported that belongs to no person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtherLeftover {
    UnusedPlace {
        name: String,
    },
    UnusedSource {
        title: String,
    },
    SourceMedia {
        title: String,
        path: String,
    },
    PlaceMedia {
        name: String,
        path: String,
    },
    /// A media attached to a record that is not in the file.
    UnattachedMedia {
        path: String,
    },
    /// A union's note, when the union has no known partner.
    UnionNote {
        note: String,
    },
    /// An event whose person or union is not in the file.
    EventWithoutPerson {
        event: String,
        date: String,
    },
}

/// What the report says about the import itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportHeader {
    pub file_name: String,
    /// The Heredis version that last wrote the file.
    pub version: String,
    pub imported_on: Option<PartialDate>,
}

/// The leftover report of an imported tree.
pub fn report(
    l: &Localizer,
    tree: &FamilyTree,
    leftovers: &Leftovers,
    header: &ReportHeader,
) -> String {
    let mut out = String::new();
    let title = l.text(msg::IMPORT_REPORT_TITLE);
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

    let mut persons: BTreeMap<PersonKey, Vec<String>> = BTreeMap::new();
    for (person, items) in &leftovers.persons {
        persons.insert(
            PersonKey::new(tree, *person),
            items
                .iter()
                .map(|item| person_item(l, tree, item))
                .collect(),
        );
    }
    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_PERSONS));
    by_person(&mut out, l, tree, &persons);

    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_PLACES));
    let places: Vec<String> = leftovers
        .places
        .iter()
        .filter_map(|place| place_item(l, tree, place))
        .collect();
    items(&mut out, l, &places);

    section(&mut out, &l.text(msg::IMPORT_REPORT_SECTION_OTHER));
    let mut other = Vec::new();
    if leftovers.root_not_found {
        let name = person_name(l, tree, tree.root());
        other.push(l.format(msg::IMPORT_REPORT_ROOT_NOT_FOUND, &[("name", name.into())]));
    }
    other.extend(leftovers.other.iter().map(|item| other_item(l, item)));
    items(&mut out, l, &other);
    out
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

fn person_name(l: &Localizer, tree: &FamilyTree, person: PersonId) -> String {
    tree.person(person)
        .map_or_else(|| l.text(msg::UNKNOWN), |person| l.person_name(person))
}

fn person_item(l: &Localizer, tree: &FamilyTree, item: &PersonLeftover) -> String {
    let code = |value: i64| [("code", value.into())];
    let partner = |partner: Option<PersonId>| {
        partner.map_or_else(|| l.text(msg::UNKNOWN), |p| person_name(l, tree, p))
    };
    match item {
        PersonLeftover::NoDescendants => l.text(msg::IMPORT_REPORT_NO_DESCENDANTS),
        PersonLeftover::NoUnion => l.text(msg::IMPORT_REPORT_NO_UNION),
        PersonLeftover::Signature(value) => l.format(msg::IMPORT_REPORT_SIGNATURE, &code(*value)),
        PersonLeftover::Filiation(value) => l.format(msg::IMPORT_REPORT_FILIATION, &code(*value)),
        PersonLeftover::FatherNotFound => l.text(msg::IMPORT_REPORT_FATHER_NOT_FOUND),
        PersonLeftover::MotherNotFound => l.text(msg::IMPORT_REPORT_MOTHER_NOT_FOUND),
        PersonLeftover::Confidential => l.text(msg::IMPORT_REPORT_CONFIDENTIAL),
        PersonLeftover::Link {
            other,
            kind,
            comment,
        } => {
            let name = person_name(l, tree, *other);
            if comment.trim().is_empty() {
                l.format(
                    msg::IMPORT_REPORT_LINK,
                    &[("name", name.into()), ("code", (*kind).into())],
                )
            } else {
                l.format(
                    msg::IMPORT_REPORT_LINK_COMMENT,
                    &[
                        ("name", name.into()),
                        ("code", (*kind).into()),
                        ("comment", comment.trim().into()),
                    ],
                )
            }
        }
        PersonLeftover::Media { path } => {
            l.format(msg::IMPORT_REPORT_MEDIA, &[("path", path.as_str().into())])
        }
        PersonLeftover::EventMedia { event, path } => {
            let event = tree.event(*event).map_or_else(
                || l.text(msg::UNKNOWN),
                |event| l.tree_event_name(tree, event),
            );
            l.format(
                msg::IMPORT_REPORT_MEDIA_EVENT,
                &[("event", event.into()), ("path", path.as_str().into())],
            )
        }
        PersonLeftover::UnionMedia {
            partner: other,
            path,
        } => l.format(
            msg::IMPORT_REPORT_MEDIA_UNION,
            &[
                ("name", partner(*other).into()),
                ("path", path.as_str().into()),
            ],
        ),
        PersonLeftover::UnionNote {
            partner: other,
            note,
        } => l.format(
            msg::IMPORT_REPORT_UNION_NOTE,
            &[
                ("name", partner(*other).into()),
                ("note", note.as_str().into()),
            ],
        ),
        PersonLeftover::UnionKind {
            partner: other,
            kind,
        } => l.format(
            msg::IMPORT_REPORT_UNION_KIND,
            &[
                ("name", partner(*other).into()),
                ("note", kind.as_str().into()),
            ],
        ),
        PersonLeftover::SecondEvent { event } => {
            let event = tree.event(*event).map_or_else(
                || l.text(msg::UNKNOWN),
                |event| l.tree_event_name(tree, event),
            );
            l.format(msg::IMPORT_REPORT_SECOND_EVENT, &[("event", event.into())])
        }
    }
}

fn place_item(l: &Localizer, tree: &FamilyTree, place: &PlaceLeftover) -> Option<String> {
    let mut details = Vec::new();
    if !place.region.trim().is_empty() {
        details.push(l.format(
            msg::IMPORT_REPORT_REGION,
            &[("value", place.region.trim().into())],
        ));
    }
    if !place.code.trim().is_empty() {
        details.push(l.format(
            msg::IMPORT_REPORT_PLACE_CODE,
            &[("value", place.code.trim().into())],
        ));
    }
    if let Some((latitude, longitude)) = place.coordinates {
        details.push(l.format(
            msg::IMPORT_REPORT_COORDINATES,
            &[
                ("latitude", l.decimal(latitude, 6).into()),
                ("longitude", l.decimal(longitude, 6).into()),
            ],
        ));
    }
    if !place.note.trim().is_empty() {
        details.push(l.format(
            msg::IMPORT_REPORT_PLACE_NOTE,
            &[("value", place.note.trim().into())],
        ));
    }
    if details.is_empty() {
        return None;
    }
    let name = tree
        .place(place.place)
        .map_or_else(|| l.text(msg::UNKNOWN), |place| place.name.clone());
    Some(l.format(
        msg::IMPORT_REPORT_PLACE,
        &[
            ("name", name.into()),
            ("details", details.join(", ").into()),
        ],
    ))
}

fn other_item(l: &Localizer, item: &OtherLeftover) -> String {
    match item {
        OtherLeftover::UnusedPlace { name } => l.format(
            msg::IMPORT_REPORT_UNUSED_PLACE,
            &[("name", name.as_str().into())],
        ),
        OtherLeftover::UnusedSource { title } => l.format(
            msg::IMPORT_REPORT_UNUSED_SOURCE,
            &[("title", title.as_str().into())],
        ),
        OtherLeftover::SourceMedia { title, path } => l.format(
            msg::IMPORT_REPORT_SOURCE_MEDIA,
            &[
                ("title", title.as_str().into()),
                ("path", path.as_str().into()),
            ],
        ),
        OtherLeftover::PlaceMedia { name, path } => l.format(
            msg::IMPORT_REPORT_PLACE_MEDIA,
            &[
                ("name", name.as_str().into()),
                ("path", path.as_str().into()),
            ],
        ),
        OtherLeftover::UnattachedMedia { path } => {
            l.format(msg::IMPORT_REPORT_MEDIA, &[("path", path.as_str().into())])
        }
        OtherLeftover::UnionNote { note } => l.format(
            msg::IMPORT_REPORT_UNION_NOTE,
            &[
                ("name", l.text(msg::UNKNOWN).into()),
                ("note", note.as_str().into()),
            ],
        ),
        OtherLeftover::EventWithoutPerson { event, date } => l.format(
            msg::IMPORT_REPORT_EVENT_WITHOUT_PERSON,
            &[
                ("event", event.as_str().into()),
                ("date", date.as_str().into()),
            ],
        ),
    }
}
