//! Building a Geneiced tree from the records of a GEDCOM file.
//!
//! | GEDCOM | Geneiced |
//! | --- | --- |
//! | `INDI` record | person; those not linked to the root person are outside persons |
//! | `NAME`, `GIVN`, `SURN`, `NICK` | first names, last name, nicknames |
//! | a `NAME` of `TYPE MARRIED`, `_MARNM` | married name |
//! | any other `NAME` | nickname |
//! | `NPFX`, `NSFX` | labelled lines of the notes |
//! | `OCCU` | profession, and an event when it has a date |
//! | `TITL` | title of nobility, and an event when it has a date |
//! | `NO DEAT` | alive, unless it stops before the date of the file |
//! | `BIRT`; `BAPM`, `CHR`, `CHRA`; `DEAT`; `MARR` | birth, baptism, death, marriage |
//! | `EVEN` | custom event of its `TYPE` |
//! | another fact (`BURI`, `RELI`, `RESI`...) | custom event when it has a date, else a labelled line of the notes |
//! | another event of a `FAM` (`DIV`, `ENGA`...) | custom event shared by both partners |
//! | `ASSO` of an event | other person of the event, their role in its description |
//! | `ASSO` of a person | labelled line of the notes |
//! | `SOUR` of an event | source of the event |
//! | `SOUR` of a person or of their name | labelled line of the notes |
//! | `FAM` record | family: `HUSB` in the first slot, `WIFE` in the second, a man always on the left of a woman |
//! | `FAM` without child nor marriage | undated marriage |
//! | `OBJE` | profile picture: the one marked as main, else the first |
//!
//! The same event in the records of several persons, each naming the others
//! (how Geneiced exports a shared event), is imported once.
//!
//! What has no place in Geneiced is kept in [`Leftovers`] for the report,
//! record-keeping structures aside.

mod details;
mod families;
mod records;
mod shared;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use geneiced_core::search::fold;
use geneiced_core::{
    CustomEventType, Date, Event, EventId, EventKind, EventPlace, EventTypeId, Family, FamilyTree,
    ImportIssue, ImportSubject, ImportWarning, ImportWarningId, Participants, Person, PersonId,
    Place, PlaceId, Sex, TreeParts,
};
use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_import::read_date;

use crate::import::GedcomError;
use crate::import::file::GedcomFile;
use crate::import::labels;
use crate::import::names::{Name, NameKind, split_list};
use crate::import::report::{Leftovers, OtherLeftover, PersonLeftover, PlaceDetail};
use crate::import::structure::Node;
use details::{Details, MediaFile, join_note};
use records::Records;

/// A tree built from a GEDCOM file, before its pictures are copied.
#[derive(Debug, Clone)]
pub struct ImportedTree {
    pub tree: FamilyTree,
    /// The picture of each person who has one, to copy into the tree's
    /// folder.
    pub pictures: Vec<PictureCandidate>,
    pub leftovers: Leftovers,
}

/// The picture a file gives a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureCandidate {
    pub person: PersonId,
    /// The path or URL of the picture, as the file writes it.
    pub file: String,
}

/// Builds the tree named `name` from a file, writing the texts the import
/// adds (types of events, labels) in the language of `l`. Persons are
/// numbered from 1 in the order of the file, so that `root` can be chosen in
/// a tree built before; the first person is the root person without it.
pub fn build_tree(
    file: &GedcomFile,
    name: &str,
    root: Option<PersonId>,
    l: &Localizer,
) -> Result<ImportedTree, GedcomError> {
    let mut builder = Builder::new(file, l);
    builder.add_persons();
    let first = builder.persons.first().ok_or(GedcomError::NoPerson)?.id;
    let root = root
        .filter(|root| builder.person(*root).is_some())
        .unwrap_or(first);
    builder.add_facts();
    builder.merge_shared_events();
    builder.add_families();
    builder.add_unused_records();
    builder.write_notes();

    let tree = FamilyTree::from_parts(TreeParts {
        name: name.trim().to_owned(),
        root: Some(root),
        persons: builder.persons,
        families: builder.families,
        family_children: builder.family_children,
        events: builder.events,
        places: builder.places,
        event_types: builder.event_types,
        import_warnings: builder.warnings,
        ..TreeParts::default()
    })
    .map_err(|error| GedcomError::Inconsistent(error.to_string()))?;
    Ok(ImportedTree {
        tree,
        pictures: builder.pictures,
        leftovers: builder.leftovers,
    })
}

