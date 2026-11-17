//! Search of persons by name.
//!
//! Matches first names, the last (maiden) name and the married name. Matches
//! are partial and ignore case and accents (`e` matches `é`). Every word of
//! the query must match a part of the person's names.
//!
//! The index keeps the folded names of every person in memory, so a search
//! is a scan of short strings: well below the 250 ms target on trees of
//! several hundred thousand persons.

use std::cmp::Reverse;
use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::id::PersonId;
use crate::operation::Operation;
use crate::person::Person;
use crate::tree::FamilyTree;

/// Lowercase, without accents, for comparisons that ignore both.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.nfd().filter(|c| !is_combining_mark(*c)) {
        // Letters that do not decompose into a base letter and an accent.
        match c {
            'Æ' | 'æ' => folded.push_str("ae"),
            'Œ' | 'œ' => folded.push_str("oe"),
            'ß' | 'ẞ' => folded.push_str("ss"),
            'Ø' | 'ø' => folded.push('o'),
            'Ł' | 'ł' => folded.push('l'),
            'Đ' | 'đ' | 'Ð' | 'ð' => folded.push('d'),
            'Þ' | 'þ' => folded.push_str("th"),
            'ı' => folded.push('i'),
            _ => folded.extend(c.to_lowercase()),
        }
    }
    folded
}

/// Words of a text, folded. Hyphens and apostrophes separate words, so that
/// "Saint-Aubry" matches "aubry".
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| c.is_whitespace() || matches!(c, '-' | '\'' | '’' | ','))
        .filter(|word| !word.is_empty())
        .map(fold)
}

#[derive(Debug, Clone)]
struct Entry {
    /// Folded words of every searchable name.
    words: Vec<String>,
    /// Sort key: folded last name, then first names.
    sort_key: (String, String),
}

impl Entry {
    fn new(person: &Person) -> Self {
        let mut all = Vec::new();
        for name in &person.first_names {
            all.extend(words(name));
        }
        all.extend(words(&person.last_name));
        if let Some(married) = &person.married_name {
            all.extend(words(married));
        }
        Self {
            words: all,
            sort_key: (fold(&person.last_name), fold(&person.first_names.join(" "))),
        }
    }

    /// Relevance of the entry for the query terms, `None` when a term does
    /// not match. Whole words rank before word starts, which rank before
    /// other partial matches.
    fn score(&self, terms: &[String]) -> Option<u32> {
        let mut score = 0;
        for term in terms {
            let best = self
                .words
                .iter()
                .filter_map(|word| {
                    if word == term {
                        Some(3)
                    } else if word.starts_with(term.as_str()) {
                        Some(2)
                    } else if word.contains(term.as_str()) {
                        Some(1)
                    } else {
                        None
                    }
                })
                .max()?;
            score += best;
        }
        Some(score)
    }
}

/// The result of a search: the best matches first, and whether some matches
/// were left out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchResults {
    pub persons: Vec<PersonId>,
    pub truncated: bool,
}

/// Searchable names of every person of a tree.
#[derive(Debug, Clone, Default)]
pub struct NameIndex {
    entries: HashMap<PersonId, Entry>,
}

impl NameIndex {
    pub fn new(tree: &FamilyTree) -> Self {
        Self {
            entries: tree
                .persons()
                .map(|person| (person.id, Entry::new(person)))
                .collect(),
        }
    }

    /// Updates the index after operations were applied to the tree.
    pub fn apply(&mut self, operations: &[Operation]) {
        for operation in operations {
            match operation {
                Operation::InsertPerson(person) | Operation::UpdatePerson { new: person, .. } => {
                    self.entries.insert(person.id, Entry::new(person));
                }
                Operation::RemovePerson(person) => {
                    self.entries.remove(&person.id);
                }
                _ => {}
            }
        }
    }

    /// Persons whose names match every word of `query`, best matches first,
    /// at most `limit` of them. An empty query matches nobody.
    pub fn search(&self, query: &str, limit: usize) -> SearchResults {
        self.search_where(query, limit, |_| true)
    }

