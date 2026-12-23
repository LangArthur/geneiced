//! What events and facts are made of: dates, places, notes, sources, media
//! and the other persons.

use geneiced_core::PersonId;
use geneiced_i18n::{MessageId, msg};

use super::Builder;
use crate::import::labels::{self, Role};
use crate::import::report::{OtherLeftover, PlaceDetail};
use crate::import::structure::Node;

const NOTES: [&str; 2] = ["NOTE", "SNOTE"];
/// What GEDCOM 7 points to when there is no record, such as a source known
/// only by the page cited.
const NO_RECORD: &str = "VOID";

/// The details of an event, a fact or a source.
#[derive(Debug, Default)]
pub(super) struct Details {
    /// The value of the fact itself.
    pub(super) value: String,
    pub(super) date: Option<RawDate>,
    pub(super) place: Option<RawPlace>,
    /// The labelled lines of the fields Geneiced has no place for, then of
    /// the roles.
    pub(super) lines: Vec<String>,
    pub(super) associates: Vec<Associate>,
    pub(super) notes: Vec<String>,
    pub(super) sources: Vec<String>,
    pub(super) media: Vec<MediaFile>,
    /// What has no place in Geneiced.
    pub(super) unused: Vec<String>,
}

impl Details {
    /// Whether there is nothing to keep in an event.
    pub(super) fn is_empty(&self) -> bool {
        self.value.is_empty()
            && self.date.is_none()
            && self.place.is_none()
            && self.lines.is_empty()
            && self.associates.is_empty()
            && self.notes.is_empty()
            && self.sources.is_empty()
            && self.media.is_empty()
            && self.unused.is_empty()
    }
}

/// A date as the file writes it.
#[derive(Debug)]
pub(super) struct RawDate {
    pub(super) text: String,
    /// The date in words, since GEDCOM 7.
    pub(super) phrase: String,
}

#[derive(Debug)]
pub(super) struct RawPlace {
    pub(super) name: String,
    pub(super) details: Vec<PlaceDetail>,
}

/// Another person of an event.
#[derive(Debug, Clone, Copy)]
pub(super) struct Associate {
    pub(super) person: PersonId,
    /// Whether a line names their role.
    pub(super) has_line: bool,
}

/// A media file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MediaFile {
    pub(super) path: String,
    pub(super) title: String,
    /// Whether it is a picture Geneiced can show (PNG or JPEG).
    pub(super) is_picture: bool,
    /// Whether the file marks it as the main one.
    pub(super) is_main: bool,
}

impl MediaFile {
    pub(super) fn description(&self) -> String {
        match (self.path.is_empty(), self.title.is_empty()) {
            (_, true) => self.path.clone(),
            (true, false) => self.title.clone(),
            (false, false) => format!("{} ({})", self.path, self.title),
        }
    }
}

impl<'a> Builder<'a> {
    /// The details of an event or a fact about `persons`.
    pub(super) fn details(&mut self, node: &'a Node, persons: &[PersonId]) -> Details {
        let mut details = Details::default();
        if node.text() != "Y" {
            details.value = node.text().to_owned();
        }
        for child in &node.children {
            self.add_detail(node, child, persons, &mut details);
        }
        details
    }

    fn add_detail(
        &mut self,
        parent: &Node,
        node: &'a Node,
        persons: &[PersonId],
        details: &mut Details,
    ) {
        let label = match node.tag.as_str() {
            "AGE" => Some(msg::IMPORT_LINE_AGE),
            "AGNC" => Some(msg::IMPORT_LINE_AGENCY),
            "CAUS" => Some(msg::IMPORT_LINE_CAUSE),
            "TIME" => Some(msg::IMPORT_LINE_TIME),
            "PHON" | "EMAIL" | "EMAI" | "FAX" | "WWW" => Some(msg::IMPORT_LINE_CONTACT),
            _ => None,
        };
        if let Some(label) = label {
            self.add_line(details, label, node.text());
            self.leave_children(node, &[], details);
            return;
        }
        match node.tag.as_str() {
            "DATE" if details.date.is_none() => self.add_date(node, details),
            "PLAC" if details.place.is_none() => self.add_place(node, details),
            "TYPE" => {
                let is_name = matches!(parent.tag.as_str(), "EVEN" | "FACT");
                let is_ceremony = parent.tag == "MARR" && labels::ceremony(node.text()).is_some();
                if !is_name && !is_ceremony {
                    self.add_line(details, msg::IMPORT_LINE_TYPE, node.text());
                }
            }
            "ADDR" => self.add_line(details, msg::IMPORT_LINE_ADDRESS, &address(node)),
            "RELI" => {
                let line = self.l.format(
                    msg::IMPORT_LINE_FACT,
                    &[
                        ("name", self.l.text(msg::IMPORT_FACT_RELIGION).into()),
                        ("value", node.text().into()),
                    ],
                );
                details.lines.push(line);
            }
            tag @ ("HUSB" | "WIFE") if node.child("AGE").is_some() => {
                let label = if tag == "HUSB" {
                    msg::IMPORT_LINE_HUSBAND_AGE
                } else {
                    msg::IMPORT_LINE_WIFE_AGE
                };
                self.add_line(details, label, node.child_text("AGE"));
                self.leave_children(node, &["AGE"], details);
            }
            "ASSO" | "_ASSO" => self.add_associate(node, persons, details),
            "NOTE" | "SNOTE" => {
                let note = self.note(node, &mut details.unused);
                details.notes.extend(note);
            }
            "SOUR" => self.add_source(node, details),
            "OBJE" => details.media.extend(self.media_files(node)),
            tag if labels::is_technical(tag) => {}
            _ => details.unused.push(self.describe(node)),
        }
    }