/// The notes of a person while the tree is built.
#[derive(Debug, Default)]
struct PersonNotes {
    /// Labelled lines, each once.
    lines: Vec<String>,
    /// The notes of the file.
    texts: Vec<String>,
}

struct Builder<'a> {
    file: &'a GedcomFile,
    l: &'a Localizer,
    records: Records<'a>,
    /// Numbered from 1, in order.
    persons: Vec<Person>,
    /// The notes of each person, in the same order.
    notes: Vec<PersonNotes>,
    families: Vec<Family>,
    family_children: Vec<(PersonId, geneiced_core::FamilyId)>,
    /// In the order of their identifiers.
    events: Vec<Event>,
    next_event: i64,
    event_types: Vec<CustomEventType>,
    /// Custom types by their folded name.
    type_ids: HashMap<String, EventTypeId>,
    places: Vec<Place>,
    /// Places by their folded name.
    place_ids: HashMap<String, PlaceId>,
    /// The notes, sources, repositories and media records used.
    used: HashSet<&'a str>,
    warnings: Vec<ImportWarning>,
    pictures: Vec<PictureCandidate>,
    leftovers: Leftovers,
}

impl<'a> Builder<'a> {
    fn new(file: &'a GedcomFile, l: &'a Localizer) -> Self {
        Self {
            file,
            l,
            records: Records::new(&file.records),
            persons: Vec::new(),
            notes: Vec::new(),
            families: Vec::new(),
            family_children: Vec::new(),
            events: Vec::new(),
            next_event: 1,
            event_types: Vec::new(),
            type_ids: HashMap::new(),
            places: Vec::new(),
            place_ids: HashMap::new(),
            used: HashSet::new(),
            warnings: Vec::new(),
            pictures: Vec::new(),
            leftovers: Leftovers::default(),
        }
    }

    fn line(&self, message: MessageId, value: &str) -> String {
        self.l.format(message, &[("value", value.into())])
    }

    fn describe(&self, node: &Node) -> String {
        self.records.describe(node, &self.persons, self.l)
    }

    fn person(&self, id: PersonId) -> Option<&Person> {
        records::position(id).and_then(|index| self.persons.get(index))
    }

    fn person_mut(&mut self, id: PersonId) -> Option<&mut Person> {
        records::position(id).and_then(|index| self.persons.get_mut(index))
    }

    fn person_name(&self, id: PersonId) -> String {
        self.person(id).map_or_else(
            || self.l.text(msg::UNKNOWN),
            |person| self.l.person_name(person),
        )
    }

    fn event_mut(&mut self, id: EventId) -> Option<&mut Event> {
        let index = self.events.binary_search_by_key(&id, |event| event.id);
        index.ok().and_then(|index| self.events.get_mut(index))
    }

    /// Adds a labelled line to the notes of a person, unless they have it.
    fn note_line(&mut self, person: PersonId, line: String) {
        if let Some(notes) = records::position(person).and_then(|index| self.notes.get_mut(index))
            && !line.trim().is_empty()
            && !notes.lines.contains(&line)
        {
            notes.lines.push(line);
        }
    }

    fn left_structure(&mut self, person: PersonId, node: &Node) {
        let text = self.describe(node);
        self.leftovers
            .person(person, PersonLeftover::Structure(text));
    }

    /// The names and sex of every person, which their events and the reports
    /// name them by.
    fn add_persons(&mut self) {
        for (index, record) in self.records.individuals.iter().enumerate() {
            let mut person = Person::new(records::person_id(index));
            person.sex = match record.child_text("SEX") {
                "M" => Sex::Male,
                "F" => Sex::Female,
                _ => Sex::Unknown,
            };
            let mut notes = PersonNotes::default();
            self.read_names(record, &mut person, &mut notes);
            self.persons.push(person.normalized());
            self.notes.push(notes);
        }
    }

