//! The dialog of the Tree menu that changes the root person of the open
//! tree. The new root person is chosen among the persons of the family tree
//! (the selected person is proposed first); the dialog says how many persons
//! would leave the family tree and that the change cannot be undone. Once
//! the change is made, it gives the number of persons who left, with their
//! list on request.

use geneiced_core::root::{RootChange, plan_change_root};
use geneiced_core::search::fold;
use geneiced_core::{EditError, EventKind, FamilyTree, NameIndex, PersonId};
use geneiced_i18n::{Localizer, msg};
use iced::widget::{
    Column, Id, button, column, container, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::errors;
use crate::person_search::{self, PersonSearch};
use crate::shortcuts::Direction;
use crate::theme;

pub const SEARCH_INPUT: Id = Id::new("change-root-search");

const WIDTH: f32 = 520.0;
/// Persons listed in the summary before the list scrolls.
const LIST_VISIBLE: usize = 8;
const LIST_HEIGHT: f32 = 260.0;

#[derive(Debug, Clone)]
pub enum Message {
    Search(String),
    Submit,
    Choose(PersonId),
    Confirm,
    /// Shows or hides the list of the persons who left the family tree.
    ToggleList,
    /// A name in the list of the persons who left the family tree.
    ShowPerson(PersonId),
    Close,
}

/// What the dialog asks the application to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// Makes this person the root person.
    Change(PersonId),
    /// Closes the dialog and shows this person.
    ShowPerson(PersonId),
    Close,
}

#[derive(Debug)]
pub struct Dialog {
    stage: Stage,
}

#[derive(Debug)]
enum Stage {
    Choose(Choice),
    Done(Summary),
}

/// Choosing the new root person.
#[derive(Debug, Default)]
struct Choice {
    search: PersonSearch,
    /// The chosen person and the number of persons who would leave the
    /// family tree with them as the root person.
    chosen: Option<(PersonId, usize)>,
    /// Why the chosen person cannot become the root person, or why the
    /// change failed.
    error: Option<String>,
}

/// The change was made.
#[derive(Debug)]
struct Summary {
    root: PersonId,
    /// The persons who left the family tree, by name.
    left: Vec<PersonId>,
    list_open: bool,
}

impl Dialog {
    /// The dialog for `tree`, proposing `selected` (the family tree's
    /// selected person) when they can become the root person.
    pub fn new(tree: &FamilyTree, selected: PersonId, localizer: &Localizer) -> Self {
        let mut choice = Choice::default();
        let planned = plan_change_root(tree, selected);
        if planned.is_ok() {
            choice.set(selected, planned, tree, localizer);
        }
        Self {
            stage: Stage::Choose(choice),
        }
    }

    /// The chosen person, while choosing.
    #[cfg(test)]
    pub fn chosen(&self) -> Option<PersonId> {
        match &self.stage {
            Stage::Choose(choice) => choice.chosen.map(|(person, _)| person),
            Stage::Done(_) => None,
        }
    }

    /// Whether the change was made and its summary is shown.
    #[cfg(test)]
    pub fn is_done(&self) -> bool {
        matches!(self.stage, Stage::Done(_))
    }

    /// Handles a message. `candidate` tells the persons the search may
    /// list: those of the family tree, the root person aside.
    pub fn update(
        &mut self,
        message: Message,
        tree: &FamilyTree,
        index: &NameIndex,
        candidate: impl Fn(PersonId) -> bool,
        localizer: &Localizer,
    ) -> Action {
        match (&mut self.stage, message) {
            (_, Message::Close) => Action::Close,
            (Stage::Choose(choice), Message::Search(query)) => {
                choice.search.search_where(query, index, candidate);
                choice.chosen = None;
                choice.error = None;
                Action::None
            }
            (Stage::Choose(choice), Message::Submit) => {
                if let Some(person) = choice.search.highlighted() {
                    choice.choose(person, tree, localizer);
                }
                Action::None
            }
            (Stage::Choose(choice), Message::Choose(person)) => {
                choice.choose(person, tree, localizer);
                Action::None
            }
            (Stage::Choose(choice), Message::Confirm) => match choice.chosen {
                Some((person, _)) if choice.error.is_none() => Action::Change(person),
                _ => Action::None,
            },
            (Stage::Done(summary), Message::ToggleList) => {
                summary.list_open = !summary.list_open;
                Action::None
            }
            (Stage::Done(_), Message::ShowPerson(person)) => Action::ShowPerson(person),
            _ => Action::None,
        }
    }

