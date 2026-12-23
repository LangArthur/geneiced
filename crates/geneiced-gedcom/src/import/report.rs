//! What a GEDCOM import leaves out, and how the import report describes it.

use std::collections::BTreeMap;

use geneiced_core::{EventId, FamilyTree, PersonId, PlaceId};
use geneiced_i18n::{Localizer, msg};
use geneiced_import::report::{event_name, person_name};
use geneiced_import::{LeftOut, ReportHeader};

/// What the import could not put into the tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leftovers {
    pub persons: BTreeMap<PersonId, Vec<PersonLeftover>>,
    pub places: BTreeMap<PlaceId, Vec<PlaceDetail>>,
    pub other: Vec<OtherLeftover>,
}

impl Leftovers {
    /// How many things were left out.
    pub fn len(&self) -> usize {
        self.persons.values().map(Vec::len).sum::<usize>() + self.places.len() + self.other.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn person(&mut self, person: PersonId, leftover: PersonLeftover) {
        self.persons.entry(person).or_default().push(leftover);
    }
}

/// The text of a structure of the file with no place in Geneiced: its tag,
/// its value and its substructures, one per line.
pub type StructureText = String;

/// Something of a person's that was not imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonLeftover {
    Structure(StructureText),
    /// A structure of one of their events.
    Event {
        event: EventId,
        text: StructureText,
    },
    /// A structure of one of their unions.
    Union {
        partner: Option<PersonId>,
        text: StructureText,
    },
    /// The note of a union that has no marriage to hold it.
    UnionNote {
        partner: Option<PersonId>,
        note: String,
    },
    /// A media of the person, other than their picture.
    Media {
        path: String,
    },
    EventMedia {
        event: EventId,
        path: String,
    },
    UnionMedia {
        partner: Option<PersonId>,
        path: String,
    },
    /// A second birth or death, imported as a custom event of that name.
    SecondEvent {
        event: EventId,
    },
    /// Other parents than those imported, with the kind of link.
    OtherParents {
        parents: Vec<PersonId>,
        kind: String,
    },
    /// The imported parents are not their birth parents.
    ParentsKind {
        kind: String,
    },
    /// Parents who would make the person their own ancestor.
    ParentsInLoop {
        parents: Vec<PersonId>,
    },
}

/// A detail of a place that its name does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceDetail {
    Coordinates { latitude: String, longitude: String },
    Note(String),
    Structure(StructureText),
}

/// Something not imported that belongs to no person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtherLeftover {
    /// The file names an encoding the import could not follow.
    Encoding(String),
    /// The note of the whole file.
    FileNote(String),
    /// A line that could not be read.
    Line(String),
    Structure(StructureText),
    /// A structure of a source.
    Source {
        title: String,
        text: StructureText,
    },
    SourceMedia {
        title: String,
        path: String,
    },
    UnusedSource {
        title: String,
    },
    UnusedNote(String),
    UnusedMedia {
        path: String,
    },
}

/// The report of the import that built `tree`.
pub fn report(
    l: &Localizer,
    tree: &FamilyTree,
    leftovers: &Leftovers,
    header: &ReportHeader,
) -> String {
    let left_out = LeftOut {
        persons: leftovers
            .persons
            .iter()
            .map(|(person, items)| {
                let texts = items
                    .iter()
                    .map(|item| person_item(l, tree, item))
                    .collect();
                (*person, texts)
            })
            .collect(),
        places: leftovers
            .places
            .iter()
            .map(|(place, details)| place_item(l, tree, *place, details))
            .collect(),
        other: leftovers
            .other
            .iter()
            .map(|item| other_item(l, item))
            .collect(),
    };
    geneiced_import::report::report(l, tree, msg::IMPORT_REPORT_TITLE_GEDCOM, header, &left_out)
}

