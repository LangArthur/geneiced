//! The relationship calculator page: two persons chosen with the name
//! search, how they are related, and the chain of persons that links them,
//! drawn as a diagram of small cards.
//!
//! The relationship is computed again when the page is shown after the tree
//! changed (see [`KinshipView::refresh`]). When several blood ties exist,
//! they are listed and the chain of the chosen one is drawn.

mod view;

use std::collections::HashMap;

use geneiced_core::kinship::{Chain, ChainNode, Kinship, Step, kinship};
use geneiced_core::{Document, EventKind, FamilyTree, NameIndex, PersonId};
use geneiced_i18n::{Localizer, msg};
use geneiced_layout::{ChainConfig, ChainLayout, layout_chain};
use iced::Font;

pub use view::view;

use crate::person_search::PersonSearch;
use crate::shortcuts::Direction;
use crate::tree_page::labels::{BOLD, fit};

/// Dimensions of the cards of the chain diagram, in pixels.
pub mod metrics {
    pub const CARD_WIDTH: f32 = 210.0;
    pub const CARD_HEIGHT: f32 = 58.0;
    pub const CARD_PADDING: f32 = 10.0;
    pub const TEXT_WIDTH: f32 = CARD_WIDTH - 2.0 * CARD_PADDING - 4.0;
    pub const NAME_SIZE: f32 = 14.0;
    pub const YEARS_SIZE: f32 = 12.0;
}

/// One of the two persons compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    First,
    Second,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The search of a person was typed.
    Search(Side, String),
    /// Enter in a search: its highlighted result is chosen.
    Submit(Side),
    Choose(Side, PersonId),
    /// The two persons swap places.
    Swap,
    /// The tie whose chain is drawn, by index.
    SelectTie(usize),
    /// A person of the chain: the application shows them on the family tree
    /// page.
    ShowPerson(PersonId),
}

/// The texts of a card of the diagram, shortened to fit.
#[derive(Debug, Clone, PartialEq)]
struct CardLabel {
    name: String,
    years: String,
}

#[derive(Debug, Default)]
pub struct KinshipView {
    first: Option<PersonId>,
    second: Option<PersonId>,
    first_search: PersonSearch,
    second_search: PersonSearch,
    kinship: Option<Kinship>,
    /// The document revision and the persons the relationship was computed
    /// from.
    computed_from: Option<(u64, PersonId, PersonId)>,
    /// The tie whose chain is drawn.
    selected: usize,
    layout: Option<ChainLayout>,
    labels: HashMap<PersonId, CardLabel>,
}

impl KinshipView {
    #[cfg(test)]
    pub fn persons(&self) -> (Option<PersonId>, Option<PersonId>) {
        (self.first, self.second)
    }

    /// Starts from `person` (the family tree's selected person) when no
    /// person is chosen yet.
    pub fn prefill(&mut self, person: PersonId, document: &Document, localizer: &Localizer) {
        if self.first.is_none() && self.second.is_none() {
            self.choose(Side::First, person, document.tree(), localizer);
        }
        self.refresh(document, localizer);
    }

    /// Follows the tree: forgets removed persons and computes the
    /// relationship again if anything changed.
    pub fn refresh(&mut self, document: &Document, localizer: &Localizer) {
        let tree = document.tree();
        for side in [Side::First, Side::Second] {
            if self
                .person(side)
                .is_some_and(|person| tree.person(person).is_none())
            {
                *self.person_mut(side) = None;
                *self.search_mut(side) = PersonSearch::default();
            }
        }
        let (Some(first), Some(second)) = (self.first, self.second) else {
            self.kinship = None;
            self.computed_from = None;
            self.layout = None;
            return;
        };
        let key = (document.revision(), first, second);
        if self.computed_from == Some(key) {
            return;
        }
        self.kinship = kinship(tree, first, second);
        self.computed_from = Some(key);
        self.selected = 0;
        self.labels.clear();
        self.prepare_chain(tree, localizer);
    }

    pub fn update(
        &mut self,
        message: Message,
        document: &Document,
        index: &NameIndex,
        localizer: &Localizer,
    ) {
        let tree = document.tree();
        match message {
            Message::Search(side, query) => {
                let other = match side {
                    Side::First => Side::Second,
                    Side::Second => Side::First,
                };
                self.search_mut(other).open = false;
                self.search_mut(side).search(query, index);
            }
            Message::Submit(side) => {
                if let Some(person) = self.search(side).highlighted() {
                    self.choose(side, person, tree, localizer);
                }
            }
            Message::Choose(side, person) => self.choose(side, person, tree, localizer),
            Message::Swap => {
                std::mem::swap(&mut self.first, &mut self.second);
                std::mem::swap(&mut self.first_search, &mut self.second_search);
                self.first_search.open = false;
                self.second_search.open = false;
            }
            Message::SelectTie(index) => {
                if index < self.tie_count() && index != self.selected {
                    self.selected = index;
                    self.prepare_chain(tree, localizer);
                }
            }
            // Handled by the application.
            Message::ShowPerson(_) => {}
        }
        self.refresh(document, localizer);
    }

    /// Closes the open search results. Returns whether something was
    /// closed.
    pub fn escape(&mut self) -> bool {
        let open = self.first_search.open || self.second_search.open;
        self.first_search.open = false;
        self.second_search.open = false;
        open
    }