    /// The change was made: `left` are the persons who left the family
    /// tree.
    pub fn done(&mut self, tree: &FamilyTree, mut left: Vec<PersonId>) {
        left.sort_by_cached_key(|id| {
            tree.person(*id).map(|person| {
                (
                    fold(&person.last_name),
                    fold(&person.first_names.join(" ")),
                    person.id,
                )
            })
        });
        self.stage = Stage::Done(Summary {
            root: tree.root(),
            left,
            list_open: false,
        });
    }

    /// The change was refused: `error` says why.
    pub fn failed(&mut self, error: String) {
        if let Stage::Choose(choice) = &mut self.stage {
            choice.error = Some(error);
        }
    }

    /// Closes the search results. Returns whether they were open.
    pub fn escape(&mut self) -> bool {
        match &mut self.stage {
            Stage::Choose(choice) if choice.search.open => {
                choice.search.open = false;
                true
            }
            _ => false,
        }
    }

    /// Moves the highlighted search result. Returns `false` when no result
    /// is shown.
    pub fn move_highlight(&mut self, direction: Direction) -> bool {
        let down = match direction {
            Direction::Up => false,
            Direction::Down => true,
            Direction::Left | Direction::Right => return false,
        };
        match &mut self.stage {
            Stage::Choose(choice) => choice.search.move_highlight(down),
            Stage::Done(_) => false,
        }
    }

    pub fn view<'a>(&'a self, tree: &'a FamilyTree, l: &Localizer) -> Element<'a, Message> {
        let content = match &self.stage {
            Stage::Choose(choice) => choice.view(tree, l),
            Stage::Done(summary) => summary.view(tree, l),
        };
        container(content.spacing(14))
            .padding(24)
            .width(Length::Fixed(WIDTH))
            .style(theme::panel)
            .into()
    }
}

impl Choice {
    /// Chooses a person; their name replaces the query.
    fn choose(&mut self, person: PersonId, tree: &FamilyTree, localizer: &Localizer) {
        self.set(person, plan_change_root(tree, person), tree, localizer);
    }

    /// Shows the chosen `person` with what making them the root person
    /// would do (`planned`).
    fn set(
        &mut self,
        person: PersonId,
        planned: Result<RootChange, EditError>,
        tree: &FamilyTree,
        localizer: &Localizer,
    ) {
        let Some(record) = tree.person(person) else {
            return;
        };
        self.search = PersonSearch {
            query: localizer.person_name(record),
            ..PersonSearch::default()
        };
        match planned {
            Ok(change) => {
                self.chosen = Some((person, change.leaving.len()));
                self.error = None;
            }
            Err(error) => {
                self.chosen = None;
                self.error = Some(errors::edit(localizer, &error));
            }
        }
    }

