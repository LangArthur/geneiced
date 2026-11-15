//! What an export holds: the persons in record order, the GEDCOM families
//! built from parent links and shared events, the source texts and the
//! pictures.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use geneiced_core::date::compare_chronologically;
use geneiced_core::{
    Date, Event, EventKind, FamilyTree, Participants, Person, PersonId, PictureFile, Sex,
};

/// Where an event is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// In the record of each person taking part.
    Individual,
    /// In the family of the two partners.
    Couple(PersonId, PersonId),
    /// In a family of its own, with the other spouse unknown: GEDCOM only
    /// has marriages between the partners of a family.
    Alone(PersonId),
}

impl Placement {
    pub(crate) fn of(event: &Event) -> Self {
        // The tree only shares events whose kind allows a couple, between
        // two different persons.
        match event.participants {
            Participants::Couple(a, b) if event.kind.allows_couple() => Placement::Couple(a, b),
            Participants::Single(person) | Participants::Couple(person, _)
                if event.kind == EventKind::Marriage =>
            {
                Placement::Alone(person)
            }
            _ => Placement::Individual,
        }
    }
}

/// A GEDCOM family: one or two partners, their children and their events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Family<'t> {
    /// Exported as `HUSB`, whatever their sex.
    pub(crate) husband: Option<PersonId>,
    /// Exported as `WIFE`, whatever their sex.
    pub(crate) wife: Option<PersonId>,
    /// In order of birth.
    pub(crate) children: Vec<PersonId>,
    /// In chronological order.
    pub(crate) events: Vec<&'t Event>,
}

impl Family<'_> {
    fn new(husband: Option<PersonId>, wife: Option<PersonId>) -> Self {
        Self {
            husband,
            wife,
            children: Vec::new(),
            events: Vec::new(),
        }
    }

    pub(crate) fn partners(&self) -> impl Iterator<Item = PersonId> {
        self.husband.into_iter().chain(self.wife)
    }
}

/// The families a person belongs to, by index in [`Plan::families`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Links {
    pub(crate) child_of: Option<usize>,
    pub(crate) partner_in: Vec<usize>,
}

/// The structure of an export, computed once from the tree.
#[derive(Debug)]
pub(crate) struct Plan<'t> {
    pub(crate) tree: &'t FamilyTree,
    /// The root person first, then the others by identifier.
    pub(crate) persons: Vec<&'t Person>,
    pub(crate) families: Vec<Family<'t>>,
    links: HashMap<PersonId, Links>,
}

impl<'t> Plan<'t> {
    pub(crate) fn new(tree: &'t FamilyTree) -> Self {
        let mut persons: Vec<&Person> = tree.persons().collect();
        persons.sort_by_key(|person| record_key(tree, person.id));

        let mut builder = FamilyBuilder::default();
        // A person's two parents are a family: the parent in the first slot
        // as `HUSB` and the one in the second slot as `WIFE`. Children with
        // the same parents share one family, even if their parents' slots
        // differ (the first child in record order decides).
        for person in &persons {
            let parents = tree.parents(person.id);
            if let Some(index) = builder.parents(parents.first, parents.second) {
                builder.families[index].children.push(person.id);
            }
        }

        let mut events: Vec<&Event> = tree.events().collect();
        events.sort_by_key(|event| event.id);
        for event in events {
            let index = match Placement::of(event) {
                Placement::Individual => continue,
                Placement::Couple(a, b) => builder.partners(tree, a, b),
                Placement::Alone(person) => builder.alone(tree, person),
            };
            builder.families[index].events.push(event);
        }

        let mut families = builder.families;
        for family in &mut families {
            family.children.sort_by(|a, b| {
                compare_chronologically(&birth_date(tree, *a), &birth_date(tree, *b))
                    .then_with(|| record_key(tree, *a).cmp(&record_key(tree, *b)))
            });
            family.events.sort_by(|a, b| chronological(a, b));
        }

        let mut links: HashMap<PersonId, Links> = HashMap::new();
        for (index, family) in families.iter().enumerate() {
            for partner in family.partners() {
                links.entry(partner).or_default().partner_in.push(index);
            }
            for child in &family.children {
                links.entry(*child).or_default().child_of = Some(index);
            }
        }

        Self {
            tree,
            persons,
            families,
            links,
        }
    }

