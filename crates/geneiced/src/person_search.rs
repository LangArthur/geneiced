//! Search of a person by name, shared by the family tree page, the
//! add-parent form and the relationship calculator: a text field with the
//! list of results under it.

use geneiced_core::{EventKind, FamilyTree, NameIndex, PersonId};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{Column, button, column, container, opaque, scrollable, text};
use iced::{Element, Length};

use crate::theme;

/// Results listed by a search.
const LIMIT: usize = 20;
pub const RESULTS_WIDTH: f32 = 320.0;
const RESULTS_MAX_HEIGHT: f32 = 480.0;

#[derive(Debug, Default)]
pub struct PersonSearch {
    pub query: String,
    pub results: Vec<PersonId>,
    pub truncated: bool,
    /// The result chosen with the arrow keys, by index.
    pub highlighted: usize,
    /// Whether the results are shown.
    pub open: bool,
}

impl PersonSearch {
    /// Searches the names matching `query`; the results open unless the
    /// query is blank.
    pub fn search(&mut self, query: String, index: &NameIndex) {
        self.search_where(query, index, |_| true);
    }

    /// Like [`PersonSearch::search`], among the persons `keep` accepts.
    pub fn search_where(
        &mut self,
        query: String,
        index: &NameIndex,
        keep: impl Fn(PersonId) -> bool,
    ) {
        let results = index.search_where(&query, LIMIT, keep);
        *self = Self {
            open: !query.trim().is_empty(),
            query,
            results: results.persons,
            truncated: results.truncated,
            highlighted: 0,
        };
    }

    /// The highlighted result, when the results are shown.
    pub fn highlighted(&self) -> Option<PersonId> {
        self.open
            .then(|| self.results.get(self.highlighted).copied())
            .flatten()
    }

    /// Moves the highlighted result. Returns `false` when no result is
    /// shown.
    pub fn move_highlight(&mut self, down: bool) -> bool {
        if !self.open || self.results.is_empty() {
            return false;
        }
        let last = self.results.len() - 1;
        self.highlighted = if down {
            (self.highlighted + 1).min(last)
        } else {
            self.highlighted.saturating_sub(1)
        };
        true
    }
}

/// The results of a search, to show under its field; `on_choose` is the
/// message of a result.
pub fn results<'a, M: Clone + 'a>(
    search: &PersonSearch,
    tree: &FamilyTree,
    l: &Localizer,
    on_choose: impl Fn(PersonId) -> M,
) -> Element<'a, M> {
    let body: Element<'a, M> = if search.results.is_empty() {
        container(
            text(l.text(msg::TREE_SEARCH_NO_RESULTS))
                .size(14)
                .style(theme::muted),
        )
        .padding([8, 12])
        .into()
    } else {
        let mut list = search
            .results
            .iter()
            .enumerate()
            .filter_map(|(index, id)| Some((index, tree.person(*id)?)))
            .fold(Column::new().spacing(2), |list, (index, person)| {
                let birth = tree
                    .unique_event(person.id, EventKind::Birth)
                    .map_or_else(|| l.text(msg::UNKNOWN), |event| l.date(&event.date));
                let entry = column![
                    text(l.person_name(person)).size(14),
                    text(l.format(msg::TREE_SEARCH_RESULT_BIRTH, &[("date", birth.into())]))
                        .size(12)
                        .style(theme::muted),
                ]
                .spacing(2);
                list.push(
                    button(entry)
                        .width(Length::Fill)
                        .padding([6, 10])
                        .style(theme::list_entry(index == search.highlighted))
                        .on_press(on_choose(person.id)),
                )
            });
        if search.truncated {
            list = list.push(
                container(
                    text(l.format(
                        msg::TREE_SEARCH_MORE_RESULTS,
                        &[("count", search.results.len().into())],
                    ))
                    .size(12)
                    .style(theme::muted),
                )
                .padding([6, 10]),
            );
        }
        scrollable(list)
            .style(theme::scrolling)
            .height(Length::Shrink)
            .into()
    };
    let panel = container(body)
        .padding(4)
        .width(Length::Fixed(RESULTS_WIDTH))
        .max_height(RESULTS_MAX_HEIGHT)
        .style(theme::panel);
    opaque(panel)
}

#[cfg(test)]
mod tests {
    use geneiced_core::{Person, Sex};

    use super::*;

    fn index() -> NameIndex {
        let mut tree = FamilyTree::new(
            "Test",
            Person {
                first_names: vec!["Aube".into()],
                last_name: "Valbrume".into(),
                sex: Sex::Female,
                ..Person::new(PersonId::from_raw(1))
            },
        );
        let other = tree.new_person_id();
        tree.apply(&geneiced_core::Operation::InsertPerson(Person {
            first_names: vec!["Odon".into()],
            last_name: "Valbrume".into(),
            ..Person::new(other)
        }))
        .unwrap();
        NameIndex::new(&tree)
    }

    #[test]
    fn results_open_for_a_query_and_follow_the_arrows() {
        let index = index();
        let mut search = PersonSearch::default();
        search.search("  ".into(), &index);
        assert!(!search.open);
        assert_eq!(search.highlighted(), None);
        assert!(!search.move_highlight(true));

        search.search("valbrume".into(), &index);
        assert!(search.open);
        assert_eq!(search.results.len(), 2);
        assert_eq!(search.highlighted(), Some(search.results[0]));
        assert!(search.move_highlight(true));
        assert!(search.move_highlight(true));
        assert_eq!(
            search.highlighted, 1,
            "the highlight stays on the last result"
        );
        assert!(search.move_highlight(false));
        assert_eq!(search.highlighted, 0);
        search.open = false;
        assert_eq!(search.highlighted(), None);
    }
}