    fn add_line(&self, details: &mut Details, label: MessageId, value: &str) {
        if !value.is_empty() {
            details.lines.push(self.line(label, value));
        }
    }

    /// Leaves out the substructures not `read`.
    fn leave_children(&self, node: &Node, read: &[&str], details: &mut Details) {
        for child in &node.children {
            let tag = child.tag.as_str();
            if !read.contains(&tag) && !labels::is_technical(tag) {
                details.unused.push(self.describe(child));
            }
        }
    }

    fn add_date(&self, node: &Node, details: &mut Details) {
        let phrase = node.child_text("PHRASE");
        if !node.text().is_empty() || !phrase.is_empty() {
            details.date = Some(RawDate {
                text: node.text().to_owned(),
                phrase: phrase.to_owned(),
            });
        }
        // Without a date, the phrase is kept by the import warning.
        if !node.text().is_empty() {
            self.add_line(details, msg::IMPORT_LINE_DATE_PHRASE, phrase);
        }
        self.add_line(details, msg::IMPORT_LINE_TIME, node.child_text("TIME"));
        self.leave_children(node, &["PHRASE", "TIME"], details);
    }

    fn add_place(&mut self, node: &'a Node, details: &mut Details) {
        // Empty jurisdictions are left out: "Lyon,,Rhône,,France".
        let name = node
            .text()
            .split(',')
            .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let mut place = Vec::new();
        for child in &node.children {
            match child.tag.as_str() {
                "FORM" | "LANG" => {}
                "MAP" if child.child("LATI").is_some() && child.child("LONG").is_some() => {
                    place.push(PlaceDetail::Coordinates {
                        latitude: child.child_text("LATI").to_owned(),
                        longitude: child.child_text("LONG").to_owned(),
                    });
                }
                tag if NOTES.contains(&tag) => {
                    let note = self.note(child, &mut details.unused);
                    place.extend(note.map(PlaceDetail::Note));
                }
                tag if labels::is_technical(tag) => {}
                _ => place.push(PlaceDetail::Structure(self.describe(child))),
            }
        }
        if name.is_empty() {
            if !place.is_empty() {
                details.unused.push(self.describe(node));
            }
            return;
        }
        details.place = Some(RawPlace {
            name,
            details: place,
        });
    }

    /// Another person of an event about `persons`, or a person linked to
    /// another one.
    pub(super) fn add_associate(
        &mut self,
        node: &'a Node,
        persons: &[PersonId],
        details: &mut Details,
    ) {
        let role_node = node.child("ROLE").or_else(|| node.child("RELA"));
        let (role, phrase) = role_node
            .map(|role| (role.text(), role.child_text("PHRASE")))
            .unwrap_or_default();
        let role = labels::role(role, phrase);
        let person = self.records.person(node);
        let sex = person
            .and_then(|person| self.person(person))
            .map(|person| person.sex)
            .unwrap_or_default();
        let role = match role {
            Role::Unknown => None,
            Role::Message(message) => {
                let sex = match sex {
                    geneiced_core::Sex::Male => "male",
                    geneiced_core::Sex::Female => "female",
                    geneiced_core::Sex::Unknown => "other",
                };
                Some(self.l.format(message, &[("sex", sex.into())]))
            }
            Role::Named(name) => Some(name.to_owned()),
        };
        // A person who is not in the file may be named in words.
        let name = match person {
            Some(person) => self.person_name(person),
            None => node.child_text("PHRASE").to_owned(),
        };
        if name.is_empty() {
            details.unused.push(self.describe(node));
            return;
        }
        let mut comments = Vec::new();
        for child in &node.children {
            match child.tag.as_str() {
                "ROLE" | "RELA" | "TYPE" => {}
                "PHRASE" if person.is_none() => {}
                "PHRASE" => comments.push(child.text().to_owned()),
                "SOUR" => self.add_source(child, details),
                tag if NOTES.contains(&tag) => {
                    comments.extend(self.note(child, &mut details.unused));
                }
                tag if labels::is_technical(tag) => {}
                _ => details.unused.push(self.describe(child)),
            }
        }
        let comments = comments.join(", ");
        let has_line = role.is_some() || person.is_none() || !comments.is_empty();
        if has_line {
            let role = role.unwrap_or_else(|| self.l.text(msg::IMPORT_ROLE_ASSOCIATED));
            details.lines.push(self.role_line(role, name, &comments));
        }
        if let Some(person) = person
            && !persons.contains(&person)
        {
            match details
                .associates
                .iter_mut()
                .find(|associate| associate.person == person)
            {
                Some(known) => known.has_line |= has_line,
                None => details.associates.push(Associate { person, has_line }),
            }
        }
    }

