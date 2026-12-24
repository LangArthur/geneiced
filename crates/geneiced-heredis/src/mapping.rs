//! Building a Geneiced tree from the records of a Heredis file.
//!
//! Every person is imported: those linked to the root person by parents
//! and children form the family tree, the others are outside persons. The
//! rules (see `CLAUDE.md`, "Heredis import"):
//!
//! - names: first names split on spaces, nicknames on commas; an alternate
//!   name of type 4 is the married name, the others are nicknames; the title
//!   is the noble title; name prefix and suffix go into the notes;
//! - families from the parent fields, the father in the first slot;
//! - births, baptisms and deaths are built-in events, civil and religious
//!   marriages are marriages with their ceremony, every other type is a
//!   custom type with its French Heredis name; an event of a union is about
//!   both partners; the persons sharing a census or a residence are linked to
//!   it, the other persons linked to an event are its other persons, their
//!   role written in its description;
//! - a union with no child and no marriage gets an undated marriage;
//! - the fields with no Geneiced equivalent are labelled lines of the
//!   description; the sources cited make the source text;
//! - every date the import changed or could not read gets an import warning.
//!
//! What is not imported is kept in [`Leftovers`] for the report.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use geneiced_core::{
    CustomEventType, Event, EventId, EventKind, EventPlace, EventTypeId, FamilyTree, ImportIssue,
    ImportSubject, ImportWarning, ImportWarningId, ParentSlot, Participants, Person, PersonId,
    Place, PlaceId, TreeParts,
};
use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_import::read_date;

use crate::error::HeredisError;
use crate::names::{
    KindOf, RoleName, french_type_name, is_sharing_role, kind_of, role_name, sentence_case, sex,
    sex_key,
};
use crate::reader::{
    AlternateName, Code, EventLink, HeredisEvent, HeredisFile, HeredisPlace, Individual, Media,
    MediaLink, MediaOwner, Owner, Source, Union,
};
use crate::report::{Leftovers, OtherLeftover, PersonLeftover, PlaceLeftover};

/// A tree built from a Heredis file, before its pictures are copied.
#[derive(Debug, Clone)]
pub struct ImportedTree {
    pub tree: FamilyTree,
    /// The picture of each person who has one in Heredis, to copy into the
    /// tree's folder.
    pub pictures: Vec<PictureCandidate>,
    pub leftovers: Leftovers,
}

/// The picture Heredis gives a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureCandidate {
    pub person: PersonId,
    /// The path Heredis stored, as it is.
    pub path: String,
    pub file_name: String,
    /// The small copy of the picture kept in the Heredis file (JPEG).
    pub thumbnail: Option<Vec<u8>>,
}

impl PictureCandidate {
    /// Where the picture file may be, in order: the path Heredis stored,
    /// then the `Media` folder beside the Heredis file (`heredis_file`).
    pub fn locations(&self, heredis_file: &Path) -> Vec<PathBuf> {
        let mut locations = Vec::new();
        if !self.path.is_empty() {
            locations.push(PathBuf::from(&self.path));
        }
        if !self.file_name.is_empty()
            && let Some(folder) = heredis_file.parent()
        {
            locations.push(folder.join(MEDIA_DIR).join(&self.file_name));
        }
        locations
    }
}

/// The folder Heredis keeps media in, beside its file.
const MEDIA_DIR: &str = "Media";

/// Builds the tree named `name` from a Heredis file, writing the texts the
/// import adds (description lines, source texts) in the language of `l`.
pub fn build_tree(
    file: &HeredisFile,
    name: &str,
    l: &Localizer,
) -> Result<ImportedTree, HeredisError> {
    let mut builder = Builder::new(file, l);
    builder.add_persons();
    let root = builder.root()?;
    builder.add_events();
    builder.add_unions();
    builder.add_media();
    builder.add_person_links();
    builder.add_unused_records();
    let links = builder.parent_links();

    let mut parts = TreeParts {
        name: name.trim().to_owned(),
        root: Some(root),
        persons: builder.persons,
        events: builder.events,
        places: builder.places,
        event_types: builder.event_types,
        import_warnings: builder.warnings,
        ..TreeParts::default()
    };
    parts.set_parent_links(links);
    let tree = FamilyTree::from_parts(parts)
        .map_err(|error| HeredisError::Inconsistent(error.to_string()))?;
    Ok(ImportedTree {
        tree,
        pictures: builder.pictures,
        leftovers: builder.leftovers,
    })
}

