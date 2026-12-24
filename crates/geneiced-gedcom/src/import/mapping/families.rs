//! Families: the parents of each person, and the events of the couples.

use std::collections::{HashMap, HashSet};

use geneiced_core::{
    Event, EventId, EventKind, Family, FamilyId, ParentSlot, Parents, Participants, PersonId, Sex,
};
use geneiced_i18n::msg;

use super::details::Details;
use super::{Builder, is_denied, records};
use crate::import::labels;
use crate::import::report::{OtherLeftover, PersonLeftover};
use crate::import::structure::Node;

/// A `FAM` record.
struct Union<'a> {
    record: &'a Node,
    parents: Parents,
}

/// What makes two records the same family: the same two known parents.
/// Families with an unknown parent are never the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Couple {
    Known(PersonId, PersonId),
    Record(usize),
}

impl Couple {
    fn of(index: usize, parents: &Parents) -> Self {
        match (parents.first, parents.second) {
            (Some(a), Some(b)) => Couple::Known(a.min(b), a.max(b)),
            _ => Couple::Record(index),
        }
    }
}

/// How sure a family is the birth family of a person, the surest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Certainty {
    /// The person's record says they were born in it.
    Birth,
    /// The person's record names it, without saying how.
    Named,
    /// Only the family's record names the person.
    Listed,
    /// The person was adopted, fostered...
    Other,
}

/// A family a person is a child of.
struct ChildLink<'a> {
    union: usize,
    certainty: Certainty,
    /// How the person is linked to it, as the file writes it.
    kind: &'a str,
}

impl<'a> Builder<'a> {
    pub(super) fn add_families(&mut self) {
        let unions: Vec<Union<'a>> = self
            .records
            .families
            .clone()
            .into_iter()
            .map(|record| Union {
                record,
                parents: self.partners(record),
            })
            .collect();
        let mut family_of = self.child_links(&unions);
        self.break_loops(&unions, &mut family_of);
        self.build_families(&unions, &family_of);

        let couple_of = |index: usize| Couple::of(index, &unions[index].parents);
        let mut settled: HashSet<Couple> =
            family_of.values().map(|index| couple_of(*index)).collect();
        for (index, union) in unions.iter().enumerate() {
            let says_no = union.record.all("NO").any(|no| no.text() == "MARR");
            let has_child = union
                .record
                .all("CHIL")
                .any(|child| self.records.person(child).is_some());
            let is_married = union
                .record
                .all("MARR")
                .any(|marriage| !is_denied(marriage));
            if says_no || has_child || is_married {
                settled.insert(couple_of(index));
            }
        }
        for (index, union) in unions.iter().enumerate() {
            // A couple without child nor marriage would leave no trace.
            let needs_marriage = settled.insert(couple_of(index));
            self.add_union(union, needs_marriage);
        }
    }

    /// The partners of a `FAM` record in their slots: `HUSB` in the first
    /// and `WIFE` in the second, unless their sexes say otherwise.
    fn partners(&self, record: &Node) -> Parents {
        let mut parents = Parents::default();
        for (node, slot) in partner_nodes(record) {
            let Some(person) = self.records.person(node) else {
                continue;
            };
            if parents.contains(person) {
                continue;
            }
            let slot = [slot, slot.other()]
                .into_iter()
                .find(|slot| parents.get(*slot).is_none());
            if let Some(slot) = slot {
                parents.set(slot, Some(person));
            }
        }
        let sex = |person: Option<PersonId>| {
            person
                .and_then(|person| self.person(person))
                .map(|person| person.sex)
        };
        let reversed = match (sex(parents.first), sex(parents.second)) {
            (Some(first), Some(second)) => first == Sex::Female && second == Sex::Male,
            (Some(first), None) => first == Sex::Female,
            (None, Some(second)) => second == Sex::Male,
            (None, None) => false,
        };
        if reversed {
            std::mem::swap(&mut parents.first, &mut parents.second);
        }
        parents
    }