    /// "role: name (comments)".
    pub(super) fn role_line(&self, role: String, name: String, comments: &str) -> String {
        if comments.is_empty() {
            return self.l.format(
                msg::IMPORT_LINE_ROLE,
                &[("role", role.into()), ("name", name.into())],
            );
        }
        self.l.format(
            msg::IMPORT_LINE_ROLE_DETAILS,
            &[
                ("role", role.into()),
                ("name", name.into()),
                ("details", comments.into()),
            ],
        )
    }

    /// The text of a note, written in place or in a record of its own.
    pub(super) fn note(&mut self, node: &'a Node, unused: &mut Vec<String>) -> Option<String> {
        let holder = match self.records.other(node, &NOTES) {
            Some((xref, record)) => {
                self.used.insert(xref);
                record
            }
            None if node.pointer().is_some() => {
                unused.push(self.describe(node));
                return None;
            }
            None => node,
        };
        for child in &holder.children {
            let tag = child.tag.as_str();
            if !matches!(tag, "MIME" | "LANG") && !labels::is_technical(tag) {
                unused.push(self.describe(child));
            }
        }
        (!holder.text().is_empty()).then(|| holder.text().to_owned())
    }

    /// The files of a media, written in place or in a record of its own.
    pub(super) fn media_files(&mut self, node: &'a Node) -> Vec<MediaFile> {
        match self.records.other(node, &["OBJE"]) {
            Some((xref, record)) => {
                self.used.insert(xref);
                files_of(record, node)
            }
            None => files_of(node, node),
        }
    }

    /// A source cited: the text of its record, then what the citation adds.
    pub(super) fn add_source(&mut self, node: &'a Node, details: &mut Details) {
        let record = self.records.other(node, &["SOUR"]);
        let mut lines = Vec::new();
        let line = |lines: &mut Vec<String>, label: MessageId, value: &str| {
            if !value.is_empty() {
                lines.push(self.l.format(label, &[("value", value.into())]));
            }
        };
        match record {
            Some((_, record)) => {
                lines.push(source_title(record).to_owned());
                line(
                    &mut lines,
                    msg::IMPORT_SOURCE_AUTHOR,
                    record.child_text("AUTH"),
                );
                line(
                    &mut lines,
                    msg::IMPORT_SOURCE_PUBLICATION,
                    record.child_text("PUBL"),
                );
            }
            None if node.pointer().is_some_and(|xref| xref != NO_RECORD) => {
                details.unused.push(self.describe(node));
                return;
            }
            None => lines.push(node.text().to_owned()),
        }
        if let Some((xref, record)) = record {
            self.used.insert(xref);
            for repository in record.all("REPO") {
                self.add_repository(repository, &mut lines);
            }
        }
        for child in &node.children {
            let text = child.text();
            match child.tag.as_str() {
                "PAGE" => lines.push(self.line(msg::IMPORT_SOURCE_PAGE, text)),
                "QUAY" => lines.push(self.line(msg::IMPORT_SOURCE_QUALITY, text)),
                "DATA" => {
                    for part in &child.children {
                        match part.tag.as_str() {
                            "DATE" => lines.push(self.line(msg::IMPORT_SOURCE_DATE, part.text())),
                            "TEXT" => {
                                lines.push(self.line(msg::IMPORT_SOURCE_CITATION, part.text()));
                            }
                            _ => details.unused.push(self.describe(part)),
                        }
                    }
                }
                "TEXT" => lines.push(self.line(msg::IMPORT_SOURCE_CITATION, text)),
                "OBJE" => details.media.extend(self.media_files(child)),
                tag if NOTES.contains(&tag) => {
                    lines.extend(self.note(child, &mut details.unused));
                }
                tag if labels::is_technical(tag) => {}
                _ => details.unused.push(self.describe(child)),
            }
        }
        if let Some((_, record)) = record {
            for child in &record.children {
                match child.tag.as_str() {
                    "TEXT" => {
                        lines.push(self.line(msg::IMPORT_SOURCE_TRANSCRIPTION, child.text()));
                    }
                    tag if NOTES.contains(&tag) => {
                        lines.extend(self.note(child, &mut details.unused));
                    }
                    _ => {}
                }
            }
        }
        lines.retain(|line| !line.is_empty());
        let text = lines.join("\n");
        if !text.is_empty() && !details.sources.contains(&text) {
            details.sources.push(text);
        }
    }