fn person_item(l: &Localizer, tree: &FamilyTree, item: &PersonLeftover) -> String {
    let partner = |partner: &Option<PersonId>| {
        partner.map_or_else(|| l.text(msg::UNKNOWN), |p| person_name(l, tree, p))
    };
    let names = |persons: &[PersonId]| {
        let names: Vec<String> = persons
            .iter()
            .map(|person| person_name(l, tree, *person))
            .collect();
        if names.is_empty() {
            l.text(msg::UNKNOWN)
        } else {
            names.join(", ")
        }
    };
    match item {
        PersonLeftover::Structure(text) => structure(l, text),
        PersonLeftover::Event { event, text } => l.format(
            msg::IMPORT_REPORT_EVENT_STRUCTURE,
            &[
                ("event", event_name(l, tree, *event).into()),
                ("text", text.as_str().into()),
            ],
        ),
        PersonLeftover::Union {
            partner: other,
            text,
        } => l.format(
            msg::IMPORT_REPORT_UNION_STRUCTURE,
            &[
                ("name", partner(other).into()),
                ("text", text.as_str().into()),
            ],
        ),
        PersonLeftover::UnionNote {
            partner: other,
            note,
        } => l.format(
            msg::IMPORT_REPORT_UNION_NOTE,
            &[
                ("name", partner(other).into()),
                ("note", note.as_str().into()),
            ],
        ),
        PersonLeftover::Media { path } => media(l, path),
        PersonLeftover::EventMedia { event, path } => l.format(
            msg::IMPORT_REPORT_MEDIA_EVENT,
            &[
                ("event", event_name(l, tree, *event).into()),
                ("path", path.as_str().into()),
            ],
        ),
        PersonLeftover::UnionMedia {
            partner: other,
            path,
        } => l.format(
            msg::IMPORT_REPORT_MEDIA_UNION,
            &[
                ("name", partner(other).into()),
                ("path", path.as_str().into()),
            ],
        ),
        PersonLeftover::SecondEvent { event } => l.format(
            msg::IMPORT_REPORT_SECOND_EVENT,
            &[("event", event_name(l, tree, *event).into())],
        ),
        PersonLeftover::OtherParents { parents, kind } if kind.is_empty() => l.format(
            msg::IMPORT_REPORT_OTHER_PARENTS,
            &[("names", names(parents).into())],
        ),
        PersonLeftover::OtherParents { parents, kind } => l.format(
            msg::IMPORT_REPORT_OTHER_PARENTS_KIND,
            &[
                ("names", names(parents).into()),
                ("kind", kind.as_str().into()),
            ],
        ),
        PersonLeftover::ParentsKind { kind } => l.format(
            msg::IMPORT_REPORT_PARENTS_KIND,
            &[("kind", kind.as_str().into())],
        ),
        PersonLeftover::ParentsInLoop { parents } => l.format(
            msg::IMPORT_REPORT_PARENTS_LOOP,
            &[("names", names(parents).into())],
        ),
    }
}

fn structure(l: &Localizer, text: &str) -> String {
    l.format(msg::IMPORT_REPORT_STRUCTURE, &[("text", text.into())])
}

fn media(l: &Localizer, path: &str) -> String {
    l.format(msg::IMPORT_REPORT_MEDIA, &[("path", path.into())])
}

fn place_item(l: &Localizer, tree: &FamilyTree, place: PlaceId, details: &[PlaceDetail]) -> String {
    let details: Vec<String> = details
        .iter()
        .map(|detail| match detail {
            PlaceDetail::Coordinates {
                latitude,
                longitude,
            } => l.format(
                msg::IMPORT_REPORT_COORDINATES,
                &[
                    ("latitude", latitude.as_str().into()),
                    ("longitude", longitude.as_str().into()),
                ],
            ),
            PlaceDetail::Note(note) => l.format(
                msg::IMPORT_REPORT_PLACE_NOTE,
                &[("value", note.as_str().into())],
            ),
            PlaceDetail::Structure(text) => text.clone(),
        })
        .collect();
    let name = tree
        .place(place)
        .map_or_else(|| l.text(msg::UNKNOWN), |place| place.name.clone());
    l.format(
        msg::IMPORT_REPORT_PLACE,
        &[
            ("name", name.into()),
            ("details", details.join(", ").into()),
        ],
    )
}

fn other_item(l: &Localizer, item: &OtherLeftover) -> String {
    match item {
        OtherLeftover::Encoding(name) if name.is_empty() => {
            l.text(msg::IMPORT_REPORT_ENCODING_UNKNOWN)
        }
        OtherLeftover::Encoding(name) => l.format(
            msg::IMPORT_REPORT_ENCODING,
            &[("name", name.as_str().into())],
        ),
        OtherLeftover::FileNote(note) => l.format(
            msg::IMPORT_REPORT_FILE_NOTE,
            &[("note", note.as_str().into())],
        ),
        OtherLeftover::Line(line) => {
            l.format(msg::IMPORT_REPORT_LINE, &[("text", line.as_str().into())])
        }
        OtherLeftover::Structure(text) => structure(l, text),
        OtherLeftover::Source { title, text } => l.format(
            msg::IMPORT_REPORT_SOURCE_STRUCTURE,
            &[
                ("title", title.as_str().into()),
                ("text", text.as_str().into()),
            ],
        ),
        OtherLeftover::SourceMedia { title, path } => l.format(
            msg::IMPORT_REPORT_SOURCE_MEDIA,
            &[
                ("title", title.as_str().into()),
                ("path", path.as_str().into()),
            ],
        ),
        OtherLeftover::UnusedSource { title } => l.format(
            msg::IMPORT_REPORT_UNUSED_SOURCE,
            &[("title", title.as_str().into())],
        ),
        OtherLeftover::UnusedNote(note) => l.format(
            msg::IMPORT_REPORT_UNUSED_NOTE,
            &[("note", note.as_str().into())],
        ),
        OtherLeftover::UnusedMedia { path } => media(l, path),
    }
}