    /// The family each person is a child of, by the index of its record: a
    /// person has only one in Geneiced, the others go to the report.
    fn child_links(&mut self, unions: &[Union<'a>]) -> HashMap<PersonId, usize> {
        let mut links: Vec<Vec<ChildLink<'a>>> = Vec::new();
        for index in 0..self.records.individuals.len() {
            let person = records::person_id(index);
            let record = self.records.individuals[index];
            let mut found = Vec::new();
            for node in record.all("FAMC") {
                match self.records.family(node) {
                    Some(union) => {
                        let kind = node.child_text("PEDI");
                        let certainty = match kind.to_uppercase().as_str() {
                            "" => Certainty::Named,
                            "BIRTH" => Certainty::Birth,
                            _ => Certainty::Other,
                        };
                        found.push(ChildLink {
                            union,
                            certainty,
                            kind,
                        });
                        for child in &node.children {
                            if child.tag != "PEDI" && !labels::is_technical(&child.tag) {
                                self.left_structure(person, child);
                            }
                        }
                    }
                    None => self.left_structure(person, node),
                }
            }
            for node in record.all("FAMS") {
                let is_partner = self
                    .records
                    .family(node)
                    .and_then(|union| unions.get(union))
                    .is_some_and(|union| union.parents.contains(person));
                if !is_partner || !node.children.is_empty() {
                    self.left_structure(person, node);
                }
            }
            links.push(found);
        }
        for (index, union) in unions.iter().enumerate() {
            for child in union.record.all("CHIL") {
                if let Some(links) = self
                    .records
                    .person(child)
                    .and_then(records::position)
                    .and_then(|position| links.get_mut(position))
                    && links.iter().all(|link| link.union != index)
                {
                    links.push(ChildLink {
                        union: index,
                        certainty: Certainty::Listed,
                        kind: "",
                    });
                }
            }
        }

        let mut family_of = HashMap::new();
        for (index, links) in links.into_iter().enumerate() {
            let person = records::person_id(index);
            let Some(chosen) = links
                .iter()
                .min_by_key(|link| link.certainty)
                .map(|link| link.union)
            else {
                continue;
            };
            family_of.insert(person, chosen);
            let couple_of = |union: usize| Couple::of(union, &unions[union].parents);
            for link in &links {
                let kind = self.pedigree(link.kind);
                if link.union == chosen {
                    if link.certainty == Certainty::Other {
                        self.leftovers
                            .person(person, PersonLeftover::ParentsKind { kind });
                    }
                } else if couple_of(link.union) != couple_of(chosen) {
                    self.leftovers.person(
                        person,
                        PersonLeftover::OtherParents {
                            parents: persons_of(&unions[link.union].parents),
                            kind,
                        },
                    );
                }
            }
        }
        family_of
    }

    /// How a child is linked to a family, in words.
    fn pedigree(&self, kind: &str) -> String {
        match kind.to_uppercase().as_str() {
            "ADOPTED" => self.l.text(msg::IMPORT_PEDIGREE_ADOPTED),
            "FOSTER" => self.l.text(msg::IMPORT_PEDIGREE_FOSTER),
            "BIRTH" => String::new(),
            _ => kind.to_owned(),
        }
    }

    /// Unlinks from their parents the persons who would be their own
    /// ancestors.
    fn break_loops(&mut self, unions: &[Union<'a>], family_of: &mut HashMap<PersonId, usize>) {
        let parents_of = |family_of: &HashMap<PersonId, usize>, person: PersonId| {
            family_of
                .get(&person)
                .map(|union| persons_of(&unions[*union].parents))
                .unwrap_or_default()
        };
        // Whether each person visited is still among the descendants of the
        // one being looked at.
        let mut in_progress: HashMap<PersonId, bool> = HashMap::new();
        for index in 0..self.persons.len() {
            let start = records::person_id(index);
            if in_progress.contains_key(&start) {
                continue;
            }
            in_progress.insert(start, true);
            // Each person with the parents still to visit.
            let mut stack = vec![(start, parents_of(family_of, start))];
            while let Some((person, remaining)) = stack.last_mut() {
                let person = *person;
                let Some(parent) = remaining.pop() else {
                    in_progress.insert(person, false);
                    stack.pop();
                    continue;
                };
                match in_progress.get(&parent) {
                    Some(true) => {
                        remaining.clear();
                        let parents = parents_of(family_of, person);
                        family_of.remove(&person);
                        self.leftovers
                            .person(person, PersonLeftover::ParentsInLoop { parents });
                    }
                    Some(false) => {}
                    None => {
                        in_progress.insert(parent, true);
                        stack.push((parent, parents_of(family_of, parent)));
                    }
                }
            }
        }
    }

    /// The families with children, those of the same couple together.
    fn build_families(&mut self, unions: &[Union<'a>], family_of: &HashMap<PersonId, usize>) {
        let mut children: Vec<Vec<PersonId>> = unions.iter().map(|_| Vec::new()).collect();
        let mut placed = HashSet::new();
        // In the order of the family's record, then of the file.
        for (index, union) in unions.iter().enumerate() {
            for child in union.record.all("CHIL") {
                if let Some(child) = self.records.person(child)
                    && family_of.get(&child) == Some(&index)
                    && placed.insert(child)
                {
                    children[index].push(child);
                }
            }
        }
        for index in 0..self.persons.len() {
            let child = records::person_id(index);
            if let Some(union) = family_of.get(&child)
                && placed.insert(child)
            {
                children[*union].push(child);
            }
        }

        let mut order: Vec<(Parents, Vec<PersonId>)> = Vec::new();
        let mut by_couple: HashMap<Couple, usize> = HashMap::new();
        for (index, (union, children)) in unions.iter().zip(children).enumerate() {
            let position = *by_couple
                .entry(Couple::of(index, &union.parents))
                .or_insert_with(|| {
                    order.push((union.parents, Vec::new()));
                    order.len() - 1
                });
            order[position].1.extend(children);
        }
        for (parents, children) in order {
            // Neither a child with a known parent nor siblings: nothing to
            // keep.
            if children.is_empty() || (parents.is_empty() && children.len() < 2) {
                continue;
            }
            let id = FamilyId::from_raw(records::raw_id(self.families.len()));
            self.families.push(Family { id, parents });
            self.family_children
                .extend(children.into_iter().map(|child| (child, id)));
        }
    }

    /// The events of a couple, and what else their record holds.
    fn add_union(&mut self, union: &Union<'a>, needs_marriage: bool) {
        let record = union.record;
        let Some(participants) = Participants::new(persons_of(&union.parents)) else {
            self.leave_union_without_partner(record);
            return;
        };
        let partners = participants.as_slice().to_vec();
        let mut marriage: Option<EventId> = None;
        // The notes, sources and media of the union itself.
        let mut own = Details::default();
        let mut structures: Vec<String> = Vec::new();
        for node in &record.children {
            let tag = node.tag.as_str();
            let event = labels::family_event(tag);
            if (tag == "MARR" || event.is_some()) && is_denied(node) {
                structures.push(self.describe(node));
                continue;
            }
            if let Some(label) = event {
                let name = self.fact_name(node, label);
                self.add_custom_event(participants.clone(), node, &name);
                continue;
            }
            if let Some(label) = labels::family_fact(tag) {
                let name = self.fact_name(node, label);
                self.add_fact(&partners, node, &name);
                continue;
            }
            match tag {
                "MARR" => {
                    let details = self.details(node, &partners);
                    let id = self.add_event(EventKind::Marriage, participants.clone(), details);
                    let ceremony = labels::ceremony(node.child_text("TYPE"));
                    if let Some(event) = self.event_mut(id) {
                        event.ceremony = ceremony;
                    }
                    marriage = marriage.or(Some(id));
                }
                "HUSB" | "WIFE" => {
                    let known = self
                        .records
                        .person(node)
                        .is_some_and(|person| partners.contains(&person));
                    if !known || !node.children.is_empty() {
                        structures.push(self.describe(node));
                    }
                }
                "CHIL" => {
                    if self.records.person(node).is_none() || !node.children.is_empty() {
                        structures.push(self.describe(node));
                    }
                }
                "NOTE" | "SNOTE" => {
                    let note = self.note(node, &mut own.unused);
                    own.notes.extend(note);
                }
                "SOUR" => self.add_source(node, &mut own),
                "OBJE" => own.media.extend(self.media_files(node)),
                _ if labels::is_technical(tag) => {}
                _ => structures.push(self.describe(node)),
            }
        }
        if needs_marriage && marriage.is_none() {
            let details = Details::default();
            marriage = Some(self.add_event(EventKind::Marriage, participants.clone(), details));
        }
        structures.append(&mut own.unused);
        self.add_union_details(&partners, marriage, own, structures);
    }

    /// The notes and sources of a union go to its first marriage. Without
    /// one, its sources go in the notes of the partners and the rest in the
    /// report.
    fn add_union_details(
        &mut self,
        partners: &[PersonId],
        marriage: Option<EventId>,
        own: Details,
        structures: Vec<String>,
    ) {
        let Some(&first) = partners.first() else {
            return;
        };
        let partner = partners.get(1).copied();
        match marriage.and_then(|id| self.event_mut(id)) {
            Some(event) => {
                add_paragraphs(event, own.notes, own.sources);
            }
            None => {
                for note in own.notes {
                    self.leftovers
                        .person(first, PersonLeftover::UnionNote { partner, note });
                }
                for source in own.sources {
                    let line = self.line(msg::IMPORT_LINE_SOURCE, &source);
                    for person in partners {
                        self.note_line(*person, line.clone());
                    }
                }
            }
        }
        for file in own.media {
            self.leftovers.person(
                first,
                PersonLeftover::UnionMedia {
                    partner,
                    path: file.description(),
                },
            );
        }
        for text in structures {
            self.leftovers
                .person(first, PersonLeftover::Union { partner, text });
        }
    }

    /// A family of siblings whose parents are both unknown: its events and
    /// notes are about nobody.
    fn leave_union_without_partner(&mut self, record: &Node) {
        for node in &record.children {
            let is_read = node.tag == "CHIL"
                && self.records.person(node).is_some()
                && node.children.is_empty();
            if !is_read && !labels::is_technical(&node.tag) {
                let text = self.describe(node);
                self.leftovers.other.push(OtherLeftover::Structure(text));
            }
        }
    }
}

/// The partners a `FAM` record names, with the slots of their tags.
fn partner_nodes(record: &Node) -> impl Iterator<Item = (&Node, ParentSlot)> {
    record
        .children
        .iter()
        .filter_map(|node| match node.tag.as_str() {
            "HUSB" => Some((node, ParentSlot::First)),
            "WIFE" => Some((node, ParentSlot::Second)),
            _ => None,
        })
}

fn persons_of(parents: &Parents) -> Vec<PersonId> {
    parents.iter().map(|(_, person)| person).collect()
}

fn add_paragraphs(event: &mut Event, notes: Vec<String>, sources: Vec<String>) {
    for (text, added) in [
        (&mut event.description, notes),
        (&mut event.source, sources),
    ] {
        for paragraph in added {
            if text.contains(&paragraph) {
                continue;
            }
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(&paragraph);
        }
    }
}