    /// Like [`NameIndex::search`], among the persons `keep` accepts.
    pub fn search_where(
        &self,
        query: &str,
        limit: usize,
        keep: impl Fn(PersonId) -> bool,
    ) -> SearchResults {
        let terms: Vec<String> = words(query).collect();
        if terms.is_empty() || limit == 0 {
            return SearchResults::default();
        }
        let mut matches: Vec<(u32, &Entry, PersonId)> = self
            .entries
            .iter()
            .filter(|(id, _)| keep(**id))
            .filter_map(|(id, entry)| entry.score(&terms).map(|score| (score, entry, *id)))
            .collect();
        let truncated = matches.len() > limit;
        let order = |a: &(u32, &Entry, PersonId), b: &(u32, &Entry, PersonId)| {
            Reverse(a.0)
                .cmp(&Reverse(b.0))
                .then_with(|| a.1.sort_key.cmp(&b.1.sort_key))
                .then_with(|| a.2.cmp(&b.2))
        };
        if truncated {
            matches.select_nth_unstable_by(limit - 1, order);
            matches.truncate(limit);
        }
        matches.sort_unstable_by(order);
        SearchResults {
            persons: matches.into_iter().map(|(_, _, id)| id).collect(),
            truncated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{GeneratorConfig, generate};

    fn person(raw: i64, first: &[&str], last: &str, married: Option<&str>) -> Person {
        Person {
            first_names: first.iter().map(|name| (*name).to_owned()).collect(),
            last_name: last.to_owned(),
            married_name: married.map(str::to_owned),
            ..Person::new(PersonId::from_raw(raw))
        }
    }

    fn index(persons: &[Person]) -> NameIndex {
        let mut index = NameIndex::default();
        let operations: Vec<Operation> = persons
            .iter()
            .cloned()
            .map(Operation::InsertPerson)
            .collect();
        index.apply(&operations);
        index
    }

    fn ids(results: &SearchResults) -> Vec<i64> {
        results.persons.iter().map(|id| id.raw()).collect()
    }

    #[test]
    fn folding_ignores_case_and_accents() {
        assert_eq!(fold("Éloïse"), "eloise");
        assert_eq!(fold("GWENAËLLE"), "gwenaelle");
        assert_eq!(fold("Œillet Ærø"), "oeillet aero");
        assert_eq!(fold("Łódź"), "lodz");
        assert_eq!(fold("Straße"), "strasse");
        assert_eq!(fold("Ça"), "ca");
    }

    #[test]
    fn matches_first_last_and_married_names_partially() {
        let index = index(&[
            person(1, &["Adélys", "Rose"], "Belcourt", None),
            person(2, &["Céleste"], "Chandoux", Some("Belcourt")),
            person(3, &["Dorian"], "Saint-Aubry", None),
        ]);
        assert_eq!(ids(&index.search("adelys", 10)), [1]);
        assert_eq!(ids(&index.search("ROSE", 10)), [1]);
        assert_eq!(ids(&index.search("lest", 10)), [2]);
        // The birth name ranks first for equal relevance.
        assert_eq!(ids(&index.search("belcourt", 10)), [1, 2]);
        assert_eq!(ids(&index.search("aubry", 10)), [3]);
        assert_eq!(ids(&index.search("céleste belc", 10)), [2]);
        assert!(index.search("celeste dorian", 10).persons.is_empty());
        assert!(index.search("   ", 10).persons.is_empty());
    }

    #[test]
    fn whole_words_rank_before_partial_matches() {
        let index = index(&[
            person(1, &["Annabelle"], "Morel", None),
            person(2, &["Belle"], "Morel", None),
            person(3, &["Isabelle"], "Morel", None),
            person(4, &["Bellamy"], "Morel", None),
        ]);
        assert_eq!(ids(&index.search("belle", 10)), [2, 1, 3]);
        // Equal relevance: alphabetical order.
        assert_eq!(ids(&index.search("bel", 10)), [4, 2, 1, 3]);
    }

    #[test]
    fn searches_can_be_limited_to_some_persons() {
        let index = index(&[
            person(1, &["Aube"], "Valbrume", None),
            person(2, &["Odon"], "Valbrume", None),
        ]);
        let results = index.search_where("valbrume", 10, |id| id.raw() == 2);
        assert_eq!(ids(&results), [2]);
        assert!(!results.truncated);
    }

    #[test]
    fn results_are_limited() {
        let persons: Vec<Person> = (1..=30)
            .map(|raw| person(raw, &["Jorel"], &format!("Morel{raw:02}"), None))
            .collect();
        let index = index(&persons);
        let results = index.search("jorel", 5);
        assert!(results.truncated);
        assert_eq!(ids(&results), [1, 2, 3, 4, 5]);
        assert!(!index.search("morel07", 5).truncated);
    }

    #[test]
    fn the_index_follows_changes() {
        let original = person(1, &["Orson"], "Noirclos", None);
        let mut index = index(std::slice::from_ref(&original));
        let renamed = person(1, &["Orson"], "Ivernel", None);
        index.apply(&[Operation::UpdatePerson {
            old: original,
            new: renamed.clone(),
        }]);
        assert!(index.search("noirclos", 10).persons.is_empty());
        assert_eq!(ids(&index.search("ivernel", 10)), [1]);
        index.apply(&[Operation::RemovePerson(renamed)]);
        assert!(index.search("orson", 10).persons.is_empty());
    }

    #[test]
    fn search_is_fast_on_large_trees() {
        let tree = generate(GeneratorConfig {
            generations: 15,
            parent_probability: 100,
            ..GeneratorConfig::default()
        })
        .unwrap();
        let index = NameIndex::new(&tree);
        let start = std::time::Instant::now();
        let results = index.search("éloïse abri", 50);
        let elapsed = start.elapsed();
        assert!(!results.persons.is_empty());
        // Generous bound: debug builds are much slower than release builds.
        assert!(elapsed.as_millis() < 2_000, "search took {elapsed:?}");
    }
}