struct Builder<'a> {
    file: &'a HeredisFile,
    l: &'a Localizer,
    persons: Vec<Person>,
    person_ids: HashMap<Code, PersonId>,
    unions: HashMap<Code, &'a Union>,
    places_by_code: HashMap<Code, &'a HeredisPlace>,
    events: Vec<Event>,
    /// The imported event of each Heredis event.
    event_ids: HashMap<Code, EventId>,
    /// The index in `events` of the first marriage of each union.
    union_marriages: HashMap<Code, usize>,
    event_types: Vec<CustomEventType>,
    type_ids: HashMap<String, EventTypeId>,
    places: Vec<Place>,
    place_ids: HashMap<Code, Option<PlaceId>>,
    /// The sources cited by an imported event.
    cited: HashSet<Code>,
    warnings: Vec<ImportWarning>,
    pictures: Vec<PictureCandidate>,
    leftovers: Leftovers,
}

impl<'a> Builder<'a> {
    fn new(file: &'a HeredisFile, l: &'a Localizer) -> Self {
        Self {
            file,
            l,
            persons: Vec::with_capacity(file.individuals.len()),
            person_ids: HashMap::with_capacity(file.individuals.len()),
            unions: file
                .unions
                .iter()
                .map(|union| (union.code, union))
                .collect(),
            places_by_code: file
                .places
                .iter()
                .map(|place| (place.code, place))
                .collect(),
            events: Vec::with_capacity(file.events.len()),
            event_ids: HashMap::with_capacity(file.events.len()),
            union_marriages: HashMap::new(),
            event_types: Vec::new(),
            type_ids: HashMap::new(),
            places: Vec::new(),
            place_ids: HashMap::new(),
            cited: HashSet::new(),
            warnings: Vec::new(),
            pictures: Vec::new(),
            leftovers: Leftovers::default(),
        }
    }

    fn line(&self, message: MessageId, value: &str) -> String {
        self.l.format(message, &[("value", value.into())])
    }

    /// The person imported for a Heredis person, if any.
    fn person_id(&self, code: Option<Code>) -> Option<PersonId> {
        code.and_then(|code| self.person_ids.get(&code)).copied()
    }

    /// Persons are numbered from 1 in the order of their Heredis
    /// identifiers.
    fn person(&self, id: PersonId) -> Option<&Person> {
        usize::try_from(id.raw() - 1)
            .ok()
            .and_then(|index| self.persons.get(index))
    }

    fn add_persons(&mut self) {
        for (index, individual) in self.file.individuals.iter().enumerate() {
            let id = PersonId::from_raw(i64::try_from(index + 1).unwrap_or(i64::MAX));
            self.person_ids.insert(individual.code, id);
        }
        let mut alternates: HashMap<Code, Vec<&AlternateName>> = HashMap::new();
        for name in &self.file.alternate_names {
            alternates.entry(name.person).or_default().push(name);
        }
        for individual in &self.file.individuals {
            let Some(&id) = self.person_ids.get(&individual.code) else {
                continue;
            };
            let names = alternates.remove(&individual.code).unwrap_or_default();
            let person = self.person_of(id, individual, &names);
            self.persons.push(person);
            self.add_flags(id, individual);
        }
    }