    /// Moves the highlighted result of the open search. Returns `false`
    /// when no search is open.
    pub fn move_highlight(&mut self, direction: Direction) -> bool {
        let down = match direction {
            Direction::Up => false,
            Direction::Down => true,
            Direction::Left | Direction::Right => return false,
        };
        self.first_search.move_highlight(down) || self.second_search.move_highlight(down)
    }

    /// Texts depend on the language.
    pub fn language_changed(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        for side in [Side::First, Side::Second] {
            if let Some(person) = self.person(side)
                && let Some(record) = tree.person(person)
            {
                self.search_mut(side).query = localizer.person_name(record);
            }
        }
        self.labels.clear();
        self.prepare_chain(tree, localizer);
    }

    fn person(&self, side: Side) -> Option<PersonId> {
        match side {
            Side::First => self.first,
            Side::Second => self.second,
        }
    }

    fn person_mut(&mut self, side: Side) -> &mut Option<PersonId> {
        match side {
            Side::First => &mut self.first,
            Side::Second => &mut self.second,
        }
    }

    fn search(&self, side: Side) -> &PersonSearch {
        match side {
            Side::First => &self.first_search,
            Side::Second => &self.second_search,
        }
    }

    fn search_mut(&mut self, side: Side) -> &mut PersonSearch {
        match side {
            Side::First => &mut self.first_search,
            Side::Second => &mut self.second_search,
        }
    }

    /// Chooses a person; their name replaces the query.
    fn choose(&mut self, side: Side, person: PersonId, tree: &FamilyTree, localizer: &Localizer) {
        let Some(record) = tree.person(person) else {
            return;
        };
        *self.person_mut(side) = Some(person);
        *self.search_mut(side) = PersonSearch {
            query: localizer.person_name(record),
            ..PersonSearch::default()
        };
    }

    fn tie_count(&self) -> usize {
        match &self.kinship {
            Some(Kinship::Blood { ties, .. }) => ties.len(),
            Some(Kinship::Affinity(_)) => 1,
            _ => 0,
        }
    }

    /// The chain drawn: the selected tie's, or the one through the common
    /// descendant.
    fn chain(&self) -> Option<&Chain> {
        match self.kinship.as_ref()? {
            Kinship::Blood { ties, .. } => ties.get(self.selected).map(|tie| &tie.chain),
            Kinship::Affinity(tie) => Some(&tie.chain),
            Kinship::Unrelated { chain } => chain.as_ref(),
            Kinship::SamePerson => None,
        }
    }

    /// Lays out the drawn chain and prepares the texts of its cards.
    fn prepare_chain(&mut self, tree: &FamilyTree, localizer: &Localizer) {
        let Some(chain) = self.chain().cloned() else {
            self.layout = None;
            return;
        };
        let couples: Vec<bool> = chain
            .nodes()
            .iter()
            .map(|node| matches!(node, ChainNode::Couple(..)))
            .collect();
        self.layout = Some(layout_chain(chain.steps(), &couples, chain_config()));
        for person in chain.nodes().iter().flat_map(|node| node.persons()) {
            if !self.labels.contains_key(&person)
                && let Some(label) = card_label(tree, person, localizer)
            {
                self.labels.insert(person, label);
            }
        }
    }
}

pub fn chain_config() -> ChainConfig {
    ChainConfig {
        card: geneiced_layout::Size::new(metrics::CARD_WIDTH, metrics::CARD_HEIGHT),
        ..ChainConfig::default()
    }
}

fn card_label(tree: &FamilyTree, person: PersonId, localizer: &Localizer) -> Option<CardLabel> {
    let record = tree.person(person)?;
    let year = |kind| {
        tree.unique_event(person, kind).map_or_else(
            || localizer.text(msg::DATE_SHORT_UNKNOWN),
            |event| localizer.short_date(&event.date),
        )
    };
    let years = localizer.format(
        msg::STATS_DATES,
        &[
            ("birth", year(EventKind::Birth).into()),
            ("death", year(EventKind::Death).into()),
        ],
    );
    Some(CardLabel {
        name: fit(
            localizer.person_name(record),
            metrics::TEXT_WIDTH,
            metrics::NAME_SIZE,
            BOLD,
        ),
        years: fit(
            years,
            metrics::TEXT_WIDTH,
            metrics::YEARS_SIZE,
            Font::DEFAULT,
        ),
    })
}

/// The node where a chain turns from going up to going down: the common
/// ancestors of a blood tie between collateral relatives.
fn peak(chain: &Chain) -> Option<ChainNode> {
    let steps = chain.steps();
    (1..steps.len())
        .find(|index| steps[index - 1] == Step::Up && steps[*index] == Step::Down)
        .and_then(|index| chain.nodes().get(index).copied())
}

/// The node where a chain turns from going down to going up: the common
/// descendant of two persons not related by blood.
fn valley(chain: &Chain) -> Option<ChainNode> {
    let steps = chain.steps();
    (1..steps.len())
        .find(|index| steps[index - 1] == Step::Down && steps[*index] == Step::Up)
        .and_then(|index| chain.nodes().get(index).copied())
}

#[cfg(test)]
mod tests;
