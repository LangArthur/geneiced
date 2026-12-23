//! What an import leaves out, and how the import report describes it.

use std::collections::BTreeMap;

use geneiced_core::{EventId, FamilyTree, PersonId, PlaceId};
use geneiced_i18n::{Localizer, msg};
use geneiced_import::report::{event_name, person_name};
use geneiced_import::{LeftOut, ReportHeader};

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

/// The leftover report of an imported tree.
pub fn report(
    l: &Localizer,
    tree: &FamilyTree,
    leftovers: &Leftovers,
    header: &ReportHeader,
) -> String {
    let mut left_out = LeftOut {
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
            .filter_map(|place| place_item(l, tree, place))
            .collect(),
        other: Vec::new(),
    };
    if leftovers.root_not_found {
        let name = person_name(l, tree, tree.root());
        left_out
            .other
            .push(l.format(msg::IMPORT_REPORT_ROOT_NOT_FOUND, &[("name", name.into())]));
    }
    left_out
        .other
        .extend(leftovers.other.iter().map(|item| other_item(l, item)));
    geneiced_import::report::report(l, tree, msg::IMPORT_REPORT_TITLE, header, &left_out)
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
            let event = event_name(l, tree, *event);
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
            let event = event_name(l, tree, *event);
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