    fn person_of(
        &self,
        id: PersonId,
        individual: &Individual,
        alternates: &[&AlternateName],
    ) -> Person {
        let mut nicknames = split_list(&individual.nicknames);
        let mut married_name = None;
        for alternate in alternates {
            let last_name = alternate.last_name.trim();
            if alternate.kind == 4 && married_name.is_none() && !last_name.is_empty() {
                married_name = Some(last_name.to_owned());
                continue;
            }
            let name = [alternate.first_names.trim(), last_name]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if !name.is_empty() {
                nicknames.push(name);
            }
            nicknames.extend(split_list(&alternate.nickname));
        }
        let mut seen = HashSet::new();
        nicknames.retain(|nickname| seen.insert(nickname.clone()));

        let mut notes = Vec::new();
        if !individual.prefix.trim().is_empty() {
            notes.push(self.line(msg::IMPORT_LINE_PREFIX, individual.prefix.trim()));
        }
        if !individual.suffix.trim().is_empty() {
            notes.push(self.line(msg::IMPORT_LINE_SUFFIX, individual.suffix.trim()));
        }
        if !individual.note.trim().is_empty() {
            notes.push(individual.note.trim().to_owned());
        }
        let title = individual.title.trim();
        Person {
            id,
            first_names: individual
                .first_names
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            last_name: individual.last_name.trim().to_owned(),
            married_name,
            nicknames,
            sex: sex(individual.sex),
            professions: split_list(&individual.profession),
            noble_title: (!title.is_empty()).then(|| title.to_owned()),
            alive: false,
            picture: None,
            notes: notes.join("\n"),
        }
        .normalized()
    }

    fn add_flags(&mut self, id: PersonId, individual: &Individual) {
        let flags = individual.flags;
        let leftovers = [
            flags
                .no_descendants
                .then_some(PersonLeftover::NoDescendants),
            flags.no_union.then_some(PersonLeftover::NoUnion),
            (flags.signature != 0).then_some(PersonLeftover::Signature(flags.signature)),
            (flags.filiation != 0).then_some(PersonLeftover::Filiation(flags.filiation)),
            flags
                .father_not_found
                .then_some(PersonLeftover::FatherNotFound),
            flags
                .mother_not_found
                .then_some(PersonLeftover::MotherNotFound),
            flags.confidential.then_some(PersonLeftover::Confidential),
        ];
        for leftover in leftovers.into_iter().flatten() {
            self.leftovers.person(id, leftover);
        }
    }

    /// Heredis' root person (de cujus), else the first person.
    fn root(&mut self) -> Result<PersonId, HeredisError> {
        if let Some(root) = self.person_id(self.file.root) {
            return Ok(root);
        }
        let first = self.persons.first().ok_or(HeredisError::NoPerson)?.id;
        self.leftovers.root_not_found = true;
        Ok(first)
    }

    /// The links from each child to the parents in its two slots.
    fn parent_links(&self) -> Vec<(PersonId, ParentSlot, PersonId)> {
        let mut links = Vec::new();
        for individual in &self.file.individuals {
            let Some(&child) = self.person_ids.get(&individual.code) else {
                continue;
            };
            for (slot, parent) in [
                (ParentSlot::First, individual.father),
                (ParentSlot::Second, individual.mother),
            ] {
                if let Some(parent) = self.person_id(parent) {
                    links.push((child, slot, parent));
                }
            }
        }
        links
    }

    fn event_type(&mut self, name: String) -> EventTypeId {
        if let Some(id) = self.type_ids.get(&name) {
            return *id;
        }
        let id =
            EventTypeId::from_raw(i64::try_from(self.event_types.len() + 1).unwrap_or(i64::MAX));
        self.event_types.push(CustomEventType {
            id,
            name: name.clone(),
        });
        self.type_ids.insert(name, id);
        id
    }

    /// The place record of a Heredis place, created when first used.
    fn place(&mut self, code: Option<Code>) -> Option<PlaceId> {
        let code = code?;
        if let Some(id) = self.place_ids.get(&code) {
            return *id;
        }
        let place = self.places_by_code.get(&code).copied();
        let id = place.and_then(|place| {
            let name = place_name(place)?;
            let id = PlaceId::from_raw(i64::try_from(self.places.len() + 1).unwrap_or(i64::MAX));
            // What the name does not hold already.
            let detail = |value: &str| {
                let value = value.trim();
                if value == name {
                    String::new()
                } else {
                    value.to_owned()
                }
            };
            let leftover = PlaceLeftover {
                place: id,
                region: detail(&place.region),
                code: detail(&place.place_code),
                coordinates: place.latitude.zip(place.longitude),
                note: place.note.trim().to_owned(),
            };
            if !leftover.is_empty() {
                self.leftovers.places.push(leftover);
            }
            self.places.push(Place { id, name });
            Some(id)
        });
        self.place_ids.insert(code, id);
        id
    }