    fn add_repository(&mut self, node: &'a Node, lines: &mut Vec<String>) {
        let name = match self.records.other(node, &["REPO"]) {
            Some((xref, record)) => {
                self.used.insert(xref);
                record.child_text("NAME")
            }
            None => node.text(),
        };
        if !name.is_empty() {
            lines.push(self.line(msg::IMPORT_SOURCE_REPOSITORY, name));
        }
        for reference in node.all("CALN").filter(|node| !node.text().is_empty()) {
            lines.push(self.line(msg::IMPORT_SOURCE_REFERENCE, reference.text()));
        }
    }

    /// What the texts of the events do not hold of a source record.
    pub(super) fn add_source_leftovers(
        &self,
        record: &Node,
        used: bool,
        other: &mut Vec<OtherLeftover>,
    ) {
        let title = source_title(record).to_owned();
        if !used {
            other.push(OtherLeftover::UnusedSource {
                title: if title.is_empty() {
                    self.describe(record)
                } else {
                    title
                },
            });
            return;
        }
        for child in &record.children {
            match child.tag.as_str() {
                "TITL" | "AUTH" | "PUBL" | "REPO" | "TEXT" => {}
                "ABBR" if child.text() == title => {}
                "OBJE" => {
                    let media = self
                        .records
                        .other(child, &["OBJE"])
                        .map_or(child, |(_, record)| record);
                    other.extend(files_of(media, child).iter().map(|file| {
                        OtherLeftover::SourceMedia {
                            title: title.clone(),
                            path: file.description(),
                        }
                    }));
                }
                tag if NOTES.contains(&tag) || labels::is_technical(tag) => {}
                _ => other.push(OtherLeftover::Source {
                    title: title.clone(),
                    text: self.describe(child),
                }),
            }
        }
    }
}

fn source_title(record: &Node) -> &str {
    match record.child_text("TITL") {
        "" => record.child_text("ABBR"),
        title => title,
    }
}

/// The files of the media `record`, used by `link`.
pub(super) fn files_of(record: &Node, link: &Node) -> Vec<MediaFile> {
    let is_main = [link, record]
        .iter()
        .any(|node| node.child_text("_PRIM").eq_ignore_ascii_case("Y"));
    let title = |node: &Node| node.child_text("TITL").to_owned();
    let files: Vec<MediaFile> = record
        .all("FILE")
        .filter(|file| !file.text().is_empty())
        .map(|file| {
            let form = match file.child_text("FORM") {
                "" => record.child_text("FORM"),
                form => form,
            };
            MediaFile {
                path: file.text().to_owned(),
                title: match title(file) {
                    empty if empty.is_empty() => title(record),
                    title => title,
                },
                is_picture: is_picture(file.text(), form),
                is_main,
            }
        })
        .collect();
    if !files.is_empty() {
        return files;
    }
    let name = match (title(record), link.pointer()) {
        (title, _) if !title.is_empty() => title,
        (_, Some(xref)) => format!("@{xref}@"),
        _ => "OBJE".to_owned(),
    };
    vec![MediaFile {
        path: String::new(),
        title: name,
        is_picture: false,
        is_main,
    }]
}

/// Whether a file is a PNG or JPEG picture, by its extension or its format
/// (an extension or a media type).
fn is_picture(path: &str, form: &str) -> bool {
    let extension = path.rsplit('.').next().unwrap_or_default();
    let form = form.rsplit('/').next().unwrap_or_default();
    [extension, form].iter().any(|name| {
        ["jpg", "jpeg", "jpe", "png"]
            .iter()
            .any(|known| name.trim().eq_ignore_ascii_case(known))
    })
}

/// An address on one line; its parts are used when it has no text of its
/// own.
pub(super) fn address(node: &Node) -> String {
    let lines: Vec<&str> = if node.text().is_empty() {
        ["ADR1", "ADR2", "ADR3", "POST", "CITY", "STAE", "CTRY"]
            .iter()
            .map(|tag| node.child_text(tag))
            .collect()
    } else {
        node.text().lines().map(str::trim).collect()
    };
    lines
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A text followed by a note, a blank line between them.
pub(super) fn join_note(text: String, note: &str) -> String {
    let note = note.trim_end();
    match (text.is_empty(), note.is_empty()) {
        (_, true) => text,
        (true, false) => note.to_owned(),
        (false, false) => format!("{text}\n\n{note}"),
    }
}