    fn read_names(&self, record: &Node, person: &mut Person, notes: &mut PersonNotes) {
        let mut names: Vec<Name> = record.all("NAME").map(Name::read).collect();
        let main = names
            .iter()
            .position(|name| name.kind == NameKind::Birth)
            .or_else(|| names.iter().position(|name| name.kind == NameKind::Other));
        let mut main_name = String::new();
        if let Some(main) = main {
            let name = names.remove(main);
            main_name = name.full();
            self.name_affixes(&name, notes);
            person.first_names = name.first_names;
            person.last_name = name.last_name;
            person.nicknames = name.nicknames;
            person.married_name = name.married_name;
        }
        for name in names {
            self.name_affixes(&name, notes);
            let full = name.full();
            if name.kind == NameKind::Married && person.married_name.is_none() {
                if person.first_names.is_empty() {
                    person.first_names = name.first_names;
                }
                person.married_name = Some(name.last_name);
            } else if full != main_name {
                person.nicknames.push(full);
            }
            person.nicknames.extend(name.nicknames);
        }
        let mut seen = HashSet::new();
        person
            .nicknames
            .retain(|nickname| seen.insert(nickname.clone()));
    }

    fn name_affixes(&self, name: &Name, notes: &mut PersonNotes) {
        for (message, value) in [
            (msg::IMPORT_LINE_PREFIX, &name.prefix),
            (msg::IMPORT_LINE_SUFFIX, &name.suffix),
        ] {
            let line = self.line(message, value);
            if !value.is_empty() && !notes.lines.contains(&line) {
                notes.lines.push(line);
            }
        }
    }

    /// Everything else in the records of the persons, their families aside.
    fn add_facts(&mut self) {
        for index in 0..self.records.individuals.len() {
            let record = self.records.individuals[index];
            self.add_facts_of(records::person_id(index), record);
        }
    }

    fn add_facts_of(&mut self, person: PersonId, record: &'a Node) {
        let mut unique: HashSet<EventKind> = HashSet::new();
        let mut media: Vec<MediaFile> = Vec::new();
        let mut alive = false;
        for node in &record.children {
            let tag = node.tag.as_str();
            if let Some(kind) = labels::built_in(tag) {
                self.add_built_in(person, node, kind, &mut unique);
                continue;
            }
            if let Some(label) = labels::person_fact(tag) {
                let label = self.fact_name(node, label);
                self.add_fact(&[person], node, &label);
                continue;
            }
            match tag {
                "SEX" => {
                    if !matches!(node.text(), "M" | "F" | "U" | "") {
                        self.left_structure(person, node);
                    }
                }
                "NAME" => self.add_name_details(person, node),
                "OCCU" => self.add_profession(person, node),
                "TITL" => self.add_title(person, node),
                "EVEN" => {
                    let name = self.fact_name(node, msg::IMPORT_FACT_EVENT);
                    self.add_custom_event(Participants::single(person), node, &name);
                }
                "NO" if node.text() == "DEAT" && self.is_still_true(node) => alive = true,
                "ASSO" => self.add_association(person, node),
                "NOTE" | "SNOTE" => {
                    let mut unused = Vec::new();
                    let note = self.note(node, &mut unused);
                    self.leave_all(person, unused);
                    if let Some(notes) =
                        records::position(person).and_then(|index| self.notes.get_mut(index))
                    {
                        notes.texts.extend(note);
                    }
                }
                "SOUR" => self.add_person_source(person, node),
                "OBJE" => media.extend(self.media_files(node)),
                "ADDR" => {
                    let address = details::address(node);
                    self.note_line(person, self.line(msg::IMPORT_LINE_ADDRESS, &address));
                }
                "PHON" | "EMAIL" | "EMAI" | "FAX" | "WWW" if !node.text().is_empty() => {
                    self.note_line(person, self.line(msg::IMPORT_LINE_CONTACT, node.text()));
                }
                // Read with the families.
                "FAMC" | "FAMS" => {}
                _ if labels::is_technical(tag) => {}
                _ => self.left_structure(person, node),
            }
        }
        if alive
            && !unique.contains(&EventKind::Death)
            && let Some(person) = self.person_mut(person)
        {
            person.alive = true;
        }
        self.add_picture(person, media);
    }

    fn leave_all(&mut self, person: PersonId, unused: Vec<String>) {
        for text in unused {
            self.leftovers
                .person(person, PersonLeftover::Structure(text));
        }
    }

    /// The name of a fact or an event: its own type for the generic ones.
    fn fact_name(&self, node: &Node, label: MessageId) -> String {
        match node.child_text("TYPE") {
            name if !name.is_empty() && matches!(node.tag.as_str(), "FACT" | "EVEN") => {
                name.split_whitespace().collect::<Vec<_>>().join(" ")
            }
            _ => self.l.text(label),
        }
    }