    fn add_warning(&mut self, subject: ImportSubject, issue: ImportIssue, original: &str) {
        let id =
            ImportWarningId::from_raw(i64::try_from(self.warnings.len() + 1).unwrap_or(i64::MAX));
        self.warnings.push(ImportWarning {
            id,
            subject,
            issue,
            original: original.trim().to_owned(),
        });
    }

    fn add_events(&mut self) {
        let mut links: HashMap<Code, Vec<&EventLink>> = HashMap::new();
        for link in &self.file.event_links {
            links.entry(link.event).or_default().push(link);
        }
        let sources: HashMap<Code, &Source> = self
            .file
            .sources
            .iter()
            .map(|source| (source.code, source))
            .collect();
        let mut citations: HashMap<Code, Vec<(&Source, &str)>> = HashMap::new();
        for citation in &self.file.citations {
            if let Some(source) = sources.get(&citation.source) {
                citations
                    .entry(citation.event)
                    .or_default()
                    .push((source, citation.text.as_str()));
            }
        }
        let mut unique: HashSet<(PersonId, EventKind)> = HashSet::new();
        for event in &self.file.events {
            let links = links.remove(&event.code).unwrap_or_default();
            let citations = citations.remove(&event.code).unwrap_or_default();
            self.add_event(event, &links, &citations, &mut unique);
        }
    }

    fn add_event(
        &mut self,
        event: &HeredisEvent,
        links: &[&EventLink],
        citations: &[(&Source, &str)],
        unique: &mut HashSet<(PersonId, EventKind)>,
    ) {
        let mut participants: Vec<PersonId> = match event.owner {
            Owner::Person(code) => self.person_id(Some(code)).into_iter().collect(),
            Owner::Union(code) => self
                .unions
                .get(&code)
                .map(|union| {
                    [union.first, union.second]
                        .into_iter()
                        .filter_map(|partner| self.person_id(partner))
                        .collect()
                })
                .unwrap_or_default(),
        };
        let Some(&first) = participants.first() else {
            self.leftovers
                .other
                .push(OtherLeftover::EventWithoutPerson {
                    event: french_type_name(event.kind, &event.kind_name),
                    date: event.date.trim().to_owned(),
                });
            return;
        };
        let id = EventId::from_raw(i64::try_from(self.events.len() + 1).unwrap_or(i64::MAX));
        let (mut kind, mut ceremony) = match kind_of(event.kind) {
            // A birth or death of a union would be about two persons.
            KindOf::BuiltIn(kind, ceremony) if kind.allows_participants(participants.len()) => {
                (kind, ceremony)
            }
            _ => {
                let name = french_type_name(event.kind, &event.kind_name);
                (EventKind::Custom(self.event_type(name)), None)
            }
        };
        // Geneiced keeps one birth and one death per person: another one is
        // imported as a custom event of its name.
        if kind.is_unique_per_person() && !unique.insert((first, kind)) {
            let name = french_type_name(event.kind, &event.kind_name);
            kind = EventKind::Custom(self.event_type(name));
            ceremony = None;
            self.leftovers
                .person(first, PersonLeftover::SecondEvent { event: id });
        }

        let mut associates = Vec::new();
        let mut roles = Vec::new();
        for link in links {
            let Some(person) = self.person_id(Some(link.person)) else {
                continue;
            };
            if !participants.contains(&person) {
                if is_sharing_role(link.role) && kind.can_be_linked() {
                    // Listed before with another role: now sharing the event.
                    associates.retain(|associate| *associate != person);
                    participants.push(person);
                } else if !associates.contains(&person) {
                    associates.push(person);
                }
            }
            if let Some(line) = self.role_line(link, person) {
                roles.push(line);
            }
        }

        let read = read_date(&event.date);
        for issue in &read.issues {
            self.add_warning(ImportSubject::EventDate(id), *issue, &event.date);
        }
        let place = self.place(event.place);
        let description = self.description(event, roles);
        let source = citations
            .iter()
            .map(|(source, citation)| self.source_text(source, citation))
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        self.cited
            .extend(citations.iter().map(|(source, _)| source.code));

        let Some(participants) = Participants::new(participants) else {
            return;
        };
        let mut imported = Event::new(id, kind, participants);
        imported.date = read.date;
        imported.place = place.map(EventPlace::Record);
        imported.description = description;
        imported.source = source;
        imported.ceremony = ceremony;
        imported.associates = associates;
        if let (Owner::Union(union), EventKind::Marriage) = (event.owner, kind) {
            self.union_marriages
                .entry(union)
                .or_insert(self.events.len());
        }
        self.event_ids.insert(event.code, id);
        self.events.push(imported);
    }