    /// The families of a person.
    pub(crate) fn links(&self, person: PersonId) -> Option<&Links> {
        self.links.get(&person)
    }

    /// The events written in a person's record, in chronological order.
    pub(crate) fn individual_events(&self, person: PersonId) -> Vec<&'t Event> {
        let mut events = self.tree.events_of(person);
        events.retain(|event| Placement::of(event) == Placement::Individual);
        events
    }

    /// Profile pictures, each once, in the order of the persons.
    pub(crate) fn pictures(&self) -> Vec<&'t PictureFile> {
        let mut seen = HashSet::new();
        self.persons
            .iter()
            .filter_map(|person| person.picture.as_ref())
            .filter(|picture| seen.insert(*picture))
            .collect()
    }

    /// Distinct source texts.
    pub(crate) fn source_count(&self) -> usize {
        self.tree
            .events()
            .map(|event| event.source.trim())
            .filter(|source| !source.is_empty())
            .collect::<HashSet<_>>()
            .len()
    }
}

/// Orders persons in the file: the root person first, then by identifier.
fn record_key(tree: &FamilyTree, person: PersonId) -> (bool, PersonId) {
    (person != tree.root(), person)
}

fn birth_date(tree: &FamilyTree, person: PersonId) -> Date {
    tree.unique_event(person, EventKind::Birth)
        .map(|event| event.date)
        .unwrap_or_default()
}

/// Orders events by date (unknown dates last), then by type, then by
/// identifier, so that the order never depends on how they are stored.
pub(crate) fn chronological(a: &Event, b: &Event) -> Ordering {
    compare_chronologically(&a.date, &b.date)
        .then(a.kind.cmp(&b.kind))
        .then(a.id.cmp(&b.id))
}

/// Builds the families, finding the family of a couple again.
#[derive(Debug, Default)]
struct FamilyBuilder<'t> {
    families: Vec<Family<'t>>,
    /// The family of two persons, by the smallest identifier first; the
    /// family of a single parent has `None` as the second.
    couples: HashMap<(PersonId, Option<PersonId>), usize>,
}

impl<'t> FamilyBuilder<'t> {
    /// The family of a person's parents, given in their slots; `None` for a
    /// person without parents.
    fn parents(&mut self, first: Option<PersonId>, second: Option<PersonId>) -> Option<usize> {
        let key = match (first, second) {
            (Some(a), Some(b)) => (a.min(b), Some(a.max(b))),
            (Some(parent), None) | (None, Some(parent)) => (parent, None),
            (None, None) => return None,
        };
        Some(self.find_or_add(key, || Family::new(first, second)))
    }

    /// The family of two partners of a shared event. When they have no
    /// child together, a male partner is `HUSB` and a female partner `WIFE`;
    /// otherwise they keep the order of the event.
    fn partners(&mut self, tree: &FamilyTree, a: PersonId, b: PersonId) -> usize {
        let key = (a.min(b), Some(a.max(b)));
        self.find_or_add(key, || {
            let sex = |person| tree.person(person).map_or(Sex::Unknown, |p| p.sex);
            let swap = (sex(b) == Sex::Male && sex(a) != Sex::Male)
                || (sex(a) == Sex::Female && sex(b) != Sex::Female);
            if swap {
                Family::new(Some(b), Some(a))
            } else {
                Family::new(Some(a), Some(b))
            }
        })
    }

    /// A new family for a marriage whose other spouse is not in the tree.
    fn alone(&mut self, tree: &FamilyTree, person: PersonId) -> usize {
        let female = tree
            .person(person)
            .is_some_and(|person| person.sex == Sex::Female);
        let family = if female {
            Family::new(None, Some(person))
        } else {
            Family::new(Some(person), None)
        };
        self.families.push(family);
        self.families.len() - 1
    }

    fn find_or_add(
        &mut self,
        key: (PersonId, Option<PersonId>),
        family: impl FnOnce() -> Family<'t>,
    ) -> usize {
        *self.couples.entry(key).or_insert_with(|| {
            self.families.push(family());
            self.families.len() - 1
        })
    }
}
