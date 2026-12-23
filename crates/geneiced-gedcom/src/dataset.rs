//! The GEDCOM 7 data stream of a tree.
//!
//! | Geneiced | GEDCOM 7 |
//! | --- | --- |
//! | person | `INDI` record, the root person first |
//! | first names, last name, nicknames | `NAME Given /Last/` with `GIVN`, `SURN` and `NICK` |
//! | married name | a second `NAME` of `TYPE MARRIED` |
//! | sex | `SEX M`, `F` or `U` |
//! | professions | one `OCCU` each |
//! | title of nobility | `TITL` (a noble person with an unknown title has none) |
//! | notes | `NOTE` |
//! | profile picture | `OBJE` record (GEDZIP only) |
//! | a person's parents | `FAM` record: first slot `HUSB`, second slot `WIFE`, whatever their sex |
//! | birth, baptism, death | `BIRT`, `BAPM`, `DEAT` |
//! | person marked as alive | `NO DEAT` up to the day of the export |
//! | marriage | `MARR` in the partners' family; with one partner, in a family of its own |
//! | civil or religious marriage | `TYPE Civil` or `TYPE Religious` of the `MARR` |
//! | custom event | `EVEN` with its `TYPE` |
//! | other persons of an event | `ASSO` of the event, with `ROLE OTHER` (their role is not recorded) |
//! | baptism or custom event shared by several persons | the event in the record of each of them, the others as `ASSO` with `ROLE OTHER` |
//! | event description | `NOTE` of the event |
//! | event source | `SOUR` record (its text as `TITL`), one per distinct text |
//! | place | `PLAC` |
//!
//! Persons, events, places and sources are exported whole: there is no
//! filtering. Events with neither date nor place get the `Y` payload where
//! GEDCOM allows it, which states that they happened.

use std::collections::HashMap;

use geneiced_core::{Ceremony, Event, EventKind, EventPlace, Person, PersonId, PictureFile, Sex};

use crate::date::{Timestamp, date_value};
use crate::lines::{Lines, RecordKind, Xref};
use crate::media;
use crate::plan::{Family, Plan};

/// Product identifier written in the header.
const PRODUCT: &str = "GENEICED";
const PRODUCT_NAME: &str = "Geneiced";
/// `TYPE` of a custom event whose name is missing; never expected, since
/// the tree refuses empty type names.
const UNNAMED_TYPE: &str = "Event";

/// Writes the data stream of a planned export. Only the pictures in
/// `pictures` are referenced, in that order.
pub(crate) fn write<'t>(
    plan: &Plan<'t>,
    created: Option<Timestamp>,
    pictures: &[&'t PictureFile],
) -> String {
    let mut writer = Writer {
        plan,
        created,
        lines: Lines::new(),
        persons: plan
            .persons
            .iter()
            .enumerate()
            .map(|(index, person)| (person.id, Xref::new(RecordKind::Individual, index)))
            .collect(),
        sources: HashMap::new(),
        source_texts: Vec::new(),
        pictures: pictures
            .iter()
            .enumerate()
            .map(|(index, picture)| (*picture, Xref::new(RecordKind::Multimedia, index)))
            .collect(),
    };
    writer.header();
    for person in &plan.persons {
        writer.individual(person);
    }
    for (index, family) in plan.families.iter().enumerate() {
        writer.family(index, family);
    }
    for picture in pictures {
        writer.multimedia(picture);
    }
    writer.sources();
    writer.lines.tag(0, "TRLR");
    writer.lines.finish()
}

#[derive(Debug)]
struct Writer<'p, 't> {
    plan: &'p Plan<'t>,
    created: Option<Timestamp>,
    lines: Lines,
    persons: HashMap<PersonId, Xref>,
    /// Source records, numbered in order of first use.
    sources: HashMap<&'t str, Xref>,
    source_texts: Vec<&'t str>,
    pictures: HashMap<&'t PictureFile, Xref>,
}