    /// The line naming the role of a person linked to an event, with the
    /// comment and age Heredis gives them.
    fn role_line(&self, link: &EventLink, person: PersonId) -> Option<String> {
        let person = self.person(person)?;
        let mut details = Vec::new();
        let role = match role_name(link.role) {
            RoleName::None => return None,
            RoleName::Message(message) => self
                .l
                .format(message, &[("sex", sex_key(person.sex).into())]),
            RoleName::Household if !link.title.trim().is_empty() => link.title.trim().to_owned(),
            RoleName::Household => self.l.text(msg::IMPORT_ROLE_HOUSEHOLD),
            RoleName::Code(code) => self
                .l
                .format(msg::IMPORT_ROLE_OTHER, &[("code", code.into())]),
        };
        if role_name(link.role) != RoleName::Household && !link.title.trim().is_empty() {
            details.push(link.title.trim().to_owned());
        }
        if !link.comment.trim().is_empty() {
            details.push(link.comment.trim().to_owned());
        }
        if !link.age.trim().is_empty() {
            details.push(self.line(msg::IMPORT_LINK_AGE, link.age.trim()));
        }
        let name = self.l.person_name(person);
        Some(if details.is_empty() {
            self.l.format(
                msg::IMPORT_LINE_ROLE,
                &[("role", role.into()), ("name", name.into())],
            )
        } else {
            self.l.format(
                msg::IMPORT_LINE_ROLE_DETAILS,
                &[
                    ("role", role.into()),
                    ("name", name.into()),
                    ("details", details.join(", ").into()),
                ],
            )
        })
    }

    /// The labelled lines of the fields Geneiced has no place for, the roles,
    /// then the Heredis note.
    fn description(&self, event: &HeredisEvent, roles: Vec<String>) -> String {
        let fields = [
            (msg::IMPORT_LINE_TITLE, &event.title),
            (msg::IMPORT_LINE_TIME, &event.time),
            (msg::IMPORT_LINE_PRECISE_PLACE, &event.subdivision),
            (msg::IMPORT_LINE_CAUSE, &event.cause),
            (msg::IMPORT_LINE_AGE, &event.age),
            (msg::IMPORT_LINE_HUSBAND_AGE, &event.husband_age),
            (msg::IMPORT_LINE_WIFE_AGE, &event.wife_age),
        ];
        let mut lines: Vec<String> = fields
            .into_iter()
            .filter(|(_, value)| !value.trim().is_empty())
            .map(|(message, value)| self.line(message, value.trim()))
            .collect();
        lines.extend(roles);
        if event.to_search {
            lines.push(self.l.text(msg::IMPORT_LINE_TO_SEARCH));
        }
        if event.private {
            lines.push(self.l.text(msg::IMPORT_LINE_PRIVATE));
        }
        join_note(lines.join("\n"), &event.note)
    }