    /// Whether what `NO` denies was still true when the file was written: it
    /// has no date, or one that goes that far.
    fn is_still_true(&self, no: &Node) -> bool {
        let day = |text: &str| read_date(text).date;
        let denied = day(no.child_text("DATE"));
        let written = day(self
            .file
            .header()
            .map(|header| header.child_text("DATE"))
            .unwrap_or_default());
        let (Some(written), Some(until)) = (written.as_exact(), last_day(&denied)) else {
            return true;
        };
        until >= written.day_number()
    }

    fn add_built_in(
        &mut self,
        person: PersonId,
        node: &'a Node,
        kind: EventKind,
        unique: &mut HashSet<EventKind>,
    ) {
        // An empty structure says nothing, but for a death: many programs
        // write it for a person known to be dead.
        if is_denied(node) || (node.is_empty() && kind != EventKind::Death) {
            if is_denied(node) {
                self.left_structure(person, node);
            }
            return;
        }
        let details = self.details(node, &[person]);
        if kind == EventKind::Birth && details.is_empty() {
            return;
        }
        let participants = Participants::single(person);
        if kind.is_unique_per_person() && !unique.insert(kind) {
            // Geneiced keeps one birth and one death per person: another one
            // is imported as a custom event of its name.
            if details.is_empty() {
                return;
            }
            let name = self.l.event_kind(kind, None);
            let kind = EventKind::Custom(self.event_type(&name));
            let event = self.add_event(kind, participants, details);
            self.leftovers
                .person(person, PersonLeftover::SecondEvent { event });
            return;
        }
        self.add_event(kind, participants, details);
    }

    fn add_custom_event(
        &mut self,
        participants: Participants,
        node: &'a Node,
        name: &str,
    ) -> EventId {
        let details = self.details(node, participants.as_slice());
        let kind = EventKind::Custom(self.event_type(name));
        self.add_event(kind, participants, details)
    }

    /// A fact Geneiced has no field for, about one person or a couple: an
    /// event when it has a date, else a line of the notes of each of them.
    fn add_fact(&mut self, persons: &[PersonId], node: &'a Node, name: &str) {
        let Some(participants) = Participants::new(persons.to_vec()) else {
            return;
        };
        if is_denied(node) {
            self.left_structure(participants.first(), node);
            return;
        }
        if node.is_empty() {
            return;
        }
        let details = self.details(node, persons);
        if details.date.is_some() {
            let kind = EventKind::Custom(self.event_type(name));
            self.add_event(kind, participants, details);
        } else {
            self.add_fact_note(persons, details, name);
        }
    }

    /// Writes a fact without a date in the notes of `persons`: "name: value,
    /// place", then its other details, one per line.
    fn add_fact_note(&mut self, persons: &[PersonId], details: Details, name: &str) {
        let Some(&first) = persons.first() else {
            return;
        };
        let mut content = vec![details.value];
        let mut lines = Vec::new();
        if let Some(place) = details.place {
            content.push(place.name);
            for detail in place.details {
                match detail {
                    PlaceDetail::Note(note) => lines.push(note),
                    PlaceDetail::Structure(text) => {
                        self.leftovers
                            .person(first, PersonLeftover::Structure(text));
                    }
                    PlaceDetail::Coordinates {
                        latitude,
                        longitude,
                    } => self.leftovers.person(
                        first,
                        PersonLeftover::Structure(format!("MAP {latitude} {longitude}")),
                    ),
                }
            }
        }
        content.retain(|part| !part.is_empty());
        let mut text = if content.is_empty() {
            name.to_owned()
        } else {
            self.l.format(
                msg::IMPORT_LINE_FACT,
                &[("name", name.into()), ("value", content.join(", ").into())],
            )
        };
        lines.extend(details.lines);
        for associate in details.associates {
            if !associate.has_line {
                let name = self.person_name(associate.person);
                lines.push(self.role_line(self.l.text(msg::IMPORT_ROLE_ASSOCIATED), name, ""));
            }
        }
        lines.extend(details.notes);
        for source in details.sources {
            lines.push(self.line(msg::IMPORT_LINE_SOURCE, &source));
        }
        for line in lines {
            text.push('\n');
            text.push_str(&line);
        }
        for person in persons {
            self.note_line(*person, text.clone());
        }
        for file in details.media {
            self.leftovers.person(
                first,
                PersonLeftover::Media {
                    path: file.description(),
                },
            );
        }
        self.leave_all(first, details.unused);
    }

