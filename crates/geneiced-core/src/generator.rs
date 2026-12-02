//! Generator of large, deterministic, fictional trees for tests and
//! performance measurements. Never use real family data in tests.

use crate::date::Date;
use crate::event::{Event, EventKind, EventPlace, Participants, Place};
use crate::id::{EventId, PersonId, PlaceId};
use crate::person::{Person, Sex};
use crate::relationship::ParentSlot;
use crate::tree::{FamilyTree, ModelError, TreeParts};

const FIRST_NAMES_MALE: &[&str] = &[
    "Albrand", "Corvin", "Dorian", "Elouan", "Fabrel", "Gaspard", "Hilaire", "Isembert", "Jorel",
    "Lucan", "Marius", "Norbert", "Orson", "Peran", "Quentel", "Romuald",
];
const FIRST_NAMES_FEMALE: &[&str] = &[
    "Adélys",
    "Bérangère",
    "Céleste",
    "Daphné",
    "Éloïse",
    "Félicie",
    "Gwenaëlle",
    "Hortense",
    "Isaure",
    "Joséphe",
    "Léonie",
    "Maëlys",
    "Noémie",
    "Ombeline",
    "Perrine",
    "Rosalie",
];
const LAST_NAMES: &[&str] = &[
    "Abrivard",
    "Belcourt",
    "Chandoux",
    "Dravelle",
    "Estrabon",
    "Fontclaire",
    "Grisemont",
    "Hautbois",
    "Ivernel",
    "Jasmeret",
    "Kerdanet",
    "Lavéron",
    "Montfaucet",
    "Noirclos",
    "Orvilliers",
    "Pradevaux",
];
const PLACE_NAMES: &[&str] = &[
    "Valcourt-sur-Lisse",
    "Bramefont",
    "Saint-Aubry-des-Prés",
    "Montrevel-le-Haut",
    "Courbelune",
    "Pierrefage",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeneratorConfig {
    /// Number of generations, the root person included.
    pub generations: u32,
    /// Probability, in percent, that a parent of a person is known.
    pub parent_probability: u8,
    pub seed: u64,
}

impl Default for GeneratorConfig {
    fn default() -> Self {
        Self {
            generations: 8,
            parent_probability: 90,
            seed: 0x5EED,
        }
    }
}

/// SplitMix64: small, fast and good enough for test data.
#[derive(Debug, Clone)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        let index = usize::try_from(self.below(items.len() as u64)).unwrap_or_default();
        items.get(index).copied().unwrap_or_default()
    }

    fn percent(&mut self, probability: u8) -> bool {
        self.below(100) < u64::from(probability)
    }
}

/// Generates a fictional pedigree: the root person and up to
/// `generations - 1` generations of ancestors, each with a birth event.
pub fn generate(config: GeneratorConfig) -> Result<FamilyTree, ModelError> {
    let mut rng = Rng(config.seed);
    let mut parts = TreeParts {
        name: format!("Generated tree ({} generations)", config.generations),
        root: Some(PersonId::from_raw(1)),
        ..TreeParts::default()
    };
    parts.places = PLACE_NAMES
        .iter()
        .zip(1..)
        .map(|(name, raw)| Place {
            id: PlaceId::from_raw(raw),
            name: (*name).to_owned(),
        })
        .collect();

    let mut next_person = 1_i64;
    let mut next_event = 1_i64;
    let root_year = 1990;
    let mut generation = vec![(PersonId::from_raw(1), Sex::Female, root_year)];
    let mut add_person =
        |parts: &mut TreeParts, rng: &mut Rng, id: PersonId, sex: Sex, year: i32| {
            let first_names = match sex {
                Sex::Male => FIRST_NAMES_MALE,
                _ => FIRST_NAMES_FEMALE,
            };
            parts.persons.push(Person {
                first_names: vec![rng.pick(first_names).to_owned()],
                last_name: rng.pick(LAST_NAMES).to_owned(),
                sex,
                ..Person::new(id)
            });
            let month = u8::try_from(rng.below(12) + 1).unwrap_or(1);
            let day = u8::try_from(rng.below(28) + 1).unwrap_or(1);
            let place = PlaceId::from_raw(
                i64::try_from(rng.below(PLACE_NAMES.len() as u64)).unwrap_or(0) + 1,
            );
            parts.events.push(Event {
                date: Date::exact(year.max(1), month, day).unwrap_or_default(),
                place: Some(EventPlace::Record(place)),
                ..Event::new(
                    EventId::from_raw(next_event),
                    EventKind::Birth,
                    Participants::single(id),
                )
            });
            next_event += 1;
        };
    add_person(
        &mut parts,
        &mut rng,
        PersonId::from_raw(1),
        Sex::Female,
        root_year,
    );
    next_person += 1;

    let mut links = Vec::new();
    for _ in 1..config.generations {
        let mut next_generation = Vec::with_capacity(generation.len() * 2);
        for (child, _, child_year) in generation {
            for (slot, sex) in [
                (ParentSlot::First, Sex::Male),
                (ParentSlot::Second, Sex::Female),
            ] {
                if !rng.percent(config.parent_probability) {
                    continue;
                }
                let id = PersonId::from_raw(next_person);
                next_person += 1;
                let gap = i32::try_from(rng.below(20)).unwrap_or(0) + 20;
                let year = child_year - gap;
                add_person(&mut parts, &mut rng, id, sex, year);
                links.push((child, slot, id));
                next_generation.push((id, sex, year));
            }
        }
        generation = next_generation;
    }
    parts.set_parent_links(links);
    FamilyTree::from_parts(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic_and_complete() {
        let config = GeneratorConfig {
            generations: 5,
            parent_probability: 100,
            seed: 7,
        };
        let a = generate(config).unwrap();
        let b = generate(config).unwrap();
        assert_eq!(a.person_count(), 31);
        assert_eq!(a.to_parts().persons, b.to_parts().persons);
        assert_eq!(a.events().count(), 31);
        assert_eq!(a.ancestors_and_self(a.root()).len(), 31);
    }

    #[test]
    fn parent_probability_prunes_the_pedigree() {
        let tree = generate(GeneratorConfig {
            generations: 10,
            parent_probability: 50,
            seed: 1,
        })
        .unwrap();
        assert!(tree.person_count() < 1023);
        assert_eq!(
            tree.ancestors_and_self(tree.root()).len(),
            tree.person_count()
        );
    }
}