    /// The text of a source cited by an event.
    fn source_text(&self, source: &Source, citation: &str) -> String {
        let mut lines = Vec::new();
        for value in [&source.title, &source.document] {
            if !value.trim().is_empty() {
                lines.push(value.trim().to_owned());
            }
        }
        let labelled = [
            (msg::IMPORT_SOURCE_REFERENCE, &source.reference),
            (msg::IMPORT_SOURCE_ARCHIVE, &source.archive),
            (msg::IMPORT_SOURCE_REPOSITORY, &source.repository),
            (msg::IMPORT_SOURCE_DATE, &source.date),
        ];
        for (message, value) in labelled {
            if !value.trim().is_empty() {
                lines.push(self.line(message, value.trim()));
            }
        }
        if !source.url.trim().is_empty() {
            lines.push(source.url.trim().to_owned());
        }
        if !citation.trim().is_empty() {
            lines.push(self.line(msg::IMPORT_SOURCE_CITATION, citation.trim()));
        }
        if !source.note.trim().is_empty() {
            lines.push(source.note.trim().to_owned());
        }
        if !source.transcription.trim().is_empty() {
            lines.push(self.line(
                msg::IMPORT_SOURCE_TRANSCRIPTION,
                source.transcription.trim(),
            ));
        }
        lines.join("\n")
    }

    /// The marriages unions need: their kind and note go to their first
    /// marriage; a union with no child and no marriage gets an undated one.
    fn add_unions(&mut self) {
        let mut with_children: HashSet<Code> = HashSet::new();
        let mut couples: HashSet<(Option<Code>, Option<Code>)> = HashSet::new();
        for individual in &self.file.individuals {
            with_children.extend(individual.parents_union);
            if individual.father.is_some() || individual.mother.is_some() {
                couples.insert((individual.father, individual.mother));
            }
        }
        for union in &self.file.unions {
            let partners: Vec<PersonId> = [union.first, union.second]
                .into_iter()
                .filter_map(|partner| self.person_id(partner))
                .collect();
            let kind = (union.kind != 0 && !union.kind_name.trim().is_empty())
                .then(|| sentence_case(&union.kind_name));
            let kind_line = kind
                .as_deref()
                .map(|kind| self.line(msg::IMPORT_LINE_UNION, kind));
            let note = union.note.trim();
            if let Some(event) = self
                .union_marriages
                .get(&union.code)
                .and_then(|index| self.events.get_mut(*index))
            {
                let mut text = event.description.clone();
                for addition in kind_line
                    .into_iter()
                    .chain((!note.is_empty()).then(|| note.to_owned()))
                {
                    if !text.is_empty() {
                        text.push_str("\n\n");
                    }
                    text.push_str(&addition);
                }
                event.description = text;
                continue;
            }
            let has_children = with_children.contains(&union.code)
                || couples.contains(&(union.first, union.second));
            if !has_children && let Some(participants) = Participants::new(partners.clone()) {
                let id =
                    EventId::from_raw(i64::try_from(self.events.len() + 1).unwrap_or(i64::MAX));
                let mut marriage = Event::new(id, EventKind::Marriage, participants);
                marriage.description = join_note(kind_line.unwrap_or_default(), note);
                self.union_marriages.insert(union.code, self.events.len());
                self.events.push(marriage);
                continue;
            }
            // A union with children and no marriage: the family links the
            // partners; its kind and note stay in the report.
            let Some(&first) = partners.first() else {
                if !note.is_empty() {
                    self.leftovers.other.push(OtherLeftover::UnionNote {
                        note: note.to_owned(),
                    });
                }
                continue;
            };
            let partner = partners.get(1).copied();
            if let Some(kind) = kind {
                self.leftovers
                    .person(first, PersonLeftover::UnionKind { partner, kind });
            }
            if !note.is_empty() {
                self.leftovers.person(
                    first,
                    PersonLeftover::UnionNote {
                        partner,
                        note: note.to_owned(),
                    },
                );
            }
        }
    }