    /// The professions, which a date also makes an event, and other details
    /// a line of the notes.
    fn add_profession(&mut self, person: PersonId, node: &'a Node) {
        let professions = split_list(node.text());
        if let Some(person) = self.person_mut(person) {
            for profession in professions {
                let profession = geneiced_core::person::normalize_profession(&profession);
                if !person.professions.contains(&profession) {
                    person.professions.push(profession);
                }
            }
        }
        if !node.children.is_empty() {
            let name = self.l.text(msg::IMPORT_FACT_OCCUPATION);
            self.add_fact(&[person], node, &name);
        }
    }

    /// The first title is the title of nobility; the others go in the notes.
    fn add_title(&mut self, person: PersonId, node: &'a Node) {
        let title = node.text();
        let mut kept = false;
        if let Some(person) = self.person_mut(person)
            && person.noble_title.is_none()
            && !title.is_empty()
        {
            person.noble_title = Some(title.to_owned());
            kept = true;
        }
        if !kept || !node.children.is_empty() {
            let name = self.l.text(msg::IMPORT_FACT_TITLE);
            self.add_fact(&[person], node, &name);
        }
    }

    /// The notes and sources of a name; its pieces are read already.
    fn add_name_details(&mut self, person: PersonId, node: &'a Node) {
        for child in &node.children {
            match child.tag.as_str() {
                "GIVN" | "SURN" | "NICK" | "NPFX" | "SPFX" | "NSFX" | "_MARNM" => {}
                "TYPE" => {}
                "SOUR" => self.add_person_source(person, child),
                "NOTE" | "SNOTE" => {
                    let mut unused = Vec::new();
                    let note = self.note(child, &mut unused);
                    self.leave_all(person, unused);
                    if let Some(note) = note {
                        self.note_line(person, note);
                    }
                }
                tag if labels::is_technical(tag) => {}
                _ => self.left_structure(person, child),
            }
        }
    }

    fn add_person_source(&mut self, person: PersonId, node: &'a Node) {
        let mut details = Details::default();
        self.add_source(node, &mut details);
        for source in details.sources {
            self.note_line(person, self.line(msg::IMPORT_LINE_SOURCE, &source));
        }
        for file in details.media {
            self.leftovers.person(
                person,
                PersonLeftover::Media {
                    path: file.description(),
                },
            );
        }
        self.leave_all(person, details.unused);
    }

    /// A person linked to another one, not to an event.
    fn add_association(&mut self, person: PersonId, node: &'a Node) {
        let mut details = Details::default();
        self.add_associate(node, &[], &mut details);
        for associate in &details.associates {
            if !associate.has_line {
                let name = self.person_name(associate.person);
                let role = self.l.text(msg::IMPORT_ROLE_ASSOCIATED);
                details.lines.push(self.role_line(role, name, ""));
            }
        }
        for line in details.lines {
            self.note_line(person, line);
        }
        for source in details.sources {
            self.note_line(person, self.line(msg::IMPORT_LINE_SOURCE, &source));
        }
        self.leave_all(person, details.unused);
    }

    /// The profile picture, the other media going to the report.
    fn add_picture(&mut self, person: PersonId, mut media: Vec<MediaFile>) {
        media.sort_by_key(|file| !file.is_main);
        let picture = media.iter().position(|file| file.is_picture);
        for (index, file) in media.into_iter().enumerate() {
            if Some(index) == picture {
                self.pictures.push(PictureCandidate {
                    person,
                    file: file.path,
                });
            } else {
                self.leftovers.person(
                    person,
                    PersonLeftover::Media {
                        path: file.description(),
                    },
                );
            }
        }
    }

    fn event_type(&mut self, name: &str) -> EventTypeId {
        let next = EventTypeId::from_raw(records::raw_id(self.event_types.len()));
        *self.type_ids.entry(fold(name)).or_insert_with(|| {
            self.event_types.push(CustomEventType {
                id: next,
                name: name.to_owned(),
            });
            next
        })
    }

    fn place(&mut self, name: &str) -> PlaceId {
        let next = PlaceId::from_raw(records::raw_id(self.places.len()));
        *self.place_ids.entry(fold(name)).or_insert_with(|| {
            self.places.push(Place {
                id: next,
                name: name.to_owned(),
            });
            next
        })
    }

    fn add_warning(&mut self, subject: ImportSubject, issue: ImportIssue, original: &str) {
        self.warnings.push(ImportWarning {
            id: ImportWarningId::from_raw(records::raw_id(self.warnings.len())),
            subject,
            issue,
            original: original.trim().to_owned(),
        });
    }