impl<'t> Writer<'_, 't> {
    fn header(&mut self) {
        let lines = &mut self.lines;
        lines.tag(0, "HEAD");
        lines.tag(1, "GEDC");
        lines.line(2, "VERS", "7.0");
        lines.line(1, "SOUR", PRODUCT);
        lines.line(2, "VERS", env!("CARGO_PKG_VERSION"));
        lines.line(2, "NAME", PRODUCT_NAME);
        if let Some(created) = self.created {
            lines.line(1, "DATE", &created.date_exact());
            lines.line(2, "TIME", &created.time());
        }
        // The name of the tree, which GEDCOM has no other place for.
        let name = self.plan.tree.name().trim();
        if !name.is_empty() {
            lines.text(1, "NOTE", name);
        }
    }

    fn individual(&mut self, person: &Person) {
        let Some(xref) = self.persons.get(&person.id).copied() else {
            return;
        };
        self.lines.record(xref, "INDI");
        self.names(person);
        self.lines.line(
            1,
            "SEX",
            match person.sex {
                Sex::Male => "M",
                Sex::Female => "F",
                Sex::Unknown => "U",
            },
        );
        for profession in person.professions.iter().map(|p| p.trim()) {
            if !profession.is_empty() {
                self.lines.line(1, "OCCU", profession);
            }
        }
        if let Some(title) = person.title().map(str::trim).filter(|t| !t.is_empty()) {
            self.lines.line(1, "TITL", title);
        }
        for event in self.plan.individual_events(person.id) {
            self.event(event, Some(person.id));
        }
        // Without a date, `NO DEAT` would state that they never die.
        if person.alive
            && let Some(created) = self.created
        {
            self.lines.line(1, "NO", "DEAT");
            self.lines
                .line(2, "DATE", &format!("TO {}", created.date_exact()));
        }
        if let Some(links) = self.plan.links(person.id) {
            if let Some(family) = links.child_of {
                self.lines
                    .pointer(1, "FAMC", Xref::new(RecordKind::Family, family));
            }
            for family in &links.partner_in {
                self.lines
                    .pointer(1, "FAMS", Xref::new(RecordKind::Family, *family));
            }
        }
        if !person.notes.trim().is_empty() {
            self.lines.text(1, "NOTE", &person.notes);
        }
        if let Some(picture) = &person.picture
            && let Some(xref) = self.pictures.get(picture).copied()
        {
            self.lines.pointer(1, "OBJE", xref);
        }
    }

    /// The birth name with the nicknames, then the married name.
    fn names(&mut self, person: &Person) {
        let given = person.given_names().unwrap_or_default();
        let surname = person.surname().unwrap_or_default();
        if !given.is_empty() || !surname.is_empty() || !person.nicknames.is_empty() {
            self.lines.line(1, "NAME", &personal_name(&given, surname));
            self.name_pieces(&given, surname);
            for nickname in &person.nicknames {
                self.lines.line(2, "NICK", nickname);
            }
        }
        if let Some(married) = &person.married_name {
            self.lines.line(1, "NAME", &personal_name(&given, married));
            self.lines.line(2, "TYPE", "MARRIED");
            self.name_pieces(&given, married);
        }
    }

    fn name_pieces(&mut self, given: &str, surname: &str) {
        if !given.is_empty() {
            self.lines.line(2, "GIVN", given);
        }
        if !surname.is_empty() {
            self.lines.line(2, "SURN", surname);
        }
    }

    fn family(&mut self, index: usize, family: &Family<'t>) {
        self.lines
            .record(Xref::new(RecordKind::Family, index), "FAM");
        for (tag, partner) in [("HUSB", family.husband), ("WIFE", family.wife)] {
            if let Some(xref) = partner.and_then(|id| self.persons.get(&id).copied()) {
                self.lines.pointer(1, tag, xref);
            }
        }
        for child in &family.children {
            if let Some(xref) = self.persons.get(child).copied() {
                self.lines.pointer(1, "CHIL", xref);
            }
        }
        for event in family.events.iter().copied() {
            self.event(event, None);
        }
    }

    /// An event at level 1, in the record of `owner` or in a family
    /// (`None`).
    fn event(&mut self, event: &'t Event, owner: Option<PersonId>) {
        let tree = self.plan.tree;
        let date = date_value(&event.date);
        let place = event.place.as_ref().and_then(|place| match place {
            EventPlace::Record(id) => tree.place(*id).map(|place| place.name.as_str()),
            EventPlace::FreeText(text) => Some(text.as_str()),
        });
        let place = place.map(str::trim).filter(|place| !place.is_empty());

        let tag = match event.kind {
            EventKind::Birth => "BIRT",
            EventKind::Baptism => "BAPM",
            EventKind::Marriage => "MARR",
            EventKind::Death => "DEAT",
            EventKind::Custom(_) => "EVEN",
        };
        if let EventKind::Custom(id) = event.kind {
            // `EVEN` has a free-text payload; its kind goes in `TYPE`.
            self.lines.tag(1, tag);
            let name = tree
                .event_type(id)
                .map(|event_type| event_type.name.trim())
                .filter(|name| !name.is_empty())
                .unwrap_or(UNNAMED_TYPE);
            self.lines.line(2, "TYPE", name);
        } else if date.is_none() && place.is_none() {
            // Without a date or a place, only `Y` states that it happened.
            self.lines.line(1, tag, "Y");
        } else {
            self.lines.tag(1, tag);
        }
        if let Some(ceremony) = event.ceremony {
            let name = match ceremony {
                Ceremony::Civil => "Civil",
                Ceremony::Religious => "Religious",
            };
            self.lines.line(2, "TYPE", name);
        }

        if let Some(date) = date {
            self.lines.line(2, "DATE", &date);
        }
        if let Some(place) = place {
            self.lines.line(2, "PLAC", place);
        }
        // In a person's record, the other persons the event is shared with
        // come first, then its other persons.
        let shared = owner
            .into_iter()
            .flat_map(|owner| event.participants.others(owner));
        for person in shared.chain(event.associates.iter().copied()) {
            if let Some(xref) = self.persons.get(&person).copied() {
                self.lines.pointer(2, "ASSO", xref);
                self.lines.line(3, "ROLE", "OTHER");
            }
        }
        if !event.description.trim().is_empty() {
            self.lines.text(2, "NOTE", event.description.trim());
        }
        let source = event.source.trim();
        if !source.is_empty() {
            let xref = self.source(source);
            self.lines.pointer(2, "SOUR", xref);
        }
    }

    /// The source record of a text, created on first use.
    fn source(&mut self, text: &'t str) -> Xref {
        let next = self.source_texts.len();
        *self.sources.entry(text).or_insert_with(|| {
            self.source_texts.push(text);
            Xref::new(RecordKind::Source, next)
        })
    }

    fn sources(&mut self) {
        for (index, text) in self.source_texts.iter().enumerate() {
            self.lines
                .record(Xref::new(RecordKind::Source, index), "SOUR");
            self.lines.text(1, "TITL", text);
        }
    }

    fn multimedia(&mut self, picture: &PictureFile) {
        let Some(xref) = self.pictures.get(picture).copied() else {
            return;
        };
        self.lines.record(xref, "OBJE");
        self.lines.line(1, "FILE", &media::file_path(picture));
        self.lines.line(2, "FORM", media::media_type(picture));
    }
}

/// The `NAME` payload: the given names, then the surname between slashes.
/// An unknown surname is written `//`, so that the given names are not read
/// as one.
///
/// GEDCOM has no way to write a slash inside a name: it is replaced by the
/// similar-looking U+2215 in the payload, while `GIVN` and `SURN` keep the
/// text as typed.
fn personal_name(given: &str, surname: &str) -> String {
    let piece = |text: &str| text.replace('/', "\u{2215}");
    if given.is_empty() {
        format!("/{}/", piece(surname))
    } else {
        format!("{} /{}/", piece(given), piece(surname))
    }
}

#[cfg(test)]
mod tests;