    /// The pictures of the persons, and the media left in the report.
    fn add_media(&mut self) {
        let media: HashMap<Code, &Media> = self.file.media.iter().map(|m| (m.code, m)).collect();
        let sources: HashMap<Code, &Source> = self
            .file
            .sources
            .iter()
            .map(|source| (source.code, source))
            .collect();
        let mut person_media: HashMap<PersonId, Vec<(usize, &MediaLink)>> = HashMap::new();
        for (index, link) in self.file.media_links.iter().enumerate() {
            let Some(item) = media.get(&link.media) else {
                continue;
            };
            let path = media_path(item);
            match link.owner {
                MediaOwner::Person(code) => match self.person_id(Some(code)) {
                    Some(person) => person_media.entry(person).or_default().push((index, link)),
                    None => self
                        .leftovers
                        .other
                        .push(OtherLeftover::UnattachedMedia { path }),
                },
                MediaOwner::Event(code) => {
                    let event = self.event_ids.get(&code).copied();
                    let owner = event.and_then(|event| {
                        usize::try_from(event.raw() - 1)
                            .ok()
                            .and_then(|index| self.events.get(index))
                            .map(|imported| imported.participants.first())
                    });
                    match (event, owner) {
                        (Some(event), Some(person)) => self
                            .leftovers
                            .person(person, PersonLeftover::EventMedia { event, path }),
                        _ => self
                            .leftovers
                            .other
                            .push(OtherLeftover::UnattachedMedia { path }),
                    }
                }
                MediaOwner::Union(code) => {
                    let partners: Vec<PersonId> = self
                        .unions
                        .get(&code)
                        .map(|union| {
                            [union.first, union.second]
                                .into_iter()
                                .filter_map(|partner| self.person_id(partner))
                                .collect()
                        })
                        .unwrap_or_default();
                    match partners.first() {
                        Some(&first) => self.leftovers.person(
                            first,
                            PersonLeftover::UnionMedia {
                                partner: partners.get(1).copied(),
                                path,
                            },
                        ),
                        None => self
                            .leftovers
                            .other
                            .push(OtherLeftover::UnattachedMedia { path }),
                    }
                }
                MediaOwner::Source(code) => {
                    let title = sources
                        .get(&code)
                        .map(|source| source.title.trim().to_owned())
                        .unwrap_or_default();
                    self.leftovers
                        .other
                        .push(OtherLeftover::SourceMedia { title, path });
                }
                MediaOwner::Place(code) => {
                    let name = self
                        .places_by_code
                        .get(&code)
                        .and_then(|place| place_name(place))
                        .unwrap_or_default();
                    self.leftovers
                        .other
                        .push(OtherLeftover::PlaceMedia { name, path });
                }
            }
        }
        let mut persons: Vec<PersonId> = person_media.keys().copied().collect();
        persons.sort();
        for person in persons {
            let mut links = person_media.remove(&person).unwrap_or_default();
            // The main media first, then in Heredis' order.
            links.sort_by_key(|(index, link)| (!link.main, link.order, *index));
            let mut chosen = false;
            for (_, link) in links {
                let Some(item) = media.get(&link.media) else {
                    continue;
                };
                if !chosen && is_picture(item) {
                    chosen = true;
                    self.pictures.push(PictureCandidate {
                        person,
                        path: item.path.trim().to_owned(),
                        file_name: item.file_name.trim().to_owned(),
                        thumbnail: item.thumbnail.clone(),
                    });
                } else {
                    self.leftovers.person(
                        person,
                        PersonLeftover::Media {
                            path: media_path(item),
                        },
                    );
                }
            }
        }
    }

    fn add_person_links(&mut self) {
        for link in &self.file.person_links {
            if let (Some(from), Some(to)) = (
                self.person_id(Some(link.from)),
                self.person_id(Some(link.to)),
            ) {
                self.leftovers.person(
                    from,
                    PersonLeftover::Link {
                        other: to,
                        kind: link.kind,
                        comment: link.comment.trim().to_owned(),
                    },
                );
            }
        }
    }

