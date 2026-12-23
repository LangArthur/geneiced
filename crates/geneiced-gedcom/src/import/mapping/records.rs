//! The records of a file by kind and identifier, and how a structure is
//! written in the report.

use std::collections::HashMap;

use geneiced_core::{Person, PersonId};
use geneiced_i18n::Localizer;

use crate::import::labels;
use crate::import::structure::{Node, Value};

/// Identifiers are numbered from 1.
pub(super) fn raw_id(index: usize) -> i64 {
    i64::try_from(index).map_or(i64::MAX, |index| index.saturating_add(1))
}

pub(super) fn person_id(index: usize) -> PersonId {
    PersonId::from_raw(raw_id(index))
}

/// The index of the record of a person.
pub(super) fn position(id: PersonId) -> Option<usize> {
    usize::try_from(id.raw().checked_sub(1)?).ok()
}

#[derive(Debug)]
pub(super) struct Records<'a> {
    pub(super) individuals: Vec<&'a Node>,
    pub(super) families: Vec<&'a Node>,
    person_ids: HashMap<&'a str, PersonId>,
    family_indices: HashMap<&'a str, usize>,
    /// The other records with an identifier.
    others: HashMap<&'a str, &'a Node>,
}

impl<'a> Records<'a> {
    pub(super) fn new(records: &'a [Node]) -> Self {
        let mut found = Self {
            individuals: Vec::new(),
            families: Vec::new(),
            person_ids: HashMap::new(),
            family_indices: HashMap::new(),
            others: HashMap::new(),
        };
        for record in records {
            let xref = record.xref.as_deref();
            match record.tag.as_str() {
                "INDI" => {
                    if let Some(xref) = xref {
                        found
                            .person_ids
                            .entry(xref)
                            .or_insert(person_id(found.individuals.len()));
                    }
                    found.individuals.push(record);
                }
                "FAM" => {
                    if let Some(xref) = xref {
                        found
                            .family_indices
                            .entry(xref)
                            .or_insert(found.families.len());
                    }
                    found.families.push(record);
                }
                _ => {
                    if let Some(xref) = xref {
                        found.others.entry(xref).or_insert(record);
                    }
                }
            }
        }
        found
    }

    /// The person a structure points to.
    pub(super) fn person(&self, node: &Node) -> Option<PersonId> {
        self.person_ids.get(node.pointer()?).copied()
    }

    /// The index of the family a structure points to.
    pub(super) fn family(&self, node: &Node) -> Option<usize> {
        self.family_indices.get(node.pointer()?).copied()
    }

    /// The record with one of `tags` a structure points to, with its
    /// identifier.
    pub(super) fn other(&self, node: &Node, tags: &[&str]) -> Option<(&'a str, &'a Node)> {
        let (xref, record) = self.others.get_key_value(node.pointer()?)?;
        tags.contains(&record.tag.as_str())
            .then_some((*xref, *record))
    }

    /// A structure as the report writes it, one line per structure; the
    /// records it points to are named.
    pub(super) fn describe(&self, node: &Node, persons: &[Person], l: &Localizer) -> String {
        let mut out = String::new();
        self.write(node, 0, persons, l, &mut out);
        out
    }

    fn write(
        &self,
        node: &Node,
        depth: usize,
        persons: &[Person],
        l: &Localizer,
        out: &mut String,
    ) {
        let indent = "  ".repeat(depth);
        if depth > 0 {
            out.push('\n');
            out.push_str(&indent);
        }
        out.push_str(&node.tag);
        let value = match &node.value {
            Value::None => String::new(),
            Value::Text(text) => text.trim().replace('\n', &format!("\n{indent}  ")),
            Value::Pointer(xref) => self
                .name_of(node, persons, l)
                .unwrap_or_else(|| format!("@{xref}@")),
        };
        if !value.is_empty() {
            out.push(' ');
            out.push_str(&value);
        }
        for child in &node.children {
            if !labels::is_technical(&child.tag) {
                self.write(child, depth + 1, persons, l, out);
            }
        }
    }

    /// The name of the person, or of the partners of the family, a structure
    /// points to.
    fn name_of(&self, node: &Node, persons: &[Person], l: &Localizer) -> Option<String> {
        let name = |id| {
            position(id)
                .and_then(|index| persons.get(index))
                .map(|person| l.person_name(person))
        };
        if let Some(person) = self.person(node) {
            return name(person);
        }
        let family = self.families.get(self.family(node)?)?;
        let partners: Vec<String> = family
            .children
            .iter()
            .filter(|child| matches!(child.tag.as_str(), "HUSB" | "WIFE"))
            .filter_map(|partner| name(self.person(partner)?))
            .collect();
        (!partners.is_empty()).then(|| partners.join(", "))
    }
}