    /// Adds an event with its details, whose persons are not `participants`.
    fn add_event(
        &mut self,
        kind: EventKind,
        participants: Participants,
        details: Details,
    ) -> EventId {
        let id = EventId::from_raw(self.next_event);
        self.next_event += 1;
        let first = participants.first();
        let mut event = Event::new(id, kind, participants);
        if let Some(date) = &details.date {
            let read = read_date(&date.text);
            event.date = read.date;
            if date.text.is_empty() {
                self.add_warning(
                    ImportSubject::EventDate(id),
                    ImportIssue::DateNotUnderstood,
                    &date.phrase,
                );
            }
            for issue in read.issues {
                self.add_warning(ImportSubject::EventDate(id), issue, &date.text);
            }
        }
        if let Some(place) = details.place {
            let place_id = self.place(&place.name);
            event.place = Some(EventPlace::Record(place_id));
            if !place.details.is_empty() {
                let known = self.leftovers.places.entry(place_id).or_default();
                for detail in place.details {
                    if !known.contains(&detail) {
                        known.push(detail);
                    }
                }
            }
        }
        let mut lines = vec![details.value];
        lines.extend(details.lines);
        lines.retain(|line| !line.is_empty());
        event.description = join_note(lines.join("\n"), &details.notes.join("\n\n"));
        event.source = details.sources.join("\n\n");
        event.associates = details
            .associates
            .iter()
            .map(|associate| associate.person)
            .collect();
        for file in details.media {
            self.leftovers.person(
                first,
                PersonLeftover::EventMedia {
                    event: id,
                    path: file.description(),
                },
            );
        }
        for text in details.unused {
            self.leftovers
                .person(first, PersonLeftover::Event { event: id, text });
        }
        self.events.push(event);
        id
    }

    /// The records nothing uses, and what could not be read at all.
    fn add_unused_records(&mut self) {
        let mut other = Vec::new();
        if let Some(name) = &self.file.unsure_encoding {
            other.push(OtherLeftover::Encoding(name.clone()));
        }
        if let Some(note) = self
            .file
            .header()
            .filter(|_| !self.file.is_from_geneiced())
            .map(|header| header.child_text("NOTE"))
            .filter(|note| !note.is_empty())
        {
            other.push(OtherLeftover::FileNote(note.to_owned()));
        }
        for record in &self.file.records[1..] {
            let used = record
                .xref
                .as_deref()
                .is_some_and(|xref| self.used.contains(xref));
            match record.tag.as_str() {
                "INDI" | "FAM" => {}
                tag if labels::is_technical(tag) => {}
                "SOUR" => self.add_source_leftovers(record, used, &mut other),
                "NOTE" | "SNOTE" if used => {}
                "NOTE" | "SNOTE" => {
                    if !record.text().is_empty() {
                        other.push(OtherLeftover::UnusedNote(record.text().to_owned()));
                    }
                }
                "OBJE" if used => {}
                "OBJE" => {
                    other.extend(details::files_of(record, record).into_iter().map(|file| {
                        OtherLeftover::UnusedMedia {
                            path: file.description(),
                        }
                    }));
                }
                "REPO"
                    if used
                        && record.children.iter().all(|child| {
                            child.tag == "NAME" || labels::is_technical(&child.tag)
                        }) => {}
                _ => other.push(OtherLeftover::Structure(self.describe(record))),
            }
        }
        other.extend(self.file.stray.iter().cloned().map(OtherLeftover::Line));
        self.leftovers.other.extend(other);
    }

    fn write_notes(&mut self) {
        for (person, notes) in self.persons.iter_mut().zip(self.notes.drain(..)) {
            person.notes = join_note(notes.lines.join("\n"), &notes.texts.join("\n\n"));
        }
    }
}

/// Whether the file says that the fact did not happen: a few programs write
/// `N` where GEDCOM has only `Y`.
fn is_denied(node: &Node) -> bool {
    node.text() == "N"
}

/// The last day a date covers, `None` when it has no end. "Before a day" is
/// how a period up to that day (`TO`) is read: that day is included.
fn last_day(date: &Date) -> Option<i64> {
    match date {
        Date::Qualified(geneiced_core::Qualifier::Before, date) => Some(date.day_number()),
        date => date.bounds().1,
    }
}