    /// Places no event uses, sources no imported event cites.
    fn add_unused_records(&mut self) {
        for place in &self.file.places {
            if !self.place_ids.contains_key(&place.code)
                && let Some(name) = place_name(place)
            {
                self.leftovers
                    .other
                    .push(OtherLeftover::UnusedPlace { name });
            }
        }
        for source in &self.file.sources {
            if !self.cited.contains(&source.code) && !source.title.trim().is_empty() {
                self.leftovers.other.push(OtherLeftover::UnusedSource {
                    title: source.title.trim().to_owned(),
                });
            }
        }
    }
}

/// The parts of a comma-separated list.
fn split_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A text followed by a note, a blank line between them.
fn join_note(text: String, note: &str) -> String {
    let note = note.trim();
    match (text.is_empty(), note.is_empty()) {
        (_, true) => text,
        (true, false) => note.to_owned(),
        (false, false) => format!("{text}\n\n{note}"),
    }
}

/// "Ville, Département, Pays", the known parts only; the region or the code
/// when nothing else is known.
fn place_name(place: &HeredisPlace) -> Option<String> {
    let parts: Vec<&str> = [&place.city, &place.department, &place.country]
        .into_iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    if !parts.is_empty() {
        return Some(parts.join(", "));
    }
    [&place.region, &place.place_code]
        .into_iter()
        .map(|part| part.trim())
        .find(|part| !part.is_empty())
        .map(str::to_owned)
}

fn media_path(media: &Media) -> String {
    if media.path.trim().is_empty() {
        media.file_name.trim().to_owned()
    } else {
        media.path.trim().to_owned()
    }
}

/// Whether a media is a picture Geneiced can show (PNG or JPEG).
fn is_picture(media: &Media) -> bool {
    [&media.file_name, &media.path].into_iter().any(|name| {
        let name = name.trim().to_lowercase();
        [".jpg", ".jpeg", ".png"]
            .iter()
            .any(|extension| name.ends_with(extension))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_names_keep_the_known_parts() {
        let place = HeredisPlace {
            city: " Brumeval ".into(),
            department: "Haute-Brume".into(),
            country: "France".into(),
            region: "Brumes".into(),
            ..HeredisPlace::default()
        };
        assert_eq!(
            place_name(&place).as_deref(),
            Some("Brumeval, Haute-Brume, France")
        );
        let region = HeredisPlace {
            region: "Brumes".into(),
            place_code: "99".into(),
            ..HeredisPlace::default()
        };
        assert_eq!(place_name(&region).as_deref(), Some("Brumes"));
        assert_eq!(place_name(&HeredisPlace::default()), None);
    }

    #[test]
    fn pictures_are_looked_for_where_heredis_stored_them_then_beside_the_file() {
        let picture = PictureCandidate {
            person: PersonId::from_raw(1),
            path: "C:/Photos/aubin.jpg".into(),
            file_name: "aubin.jpg".into(),
            thumbnail: None,
        };
        let file = Path::new("trees")
            .join("Valbrume.hmw")
            .join("Valbrume.heredis");
        assert_eq!(
            picture.locations(&file),
            [
                PathBuf::from("C:/Photos/aubin.jpg"),
                Path::new("trees")
                    .join("Valbrume.hmw")
                    .join("Media")
                    .join("aubin.jpg"),
            ]
        );
        let unnamed = PictureCandidate {
            path: String::new(),
            file_name: String::new(),
            ..picture
        };
        assert!(unnamed.locations(&file).is_empty());
    }

    #[test]
    fn lists_notes_and_pictures() {
        assert_eq!(split_list(" le Grand, , Bibi "), ["le Grand", "Bibi"]);
        assert_eq!(join_note(String::new(), " Note "), "Note");
        assert_eq!(join_note("Cause: x".into(), ""), "Cause: x");
        assert_eq!(join_note("Cause: x".into(), "Note"), "Cause: x\n\nNote");
        let picture = Media {
            file_name: "Portrait.JPG".into(),
            ..Media::default()
        };
        assert!(is_picture(&picture));
        let scan = Media {
            path: "D:/scans/act.pdf".into(),
            ..Media::default()
        };
        assert!(!is_picture(&scan));
        assert_eq!(media_path(&scan), "D:/scans/act.pdf");
    }
}
