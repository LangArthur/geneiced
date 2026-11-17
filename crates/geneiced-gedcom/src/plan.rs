//! What an export holds: the persons in record order, the GEDCOM families
//! built from parent links and shared events, the source texts and the
//! pictures.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use geneiced_core::date::compare_chronologically;
use geneiced_core::families::family_of_couple;
use geneiced_core::{
    Date, Event, EventKind, FamilyId, FamilyTree, Parents, Person, PersonId, PictureFile, Sex,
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
    /// Marriages go in the family of their two partners (or a family of
    /// their own when the other spouse is not in the tree); a custom event
    /// of exactly the two parents of a family goes in that family; any other
    /// event is written in the record of each person taking part.
    pub(crate) fn of(tree: &FamilyTree, event: &Event) -> Self {
        let persons = event.participants.as_slice();
        match (event.kind, persons) {
            (EventKind::Marriage, [a, b]) => Placement::Couple(*a, *b),
            (EventKind::Marriage, [person, ..]) => Placement::Alone(*person),
            (EventKind::Custom(_), [a, b]) if are_parents_together(tree, *a, *b) => {
                Placement::Couple(*a, *b)
            }
            _ => Placement::Individual,
        }
    }
}

/// Whether `a` and `b` are the two parents of a family of the tree.
fn are_parents_together(tree: &FamilyTree, a: PersonId, b: PersonId) -> bool {
    let couple = Parents {
        first: Some(a),
        second: Some(b),
    };
    family_of_couple(tree, &couple).is_some()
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
        // The families of the tree, in the order of their first child in
        // the file: the parent in the first slot as `HUSB` and the one in
        // the second slot as `WIFE`.
        for person in &persons {
            if let Some(family) = tree.family_of(person.id) {
                let index = builder.family(tree, family);
                builder.families[index].children.push(person.id);
            }
        }

        let mut events: Vec<&Event> = tree.events().collect();
        events.sort_by_key(|event| event.id);
        for event in events {
            let index = match Placement::of(tree, event) {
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
        events.retain(|event| Placement::of(self.tree, event) == Placement::Individual);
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
    /// The exported family of each family of the tree.
    records: HashMap<FamilyId, usize>,
    /// The family of two persons, by the smallest identifier first.
    couples: HashMap<(PersonId, PersonId), usize>,
}

impl<'t> FamilyBuilder<'t> {
    /// The exported family of a family of the tree.
    fn family(&mut self, tree: &FamilyTree, id: FamilyId) -> usize {
        if let Some(index) = self.records.get(&id) {
            return *index;
        }
        let parents = tree
            .family(id)
            .map(|family| family.parents)
            .unwrap_or_default();
        let index = match (parents.first, parents.second) {
            (Some(a), Some(b)) => self.find_or_add((a.min(b), a.max(b)), || {
                Family::new(parents.first, parents.second)
            }),
            _ => {
                self.families
                    .push(Family::new(parents.first, parents.second));
                self.families.len() - 1
            }
        };
        self.records.insert(id, index);
        index
    }

    /// The family of two partners of a shared event. When they have no
    /// child together, a male partner is `HUSB` and a female partner `WIFE`;
    /// otherwise they keep the order of the event.
    fn partners(&mut self, tree: &FamilyTree, a: PersonId, b: PersonId) -> usize {
        let key = (a.min(b), a.max(b));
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
        key: (PersonId, PersonId),
        family: impl FnOnce() -> Family<'t>,
    ) -> usize {
        *self.couples.entry(key).or_insert_with(|| {
            self.families.push(family());
            self.families.len() - 1
        })
    }
}