    fn view<'a>(&'a self, tree: &'a FamilyTree, l: &Localizer) -> Column<'a, Message> {
        let current = name(tree, tree.root(), l);
        let input = text_input(&l.text(msg::TREE_SEARCH_PLACEHOLDER), &self.search.query)
            .id(SEARCH_INPUT)
            .on_input(Message::Search)
            .on_submit(Message::Submit)
            .padding([6, 10])
            .width(Length::Fixed(person_search::RESULTS_WIDTH));
        let mut picker = column![
            text(l.text(msg::CHANGE_ROOT_NEW))
                .size(13)
                .style(theme::muted),
            input
        ]
        .spacing(4);
        if self.search.open {
            picker = picker.push(person_search::results(
                &self.search,
                tree,
                l,
                Message::Choose,
            ));
        } else if let Some((person, _)) = self.chosen {
            let birth = tree
                .unique_event(person, EventKind::Birth)
                .map_or_else(|| l.text(msg::UNKNOWN), |event| l.date(&event.date));
            picker = picker.push(
                text(l.format(msg::TREE_SEARCH_RESULT_BIRTH, &[("date", birth.into())]))
                    .size(12)
                    .style(theme::muted),
            );
        }

        let mut content = column![
            text(l.text(msg::CHANGE_ROOT_TITLE)).size(22),
            text(l.format(msg::CHANGE_ROOT_CURRENT, &[("name", current.into())])).size(14),
            text(l.text(msg::CHANGE_ROOT_HELP))
                .size(13)
                .style(theme::muted),
            picker,
        ];
        if let Some((_, leaving)) = self.chosen {
            content = content.push(
                text(l.format(msg::CHANGE_ROOT_LEAVING, &[("count", leaving.into())])).size(14),
            );
        }
        if let Some(error) = &self.error {
            content = content.push(text(error.clone()).size(13).style(theme::error_text));
        }
        let confirm = self
            .chosen
            .filter(|_| self.error.is_none())
            .map(|_| Message::Confirm);
        content
            .push(
                container(text(l.text(msg::CHANGE_ROOT_IRREVERSIBLE)).size(13))
                    .padding([8, 12])
                    .width(Length::Fill)
                    .style(theme::attention_box),
            )
            .push(
                row![
                    space::horizontal(),
                    button(text(l.text(msg::DIALOG_CANCEL)))
                        .style(button::secondary)
                        .padding([8, 16])
                        .on_press(Message::Close),
                    button(text(l.text(msg::CHANGE_ROOT_CONFIRM)))
                        .style(button::primary)
                        .padding([8, 16])
                        .on_press_maybe(confirm),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
    }
}

impl Summary {
    fn view<'a>(&'a self, tree: &'a FamilyTree, l: &Localizer) -> Column<'a, Message> {
        let root = name(tree, self.root, l);
        let mut content = column![
            text(l.text(msg::CHANGE_ROOT_DONE_TITLE)).size(22),
            text(l.format(msg::CHANGE_ROOT_DONE, &[("name", root.into())])).size(14),
            text(l.format(msg::CHANGE_ROOT_LEFT, &[("count", self.left.len().into())])).size(14),
        ];
        if !self.left.is_empty() {
            let toggle = if self.list_open {
                msg::CHANGE_ROOT_HIDE_LIST
            } else {
                msg::CHANGE_ROOT_SHOW_LIST
            };
            content = content.push(
                button(text(l.text(toggle)).size(14))
                    .padding([2, 4])
                    .style(theme::link)
                    .on_press(Message::ToggleList),
            );
        }
        if self.list_open {
            let list = self
                .left
                .iter()
                .fold(Column::new().spacing(2), |list, person| {
                    list.push(
                        button(text(name(tree, *person, l)).size(14))
                            .padding([2, 4])
                            .style(theme::link)
                            .on_press(Message::ShowPerson(*person)),
                    )
                });
            // A shrinking scrollable never scrolls: long lists get a fixed
            // height instead.
            let height = if self.left.len() > LIST_VISIBLE {
                Length::Fixed(LIST_HEIGHT)
            } else {
                Length::Shrink
            };
            content = content.push(scrollable(list).height(height));
        }
        content.push(
            row![
                space::horizontal(),
                button(text(l.text(msg::DIALOG_CLOSE)))
                    .style(button::primary)
                    .padding([8, 16])
                    .on_press(Message::Close),
            ]
            .align_y(Alignment::Center),
        )
    }
}

fn name(tree: &FamilyTree, person: PersonId, l: &Localizer) -> String {
    tree.person(person)
        .map_or_else(|| l.text(msg::UNKNOWN), |record| l.person_name(record))
}

#[cfg(test)]
mod tests {
    use geneiced_core::{Language, Membership, Operation, ParentSlot, Person, Sex};
    use iced_test::simulator;

    use super::*;

    fn id(raw: i64) -> PersonId {
        PersonId::from_raw(raw)
    }

    /// Root 1 (Aube Valbrume) with her father 2 (Odon Valbrume); 3 (Ilda
    /// Corbel) and 4 (Rose Belcourt) are outside persons.
    fn tree() -> FamilyTree {
        let person = |raw, first: &str, last: &str, sex| Person {
            first_names: vec![first.to_owned()],
            last_name: last.to_owned(),
            sex,
            ..Person::new(id(raw))
        };
        let mut tree = FamilyTree::new("Valbrume", person(1, "Aube", "Valbrume", Sex::Female));
        for (raw, first, last, sex) in [
            (2, "Odon", "Valbrume", Sex::Male),
            (3, "Ilda", "Corbel", Sex::Female),
            (4, "Rose", "Belcourt", Sex::Female),
        ] {
            assert_eq!(tree.new_person_id(), id(raw));
            tree.apply(&Operation::InsertPerson(person(raw, first, last, sex)))
                .unwrap();
        }
        tree.link_parent(id(1), ParentSlot::First, id(2)).unwrap();
        tree
    }

    struct Fixture {
        tree: FamilyTree,
        index: NameIndex,
        localizer: Localizer,
        dialog: Dialog,
    }

    impl Fixture {
        fn new(selected: i64) -> Self {
            let tree = tree();
            let localizer = Localizer::new(Language::English);
            let dialog = Dialog::new(&tree, id(selected), &localizer);
            Self {
                index: NameIndex::new(&tree),
                tree,
                localizer,
                dialog,
            }
        }

        fn send(&mut self, message: Message) -> Action {
            let membership = Membership::new(&self.tree);
            let root = self.tree.root();
            self.dialog.update(
                message,
                &self.tree,
                &self.index,
                |person| person != root && membership.in_tree(person),
                &self.localizer,
            )
        }

        fn shows(&self, text: &str) -> bool {
            simulator(self.dialog.view(&self.tree, &self.localizer))
                .find(text)
                .is_ok()
        }
    }

    #[test]
    fn the_selected_person_is_proposed_when_they_can_become_the_root_person() {
        let fixture = Fixture::new(2);
        assert_eq!(fixture.dialog.chosen(), Some(id(2)));
        assert!(fixture.shows("Odon Valbrume"));
        assert!(fixture.shows("Nobody will leave the family tree."));
        // The root person and outside persons are not proposed.
        for selected in [1, 3] {
            let fixture = Fixture::new(selected);
            assert_eq!(fixture.dialog.chosen(), None);
            assert!(!fixture.shows("Nobody will leave the family tree."));
        }
    }

    #[test]
    fn the_search_offers_the_persons_of_the_tree_and_the_choice_is_confirmed() {
        let mut fixture = Fixture::new(1);
        assert_eq!(fixture.send(Message::Confirm), Action::None);
        fixture.send(Message::Search("e".into()));
        // Ilda and Rose are outside persons, Aube is the root person.
        assert!(fixture.shows("Odon Valbrume"));
        assert!(!fixture.shows("Ilda Corbel"));
        assert!(!fixture.shows("Aube Valbrume"));
        assert!(fixture.dialog.move_highlight(Direction::Down));
        assert!(fixture.dialog.escape());
        assert!(!fixture.dialog.escape());
        assert!(!fixture.dialog.move_highlight(Direction::Down));

        fixture.send(Message::Search("odon".into()));
        fixture.send(Message::Submit);
        assert_eq!(fixture.dialog.chosen(), Some(id(2)));
        assert!(fixture.shows("Birth: Unknown"));
        assert_eq!(fixture.send(Message::Confirm), Action::Change(id(2)));
        // Typing again forgets the choice.
        fixture.send(Message::Search("odo".into()));
        assert_eq!(fixture.dialog.chosen(), None);
        assert_eq!(fixture.send(Message::Confirm), Action::None);
        assert_eq!(fixture.send(Message::Close), Action::Close);
    }

    #[test]
    fn a_refused_person_or_change_is_explained() {
        let mut fixture = Fixture::new(1);
        fixture.send(Message::Choose(id(3)));
        assert!(fixture.shows("An outside person cannot become the root person."));
        assert_eq!(fixture.send(Message::Confirm), Action::None);

        fixture.send(Message::Choose(id(2)));
        assert!(!fixture.shows("An outside person cannot become the root person."));
        fixture.dialog.failed("The change failed.".into());
        assert!(fixture.shows("The change failed."));
        assert_eq!(fixture.send(Message::Confirm), Action::None);
    }

    #[test]
    fn counts_of_persons_leaving_are_worded_in_both_languages() {
        // French counts 0 as singular: nobody leaving has its own wording.
        let cases: [(Language, _, usize, &str); 6] = [
            (
                Language::English,
                msg::CHANGE_ROOT_LEAVING,
                0,
                "Nobody will leave the family tree.",
            ),
            (
                Language::English,
                msg::CHANGE_ROOT_LEFT,
                1,
                "1 person left the family tree and is now an outside person.",
            ),
            (
                Language::French,
                msg::CHANGE_ROOT_LEAVING,
                0,
                "Personne ne quittera l’arbre généalogique.",
            ),
            (
                Language::French,
                msg::CHANGE_ROOT_LEFT,
                0,
                "Personne n’a quitté l’arbre généalogique.",
            ),
            (
                Language::French,
                msg::CHANGE_ROOT_LEFT,
                1,
                "1 personne a quitté l’arbre généalogique et est désormais une personne extérieure.",
            ),
            (
                Language::French,
                msg::CHANGE_ROOT_LEAVING,
                3,
                "3 personnes quitteront l’arbre généalogique et deviendront des personnes extérieures.",
            ),
        ];
        for (language, id, count, expected) in cases {
            let l = Localizer::new(language);
            assert_eq!(l.format(id, &[("count", count.into())]), expected);
        }
    }

    #[test]
    fn the_summary_lists_the_persons_who_left_on_request() {
        let mut fixture = Fixture::new(2);
        fixture
            .tree
            .apply(&Operation::SetRoot {
                old: id(1),
                new: id(2),
            })
            .unwrap();
        fixture.dialog.done(&fixture.tree, Vec::new());
        assert!(fixture.dialog.is_done());
        assert!(fixture.shows("Odon Valbrume is now the root person."));
        assert!(fixture.shows("Nobody left the family tree."));
        assert!(!fixture.shows("Show the list"));

        // Nobody leaves the family tree with the rules of today: the list is
        // given as a later rule could make it.
        fixture.dialog.done(&fixture.tree, vec![id(4), id(3)]);
        assert!(fixture.shows("2 persons left the family tree and are now outside persons."));
        assert!(!fixture.shows("Ilda Corbel"));
        assert_eq!(fixture.send(Message::ToggleList), Action::None);
        assert!(fixture.shows("Hide the list"));
        let mut ui = simulator(fixture.dialog.view(&fixture.tree, &fixture.localizer));
        // By name: Belcourt before Corbel.
        let belcourt = ui.find("Rose Belcourt").unwrap().bounds().y;
        let corbel = ui.find("Ilda Corbel").unwrap().bounds().y;
        assert!(belcourt < corbel);
        ui.click("Ilda Corbel").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(
            messages.as_slice(),
            [Message::ShowPerson(person)] if *person == id(3)
        ));
        assert_eq!(
            fixture.send(Message::ShowPerson(id(3))),
            Action::ShowPerson(id(3))
        );
        fixture.send(Message::ToggleList);
        assert!(!fixture.shows("Ilda Corbel"));
    }
}
