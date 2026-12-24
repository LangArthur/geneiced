use geneiced_core::date_input::DateMode;
use geneiced_core::{
    CardDisplay, CommandKind, CompletenessChecks, EventKind, EventRef, History, KindInput,
    Language, LongNames, NameOrder, ParentAges, ParentSlot, Person, Sex, TreeViewSettings,
    WarningKind,
};
use geneiced_layout::Point;

use crate::measure::text_width;
use iced::mouse;
use iced::widget::text_editor;

use super::*;

/// Root person 1 (Aube Valbrume), parents 2 (Odon Valbrume) and 3 (Ilda
/// Corbel); person 4 (Brune Corbel) is the mother of 3 and of 2 (pedigree
/// collapse: Sosa numbers 5 and 7).
fn tree() -> FamilyTree {
    let person = |first: &str, last: &str, sex| Person {
        first_names: vec![first.to_owned()],
        last_name: last.to_owned(),
        sex,
        ..Person::new(PersonId::from_raw(0))
    };
    let mut tree = FamilyTree::new("Valbrume", person("Aube", "Valbrume", Sex::Female));
    let root = tree.root();
    let (father, mother, grandmother) = (
        tree.new_person_id(),
        tree.new_person_id(),
        tree.new_person_id(),
    );
    tree.apply_all(&[
        Operation::InsertPerson(Person {
            id: father,
            ..person("Odon", "Valbrume", Sex::Male)
        }),
        Operation::InsertPerson(Person {
            id: mother,
            ..person("Ilda", "Corbel", Sex::Female)
        }),
        Operation::InsertPerson(Person {
            id: grandmother,
            ..person("Brune", "Corbel", Sex::Female)
        }),
    ])
    .unwrap();
    for (child, slot, parent) in [
        (root, ParentSlot::First, father),
        (root, ParentSlot::Second, mother),
        (mother, ParentSlot::Second, grandmother),
        (father, ParentSlot::Second, grandmother),
    ] {
        tree.link_parent(child, slot, parent).unwrap();
    }
    tree
}

const TODAY: i64 = 20_810;

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn localizer() -> Localizer {
    Localizer::new(Language::English)
}

struct Fixture {
    document: Document,
    localizer: Localizer,
    view: TreeView,
    /// Holds the pictures of the tree.
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let tree = tree();
        let localizer = localizer();
        let dir = tempfile::tempdir().unwrap();
        let mut document = Document::new(tree, History::DEFAULT_CAPACITY);
        let mut view = TreeView::new(
            document.tree(),
            TreeViewSettings::default(),
            dir.path().to_owned(),
            WarningChecks::on(TODAY),
            CompletenessChecks::default(),
            CardDisplay::default(),
        );
        view.update(
            Message::Viewport(Size::new(1000.0, 700.0)),
            &mut document,
            &localizer,
        );
        Self {
            document,
            localizer,
            view,
            dir,
        }
    }

    fn tree(&self) -> &FamilyTree {
        self.document.tree()
    }

    fn send(&mut self, message: Message) -> Outcome {
        self.view
            .update(message, &mut self.document, &self.localizer)
    }

    fn escape(&mut self) -> bool {
        self.view.escape(&mut self.document, &self.localizer).0
    }

    fn move_highlight(&mut self, direction: Direction) -> bool {
        self.view.move_highlight(direction, self.document.tree())
    }

    fn step(&mut self, direction: Direction) {
        self.view
            .step(direction, self.document.tree(), &self.localizer);
    }

    /// Applies operations to the tree as an edit made elsewhere.
    fn apply(&mut self, operations: &[Operation]) {
        self.document
            .execute(Command::new(CommandKind::EditPerson, operations.to_vec()))
            .unwrap();
        self.view
            .tree_changed(self.document.tree(), operations, &self.localizer);
    }

    /// Opens the full card of `person` by hovering their card.
    fn open_card(&mut self, person: i64) {
        let node = self.node_of(person);
        self.send(Message::Hover(Some(node)));
        let since = self.view.hovered_since.unwrap();
        self.send(Message::HoverTick(since + HOVER_DELAY));
        assert_eq!(self.view.card.as_ref().unwrap().person, id(person));
    }

    fn layout(&self) -> &TreeLayout {
        self.view.layout.as_ref().unwrap()
    }

    fn node_of(&self, person: i64) -> NodeId {
        self.layout().find(id(person)).unwrap()
    }

    /// Ends the running animation.
    fn finish_animation(&mut self) {
        self.send(Message::Frame(Instant::now() + Duration::from_secs(5)));
    }
}

fn close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
}

#[test]
fn a_tree_opens_on_its_root_person() {
    let fixture = Fixture::new();
    assert_eq!(fixture.view.selected_person(), id(1));
    assert_eq!(fixture.view.selection.sosa, Some(Sosa::ROOT));
    let layout = fixture.layout();
    assert_eq!(layout.nodes().len(), 5);
    assert!(close(
        fixture.view.camera.center,
        fixture.view.selected_center()
    ));
    assert_eq!(fixture.view.camera.zoom(), 1.0);
    // The cards in view have their texts.
    let texts = fixture.view.labels.get(id(1)).unwrap();
    assert_eq!(texts.last_name, "Valbrume");
    assert_eq!(texts.birth, "b. Unknown");
}

#[test]
fn double_clicking_a_card_keeps_its_line() {
    let mut fixture = Fixture::new();
    // The grandmother through the mother: Sosa 7.
    let occurrences = fixture.layout().occurrences(id(4)).to_vec();
    assert_eq!(occurrences.len(), 2);
    let through_mother = occurrences
        .into_iter()
        .find(|node| fixture.layout().node(*node).unwrap().sosa == Sosa::new(7))
        .unwrap();
    fixture.send(Message::SelectNode(through_mother));
    assert_eq!(fixture.view.selected_person(), id(4));
    assert_eq!(fixture.view.selection.sosa, Sosa::new(7));
    // Her child along the line is the mother (Sosa 3).
    let mother = fixture.layout().node(fixture.node_of(3)).unwrap();
    assert_eq!(mother.sosa, Sosa::new(3));
    // The camera moves to her.
    assert!(fixture.view.animation.is_some());
    fixture.finish_animation();
    assert!(fixture.view.animation.is_none());
    assert!(close(
        fixture.view.camera.center,
        fixture.view.selected_center()
    ));
}

#[test]
fn links_and_search_use_the_smallest_number() {
    let mut fixture = Fixture::new();
    fixture.send(Message::Select(id(4)));
    assert_eq!(fixture.view.selection.sosa, Sosa::new(5));
    fixture.send(Message::ShowRoot);
    assert_eq!(fixture.view.selected_person(), id(1));
    assert_eq!(fixture.view.selection.sosa, Some(Sosa::ROOT));
}

#[test]
fn previous_person_goes_back_through_the_selections() {
    let mut fixture = Fixture::new();
    assert!(!fixture.view.has_previous());
    fixture.send(Message::Select(id(2)));
    fixture.send(Message::SelectNode(fixture.node_of(4)));
    // Selecting the same person again is not a step back.
    fixture.send(Message::Select(id(4)));
    assert_eq!(fixture.view.selected_person(), id(4));

    fixture.send(Message::ShowPrevious);
    assert_eq!(fixture.view.selected_person(), id(2));
    assert_eq!(fixture.view.selection.sosa, Sosa::new(2));
    fixture.send(Message::ShowPrevious);
    assert_eq!(fixture.view.selected_person(), id(1));
    assert!(!fixture.view.has_previous());
    // Nothing left: the button does nothing.
    fixture.send(Message::ShowPrevious);
    assert_eq!(fixture.view.selected_person(), id(1));
}

#[test]
fn previous_person_skips_deleted_persons() {
    let mut fixture = Fixture::new();
    fixture.send(Message::Select(id(3)));
    fixture.send(Message::Select(id(2)));
    fixture.send(Message::Delete(id(3)));
    fixture.send(Message::ConfirmDelete);
    assert!(fixture.tree().person(id(3)).is_none());
    assert_eq!(fixture.view.selected_person(), id(2));

    fixture.send(Message::ShowPrevious);
    assert_eq!(fixture.view.selected_person(), id(1));
    assert!(!fixture.view.has_previous());
}

#[test]
fn the_wheel_zooms_around_the_pointer() {
    let mut fixture = Fixture::new();
    let anchor = Vector::new(100.0, -50.0);
    let viewport = layout_size(Size::new(1000.0, 700.0));
    let screen = Point::new(600.0, 300.0);
    let under_pointer = fixture.view.camera.to_layout(screen, viewport);
    fixture.send(Message::Zoom {
        factor: 2.0,
        anchor,
    });
    // A second notch during the animation accumulates.
    fixture.send(Message::Zoom {
        factor: 1.25,
        anchor,
    });
    fixture.finish_animation();
    assert!((fixture.view.camera.zoom() - 2.5).abs() < 1e-3);
    assert!(close(
        fixture.view.camera.to_layout(screen, viewport),
        under_pointer
    ));
}

#[test]
fn dragging_and_arrow_keys_move_the_tree() {
    let mut fixture = Fixture::new();
    let start = fixture.view.camera.center;
    fixture.send(Message::Pan(Vector::new(40.0, 10.0)));
    assert!(close(
        fixture.view.camera.center,
        Point::new(start.x - 40.0, start.y - 10.0)
    ));
    fixture.step(Direction::Right);
    fixture.step(Direction::Right);
    fixture.finish_animation();
    assert!((fixture.view.camera.center.x - (start.x - 40.0 + 2.0 * ARROW_STEP)).abs() < 1e-3);
}

#[test]
fn fitting_shows_the_whole_tree() {
    let mut fixture = Fixture::new();
    // An icon button, named by its tooltip.
    assert!(!shows(&fixture, "Fit to screen"));
    assert!(matches!(
        click_id(&fixture, view::FIT_BUTTON)[..],
        [Message::Fit]
    ));
    fixture.send(Message::Fit);
    fixture.finish_animation();
    let viewport = layout_size(Size::new(1000.0, 700.0));
    let visible = fixture.view.camera.visible(viewport);
    let bounds = fixture.layout().bounds();
    assert!(visible.x <= bounds.x && visible.right() >= bounds.right());
    assert!(visible.y <= bounds.y && visible.bottom() >= bounds.bottom());
    // Under the floating search bar.
    let screen = fixture.view.camera.rect_to_screen(bounds, viewport);
    assert!(screen.y >= view::SEARCH_REACH);
}

#[test]
fn the_controls_float_over_the_chart() {
    let mut fixture = Fixture::new();
    for label in [
        "Close relatives",
        "Generations",
        "Root person",
        "Previous person",
    ] {
        assert!(shows(&fixture, label), "{label}");
    }
    let mut ui = iced_test::simulator(view(
        &fixture.view,
        fixture.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    ui.click(iced_test::selector::id(SEARCH_INPUT)).unwrap();
    ui.typewrite("Val");
    assert!(
        ui.into_messages()
            .any(|message| matches!(message, Message::SearchChanged(query) if query == "Val"))
    );
    // The results are listed under the search bar.
    fixture.send(Message::SearchChanged("Val".into()));
    assert!(shows(&fixture, "Aube Valbrume"));
    // The tree is shown completely: no note says otherwise.
    assert!(!shows(&fixture, "The tree is too large"));
}

#[test]
fn the_tree_settings_react_to_their_labels_and_buttons() {
    let fixture = Fixture::new();
    let click = |label: &str| {
        let mut ui = iced_test::simulator(view(
            &fixture.view,
            fixture.tree(),
            &fixture.localizer,
            None,
            std::convert::identity,
        ));
        ui.click(label).unwrap();
        ui.into_messages().collect::<Vec<_>>()
    };
    // The label of a tick toggles it, like the tick itself.
    assert!(matches!(
        click("Close relatives").as_slice(),
        [Message::CloseRelativesShown(true)]
    ));
    assert!(matches!(
        click("Root person").as_slice(),
        [Message::ShowRoot]
    ));
    // Nobody was selected before.
    assert!(click("Previous person").is_empty());
}

#[test]
fn the_next_occurrence_is_brought_into_view() {
    let mut fixture = Fixture::new();
    let occurrences = fixture.layout().occurrences(id(4)).to_vec();
    fixture.send(Message::NextOccurrence(occurrences[0]));
    fixture.finish_animation();
    let second = fixture.layout().node(occurrences[1]).unwrap().rect.center();
    assert!(close(fixture.view.camera.center, second));
}

#[test]
fn hovering_opens_the_full_card_after_a_delay() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::Hover(Some(node)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY / 2));
    assert!(fixture.view.card.is_none());
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(2));

    // Moving to the full card keeps it open.
    fixture.send(Message::Hover(None));
    fixture.send(Message::CardPointer(true));
    fixture.send(Message::HoverTick(Instant::now() + CLOSE_DELAY * 2));
    assert!(fixture.view.card.is_some());

    // Leaving both closes it after a delay.
    fixture.send(Message::CardPointer(false));
    let left = fixture.view.card.as_ref().unwrap().left_at.unwrap();
    fixture.send(Message::HoverTick(left + CLOSE_DELAY / 2));
    assert!(fixture.view.card.is_some());
    fixture.send(Message::HoverTick(left + CLOSE_DELAY));
    assert!(fixture.view.card.is_none());
}

#[test]
fn escape_closes_the_card_until_the_pointer_leaves() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::Hover(Some(node)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    assert!(fixture.escape());
    assert!(fixture.view.card.is_none());
    fixture.send(Message::HoverTick(since + HOVER_DELAY * 3));
    assert!(fixture.view.card.is_none());
    assert!(!fixture.escape());

    fixture.send(Message::Hover(None));
    fixture.send(Message::Hover(Some(node)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    assert!(fixture.view.card.is_some());
}

#[test]
fn moving_the_tree_closes_the_card() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::Hover(Some(node)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    fixture.send(Message::Pan(Vector::new(5.0, 0.0)));
    assert!(fixture.view.card.is_none());
}

#[test]
fn search_lists_matches_and_selects_one() {
    let mut fixture = Fixture::new();
    fixture.send(Message::SearchChanged("corb".into()));
    assert!(fixture.view.search.open);
    // Brune before Ilda: same last name, alphabetical first names.
    assert_eq!(fixture.view.search.results, [id(4), id(3)]);
    assert!(fixture.move_highlight(Direction::Down));
    assert!(fixture.move_highlight(Direction::Down));
    assert_eq!(fixture.view.search.highlighted, 1);
    fixture.send(Message::SearchSubmitted);
    assert_eq!(fixture.view.selected_person(), id(3));
    assert!(!fixture.view.search.open);

    // Escape closes the results first.
    fixture.send(Message::SearchChanged("x".into()));
    assert!(fixture.escape());
    assert!(!fixture.move_highlight(Direction::Down));
}

#[test]
fn the_generation_limit_rebuilds_the_view() {
    let mut fixture = Fixture::new();
    fixture.send(Message::GenerationsSelected(Some(1)));
    assert_eq!(fixture.view.settings().max_generations(), Some(1));
    assert_eq!(fixture.layout().generations(), 1);
    assert_eq!(fixture.layout().nodes().len(), 3);
    fixture.send(Message::GenerationsSelected(None));
    assert_eq!(fixture.layout().nodes().len(), 5);
}

#[test]
fn tree_changes_update_the_view() {
    let mut fixture = Fixture::new();
    fixture.send(Message::Select(id(3)));
    let grandmother = fixture.tree().person(id(4)).unwrap().clone();
    let renamed = Person {
        last_name: "Brumaire".into(),
        ..grandmother.clone()
    };
    let rename = [Operation::UpdatePerson {
        old: grandmother,
        new: renamed.clone(),
    }];
    fixture.apply(&rename);
    assert_eq!(
        fixture.view.labels.get(id(4)).unwrap().last_name,
        "Brumaire"
    );
    fixture.send(Message::SearchChanged("brumaire".into()));
    assert_eq!(fixture.view.search.results, [id(4)]);

    // The mother loses her parent: the layout follows.
    let unlink = [Operation::SetFamilyParent {
        family: fixture.tree().family_of(id(3)).unwrap(),
        slot: ParentSlot::Second,
        old: Some(id(4)),
        new: None,
    }];
    fixture.apply(&unlink);
    assert_eq!(fixture.view.selected_person(), id(3));
    assert_eq!(fixture.layout().generations(), 0);
}

#[test]
fn the_language_changes_the_card_texts() {
    let mut fixture = Fixture::new();
    let french = Localizer::new(Language::French);
    fixture
        .view
        .language_changed(fixture.document.tree(), &french);
    assert_eq!(fixture.view.labels.get(id(1)).unwrap().birth, "° Inconnu");
}

#[test]
fn a_broken_line_falls_back_to_the_smallest_number() {
    let mut fixture = Fixture::new();
    // The grandmother through the mother (Sosa 7), then the mother loses
    // her: the grandmother keeps her other line, Sosa 5.
    let through_mother = fixture
        .layout()
        .occurrences(id(4))
        .iter()
        .copied()
        .find(|node| fixture.layout().node(*node).unwrap().sosa == Sosa::new(7))
        .unwrap();
    fixture.send(Message::SelectNode(through_mother));
    let unlink = [Operation::SetFamilyParent {
        family: fixture.tree().family_of(id(3)).unwrap(),
        slot: ParentSlot::Second,
        old: Some(id(4)),
        new: None,
    }];
    fixture.apply(&unlink);
    assert_eq!(fixture.view.selection.sosa, Sosa::new(5));
    let selected = fixture.layout().node(fixture.layout().selected()).unwrap();
    assert_eq!(selected.sosa, Sosa::new(5));
}

#[test]
fn the_card_delay_restarts_after_the_tree_moved() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::Hover(Some(node)));
    fixture.send(Message::Pan(Vector::new(5.0, 0.0)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    assert_eq!(
        fixture.view.card.as_ref().unwrap().anchor,
        Anchor::Node(node)
    );
}

fn input(field: Field, text: &str) -> Message {
    Message::Editor(EditorMessage::Input(field, text.to_owned()))
}

/// Types a letter in a field of several lines.
fn insert(field: Field, letter: char) -> Message {
    let edit = text_editor::Edit::Insert(letter);
    Message::Editor(EditorMessage::Text(field, text_editor::Action::Edit(edit)))
}

/// The last name typed in the open form.
fn form_last_name(fixture: &Fixture) -> &str {
    &fixture
        .view
        .form
        .as_ref()
        .unwrap()
        .draft
        .record()
        .person
        .last_name
}

#[test]
fn a_new_father_takes_the_name_of_the_child_until_made_a_woman() {
    let mut fixture = Fixture::new();
    // Odon has only his mother: the new parent is his father.
    fixture.send(Message::AddParent(id(2)));
    let sex = |fixture: &Fixture| {
        fixture
            .view
            .form
            .as_ref()
            .unwrap()
            .draft
            .record()
            .person
            .sex
    };
    assert_eq!(sex(&fixture), Sex::Male);
    assert_eq!(form_last_name(&fixture), "Valbrume");

    fixture.send(Message::Editor(EditorMessage::Sex(Sex::Female)));
    assert_eq!(form_last_name(&fixture), "");
    fixture.send(Message::Editor(EditorMessage::Sex(Sex::Male)));
    assert_eq!(form_last_name(&fixture), "Valbrume");

    // A name typed over is kept.
    fixture.send(input(Field::LastName, "Martin"));
    fixture.send(Message::Editor(EditorMessage::Submit(Field::LastName)));
    fixture.send(Message::Editor(EditorMessage::Sex(Sex::Female)));
    assert_eq!(form_last_name(&fixture), "Martin");
}

#[test]
fn a_new_mother_starts_without_a_last_name() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParentAt {
        child: id(4),
        slot: ParentSlot::Second,
    });
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.draft.record().person.sex, Sex::Female);
    assert_eq!(form_last_name(&fixture), "");
}

#[test]
fn a_new_person_is_created_from_the_search_of_an_event() {
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    fixture.send(Message::Editor(EditorMessage::OpenPersonSearch(
        EventRef::Birth,
    )));
    assert!(shows(&fixture, "New person…"));
    fixture.send(Message::Editor(EditorMessage::NewAssociate(
        EventRef::Birth,
    )));
    assert_eq!(fixture.view.card.as_ref().unwrap().editor.editing(), None);
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(
        form.purpose,
        FormPurpose::Associate {
            person: id(1),
            event: EventRef::Birth
        }
    );
    assert!(shows(&fixture, "New person"));

    fixture.send(input(Field::FirstNames, "Rozenn"));
    fixture.send(input(Field::LastName, "Ardal"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(outcome.applied[0].kind, CommandKind::AddOutsidePerson);
    assert!(fixture.view.form.is_none());
    // Back on Aube's card, the new person is one of the others of her birth.
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(1));
    let birth = fixture
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap();
    let [added] = birth.associates[..] else {
        panic!("one other person expected");
    };
    assert_eq!(fixture.tree().person(added).unwrap().last_name, "Ardal");
    assert_eq!(fixture.view.membership.outside_count(), 1);
    assert!(shows(&fixture, "Rozenn Ardal"));
}

#[test]
fn the_typing_of_a_form_is_undone_in_its_field() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    fixture.send(input(Field::FirstNames, "Jean"));
    let (step, _) = fixture.view.step_typing(false, &fixture.document);
    assert_eq!(step, TypingStep::Done(Some((Field::FirstNames.id(), 0))));
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.editor.editing(), Some(Field::FirstNames));
    // Nothing is left to undo in the field: the undo is for the tree, which
    // the application refuses while the form is open.
    let (step, _) = fixture.view.step_typing(false, &fixture.document);
    assert_eq!(step, TypingStep::Tree);
    fixture.send(Message::SaveForm);
    let father = fixture.tree().parents(id(2)).first.unwrap();
    assert!(
        fixture
            .tree()
            .person(father)
            .unwrap()
            .first_names
            .is_empty()
    );
}

#[test]
fn the_typing_of_a_full_card_is_undone_before_it_is_saved() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    fixture.send(input(Field::Professions, "Miller"));
    let (step, _) = fixture.view.step_typing(true, &fixture.document);
    assert_eq!(step, TypingStep::Exhausted);
    let (step, _) = fixture.view.step_typing(false, &fixture.document);
    assert_eq!(step, TypingStep::Done(Some((Field::Professions.id(), 0))));
    let (step, _) = fixture.view.step_typing(false, &fixture.document);
    assert_eq!(step, TypingStep::Tree);
    // Nothing was saved, and leaving the card saves nothing.
    let (closed, outcome) = fixture
        .view
        .escape(&mut fixture.document, &fixture.localizer);
    assert!(closed);
    assert!(outcome.applied.is_empty());
    assert!(!fixture.document.history().can_undo());
}

#[test]
fn the_context_menu_opens_the_add_parent_form() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::ContextMenu {
        node,
        position: iced::Point::new(10.0, 20.0),
    });
    assert_eq!(fixture.view.menu.as_ref().unwrap().person, id(2));
    fixture.send(Message::AddParent(id(2)));
    assert!(fixture.view.menu.is_none());
    let form = fixture.view.form.as_ref().unwrap();
    // The existing parent is a woman: the new one is suggested male.
    assert_eq!(form.draft.record().person.sex, Sex::Male);

    fixture.send(input(Field::FirstNames, "Aldric"));
    fixture.send(input(Field::LastName, "Valbrume"));
    fixture.send(input(Field::Date(EventRef::Birth), "12/03/1820"));
    fixture.send(input(Field::Place(EventRef::Birth), "Brumeval"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied.len(), 1, "one undoable action");
    assert_eq!(outcome.applied[0].kind, CommandKind::AddParent);
    assert!(fixture.view.form.is_none());

    let father = fixture.tree().parents(id(2)).first.unwrap();
    let person = fixture.tree().person(father).unwrap();
    assert_eq!(person.first_names, ["Aldric"]);
    let birth = fixture
        .tree()
        .unique_event(father, EventKind::Birth)
        .unwrap();
    assert_eq!(birth.date, geneiced_core::Date::exact(1820, 3, 12).unwrap());
    assert_eq!(fixture.tree().places().next().unwrap().name, "Brumeval");
    assert!(fixture.layout().find(father).is_some());

    fixture.document.undo().unwrap();
    assert!(fixture.tree().person(father).is_none());
    assert_eq!(fixture.tree().places().count(), 0);
}

#[test]
fn a_person_with_two_parents_gets_no_form() {
    let mut fixture = Fixture::new();
    let outcome = fixture.send(Message::AddParent(id(1)));
    assert!(fixture.view.form.is_none());
    assert_eq!(
        outcome.notices,
        [Notice::Info("This person already has two parents.".into())]
    );
}

#[test]
fn an_existing_person_can_be_copied_as_the_parent() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(3)));
    fixture.send(Message::CopySearch("odon".into()));
    assert_eq!(fixture.view.form.as_ref().unwrap().copy.results, [id(2)]);
    assert!(fixture.move_highlight(Direction::Down));

    // A descendant cannot become an ancestor: the form says why.
    let outcome = fixture.send(Message::CopyPerson(id(1)));
    assert!(outcome.applied.is_empty());
    assert_eq!(
        fixture.view.form.as_ref().unwrap().error.as_deref(),
        Some("A person can never be their own ancestor.")
    );

    let outcome = fixture.send(Message::CopyPerson(id(2)));
    assert_eq!(outcome.applied.len(), 1);
    assert!(fixture.view.form.is_none());
    assert_eq!(fixture.tree().parents(id(3)).first, Some(id(2)));
    // Odon now appears twice: as the father and as the mother's father.
    assert_eq!(fixture.layout().occurrences(id(2)).len(), 2);
}

#[test]
fn escape_closes_the_form_without_saving() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    fixture.send(input(Field::FirstNames, "Aldric"));
    assert!(fixture.view.has_dialog());
    assert!(fixture.escape());
    assert!(fixture.view.form.is_none());
    assert_eq!(fixture.tree().person_count(), 4);
}

#[test]
fn deleting_asks_for_confirmation_and_keeps_shared_ancestors() {
    let mut fixture = Fixture::new();
    let outcome = fixture.send(Message::Delete(id(1)));
    assert!(fixture.view.delete.is_none());
    assert_eq!(
        outcome.notices,
        [Notice::Error("The root person cannot be deleted.".into())]
    );

    fixture.send(Message::Delete(id(3)));
    // The grandmother is still the father's mother: only Ilda goes.
    assert_eq!(fixture.view.delete.as_ref().unwrap().count, 1);
    fixture.send(Message::CloseDialog);
    assert!(fixture.view.delete.is_none());
    assert!(fixture.tree().person(id(3)).is_some());

    fixture.send(Message::Delete(id(3)));
    let outcome = fixture.send(Message::ConfirmDelete);
    assert_eq!(outcome.applied[0].kind, CommandKind::DeletePersons);
    assert_eq!(
        outcome.notices,
        [Notice::Info("1 person was deleted.".into())]
    );
    assert!(fixture.tree().person(id(3)).is_none());
    assert!(fixture.tree().person(id(4)).is_some());
    assert_eq!(fixture.layout().occurrences(id(4)).len(), 0);
}

/// Presses and releases the left button at `position` over the page and
/// returns the produced messages.
fn press_at(fixture: &Fixture, position: iced::Point) -> Vec<Message> {
    let mut ui = iced_test::simulator(view(
        &fixture.view,
        fixture.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    ui.point_at(position);
    ui.simulate([
        iced::Event::Mouse(LEFT_PRESS),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    ui.into_messages().collect()
}

/// Clicks the close button (×) of the dialog over the page and returns the
/// produced messages.
fn click_cross(fixture: &Fixture) -> Vec<Message> {
    let mut ui = iced_test::simulator(view(
        &fixture.view,
        fixture.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    ui.click(iced_test::selector::id(crate::modal::CLOSE_BUTTON))
        .unwrap();
    ui.into_messages().collect()
}

#[test]
fn the_person_form_closes_with_its_cross_and_the_deletion_with_a_click_outside() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    assert!(fixture.view.form.is_some());
    // A stray press around the form does not lose what was typed.
    assert!(press_at(&fixture, iced::Point::new(4.0, 300.0)).is_empty());
    assert!(!shows(&fixture, "Cancel"));
    assert!(matches!(click_cross(&fixture)[..], [Message::CloseDialog]));
    fixture.send(Message::CloseDialog);
    assert!(fixture.view.form.is_none());

    fixture.send(Message::Delete(id(3)));
    assert!(fixture.view.delete.is_some());
    assert!(!shows(&fixture, "Cancel"));
    assert!(matches!(
        press_at(&fixture, iced::Point::new(4.0, 300.0))[..],
        [Message::CloseDialog]
    ));
    assert!(matches!(click_cross(&fixture)[..], [Message::CloseDialog]));
}

#[test]
fn a_field_is_saved_when_it_loses_the_focus() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    let outcome = fixture.send(input(Field::LastName, "Valbrumé"));
    assert!(
        outcome.applied.is_empty(),
        "saved only when the field is left"
    );
    assert!(fixture.view.card.as_ref().unwrap().pinned);

    // Still focused: nothing happens.
    fixture.send(Message::FocusChecked {
        field: Field::LastName,
        focused: true,
    });
    assert_eq!(fixture.tree().person(id(2)).unwrap().last_name, "Valbrume");
    let outcome = fixture.send(Message::FocusChecked {
        field: Field::LastName,
        focused: false,
    });
    assert_eq!(outcome.applied[0].kind, CommandKind::EditPerson);
    assert_eq!(fixture.tree().person(id(2)).unwrap().last_name, "Valbrumé");
    assert_eq!(
        fixture.view.labels.get(id(2)).unwrap().last_name,
        "Valbrumé"
    );

    // Being edited, the card stays open when the pointer leaves it.
    fixture.send(Message::Hover(None));
    fixture.send(Message::CardPointer(false));
    fixture.send(Message::HoverTick(Instant::now() + CLOSE_DELAY * 4));
    assert!(fixture.view.card.is_some());

    // Escape closes it, saving the field being typed.
    fixture.send(input(Field::Professions, "Miller"));
    let (closed, outcome) = fixture
        .view
        .escape(&mut fixture.document, &fixture.localizer);
    assert!(closed);
    assert!(fixture.view.card.is_none());
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(
        fixture.tree().person(id(2)).unwrap().professions,
        ["miller"]
    );
}

#[test]
fn a_sex_change_keeps_the_card_open() {
    let mut fixture = Fixture::new();
    fixture.open_card(4);
    // Brune is the second parent of both her children; as a man he moves
    // to the free first slot of Ilda, which rebuilds the view.
    let outcome = fixture.send(Message::Editor(EditorMessage::Sex(Sex::Male)));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(fixture.tree().parents(id(3)).first, Some(id(4)));
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!(card.person, id(4));
    assert_eq!(
        fixture
            .layout()
            .node(card.anchor.node().unwrap())
            .unwrap()
            .person,
        id(4)
    );
}

#[test]
fn an_invalid_date_is_reported_when_the_card_closes() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    fixture.send(input(Field::Date(EventRef::Birth), "31/02/1800"));
    let outcome = fixture.send(Message::Editor(EditorMessage::Submit(Field::Date(
        EventRef::Birth,
    ))));
    assert!(outcome.applied.is_empty());
    let outcome = fixture.send(Message::Pressed);
    assert!(fixture.view.card.is_none());
    assert_eq!(
        outcome.notices,
        [Notice::Error(
            "A date was not saved. This day does not exist in this month.".into()
        )]
    );
}

#[test]
fn an_impossible_date_is_told_while_typed_and_kept_until_corrected() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    let birth = Field::Date(EventRef::Birth);
    fixture.send(input(birth, "36/18/199"));
    assert!(
        !shows(&fixture, "This month does not exist."),
        "still typed"
    );
    fixture.send(input(birth, "36/18/1998"));
    assert!(shows(&fixture, "This month does not exist."));

    // Typing in another field refuses the date: its error stays.
    let outcome = fixture.send(input(Field::Professions, "Baker"));
    assert!(outcome.applied.is_empty());
    assert!(card_editor(&fixture).has_rejected_dates());
    assert!(shows(&fixture, "This month does not exist."));

    // Closing the card saves the other field and tells the date was lost.
    let outcome = fixture.send(Message::Pressed);
    assert!(fixture.view.card.is_none());
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(fixture.tree().person(id(2)).unwrap().professions, ["baker"]);
    assert_eq!(
        outcome.notices,
        [Notice::Error(
            "A date was not saved. This month does not exist.".into()
        )]
    );
    assert!(
        fixture
            .tree()
            .unique_event(id(2), EventKind::Birth)
            .is_none()
    );
}

#[test]
fn a_form_is_not_saved_while_a_date_is_refused() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    let birth = Field::Date(EventRef::Birth);
    fixture.send(input(birth, "31/04/1820"));
    fixture.send(input(Field::LastName, "Valbrume"));
    let outcome = fixture.send(Message::SaveForm);
    assert!(outcome.applied.is_empty());
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(
        form.error.as_deref(),
        Some("Correct the highlighted fields first.")
    );

    fixture.send(input(birth, "30/04/1820"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied.len(), 1);
    assert!(fixture.view.form.is_none());
    let father = fixture.tree().parents(id(2)).first.unwrap();
    assert_eq!(fixture.tree().person(father).unwrap().last_name, "Valbrume");
    assert_eq!(
        fixture
            .tree()
            .unique_event(father, EventKind::Birth)
            .unwrap()
            .date,
        geneiced_core::Date::exact(1820, 4, 30).unwrap()
    );
}

/// Edits a person directly, as an edit made elsewhere.
fn edit_elsewhere(fixture: &mut Fixture, person: i64, change: Change) {
    let (applied, _) = fixture.document.edit(id(person), change).unwrap().unwrap();
    fixture.view.tree_changed(
        fixture.document.tree(),
        &applied.operations,
        &fixture.localizer,
    );
}

fn born(year: i32) -> Change {
    let date = geneiced_core::PartialDate::year_only(year).unwrap();
    Change::Date(EventRef::Birth, geneiced_core::Date::On(date))
}

#[test]
fn warnings_and_duplicates_are_flagged() {
    let mut fixture = Fixture::new();
    edit_elsewhere(&mut fixture, 3, born(1880));
    edit_elsewhere(&mut fixture, 4, born(1890));
    assert!(fixture.view.warnings.has_warnings(id(3)));
    assert!(fixture.view.warnings.has_warnings(id(4)));
    assert!(!fixture.view.warnings.has_warnings(id(1)));

    // A second "Ilda Corbel", mother of Odon.
    let duplicate = Person {
        first_names: vec!["Ilda".into()],
        last_name: "Corbel".into(),
        sex: Sex::Female,
        ..Person::new(id(5))
    };
    let family = fixture.tree().family_of(id(2)).unwrap();
    fixture.apply(&[
        Operation::InsertPerson(duplicate),
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::First,
            old: None,
            new: Some(id(5)),
        },
    ]);
    // Different birth dates: no suspicion until Ilda's birth is cleared.
    assert!(!fixture.view.duplicates.is_suspected(fixture.tree(), id(5)));
    edit_elsewhere(
        &mut fixture,
        3,
        Change::Date(EventRef::Birth, geneiced_core::Date::Unknown),
    );
    assert_eq!(
        fixture.view.duplicates.suspects(fixture.tree(), id(3)),
        [id(5)]
    );

    let outcome = fixture.send(Message::Merge {
        kept: id(3),
        other: id(5),
    });
    assert_eq!(outcome.applied[0].kind, CommandKind::MergePersons);
    assert!(fixture.tree().person(id(5)).is_none());
    assert_eq!(fixture.tree().parents(id(2)).first, Some(id(3)));
    let undone = fixture.document.undo().unwrap().unwrap();
    fixture.view.tree_changed(
        fixture.document.tree(),
        &undone.operations,
        &fixture.localizer,
    );
    assert!(fixture.view.duplicates.is_suspected(fixture.tree(), id(5)));

    let outcome = fixture.send(Message::Distinct(id(5), id(3)));
    assert_eq!(outcome.applied[0].kind, CommandKind::MarkDistinct);
    assert!(!fixture.view.duplicates.is_suspected(fixture.tree(), id(5)));
}

#[test]
fn parents_too_old_or_dead_before_the_birth_are_flagged() {
    let mut fixture = Fixture::new();
    // Odon was 90 at the birth of Aube, and Ilda died long before it.
    edit_elsewhere(&mut fixture, 2, born(1800));
    edit_elsewhere(&mut fixture, 1, born(1890));
    edit_elsewhere(
        &mut fixture,
        3,
        Change::Date(EventRef::Death, "1880".parse().unwrap()),
    );
    assert!(fixture.view.warnings.has_warnings(id(1)));
    assert!(fixture.view.warnings.has_warnings(id(2)));
    fixture.open_card(1);
    assert!(shows(
        &fixture,
        "Their parent Odon Valbrume was older than 75 at their birth."
    ));
    assert!(shows(
        &fixture,
        "Their parent Ilda Corbel died more than a year before their birth."
    ));
    assert!(fixture.escape());
    fixture.open_card(2);
    assert!(shows(
        &fixture,
        "Older than 75 at the birth of their child Aube Valbrume."
    ));

    // Older parents allowed by the settings: Odon is no longer flagged.
    let mut checks = WarningChecks {
        ages: ParentAges::new(14, 95).unwrap(),
        ..WarningChecks::on(TODAY)
    };
    fixture
        .view
        .set_warning_checks(fixture.document.tree(), checks);
    assert!(!fixture.view.warnings.has_warnings(id(2)));
    assert!(!shows(
        &fixture,
        "Older than 75 at the birth of their child Aube Valbrume."
    ));
    // Ilda's death still is, until that kind is turned off.
    assert!(fixture.view.warnings.has_warnings(id(1)));
    checks.kinds.set(WarningKind::ParentDiedBeforeBirth, false);
    fixture
        .view
        .set_warning_checks(fixture.document.tree(), checks);
    assert!(!fixture.view.warnings.has_warnings(id(1)));
}

#[test]
fn complete_cards_are_marked() {
    let mut fixture = Fixture::new();
    // Names and sexes, but no dates: nobody is complete.
    assert!(!fixture.view.completeness.is_complete(id(1)));
    // Aube misses a death date until she is ticked as alive.
    edit_elsewhere(&mut fixture, 1, born(1990));
    assert!(!fixture.view.completeness.is_complete(id(1)));
    edit_elsewhere(&mut fixture, 1, Change::Alive(true));
    assert!(fixture.view.completeness.is_complete(id(1)));
    // Odon misses his death date until it is known.
    edit_elsewhere(&mut fixture, 2, born(1850));
    assert!(!fixture.view.completeness.is_complete(id(2)));
    edit_elsewhere(
        &mut fixture,
        2,
        Change::Date(EventRef::Death, "1920".parse().unwrap()),
    );
    assert!(fixture.view.completeness.is_complete(id(2)));
    // Undo follows too.
    let undone = fixture.document.undo().unwrap().unwrap();
    fixture.view.tree_changed(
        fixture.document.tree(),
        &undone.operations,
        &fixture.localizer,
    );
    assert!(!fixture.view.completeness.is_complete(id(2)));
}

#[test]
fn strict_completion_needs_exact_dates() {
    let mut fixture = Fixture::new();
    edit_elsewhere(&mut fixture, 1, born(1990));
    edit_elsewhere(&mut fixture, 1, Change::Alive(true));
    assert!(fixture.view.completeness.is_complete(id(1)));
    let strict = CompletenessChecks { exact_dates: true };
    fixture
        .view
        .set_completeness_checks(fixture.document.tree(), strict);
    assert!(!fixture.view.completeness.is_complete(id(1)));
    edit_elsewhere(
        &mut fixture,
        1,
        Change::Date(EventRef::Birth, "1990-05-02".parse().unwrap()),
    );
    assert!(fixture.view.completeness.is_complete(id(1)));
}

#[test]
fn a_chosen_picture_is_shown_on_the_card() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    fixture.send(Message::Editor(EditorMessage::ChoosePicture));
    let source = fixture.dir.path().join("source.png");
    image::RgbImage::from_pixel(24, 24, image::Rgb([20, 90, 160]))
        .save(&source)
        .unwrap();
    let picture = pictures::import_picture(fixture.dir.path(), &source).unwrap();
    let outcome = fixture.send(Message::PictureImported(Ok(picture.clone())));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(
        fixture.tree().person(id(2)).unwrap().picture.as_ref(),
        Some(&picture)
    );
    assert!(fixture.view.labels.get(id(2)).unwrap().picture.is_some());

    // A failed import is reported and changes nothing.
    fixture.send(Message::Editor(EditorMessage::ChoosePicture));
    let outcome = fixture.send(Message::PictureImported(Err(Arc::new(
        StorageError::UnsupportedPicture("notes.txt".into()),
    ))));
    assert!(outcome.applied.is_empty());
    assert_eq!(
        outcome.notices,
        [Notice::Error(
            "The picture could not be added: notes.txt is not a PNG or JPEG picture".into()
        )]
    );
}

fn shows(fixture: &Fixture, label: &str) -> bool {
    iced_test::simulator(view(
        &fixture.view,
        fixture.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ))
    .find(label)
    .is_ok()
}

#[test]
fn the_full_card_shows_editable_fields_warnings_and_suggestions() {
    let mut fixture = Fixture::new();
    edit_elsewhere(&mut fixture, 3, born(1880));
    edit_elsewhere(&mut fixture, 4, born(1890));
    fixture.open_card(4);
    for label in [
        "Brune Corbel",
        "Married name",
        "Nicknames",
        "Choose a picture…",
        "Data warnings",
        "Born after their child Ilda Corbel.",
        "Notes",
        "Children",
    ] {
        assert!(shows(&fixture, label), "{label}");
    }
    fixture.send(input(Field::Place(EventRef::Birth), "Brum"));
    assert!(shows(&fixture, "New place: Brum"));
    assert!(shows(&fixture, "“Brum” for this event only"));
    fixture.send(input(Field::Date(EventRef::Death), "1850/"));
    fixture.send(Message::Editor(EditorMessage::Submit(Field::Date(
        EventRef::Death,
    ))));
    assert!(shows(
        &fixture,
        "Type the date as DD/MM/YYYY, MM/YYYY or YYYY."
    ));
}

#[test]
fn a_person_is_ticked_as_alive_until_a_death_is_recorded() {
    let mut fixture = Fixture::new();
    let alive = |fixture: &Fixture| fixture.tree().person(id(1)).unwrap().alive;
    fixture.open_card(1);
    assert!(shows(&fixture, "Is alive"));
    assert!(!alive(&fixture));
    assert_eq!(death_line(&mut fixture, 1), "d. Unknown");

    // Ticking keeps the fields of the death.
    fixture.send(Message::Editor(EditorMessage::Alive(true)));
    assert!(alive(&fixture));
    assert!(shows(&fixture, "Is alive") && shows(&fixture, "Death"));
    assert_eq!(death_line(&mut fixture, 1), "alive");

    // A death date unticks and hides it.
    edit_elsewhere(
        &mut fixture,
        1,
        Change::Date(EventRef::Death, "2001".parse().unwrap()),
    );
    assert!(!alive(&fixture));
    assert!(!shows(&fixture, "Is alive") && shows(&fixture, "Death"));
    assert_eq!(death_line(&mut fixture, 1), "d. 2001");

    // Undone, she is alive again.
    let undone = fixture.document.undo().unwrap().unwrap();
    fixture.view.tree_changed(
        fixture.document.tree(),
        &undone.operations,
        &fixture.localizer,
    );
    assert!(alive(&fixture));
    assert!(shows(&fixture, "Is alive"));
    assert_eq!(death_line(&mut fixture, 1), "alive");
}

#[test]
fn a_person_too_old_is_not_offered_to_be_ticked_as_alive() {
    const WARNING: &str = "Ticked as alive, but older than 120.";
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    assert!(shows(&fixture, "Is alive"), "no birth date");
    edit_elsewhere(&mut fixture, 1, born(1905));
    assert!(shows(&fixture, "Is alive"), "not certainly older than 120");
    edit_elsewhere(&mut fixture, 1, born(1904));
    assert!(!shows(&fixture, "Is alive"));
    assert!(!fixture.view.warnings.has_warnings(id(1)));

    // Always shown when the setting is off.
    let always = CardDisplay {
        hide_alive_when_too_old: false,
        ..CardDisplay::default()
    };
    fixture
        .view
        .set_card_display(fixture.document.tree(), &fixture.localizer, always);
    assert!(shows(&fixture, "Is alive"));
    fixture.send(Message::Editor(EditorMessage::Alive(true)));
    assert!(fixture.view.warnings.has_warnings(id(1)));
    assert!(shows(&fixture, WARNING));

    // Once ticked, it stays until it is unticked.
    fixture.view.set_card_display(
        fixture.document.tree(),
        &fixture.localizer,
        CardDisplay::default(),
    );
    assert!(shows(&fixture, "Is alive") && shows(&fixture, WARNING));
    fixture.send(Message::Editor(EditorMessage::Alive(false)));
    assert!(!shows(&fixture, "Is alive") && !shows(&fixture, WARNING));
    assert!(!fixture.view.warnings.has_warnings(id(1)));
}

#[test]
fn the_person_form_does_not_offer_alive_to_a_person_too_old() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    assert!(shows(&fixture, "Is alive"));
    let birth = |year: &str| {
        [
            Message::Editor(EditorMessage::Input(
                Field::Date(EventRef::Birth),
                year.into(),
            )),
            Message::Editor(EditorMessage::Submit(Field::Date(EventRef::Birth))),
        ]
    };
    for message in birth("1850") {
        fixture.send(message);
    }
    assert!(!shows(&fixture, "Is alive"));
    for message in birth("1950") {
        fixture.send(message);
    }
    assert!(shows(&fixture, "Is alive"));
}

#[test]
fn alive_is_offered_as_the_birth_date_is_typed() {
    const BIRTH: Field = Field::Date(EventRef::Birth);
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    // Hidden once the year is written in full, not by the first digits.
    for typed in ["1", "18", "185"] {
        fixture.send(input(BIRTH, typed));
        assert!(shows(&fixture, "Is alive"), "{typed}");
    }
    fixture.send(input(BIRTH, "1850"));
    assert!(!shows(&fixture, "Is alive"));
    assert!(
        fixture
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .is_none()
    );
    fixture.send(Message::Editor(EditorMessage::Submit(BIRTH)));
    assert!(!shows(&fixture, "Is alive"));

    // Until another date is written in full, the saved one counts.
    for typed in ["01850", "0/1850", "05/1850", "185", "19", "13/1990", "abc"] {
        fixture.send(input(BIRTH, typed));
        assert!(!shows(&fixture, "Is alive"), "{typed}");
    }
    for typed in ["1990", "05/1990", ""] {
        fixture.send(input(BIRTH, typed));
        assert!(shows(&fixture, "Is alive"), "{typed:?}");
        fixture.send(input(BIRTH, "1850"));
        assert!(!shows(&fixture, "Is alive"));
    }

    // A range counts once both of its dates are written.
    let mode = |mode| Message::Editor(EditorMessage::Mode(EventRef::Birth, mode));
    fixture.send(mode(DateMode::Between));
    for (end, shown) in [("19", false), ("1990", true), ("1860", false)] {
        fixture.send(Message::Editor(EditorMessage::RangeEnd(
            EventRef::Birth,
            end.into(),
        )));
        assert_eq!(shows(&fixture, "Is alive"), shown, "{end}");
    }
}

#[test]
fn alive_is_offered_as_the_death_is_typed() {
    const DATE: Field = Field::Date(EventRef::Death);
    const PLACE: Field = Field::Place(EventRef::Death);
    let mut fixture = Fixture::new();
    edit_elsewhere(
        &mut fixture,
        1,
        Change::Date(EventRef::Death, "2001".parse().unwrap()),
    );
    fixture.open_card(1);
    assert!(!shows(&fixture, "Is alive"));

    // Shown as soon as the date is cleared, hidden as soon as one is typed.
    fixture.send(input(DATE, ""));
    assert!(shows(&fixture, "Is alive"));
    assert!(
        fixture
            .tree()
            .unique_event(id(1), EventKind::Death)
            .is_some()
    );
    fixture.send(input(DATE, "2"));
    assert!(!shows(&fixture, "Is alive"));

    // Ticking it saves the cleared date first.
    fixture.send(input(DATE, ""));
    fixture.send(Message::Editor(EditorMessage::Alive(true)));
    assert!(
        fixture
            .tree()
            .unique_event(id(1), EventKind::Death)
            .is_none()
    );
    assert!(fixture.tree().person(id(1)).unwrap().alive);

    // Any other field of the death records it too.
    fixture.send(input(PLACE, "B"));
    assert!(!shows(&fixture, "Is alive"));
    fixture.send(input(PLACE, ""));
    assert!(shows(&fixture, "Is alive"));
    fixture.send(insert(Field::Source(EventRef::Death), 'x'));
    assert!(!shows(&fixture, "Is alive"));
    fixture.send(Message::Editor(EditorMessage::Submit(Field::Source(
        EventRef::Death,
    ))));
    assert!(!fixture.tree().person(id(1)).unwrap().alive);

    // The source is still there once the date typed is cleared.
    fixture.send(input(DATE, "2001"));
    fixture.send(input(DATE, ""));
    assert!(!shows(&fixture, "Is alive"));
}

#[test]
fn a_refused_death_date_hides_alive_until_it_is_cleared() {
    const DATE: Field = Field::Date(EventRef::Death);
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    fixture.send(input(DATE, "31/02/2001"));
    fixture.send(Message::Editor(EditorMessage::Submit(DATE)));
    assert!(!shows(&fixture, "Is alive"));
    // It stays in its field while another one is typed.
    fixture.send(input(Field::LastName, "Corbel"));
    assert!(!shows(&fixture, "Is alive"));
    fixture.send(input(DATE, ""));
    assert!(shows(&fixture, "Is alive"));
}

#[test]
fn a_death_recorded_without_details_hides_alive() {
    let mut fixture = Fixture::new();
    let event = fixture.document.with_ids(|_, ids| ids.event());
    let death = geneiced_core::Event::new(
        event,
        EventKind::Death,
        geneiced_core::Participants::single(id(1)),
    );
    fixture.apply(&[Operation::InsertEvent(death)]);
    fixture.open_card(1);
    assert!(!shows(&fixture, "Is alive"));
}

#[test]
fn the_person_form_offers_alive_as_dates_are_typed() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    assert!(shows(&fixture, "Is alive"));
    for (field, typed, shown) in [
        (Field::Date(EventRef::Birth), "1850", false),
        (Field::Date(EventRef::Birth), "1990", true),
        (Field::Date(EventRef::Death), "2", false),
        (Field::Date(EventRef::Death), "", true),
    ] {
        fixture.send(input(field, typed));
        assert_eq!(shows(&fixture, "Is alive"), shown, "{field:?} {typed:?}");
    }
}

/// What the summary card of `person` says of their death.
fn death_line(fixture: &mut Fixture, person: i64) -> String {
    let labels = &mut fixture.view.labels;
    labels.prepare(
        [id(person)],
        fixture.document.tree(),
        &fixture.localizer,
        std::path::Path::new(""),
    );
    labels.get(id(person)).unwrap().death.clone()
}

#[test]
fn ticking_noble_adds_a_title_shown_under_the_name() {
    let mut fixture = Fixture::new();
    fixture.open_card(4);
    assert!(shows(&fixture, "Noble"));
    assert!(!shows(&fixture, "Title of nobility"));

    fixture.send(Message::Editor(EditorMessage::Noble(true)));
    assert!(fixture.tree().person(id(4)).unwrap().is_noble());
    assert!(shows(&fixture, "Title of nobility"));
    fixture.send(input(Field::Title, "Dame de Brumeval"));
    fixture.send(Message::Editor(EditorMessage::Submit(Field::Title)));
    assert_eq!(
        fixture.tree().person(id(4)).unwrap().title(),
        Some("Dame de Brumeval")
    );
    assert!(shows(&fixture, "Dame de Brumeval"));

    // Unticking while the title is typed drops the typed text with it.
    fixture.send(input(Field::Title, "Dame de"));
    fixture.send(Message::Editor(EditorMessage::Noble(false)));
    let person = fixture.tree().person(id(4)).unwrap();
    assert_eq!(person.noble_title, None);
    assert_eq!(fixture.view.card.as_ref().unwrap().editor.editing(), None);
    assert!(!shows(&fixture, "Title of nobility"));
}

#[test]
fn the_menu_dialogs_and_form_are_drawn() {
    let mut fixture = Fixture::new();
    fixture.send(Message::ContextMenu {
        node: fixture.node_of(2),
        position: iced::Point::new(40.0, 40.0),
    });
    assert!(shows(&fixture, "Add parent"));
    assert!(shows(&fixture, "Delete"));
    fixture.send(Message::CloseMenu);

    fixture.send(Message::Delete(id(3)));
    assert!(shows(&fixture, "Delete Ilda Corbel?"));
    assert!(shows(&fixture, "Ilda Corbel will be deleted."));
    fixture.send(Message::CloseDialog);

    fixture.send(Message::AddParent(id(2)));
    assert!(shows(&fixture, "New parent of Odon Valbrume"));
    assert!(shows(&fixture, "Copy an existing person"));
    assert!(shows(&fixture, "Add the parent"));
    fixture.send(Message::CopySearch("corb".into()));
    assert!(shows(&fixture, "Ilda Corbel"));
}

#[test]
fn the_form_is_not_saved_while_a_field_is_wrong() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddParent(id(2)));
    fixture.send(input(Field::Date(EventRef::Birth), "1820/"));
    let outcome = fixture.send(Message::SaveForm);
    assert!(outcome.applied.is_empty());
    assert_eq!(
        fixture.view.form.as_ref().unwrap().error.as_deref(),
        Some("Correct the highlighted fields first.")
    );
    fixture.send(input(Field::Date(EventRef::Birth), "1820"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied.len(), 1);
    assert!(fixture.view.form.is_none());
}

impl Fixture {
    fn show_fan(&mut self) {
        self.send(Message::ShowView(ViewMode::Fan));
        assert_eq!(self.view.mode, ViewMode::Fan);
    }

    fn fan(&self) -> &FanLayout {
        self.view.fan.as_ref().unwrap()
    }

    fn fan_node(&self, person: i64) -> NodeId {
        self.fan().find(id(person)).unwrap()
    }

    /// Where a layout point is in the view.
    fn on_screen(&self, point: Point) -> iced::Point {
        let viewport = layout_size(self.view.viewport.unwrap());
        let screen = self.view.camera.to_screen(point, viewport);
        iced::Point::new(screen.x, screen.y)
    }

    /// Sends a pointer event at `position` to the fan chart's canvas and
    /// returns the message it publishes.
    fn fan_event(
        &self,
        state: &mut fan::FanCanvasState,
        event: mouse::Event,
        position: iced::Point,
    ) -> Option<Message> {
        use iced::widget::canvas::Program;
        let view = &self.view;
        let canvas = fan::FanCanvas {
            scene: fan::FanScene {
                layout: self.fan(),
                tree: self.tree(),
                camera: view.camera,
                localizer: &self.localizer,
                warnings: &view.warnings,
                duplicates: &view.duplicates,
                completeness: &view.completeness,
                cache: &view.fan_cache,
            },
            revision: view.revision,
            viewport: view.viewport,
        };
        let bounds = iced::Rectangle::new(iced::Point::ORIGIN, view.viewport.unwrap());
        canvas
            .update(
                state,
                &iced::widget::canvas::Event::Mouse(event),
                bounds,
                mouse::Cursor::Available(position),
            )
            .and_then(|action| action.into_inner().0)
    }
}

/// The messages published by a click on the button with the identifier
/// `id`, such as the buttons showing a view, which have no text.
fn click_id(fixture: &Fixture, id: &'static str) -> Vec<Message> {
    let mut ui = iced_test::simulator(view(
        &fixture.view,
        fixture.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    ui.click(iced_test::selector::id(id)).unwrap();
    ui.into_messages().collect()
}

const LEFT_PRESS: mouse::Event = mouse::Event::ButtonPressed(mouse::Button::Left);
const RIGHT_PRESS: mouse::Event = mouse::Event::ButtonPressed(mouse::Button::Right);

#[test]
fn the_fan_chart_shows_the_ancestors_around_the_selected_person() {
    let mut fixture = Fixture::new();
    // The views are chosen with icon buttons, named by their tooltips.
    assert!(!shows(&fixture, "Fan chart"));
    assert!(matches!(
        click_id(&fixture, view::view_button_id(ViewMode::Fan))[..],
        [Message::ShowView(ViewMode::Fan)]
    ));
    fixture.show_fan();
    assert!(
        fixture.view.layout.is_none(),
        "only the active view is laid out"
    );
    let fan = fixture.fan();
    assert_eq!(fan.node(fan.selected()).unwrap().person, id(1));
    assert_eq!(fan.nodes().len(), 5);
    // The grandmother is reached through both parents.
    assert_eq!(fan.occurrences(id(4)).len(), 2);
    // The fan opens on the selected person, centred across the screen, its
    // rings in view under the floating search bar.
    let viewport = layout_size(fixture.view.viewport.unwrap());
    let (_, radius) = fan.config().ring(fan.rings());
    let disc = fixture.view.camera.rect_to_screen(
        Rect::new(-radius, -radius, 2.0 * radius, 2.0 * radius),
        viewport,
    );
    assert!((disc.center().x - viewport.width / 2.0).abs() < 1e-3);
    assert!(disc.y >= view::SEARCH_REACH);
    assert!(disc.bottom() <= viewport.height);
    assert!(matches!(
        click_id(&fixture, view::view_button_id(ViewMode::Tree))[..],
        [Message::ShowView(ViewMode::Tree)]
    ));

    fixture.send(Message::Fit);
    fixture.finish_animation();
    let visible = fixture
        .view
        .camera
        .visible(layout_size(fixture.view.viewport.unwrap()));
    let bounds = fixture.fan().bounds();
    assert!(visible.x <= bounds.x && visible.right() >= bounds.right());

    fixture.send(Message::ShowView(ViewMode::Tree));
    assert!(fixture.view.fan.is_none());
    assert_eq!(fixture.layout().nodes().len(), 5);
    assert!(close(
        fixture.view.camera.center,
        fixture.view.selected_center()
    ));
    assert_eq!(fixture.view.camera.zoom(), 1.0);
}

#[test]
fn double_clicking_a_fan_cell_selects_its_person_on_its_line() {
    let mut fixture = Fixture::new();
    fixture.show_fan();
    let mut state = fan::FanCanvasState::default();
    // The grandmother along the mother line.
    let node = fixture.fan().occurrences(id(4))[1];
    let cell = fixture.fan().node(node).unwrap().cell;
    let position = fixture.on_screen(cell.center());
    assert!(matches!(
        fixture.fan_event(&mut state, LEFT_PRESS, position),
        Some(Message::Pressed)
    ));
    let Some(message @ Message::SelectNode(_)) =
        fixture.fan_event(&mut state, LEFT_PRESS, position)
    else {
        panic!("a double click selects the person of the cell");
    };
    fixture.send(message);
    assert_eq!(fixture.view.selected_person(), id(4));
    assert_eq!(fixture.view.selection.sosa, Some(Sosa::new(7).unwrap()));
    let fan = fixture.fan();
    assert_eq!(fan.node(fan.selected()).unwrap().person, id(4));
    // The new fan starts where the cell was, then moves to the centre.
    let animation = fixture.view.animation.unwrap();
    assert!(close(animation.transition.target().center, Point::ORIGIN));
    assert!(!close(fixture.view.camera.center, Point::ORIGIN));
}

#[test]
fn hovering_a_fan_cell_opens_its_full_card() {
    let mut fixture = Fixture::new();
    fixture.show_fan();
    let mut state = fan::FanCanvasState::default();
    let center = fixture
        .fan()
        .node(fixture.fan_node(2))
        .unwrap()
        .cell
        .center();
    let position = fixture.on_screen(center);
    let moved = mouse::Event::CursorMoved { position };
    let Some(Message::Hover(Some(node))) = fixture.fan_event(&mut state, moved, position) else {
        panic!("the cell under the pointer is hovered");
    };
    assert_eq!(node, fixture.fan_node(2));
    fixture.send(Message::Hover(Some(node)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(2));
    // The full card gives the number of the line of the cell.
    assert!(shows(&fixture, "Male · Sosa 2"));
}

#[test]
fn fan_cells_have_menus_markers_and_zoom() {
    let mut fixture = Fixture::new();
    fixture.show_fan();
    let mut state = fan::FanCanvasState::default();
    let center = fixture
        .fan()
        .node(fixture.fan_node(3))
        .unwrap()
        .cell
        .center();
    let position = fixture.on_screen(center);
    let Some(message @ Message::ContextMenu { .. }) =
        fixture.fan_event(&mut state, RIGHT_PRESS, position)
    else {
        panic!("a right-click on a cell opens its menu");
    };
    fixture.send(message);
    assert_eq!(fixture.view.menu.as_ref().unwrap().person, id(3));
    assert!(shows(&fixture, "Delete"));
    fixture.send(Message::CloseMenu);

    // The wheel zooms.
    let wheel = mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 },
    };
    assert!(matches!(
        fixture.fan_event(&mut state, wheel, position),
        Some(Message::Zoom { factor, .. }) if factor > 1.0
    ));

    // The marker of a repeated ancestor moves to their other cell. It is
    // at the end of the texts of the cell.
    let occurrences = fixture.fan().occurrences(id(4)).to_vec();
    let first = fixture.fan().node(occurrences[0]).unwrap();
    let label = first.cell.label(fixture.fan().config());
    let strip = Rect::new(
        label.length / 2.0 - 48.0,
        -label.thickness / 2.0,
        48.0,
        label.thickness,
    );
    let hit = (0..48)
        .flat_map(|x| (0..24).map(move |y| (x, y)))
        .map(|(x, y)| {
            Point::new(
                strip.x + strip.width * x as f32 / 48.0,
                strip.y + strip.height * y as f32 / 24.0,
            )
        })
        .find_map(|local| {
            let position = fixture.on_screen(label.to_layout(local));
            let mut state = fan::FanCanvasState::default();
            match fixture.fan_event(&mut state, LEFT_PRESS, position) {
                Some(message @ Message::NextOccurrence(_)) => Some(message),
                _ => None,
            }
        })
        .expect("the cell of a repeated ancestor has a marker");
    fixture.send(hit);
    let target = fixture.view.animation.unwrap().transition.target().center;
    let other = fixture.fan().node(occurrences[1]).unwrap().cell.center();
    assert!(close(target, other));
}

#[test]
fn an_empty_fan_cell_offers_to_add_the_missing_parent() {
    let mut fixture = Fixture::new();
    fixture.show_fan();
    let mut state = fan::FanCanvasState::default();
    // The first parent of the father is missing.
    let (index, empty) = fixture
        .fan()
        .empty_slots()
        .iter()
        .enumerate()
        .find(|(_, slot)| fixture.fan().node(slot.child).unwrap().person == id(2))
        .unwrap();
    assert_eq!(empty.slot, ParentSlot::First);
    let position = fixture.on_screen(empty.cell.center());
    // Hovering it opens no card.
    let moved = mouse::Event::CursorMoved { position };
    assert!(fixture.fan_event(&mut state, moved, position).is_none());
    let Some(message @ Message::EmptySlotMenu { slot, .. }) =
        fixture.fan_event(&mut state, RIGHT_PRESS, position)
    else {
        panic!("a right-click on an empty cell opens its menu");
    };
    assert_eq!(slot, index);
    fixture.send(message);
    let menu = fixture.view.menu.as_ref().unwrap();
    assert_eq!((menu.person, menu.slot), (id(2), Some(ParentSlot::First)));
    // Only adding the parent is offered.
    assert!(shows(&fixture, "Add parent"));
    assert!(!shows(&fixture, "Delete"));

    fixture.send(Message::AddParentAt {
        child: id(2),
        slot: ParentSlot::First,
    });
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.purpose, FormPurpose::Parent(id(2)));
    assert_eq!(form.draft.record().person.sex, Sex::Male);
}

#[test]
fn the_generation_limit_and_tree_changes_rebuild_the_fan() {
    let mut fixture = Fixture::new();
    fixture.show_fan();
    assert_eq!(fixture.fan().rings(), 3);
    fixture.send(Message::GenerationsSelected(Some(1)));
    assert_eq!(fixture.fan().rings(), 1);
    assert!(fixture.fan().empty_slots().is_empty());
    fixture.send(Message::GenerationsSelected(None));

    // A new parent of the mother fills her empty cell.
    let parent = fixture.document.new_person_id();
    let family = fixture.tree().family_of(id(3)).unwrap();
    fixture.apply(&[
        Operation::InsertPerson(Person::new(parent)),
        Operation::SetFamilyParent {
            family,
            slot: ParentSlot::First,
            old: None,
            new: Some(parent),
        },
    ]);
    let fan = fixture.fan();
    let node = fan.node(fan.find(parent).unwrap()).unwrap();
    assert_eq!(node.sosa, Some(Sosa::new(6).unwrap()));
    assert!(
        fan.empty_slots()
            .iter()
            .all(|slot| fan.node(slot.child).unwrap().person != id(3))
    );
}

#[test]
fn clicking_a_card_opens_its_full_card_at_once() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::Hover(Some(node)));
    fixture.send(Message::OpenCard(node));
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(2));
    assert!(fixture.view.card.as_ref().unwrap().pinned);

    // A card closed with Escape opens again on a click.
    assert!(fixture.escape());
    assert!(fixture.view.card.is_none());
    fixture.send(Message::OpenCard(node));
    assert!(fixture.view.card.is_some());

    // Not while a dialog is open.
    fixture.escape();
    fixture.send(Message::AddParent(id(3)));
    fixture.send(Message::OpenCard(node));
    assert!(fixture.view.card.is_none());
}

#[test]
fn a_card_opened_by_a_click_stays_until_a_click_outside_it() {
    let mut fixture = Fixture::new();
    let node = fixture.node_of(2);
    fixture.send(Message::Hover(Some(node)));
    fixture.send(Message::OpenCard(node));

    // The pointer leaves it, rests on another card, the view zooms: it stays.
    fixture.send(Message::Hover(None));
    fixture.send(Message::HoverTick(Instant::now() + CLOSE_DELAY * 2));
    let other = fixture.node_of(3);
    fixture.send(Message::Hover(Some(other)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY * 2));
    fixture.send(Message::Zoom {
        factor: 1.2,
        anchor: Vector::new(0.0, 0.0),
    });
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(2));

    // A click on another card opens that one instead, staying as well.
    fixture.send(Message::Pressed);
    fixture.send(Message::OpenCard(other));
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!((card.person, card.pinned), (id(3), true));

    // A click on the background closes it.
    fixture.send(Message::Pressed);
    assert!(fixture.view.card.is_none());

    // A card opened by hovering stays once clicked.
    fixture.open_card(2);
    assert!(!fixture.view.card.as_ref().unwrap().pinned);
    fixture.send(Message::OpenCard(node));
    fixture.send(Message::Hover(None));
    fixture.send(Message::HoverTick(Instant::now() + CLOSE_DELAY * 2));
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!((card.person, card.pinned), (id(2), true));
}

#[test]
fn a_click_on_a_fan_cell_opens_its_card_but_a_drag_does_not() {
    let mut fixture = Fixture::new();
    fixture.show_fan();
    let node = fixture.fan_node(2);
    let position = fixture.on_screen(fixture.fan().node(node).unwrap().cell.center());
    let release = mouse::Event::ButtonReleased(mouse::Button::Left);

    let mut state = fan::FanCanvasState::default();
    assert!(matches!(
        fixture.fan_event(&mut state, LEFT_PRESS, position),
        Some(Message::Pressed)
    ));
    // A small move still counts as a click.
    let nudged = iced::Point::new(position.x + 2.0, position.y);
    fixture.fan_event(
        &mut state,
        mouse::Event::CursorMoved { position: nudged },
        nudged,
    );
    let Some(Message::OpenCard(clicked)) = fixture.fan_event(&mut state, release, nudged) else {
        panic!("a click opens the card");
    };
    assert_eq!(clicked, node);
    fixture.send(Message::OpenCard(clicked));
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!((card.person, card.pinned), (id(2), true));

    let mut state = fan::FanCanvasState::default();
    fixture.fan_event(&mut state, LEFT_PRESS, position);
    let far = iced::Point::new(position.x + 40.0, position.y);
    fixture.fan_event(&mut state, mouse::Event::CursorMoved { position: far }, far);
    assert!(fixture.fan_event(&mut state, release, far).is_none());
}

#[test]
fn a_child_is_added_with_the_other_parent_chosen_in_the_form() {
    let mut fixture = Fixture::new();
    // Odon's only partner is Ilda: she is the other parent at first.
    let node = fixture.node_of(2);
    fixture.send(Message::ContextMenu {
        node,
        position: iced::Point::new(10.0, 20.0),
    });
    assert!(shows(&fixture, "Add child"));
    fixture.send(Message::AddChild(id(2)));
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.purpose, FormPurpose::Child(id(2)));
    assert_eq!(form.other_parent, Some(id(3)));
    assert!(shows(&fixture, "New child of Odon Valbrume"));
    assert!(shows(&fixture, "Other parent"));

    fixture.send(input(Field::FirstNames, "Jorel"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied.len(), 1, "one undoable action");
    assert_eq!(outcome.applied[0].kind, CommandKind::AddChild);
    assert_eq!(
        outcome.notices,
        [Notice::Info("The child was added.".into())]
    );
    let child = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Jorel"])
        .unwrap()
        .id;
    // A full sibling of the root person.
    assert_eq!(
        fixture.tree().family_of(child),
        fixture.tree().family_of(id(1))
    );

    // With an unknown other parent, a family of their own.
    fixture.send(Message::AddChild(id(2)));
    fixture.send(Message::OtherParent(None));
    fixture.send(input(Field::FirstNames, "Mael"));
    fixture.send(Message::SaveForm);
    let half = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Mael"])
        .unwrap()
        .id;
    assert_ne!(
        fixture.tree().family_of(half),
        fixture.tree().family_of(id(1))
    );
    assert_eq!(fixture.tree().parents(half).first, Some(id(2)));
}

#[test]
fn a_new_child_takes_the_last_name_of_their_father() {
    let mut fixture = Fixture::new();
    let last_name = |fixture: &Fixture| {
        let form = fixture.view.form.as_ref().unwrap();
        form.draft.record().person.last_name.clone()
    };
    // The mother's child: the father is her partner.
    fixture.send(Message::AddChild(id(3)));
    assert_eq!(
        fixture.view.form.as_ref().unwrap().other_parent,
        Some(id(2))
    );
    assert_eq!(last_name(&fixture), "Valbrume");
    // The default name follows the father.
    fixture.send(Message::OtherParent(None));
    assert_eq!(last_name(&fixture), "");
    fixture.send(Message::OtherParent(Some(id(2))));
    assert_eq!(last_name(&fixture), "Valbrume");
    // A name typed by the user stays.
    fixture.send(input(Field::LastName, "Corbel"));
    fixture.send(Message::Editor(EditorMessage::Submit(Field::LastName)));
    fixture.send(Message::OtherParent(None));
    assert_eq!(last_name(&fixture), "Corbel");
    fixture.send(Message::CloseDialog);

    // The father's child.
    fixture.send(Message::AddChild(id(2)));
    assert_eq!(last_name(&fixture), "Valbrume");
}

#[test]
fn the_full_card_lists_siblings_and_the_parent_form_names_them() {
    let mut fixture = Fixture::new();
    fixture.send(Message::AddChild(id(2)));
    fixture.send(input(Field::FirstNames, "Jorel"));
    fixture.send(Message::SaveForm);
    fixture.send(Message::AddChild(id(2)));
    fixture.send(Message::OtherParent(None));
    fixture.send(input(Field::FirstNames, "Mael"));
    fixture.send(Message::SaveForm);

    fixture.open_card(1);
    assert!(shows(&fixture, "Sibling"));
    assert!(shows(&fixture, "Half-sibling"));
    fixture.escape();

    // Mael has one parent: the new one is the parent of Mael alone.
    let mael = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Mael"])
        .unwrap()
        .id;
    fixture.send(Message::AddParent(mael));
    assert!(!shows(&fixture, "Also the parent of"));
    fixture.escape();
    // A second child of Odon with an unknown other parent is Mael's full
    // sibling: Mael's new parent is theirs too.
    fixture.send(Message::AddChild(id(2)));
    fixture.send(Message::OtherParent(None));
    fixture.send(input(Field::FirstNames, "Lena"));
    fixture.send(Message::SaveForm);
    fixture.send(Message::AddParent(mael));
    // Both took their father's last name.
    assert!(shows(
        &fixture,
        "Also the parent of the full siblings of Mael Valbrume: Lena Valbrume."
    ));
    fixture.escape();
    // The root person's parents are both known; Jorel's family is theirs.
    let jorel = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Jorel"])
        .unwrap()
        .id;
    assert_eq!(fixture.tree().parents(jorel), fixture.tree().parents(id(1)));
}

#[test]
fn an_existing_person_can_be_linked_as_a_child() {
    let mut fixture = Fixture::new();
    // An outside person, linked to nobody.
    let outside = fixture.document.new_person_id();
    fixture.apply(&[Operation::InsertPerson(Person {
        first_names: vec!["Rozenn".into()],
        last_name: "Ardal".into(),
        ..Person::new(outside)
    })]);
    // The tree search does not list them.
    fixture.send(Message::SearchChanged("rozenn".into()));
    assert!(fixture.view.search.results.is_empty());

    fixture.send(Message::AddChild(id(2)));
    fixture.send(Message::CopySearch("rozenn".into()));
    assert_eq!(fixture.view.form.as_ref().unwrap().copy.results, [outside]);
    let outcome = fixture.send(Message::CopyPerson(outside));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(
        outcome.notices,
        [Notice::Info("The person was added as a child.".into())]
    );
    assert_eq!(
        fixture.tree().family_of(outside),
        fixture.tree().family_of(id(1))
    );
    // They joined the tree: the search finds them now.
    fixture.send(Message::SearchChanged("rozenn".into()));
    assert_eq!(fixture.view.search.results, [outside]);
}

#[test]
fn the_close_relatives_tick_shows_siblings_uncles_and_aunts() {
    let mut fixture = Fixture::new();
    let added = |fixture: &mut Fixture, parent: i64, name: &str| {
        fixture.send(Message::AddChild(id(parent)));
        fixture.send(Message::OtherParent(None));
        fixture.send(input(Field::FirstNames, name));
        fixture.send(Message::SaveForm);
        fixture
            .tree()
            .persons()
            .find(|person| person.first_names == [name])
            .unwrap()
            .id
    };
    // A brother of the root person, and a brother of the mother (a child
    // of the grandmother Brune).
    fixture.send(Message::AddChild(id(2)));
    fixture.send(input(Field::FirstNames, "Jorel"));
    fixture.send(Message::SaveForm);
    let sibling = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Jorel"])
        .unwrap()
        .id;
    let uncle = added(&mut fixture, 4, "Corentin");
    assert!(fixture.layout().find(sibling).is_none());
    assert!(fixture.layout().find(uncle).is_none());
    assert!(shows(&fixture, "Close relatives"));

    fixture.send(Message::CloseRelativesShown(true));
    assert!(fixture.view.settings().show_close_relatives());
    let role = |fixture: &Fixture, person| {
        let layout = fixture.layout();
        layout.node(layout.find(person).unwrap()).unwrap().role
    };
    assert_eq!(role(&fixture, sibling), geneiced_layout::Role::Sibling);
    assert_eq!(role(&fixture, uncle), geneiced_layout::Role::ParentSibling);
    // Only for the selected person: selecting the father shows his own
    // close relatives, the root person's brother being his child.
    fixture.send(Message::Select(id(2)));
    assert_eq!(role(&fixture, sibling), geneiced_layout::Role::Child);

    // The fan chart has no such option.
    fixture.send(Message::ShowView(ViewMode::Fan));
    assert!(!shows(&fixture, "Close relatives"));
}

#[test]
fn the_tree_background_menu_adds_an_outside_person() {
    let mut fixture = Fixture::new();
    fixture.send(Message::BackgroundMenu {
        position: iced::Point::new(40.0, 50.0),
    });
    assert!(shows(&fixture, "Add an outside person"));
    let outcome = fixture.send(Message::NewOutsidePerson);
    assert_eq!(outcome.section, Some(Section::Outside));
    assert_eq!(fixture.view.section, Section::Outside);
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.purpose, FormPurpose::Outside);
    assert!(shows(&fixture, "New person"));
    assert!(!shows(&fixture, "Copy an existing person"));

    fixture.send(input(Field::FirstNames, "Rozenn"));
    fixture.send(input(Field::LastName, "Ardal"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied[0].kind, CommandKind::AddOutsidePerson);
    let rozenn = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Rozenn"])
        .unwrap()
        .id;
    assert!(fixture.view.is_outside(rozenn));
    // Their full card opens over the gallery, and stays.
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!(
        (card.person, card.anchor, card.pinned),
        (rozenn, Anchor::Outside(rozenn), true)
    );
    assert!(shows(&fixture, "Rozenn Ardal"));
    assert_eq!(fixture.view.membership.outside_count(), 1);
}

#[test]
fn the_outside_section_floats_its_controls_like_the_tree() {
    let mut fixture = Fixture::new();
    fixture
        .view
        .set_section(Section::Outside, &mut fixture.document, &fixture.localizer);
    // The "+" button at the bottom right adds a person.
    assert!(matches!(
        click_id(&fixture, outside::NEW_BUTTON).as_slice(),
        [Message::NewOutsidePerson]
    ));
    // The search field, at the top, says how many persons it searches.
    let mut ui = iced_test::simulator(view(
        &fixture.view,
        fixture.tree(),
        &fixture.localizer,
        None,
        std::convert::identity,
    ));
    ui.click(iced_test::selector::id(OUTSIDE_SEARCH_INPUT))
        .unwrap();
    ui.typewrite("Ard");
    assert!(
        ui.into_messages()
            .any(|message| matches!(message, Message::OutsideQuery(query) if query == "Ard"))
    );
    let french = Localizer::new(Language::French);
    let placeholder = |l: &Localizer, count: i64| {
        l.format(msg::OUTSIDE_SEARCH_PLACEHOLDER, &[("count", count.into())])
    };
    // None to search: no count.
    let english = &fixture.localizer;
    assert_eq!(placeholder(english, 0), "Search an outside person…");
    assert_eq!(placeholder(english, 1), "Search among 1 person…");
    assert_eq!(placeholder(english, 12), "Search among 12 persons…");
    let none = placeholder(&french, 0);
    assert_eq!(none, "Rechercher une personne extérieure…");
    assert_eq!(placeholder(&french, 1), "Rechercher parmi 1 personne…");
}

#[test]
fn the_outside_list_is_searched_and_its_cards_link_to_the_tree() {
    let mut fixture = Fixture::new();
    let outside = fixture.document.new_person_id();
    fixture.apply(&[Operation::InsertPerson(Person {
        first_names: vec!["Rozenn".into(), "Maela".into()],
        last_name: "Ardal".into(),
        ..Person::new(outside)
    })]);
    let _ = fixture
        .view
        .set_section(Section::Outside, &mut fixture.document, &fixture.localizer);
    assert_eq!(fixture.view.outside_persons(fixture.tree()), [outside]);
    // The gallery shows them as a card, with their first first name only;
    // a click opens their full card.
    let label = fixture.view.labels.get(outside).unwrap();
    assert_eq!(label.last_name, "Ardal");
    assert_eq!(label.first_names, ["Rozenn"]);
    fixture.send(Message::OpenOutside(outside));
    assert!(shows(&fixture, "Rozenn Maela Ardal"));
    // The search leaves them out: their card closes.
    fixture.send(Message::OutsideQuery("odon".into()));
    assert!(fixture.view.outside_persons(fixture.tree()).is_empty());
    assert!(fixture.view.card.is_none());
    assert!(shows(&fixture, "No outside person matches this search."));
    fixture.send(Message::OutsideQuery("ard".into()));
    assert_eq!(fixture.view.outside_persons(fixture.tree()), [outside]);

    // A right-click on their card opens the menu linking them to the tree.
    fixture.send(Message::OutsideMenu {
        person: outside,
        position: iced::Point::new(60.0, 60.0),
    });
    assert!(shows(&fixture, "Add child"));
    // Rozenn becomes the mother of a new child of Odon: she joins the tree.
    fixture.send(Message::AddChild(outside));
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.purpose, FormPurpose::Child(outside));
    fixture.send(Message::CopySearch("aube".into()));
    let outcome = fixture.send(Message::CopyPerson(id(1)));
    // The root person has both parents: she cannot get a third one.
    assert!(outcome.applied.is_empty());
    fixture.send(Message::CloseDialog);

    // Odon's new child, with Rozenn as the other parent.
    fixture.send(Message::AddChild(outside));
    fixture.send(input(Field::FirstNames, "Mael"));
    fixture.send(Message::SaveForm);
    let mael = fixture
        .tree()
        .persons()
        .find(|person| person.first_names == ["Mael"])
        .unwrap()
        .id;
    // Mael and Rozenn are linked together, still outside the tree.
    assert!(fixture.view.is_outside(mael));
    fixture.send(Message::OpenOutside(mael));
    fixture.send(Message::AddParent(mael));
    fixture.send(Message::CopySearch("odon".into()));
    let outcome = fixture.send(Message::CopyPerson(id(2)));
    assert_eq!(outcome.applied.len(), 1);
    assert!(!fixture.view.is_outside(mael));
    assert!(!fixture.view.is_outside(outside));
    assert!(
        outcome
            .notices
            .contains(&Notice::Info("2 persons joined the family tree.".into()))
    );
    assert!(fixture.view.card.is_none());
    assert!(fixture.view.outside_persons(fixture.tree()).is_empty());

    // Undone: both leave the tree again.
    fixture.document.undo().unwrap();
    let operations = fixture
        .document
        .history()
        .next_redo()
        .unwrap()
        .operations
        .clone();
    fixture.view.tree_changed(
        fixture.document.tree(),
        &geneiced_core::operation::invert_all(&operations),
        &fixture.localizer,
    );
    assert!(fixture.view.is_outside(mael));
}

#[test]
fn a_link_to_a_person_of_the_tree_leaves_the_outside_section() {
    let mut fixture = Fixture::new();
    let _ = fixture
        .view
        .set_section(Section::Outside, &mut fixture.document, &fixture.localizer);
    let outcome = fixture.send(Message::Select(id(2)));
    assert_eq!(outcome.section, Some(Section::Tree));
    assert_eq!(fixture.view.section, Section::Tree);
    assert_eq!(fixture.view.selected_person(), id(2));
}

#[test]
fn other_persons_are_added_to_an_event_from_the_full_card() {
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    assert!(!shows(&fixture, "Other persons"));
    // The link of the birth (not recorded yet) opens its search.
    // A tall window, so that the whole card is visible.
    let viewport = fixture.view.viewport.replace(Size::new(1000.0, 2000.0));
    let mut ui = iced_test::Simulator::with_size(
        iced::Settings::default(),
        Size::new(1000.0, 2000.0),
        view(
            &fixture.view,
            fixture.tree(),
            &fixture.localizer,
            None,
            std::convert::identity,
        ),
    );
    ui.click("+ Add a person").unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    fixture.view.viewport = viewport;
    assert!(matches!(
        messages[..],
        [Message::Editor(EditorMessage::OpenPersonSearch(
            EventRef::Birth
        ))]
    ));
    let field = Field::Person(EventRef::Birth);
    let outcome = fixture.send(Message::Editor(EditorMessage::OpenPersonSearch(
        EventRef::Birth,
    )));
    assert!(outcome.applied.is_empty());
    assert_eq!(
        fixture.view.card.as_ref().unwrap().editor.editing(),
        Some(field)
    );
    fixture.send(input(field, "odon"));
    // The match is listed; Enter adds it, which creates the birth.
    assert!(shows(&fixture, "Odon Valbrume"));
    fixture.send(Message::Editor(EditorMessage::Submit(field)));
    let persons = |fixture: &Fixture| {
        fixture
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .map(|birth| birth.associates.clone())
            .unwrap_or_default()
    };
    assert_eq!(persons(&fixture), [id(2)]);
    assert!(shows(&fixture, "Other persons"));
    // The search closed after adding.
    assert_eq!(fixture.view.card.as_ref().unwrap().editor.editing(), None);

    // A click on a match adds it too; nobody is listed twice.
    fixture.send(Message::Editor(EditorMessage::OpenPersonSearch(
        EventRef::Birth,
    )));
    fixture.send(input(field, "corbel"));
    fixture.send(Message::Editor(EditorMessage::AddAssociate(
        EventRef::Birth,
        id(3),
    )));
    assert_eq!(persons(&fixture), [id(2), id(3)]);
    // A search left unfinished adds nobody.
    fixture.send(Message::Editor(EditorMessage::OpenPersonSearch(
        EventRef::Birth,
    )));
    fixture.send(input(field, "brune"));
    fixture.send(input(Field::Professions, "Weaver"));
    assert_eq!(persons(&fixture).len(), 2);
    // Enter on a search matching nobody chooses "New person…": the form
    // of a new person opens over the card.
    fixture.send(Message::Editor(EditorMessage::OpenPersonSearch(
        EventRef::Birth,
    )));
    fixture.send(input(field, "nobody"));
    fixture.send(Message::Editor(EditorMessage::Submit(field)));
    assert_eq!(
        fixture.view.form.as_ref().map(|form| form.purpose),
        Some(FormPurpose::Associate {
            person: id(1),
            event: EventRef::Birth
        })
    );
    fixture.send(Message::CloseDialog);
    assert_eq!(fixture.view.card.as_ref().unwrap().editor.editing(), None);
    assert!(fixture.view.card.is_some());
    assert_eq!(persons(&fixture).len(), 2);

    // Odon does not see the birth in his own card.
    assert!(fixture.tree().events_of(id(2)).is_empty());
    fixture.send(Message::Editor(EditorMessage::RemoveAssociate(
        EventRef::Birth,
        id(2),
    )));
    assert_eq!(persons(&fixture), [id(3)]);
    // A name selects the person.
    fixture.send(Message::Editor(EditorMessage::ShowPerson(id(3))));
    assert_eq!(fixture.view.selected_person(), id(3));
    assert!(fixture.view.card.is_none());
}

#[test]
fn an_event_is_shared_by_linking_one_of_its_other_persons() {
    let mut fixture = Fixture::new();
    edit_elsewhere(
        &mut fixture,
        1,
        Change::AddEvent(KindInput::NewCustom("Divorce".into())),
    );
    let event = fixture.tree().events_of(id(1))[0].id;
    edit_elsewhere(
        &mut fixture,
        1,
        Change::AddAssociate(EventRef::Event(event), id(2)),
    );
    let persons = |fixture: &Fixture| {
        let event = fixture.tree().event(event).unwrap();
        (
            event.participants.as_slice().to_vec(),
            event.associates.clone(),
        )
    };
    fixture.open_card(1);
    assert!(shows(&fixture, "Other persons"));
    assert!(!shows(&fixture, "Shared with"));

    // Linked, Odon is listed under "Shared with" instead.
    fixture.send(Message::Editor(EditorMessage::Link(event, id(2))));
    assert_eq!(persons(&fixture), (vec![id(1), id(2)], vec![]));
    assert!(shows(&fixture, "Shared with"));
    assert!(!shows(&fixture, "Other persons"));
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(1));

    // The event is in Odon's card too, shared with Aube; unlinked from
    // there, she becomes one of its other persons.
    while fixture.view.card.is_some() {
        assert!(fixture.escape());
    }
    fixture.open_card(2);
    assert!(shows(&fixture, "Shared with"));
    fixture.send(Message::Editor(EditorMessage::Unlink(event, id(1))));
    assert_eq!(persons(&fixture), (vec![id(2)], vec![id(1)]));
    assert!(shows(&fixture, "Other persons"));
    assert!(!shows(&fixture, "Shared with"));
    assert!(fixture.tree().events_of(id(1)).is_empty());

    // Linked again, then removed: Aube leaves the event.
    fixture.send(Message::Editor(EditorMessage::Link(event, id(1))));
    assert_eq!(persons(&fixture), (vec![id(2), id(1)], vec![]));
    fixture.send(Message::Editor(EditorMessage::RemoveLinked(event, id(1))));
    assert_eq!(persons(&fixture), (vec![id(2)], vec![]));
    assert!(!shows(&fixture, "Shared with"));
    assert!(!shows(&fixture, "Other persons"));
}

#[test]
fn a_press_on_a_suggestion_keeps_the_field_open() {
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    let field = Field::Person(EventRef::Birth);
    fixture.send(Message::Editor(EditorMessage::OpenPersonSearch(
        EventRef::Birth,
    )));
    fixture.send(input(field, "odon"));
    // While the pointer is over the suggestions, a press does not check
    // the focus (the field would lose it before the click is released).
    fixture.send(Message::Editor(EditorMessage::SuggestionsPointer(
        field, true,
    )));
    let editor = &fixture.view.card.as_ref().unwrap().editor;
    assert!(
        editor
            .focus_check(|field, focused| Message::FocusChecked { field, focused })
            .units()
            == 0
    );
    fixture.send(Message::FocusChecked {
        field,
        focused: true,
    });
    fixture.send(Message::Editor(EditorMessage::SuggestionsPointer(
        field, false,
    )));
    let editor = &fixture.view.card.as_ref().unwrap().editor;
    assert!(
        editor
            .focus_check(|field, focused| Message::FocusChecked { field, focused })
            .units()
            > 0
    );
    // Matching nobody, the list keeps its "New person…" entry: the pointer
    // over it still holds the field.
    fixture.send(Message::Editor(EditorMessage::SuggestionsPointer(
        field, true,
    )));
    fixture.send(input(field, "odonxx"));
    assert!(shows(&fixture, "New person…"));
    let editor = &fixture.view.card.as_ref().unwrap().editor;
    assert!(
        editor
            .focus_check(|field, focused| Message::FocusChecked { field, focused })
            .units()
            == 0
    );
    fixture.send(Message::Editor(EditorMessage::SuggestionsPointer(
        field, false,
    )));
    // Leaving the field closes the search.
    fixture.send(Message::FocusChecked {
        field,
        focused: false,
    });
    assert_eq!(fixture.view.card.as_ref().unwrap().editor.editing(), None);
    assert!(
        fixture
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .is_none()
    );
}

/// Adds a marriage from the editor open (full card or form), returning it.
fn add_marriage(fixture: &mut Fixture) -> EventId {
    fixture.send(Message::Editor(EditorMessage::Type(
        None,
        editor::TypeChoice::Kind(EventKind::Marriage),
    )));
    let events = match &fixture.view.form {
        Some(form) => &form.draft.record().events,
        None => &fixture.view.card.as_ref().unwrap().record.events,
    };
    events
        .iter()
        .filter(|event| event.kind == EventKind::Marriage)
        .map(|event| event.id)
        .max()
        .unwrap()
}

fn card_editor(fixture: &Fixture) -> &Editor {
    &fixture.view.card.as_ref().unwrap().editor
}

#[test]
fn a_new_marriage_is_shared_with_the_latest_partner() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    let marriage = add_marriage(&mut fixture);
    let event = fixture.tree().event(marriage).unwrap();
    // Odon's partner is the other parent of his child.
    assert_eq!(event.participants.as_slice(), [id(2), id(3)]);
    assert_eq!(fixture.tree().events_of(id(3)), [event]);
    assert!(!shows(&fixture, "+ Choose the partner"));
    // The list of the ceremony is drawn by the widget: its label is checked.
    assert!(shows(&fixture, "Ceremony"));
    assert_eq!(event.ceremony, None);

    // Civil or religious, on both cards.
    let outcome = fixture.send(Message::Editor(EditorMessage::Ceremony(
        marriage,
        Some(geneiced_core::Ceremony::Religious),
    )));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(
        fixture.tree().events_of(id(3))[0].ceremony,
        Some(geneiced_core::Ceremony::Religious)
    );

    // The partner is a link selecting them.
    fixture.send(Message::Editor(EditorMessage::ShowPerson(id(3))));
    assert_eq!(fixture.view.selected_person(), id(3));
}

#[test]
fn the_partner_of_a_marriage_is_chosen_in_a_search() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    let marriage = add_marriage(&mut fixture);
    fixture.send(Message::Editor(EditorMessage::Partner(marriage, None)));
    let alone = |fixture: &Fixture| {
        fixture
            .tree()
            .event(marriage)
            .unwrap()
            .participants
            .is_only(id(2))
    };
    assert!(alone(&fixture));
    assert!(shows(&fixture, "+ Choose the partner"));

    // Nothing typed: the known partners, then "New person…".
    let field = Field::Partner(marriage);
    fixture.send(Message::Editor(EditorMessage::OpenPartnerSearch(marriage)));
    assert_eq!(card_editor(&fixture).editing(), Some(field));
    assert!(shows(&fixture, "Ilda Corbel"));
    assert!(shows(&fixture, "New person…"));
    assert!(fixture.move_highlight(Direction::Down));
    assert!(fixture.move_highlight(Direction::Up));
    // A typed name finds any person; Enter chooses the first match.
    fixture.send(input(field, "brune"));
    fixture.send(Message::Editor(EditorMessage::Submit(field)));
    assert_eq!(
        fixture
            .tree()
            .event(marriage)
            .unwrap()
            .participants
            .as_slice(),
        [id(2), id(4)]
    );
    assert_eq!(card_editor(&fixture).editing(), None);

    // Escape closes a search, choosing nobody, before the card.
    fixture.send(Message::Editor(EditorMessage::Partner(marriage, None)));
    fixture.send(Message::Editor(EditorMessage::OpenPartnerSearch(marriage)));
    fixture.send(input(field, "ilda"));
    assert!(fixture.escape());
    assert_eq!(card_editor(&fixture).editing(), None);
    assert!(fixture.view.card.is_some());
    assert!(alone(&fixture));
    // A click on a match chooses it.
    fixture.send(Message::Editor(EditorMessage::OpenPartnerSearch(marriage)));
    fixture.send(Message::Editor(EditorMessage::Partner(
        marriage,
        Some(id(3)),
    )));
    assert_eq!(
        fixture
            .tree()
            .event(marriage)
            .unwrap()
            .participants
            .as_slice(),
        [id(2), id(3)]
    );
    assert_eq!(card_editor(&fixture).editing(), None);
}

#[test]
fn parents_are_replaced_and_removed_from_the_full_card() {
    let mut fixture = Fixture::new();
    let yann = fixture.document.new_person_id();
    fixture.apply(&[Operation::InsertPerson(Person {
        first_names: vec!["Yann".into()],
        last_name: "Le Bihan".into(),
        sex: Sex::Male,
        ..Person::new(yann)
    })]);
    fixture.open_card(1);
    assert!(shows(&fixture, "Replace"));

    // The search leaves out the parents and the person herself.
    let field = Field::Parent(id(2));
    fixture.send(Message::Editor(EditorMessage::OpenParentSearch(id(2))));
    assert_eq!(card_editor(&fixture).editing(), Some(field));
    fixture.send(input(field, "valbrume"));
    assert!(!fixture.move_highlight(Direction::Down), "no match");
    fixture.send(input(field, "yann"));
    assert!(shows(&fixture, "Yann Le Bihan"));
    let outcome = fixture.send(Message::Editor(EditorMessage::Submit(field)));
    assert_eq!(outcome.applied[0].kind, CommandKind::ReplaceParent);
    let parents = fixture.tree().parents(id(1));
    assert_eq!((parents.first, parents.second), (Some(yann), Some(id(3))));
    assert_eq!(card_editor(&fixture).editing(), None);
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(1));

    // Undone, the search of a parent who is no longer one closes.
    fixture.send(Message::Editor(EditorMessage::OpenParentSearch(yann)));
    assert_eq!(card_editor(&fixture).editing(), Some(Field::Parent(yann)));
    let undone = fixture.document.undo().unwrap().unwrap();
    fixture.view.tree_changed(
        fixture.document.tree(),
        &undone.operations,
        &fixture.localizer,
    );
    assert_eq!(card_editor(&fixture).editing(), None);
    assert_eq!(fixture.tree().parents(id(1)).first, Some(id(2)));

    let outcome = fixture.send(Message::Editor(EditorMessage::RemoveParent(id(2))));
    assert_eq!(outcome.applied[0].kind, CommandKind::RemoveParent);
    let parents = fixture.tree().parents(id(1));
    assert_eq!((parents.first, parents.second), (None, Some(id(3))));
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(1));
}

#[test]
fn a_new_spouse_is_added_from_the_search_of_the_partner() {
    let mut fixture = Fixture::new();
    fixture.open_card(1);
    // Aube has no partner: her marriage has none yet.
    let marriage = add_marriage(&mut fixture);
    assert!(
        fixture
            .tree()
            .event(marriage)
            .unwrap()
            .participants
            .is_only(id(1))
    );
    let field = Field::Partner(marriage);
    fixture.send(Message::Editor(EditorMessage::OpenPartnerSearch(marriage)));
    // "New person…" is the only entry: Enter opens the form of the spouse,
    // over the card, which stays open.
    fixture.send(Message::Editor(EditorMessage::Submit(field)));
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(
        form.purpose,
        FormPurpose::Spouse {
            person: id(1),
            marriage
        }
    );
    assert_eq!(form.draft.record().person.sex, Sex::Male);
    assert!(fixture.view.card.is_some());
    assert!(shows(&fixture, "New spouse of Aube Valbrume"));
    assert!(!shows(&fixture, "Copy an existing person"));

    fixture.send(input(Field::FirstNames, "Yann"));
    fixture.send(input(Field::LastName, "Ardal"));
    let outcome = fixture.send(Message::SaveForm);
    assert_eq!(outcome.applied.len(), 1, "one undoable action");
    assert_eq!(outcome.applied[0].kind, CommandKind::AddSpouse);
    assert_eq!(
        outcome.notices,
        [Notice::Info("The spouse was added.".into())]
    );
    assert!(fixture.view.form.is_none());
    let spouse = fixture.tree().partners(id(1))[0];
    assert_eq!(fixture.tree().person(spouse).unwrap().last_name, "Ardal");
    assert_eq!(
        fixture
            .tree()
            .event(marriage)
            .unwrap()
            .participants
            .as_slice(),
        [id(1), spouse]
    );
    // Linked by the marriage only, the spouse is an outside person; the
    // card shows them, and their link opens their section.
    assert!(fixture.view.is_outside(spouse));
    assert!(fixture.layout().find(spouse).is_none());
    assert!(shows(&fixture, "Yann Ardal"));
    let outcome = fixture.send(Message::Editor(EditorMessage::ShowPerson(spouse)));
    assert_eq!(outcome.section, Some(Section::Outside));

    // A new child of Aube gets her spouse as the other parent.
    fixture.send(Message::AddChild(id(1)));
    assert_eq!(
        fixture.view.form.as_ref().unwrap().other_parent,
        Some(spouse)
    );
}

#[test]
fn a_marriage_in_a_form_is_shared_with_the_other_parent() {
    let mut fixture = Fixture::new();
    // Odon's only parent is Brune: the new father marries her by default.
    fixture.send(Message::AddParent(id(2)));
    let marriage = add_marriage(&mut fixture);
    let new = fixture.view.form.as_ref().unwrap().draft.record().person.id;
    let participants = |fixture: &Fixture, marriage: EventId| {
        fixture
            .view
            .form
            .as_ref()
            .unwrap()
            .draft
            .record()
            .events
            .iter()
            .find(|event| event.id == marriage)
            .unwrap()
            .participants
            .clone()
    };
    assert_eq!(participants(&fixture, marriage).as_slice(), [new, id(4)]);
    // In a form, the search lists existing persons only.
    fixture.send(Message::Editor(EditorMessage::Partner(marriage, None)));
    fixture.send(Message::Editor(EditorMessage::OpenPartnerSearch(marriage)));
    assert!(shows(&fixture, "Brune Corbel"));
    assert!(!shows(&fixture, "New person…"));
    fixture.send(Message::Editor(EditorMessage::Submit(Field::Partner(
        marriage,
    ))));
    assert_eq!(participants(&fixture, marriage).as_slice(), [new, id(4)]);
    fixture.send(Message::SaveForm);
    assert_eq!(
        fixture
            .tree()
            .event(marriage)
            .unwrap()
            .participants
            .as_slice(),
        [new, id(4)]
    );

    // A new child has no partner yet: their marriage has none.
    fixture.send(Message::AddChild(id(1)));
    let marriage = add_marriage(&mut fixture);
    assert_eq!(participants(&fixture, marriage).len(), 1);
    fixture.send(Message::Editor(EditorMessage::OpenPartnerSearch(marriage)));
    let field = Field::Partner(marriage);
    // With nothing listed, Enter on an empty search closes it.
    fixture.send(Message::Editor(EditorMessage::Submit(field)));
    let form = fixture.view.form.as_ref().unwrap();
    assert_eq!(form.editor.editing(), None);
}

#[test]
fn a_link_to_an_outside_person_opens_their_section() {
    let mut fixture = Fixture::new();
    let outside = fixture.document.new_person_id();
    fixture.apply(&[Operation::InsertPerson(Person {
        first_names: vec!["Rozenn".into()],
        last_name: "Ardal".into(),
        ..Person::new(outside)
    })]);
    edit_elsewhere(
        &mut fixture,
        1,
        Change::AddAssociate(EventRef::Birth, outside),
    );
    fixture.open_card(1);
    assert!(shows(&fixture, "Rozenn Ardal"));
    let outcome = fixture.send(Message::Editor(EditorMessage::ShowPerson(outside)));
    assert_eq!(outcome.section, Some(Section::Outside));
    assert_eq!(fixture.view.section, Section::Outside);
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!(
        (card.person, card.anchor, card.pinned),
        (outside, Anchor::Outside(outside), true)
    );
    // The birth is not part of Rozenn's life.
    assert!(card.record.events.is_empty());
}

/// Two baptisms of Aube on the same day, the second with a source.
fn baptised_twice(fixture: &mut Fixture) -> (EventId, EventId) {
    for _ in 0..2 {
        edit_elsewhere(
            fixture,
            1,
            Change::AddEvent(KindInput::Existing(EventKind::Baptism)),
        );
    }
    let baptisms: Vec<EventId> = fixture
        .tree()
        .events_of(id(1))
        .into_iter()
        .filter(|event| event.kind == EventKind::Baptism)
        .map(|event| event.id)
        .collect();
    let [first, second] = baptisms[..] else {
        panic!("two baptisms expected");
    };
    for event in [first, second] {
        edit_elsewhere(
            fixture,
            1,
            Change::Date(EventRef::Event(event), "1850-03-14".parse().unwrap()),
        );
    }
    edit_elsewhere(
        fixture,
        1,
        Change::Source(EventRef::Event(second), "Register 12".into()),
    );
    (first, second)
}

#[test]
fn copies_of_an_event_are_flagged_beside_them_and_merged() {
    let mut fixture = Fixture::new();
    let (first, second) = baptised_twice(&mut fixture);
    assert!(fixture.view.warnings.has_warnings(id(1)));
    fixture.open_card(1);
    assert!(shows(
        &fixture,
        "Entered twice, with the same type, date and persons."
    ));
    assert!(shows(&fixture, "Merge"));
    // Shown beside the events, not in the warnings at the top.
    assert!(!shows(&fixture, "The event “Baptism” is entered twice."));

    let outcome = fixture.send(Message::Editor(EditorMessage::MergeDuplicates(first)));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(outcome.applied[0].kind, CommandKind::MergeEvents);
    assert!(fixture.tree().event(second).is_none());
    assert_eq!(fixture.tree().event(first).unwrap().source, "Register 12");
    assert!(!fixture.view.warnings.has_warnings(id(1)));
    assert!(!shows(
        &fixture,
        "Entered twice, with the same type, date and persons."
    ));
}

#[test]
fn a_copy_of_an_event_is_deleted_from_its_own_warning() {
    let mut fixture = Fixture::new();
    let (first, second) = baptised_twice(&mut fixture);
    fixture.open_card(1);
    let outcome = fixture.send(Message::Editor(EditorMessage::RemoveEvent(
        EventRef::Event(second),
    )));
    assert_eq!(outcome.applied[0].kind, CommandKind::DeleteEvent);
    assert!(fixture.tree().event(second).is_none());
    assert!(fixture.tree().event(first).is_some());
    assert!(!fixture.view.warnings.has_warnings(id(1)));
}

#[test]
fn duplicate_events_are_not_flagged_when_turned_off() {
    let mut fixture = Fixture::new();
    baptised_twice(&mut fixture);
    let mut checks = WarningChecks::on(TODAY);
    checks.kinds.set(WarningKind::DuplicateEvent, false);
    fixture
        .view
        .set_warning_checks(fixture.document.tree(), checks);
    assert!(!fixture.view.warnings.has_warnings(id(1)));
    fixture.open_card(1);
    assert!(!shows(&fixture, "Merge"));
}

#[test]
fn an_import_warning_is_dismissed_from_the_full_card() {
    use geneiced_core::{ImportIssue, ImportSubject, ImportWarning, ImportWarningId};

    let mut fixture = Fixture::new();
    let warning = ImportWarning {
        id: ImportWarningId::from_raw(1),
        subject: ImportSubject::Picture(id(1)),
        issue: ImportIssue::PictureNotImported,
        original: "C:/Photos/aube.jpg".into(),
    };
    fixture.apply(&[Operation::InsertImportWarning(warning.clone())]);
    assert_eq!(fixture.tree().import_warning_count(), 1);

    let outcome = fixture.send(Message::DismissImportWarning(warning.id));
    assert_eq!(outcome.applied.len(), 1);
    assert_eq!(outcome.applied[0].kind, CommandKind::DismissImportWarning);
    assert_eq!(
        outcome.applied[0].operations,
        [Operation::RemoveImportWarning(warning.clone())]
    );
    assert_eq!(fixture.tree().import_warning_count(), 0);
    // Already gone: nothing happens.
    let outcome = fixture.send(Message::DismissImportWarning(warning.id));
    assert!(outcome.applied.is_empty());
}

/// Width of the outside persons gallery in the tests: three cards a row.
const GALLERY_WIDTH: f32 = 808.0;

impl Fixture {
    /// Adds outside persons named `names` (first name, last name), and
    /// shows their section.
    fn outside_persons(&mut self, names: &[(&str, &str)]) -> Vec<PersonId> {
        let mut ids = Vec::new();
        for (first, last) in names {
            let person = self.document.new_person_id();
            self.apply(&[Operation::InsertPerson(Person {
                first_names: vec![(*first).to_owned()],
                last_name: (*last).to_owned(),
                ..Person::new(person)
            })]);
            ids.push(person);
        }
        let _ = self
            .view
            .set_section(Section::Outside, &mut self.document, &self.localizer);
        ids
    }

    /// Sends a pointer event at `position` to the outside persons gallery
    /// and returns the message it publishes.
    fn gallery_event(
        &self,
        state: &mut gallery::GalleryState,
        event: mouse::Event,
        position: iced::Point,
    ) -> Option<Message> {
        use iced::widget::canvas::Program;
        let view = &self.view;
        let persons = view.outside_persons(self.tree());
        let grid = gallery::Grid::uniform(GALLERY_WIDTH, persons.len());
        let bounds =
            iced::Rectangle::new(iced::Point::ORIGIN, Size::new(GALLERY_WIDTH, grid.height()));
        let canvas = gallery::GalleryCanvas {
            persons,
            grid,
            visible: bounds,
            tree: self.tree(),
            labels: &view.labels,
            pictures: &view.pictures,
            warnings: &view.warnings,
            duplicates: &view.duplicates,
            completeness: &view.completeness,
            hovered: None,
            open: None,
        };
        canvas
            .update(
                state,
                &iced::widget::canvas::Event::Mouse(event),
                bounds,
                mouse::Cursor::Available(position),
            )
            .and_then(|action| action.into_inner().0)
    }
}

#[test]
fn outside_persons_open_their_full_card_like_the_tree() {
    let mut fixture = Fixture::new();
    let [rozenn, mael] = fixture.outside_persons(&[("Rozenn", "Ardal"), ("Mael", "Ardal")])[..]
    else {
        unreachable!()
    };
    // Listed by name: Mael first.
    assert_eq!(fixture.view.outside_persons(fixture.tree()), [mael, rozenn]);
    let grid = gallery::Grid::uniform(GALLERY_WIDTH, 2);
    let mut state = gallery::GalleryState::default();

    // Hovered, Rozenn's card opens after the delay, without staying.
    let position = grid.card(1).center();
    let moved = mouse::Event::CursorMoved { position };
    let Some(Message::HoverOutside(Some(person))) =
        fixture.gallery_event(&mut state, moved, position)
    else {
        panic!("the card under the pointer is hovered");
    };
    assert_eq!(person, rozenn);
    fixture.send(Message::HoverOutside(Some(rozenn)));
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY / 2));
    assert!(fixture.view.card.is_none());
    fixture.send(Message::HoverTick(since + HOVER_DELAY));
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!((card.anchor, card.pinned), (Anchor::Outside(rozenn), false));
    assert!(shows(&fixture, "Rozenn Ardal"));
    // The pointer left both cards: it closes after the grace delay.
    fixture.send(Message::HoverOutside(None));
    let left = fixture.view.card.as_ref().unwrap().left_at.unwrap();
    fixture.send(Message::HoverTick(left + CLOSE_DELAY));
    assert!(fixture.view.card.is_none());

    // A click opens Mael's card at once.
    let position = grid.card(0).center();
    let pressed = mouse::Event::ButtonPressed(mouse::Button::Left);
    let released = mouse::Event::ButtonReleased(mouse::Button::Left);
    assert!(matches!(
        fixture.gallery_event(&mut state, pressed, position),
        Some(Message::Pressed)
    ));
    let Some(Message::OpenOutside(person)) = fixture.gallery_event(&mut state, released, position)
    else {
        panic!("a click opens the full card");
    };
    assert_eq!(person, mael);
    fixture.send(Message::Pressed);
    fixture.send(Message::HoverOutside(Some(mael)));
    fixture.send(Message::OpenOutside(mael));
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!((card.person, card.pinned), (mael, true));
    // Closed with Escape, it does not open again while hovered.
    assert!(fixture.escape());
    let since = fixture.view.hovered_since.unwrap();
    fixture.send(Message::HoverTick(since + HOVER_DELAY * 4));
    assert!(fixture.view.card.is_none());

    // A drag is not a click.
    fixture.gallery_event(&mut state, pressed, position);
    let away = iced::Point::new(position.x + 20.0, position.y);
    fixture.gallery_event(
        &mut state,
        mouse::Event::CursorMoved { position: away },
        away,
    );
    assert!(fixture.gallery_event(&mut state, released, away).is_none());

    // A right-click on a card opens its menu, not between the cards.
    let right = mouse::Event::ButtonPressed(mouse::Button::Right);
    let Some(Message::OutsideMenu { person, .. }) =
        fixture.gallery_event(&mut state, right, position)
    else {
        panic!("a right-click on a card opens its menu");
    };
    assert_eq!(person, mael);
    let between = iced::Point::new(grid.card(0).x + 250.0, position.y);
    assert!(fixture.gallery_event(&mut state, right, between).is_none());
    fixture.send(Message::OutsideMenu {
        person: mael,
        position,
    });
    for label in ["Add parent", "Add child", "Delete"] {
        assert!(shows(&fixture, label), "{label}");
    }
}

#[test]
fn a_link_lists_the_outside_person_and_reveals_their_card() {
    let mut fixture = Fixture::new();
    let persons = fixture.outside_persons(&[
        ("Rozenn", "Ardal"),
        ("Anna", "Bihan"),
        ("Bleuenn", "Cadiou"),
        ("Corentin", "Derrien"),
        ("Dewi", "Even"),
        ("Elouan", "Floch"),
        ("Gwen", "Guivarch"),
        ("Hoel", "Hamon"),
        ("Iwan", "Jaouen"),
        ("Jakez", "Kervella"),
    ]);
    let jakez = persons[9];
    fixture.send(Message::OutsideQuery("mael".into()));
    assert!(fixture.view.outside_persons(fixture.tree()).is_empty());
    // The gallery was never drawn: the card is revealed once it is.
    fixture.send(Message::ShowOutside(jakez));
    assert!(fixture.view.outside_query.is_empty());
    let card = fixture.view.card.as_ref().unwrap();
    assert_eq!((card.anchor, card.pinned), (Anchor::Outside(jakez), true));
    assert_eq!(fixture.view.reveal, Some(jakez));
    // Three cards a row, two rows in view: the gallery scrolls to the row
    // of the card.
    fixture.send(Message::OutsideResized(Size::new(GALLERY_WIDTH, 300.0)));
    assert_eq!(fixture.view.reveal, None);
    let listed = fixture.view.outside_persons(fixture.tree());
    let index = listed.iter().position(|person| *person == jakez).unwrap();
    let summary = gallery::Grid::uniform(GALLERY_WIDTH, listed.len()).card(index);
    assert!(summary.y + summary.height > 300.0);
    let offset = summary.y - gallery::TOP;
    assert_eq!(fixture.view.outside_offset, offset);
    fixture.send(Message::OutsideScrolled(offset));
    assert!(shows(&fixture, "Jakez Kervella"));
    // The pointer elsewhere does not close it.
    fixture.send(Message::HoverOutside(None));
    fixture.send(Message::HoverTick(Instant::now() + CLOSE_DELAY * 4));
    assert!(fixture.view.card.is_some());

    // A card in view stays where it is; another is scrolled to.
    fixture.send(Message::Pressed);
    assert!(fixture.view.card.is_none());
    fixture.send(Message::ShowOutside(jakez));
    assert_eq!(fixture.view.outside_offset, offset);
    fixture.send(Message::ShowOutside(listed[0]));
    assert_eq!(fixture.view.outside_offset, 0.0);
}

#[test]
fn a_title_of_nobility_has_a_line_on_the_cards() {
    let mut fixture = Fixture::new();
    edit_elsewhere(&mut fixture, 2, Change::Noble(true));
    // Noble, title unknown: no line.
    assert_eq!(fixture.view.labels.get(id(2)).unwrap().title, None);
    edit_elsewhere(&mut fixture, 2, Change::Title("Comte de Valbrume".into()));
    let texts = fixture.view.labels.get(id(2)).unwrap();
    assert_eq!(texts.title.as_deref(), Some("Comte de Valbrume"));
    assert_eq!(texts.last_name, "Valbrume");
    assert_eq!(fixture.view.labels.get(id(1)).unwrap().title, None);
}

#[test]
fn the_full_card_and_the_form_can_hide_the_married_name() {
    let mut fixture = Fixture::new();
    fixture.open_card(2);
    assert!(shows(&fixture, "Married name"));
    let hidden = CardDisplay {
        married_name: false,
        ..CardDisplay::default()
    };
    fixture
        .view
        .set_card_display(fixture.document.tree(), &fixture.localizer, hidden);
    assert!(shows(&fixture, "Odon Valbrume"));
    assert!(!shows(&fixture, "Married name"));
    assert!(fixture.escape());
    fixture.send(Message::AddParent(id(2)));
    assert!(shows(&fixture, "Last name (birth name)"));
    assert!(!shows(&fixture, "Married name"));
    fixture.send(Message::CloseDialog);
    fixture.view.set_card_display(
        fixture.document.tree(),
        &fixture.localizer,
        CardDisplay::default(),
    );
    fixture.send(Message::OpenCard(fixture.node_of(2)));
    assert!(shows(&fixture, "Married name"));
}

#[test]
fn the_name_order_moves_no_card() {
    let mut fixture = Fixture::new();
    edit_elsewhere(
        &mut fixture,
        2,
        Change::FirstNames("Odon, Jakez, Loeiz, Gwenaël, Tugdual, Maëlig".into()),
    );
    let grow = CardDisplay {
        all_first_names: true,
        ..CardDisplay::default()
    };
    fixture
        .view
        .set_card_display(fixture.document.tree(), &fixture.localizer, grow);
    let rect = |fixture: &Fixture| fixture.layout().node(fixture.node_of(2)).unwrap().rect;
    let before = rect(&fixture);
    let texts = fixture.view.labels.get(id(2)).cloned();
    assert_eq!(fixture.view.labels.name_order(), NameOrder::LastNameFirst);
    let first_names_first = CardDisplay {
        name_order: NameOrder::FirstNamesFirst,
        ..grow
    };
    fixture.view.set_card_display(
        fixture.document.tree(),
        &fixture.localizer,
        first_names_first,
    );
    // Only the order the cards draw their names in changes: the same texts,
    // the same card.
    assert_eq!(fixture.view.labels.name_order(), NameOrder::FirstNamesFirst);
    assert_eq!(fixture.view.labels.get(id(2)).cloned(), texts);
    assert_eq!(rect(&fixture), before);
}

#[test]
fn every_first_name_is_shown_without_being_cut() {
    const NAMES: &str = "Odon Jakez Loeiz Gwenaël Tugdual Maëlig";
    const TYPED: &str = "Odon, Jakez, Loeiz, Gwenaël, Tugdual, Maëlig";
    let mut fixture = Fixture::new();
    edit_elsewhere(&mut fixture, 2, Change::FirstNames(TYPED.into()));
    let outside = fixture.document.new_person_id();
    fixture.apply(&[Operation::InsertPerson(Person {
        first_names: NAMES.split(' ').map(str::to_owned).collect(),
        last_name: "Ardal".into(),
        ..Person::new(outside)
    })]);
    let height = |fixture: &Fixture, person: i64| {
        fixture
            .layout()
            .node(fixture.node_of(person))
            .unwrap()
            .rect
            .height
    };
    // By default, the first of the first names, on cards of one height.
    assert_eq!(
        fixture.view.labels.get(id(2)).unwrap().first_names,
        ["Odon"]
    );
    assert_eq!(height(&fixture, 2), metrics::CARD_HEIGHT);
    fixture.open_card(2);

    // Every first name, on as many lines as needed: the card grows.
    let grow = CardDisplay {
        all_first_names: true,
        ..CardDisplay::default()
    };
    fixture
        .view
        .set_card_display(fixture.document.tree(), &fixture.localizer, grow);
    let texts = fixture.view.labels.get(id(2)).unwrap();
    assert!(texts.first_names.len() > 1, "{:?}", texts.first_names);
    assert_eq!(texts.first_names.join(" "), NAMES);
    for line in &texts.first_names {
        let width = text_width(line, metrics::FIRST_NAMES_SIZE, iced::Font::DEFAULT);
        assert!(width <= metrics::TEXT_WIDTH + 1.0, "{line}: {width}");
    }
    let tall = metrics::CARD_HEIGHT + texts.extra_height();
    assert_eq!(height(&fixture, 2), tall);
    // Only their card: the other parent keeps the usual height, and the
    // row below starts under the tall card.
    assert_eq!(height(&fixture, 3), metrics::CARD_HEIGHT);
    let (father, root) = (fixture.node_of(2), fixture.node_of(1));
    let gap = fixture.layout().node(root).unwrap().rect.y
        - fixture.layout().node(father).unwrap().rect.bottom();
    assert_eq!(gap, layout_config().generation_gap);
    // The open full card stayed on its person.
    assert_eq!(fixture.view.card.as_ref().unwrap().person, id(2));
    // A shorter name gives the usual card back.
    edit_elsewhere(&mut fixture, 2, Change::FirstNames("Odon".into()));
    assert_eq!(height(&fixture, 2), metrics::CARD_HEIGHT);
    edit_elsewhere(&mut fixture, 2, Change::FirstNames(TYPED.into()));
    assert_eq!(height(&fixture, 2), tall);
    // The outside persons' cards grow too, and their row with them.
    let _ = fixture
        .view
        .set_section(Section::Outside, &mut fixture.document, &fixture.localizer);
    assert_eq!(fixture.view.labels.prepared_height(outside), tall);

    // Or on one line in a smaller font: the cards keep their height.
    let shrink = CardDisplay {
        long_names: LongNames::ShrinkText,
        ..grow
    };
    fixture
        .view
        .set_card_display(fixture.document.tree(), &fixture.localizer, shrink);
    let texts = fixture.view.labels.get(outside).unwrap();
    assert_eq!(texts.first_names, [NAMES]);
    assert!(texts.first_names_size < metrics::FIRST_NAMES_SIZE);
    let width = text_width(NAMES, texts.first_names_size, iced::Font::DEFAULT);
    assert!(width <= metrics::TEXT_WIDTH, "{width}");
    assert_eq!(
        fixture.view.labels.prepared_height(outside),
        metrics::CARD_HEIGHT
    );
    let _ = fixture
        .view
        .set_section(Section::Tree, &mut fixture.document, &fixture.localizer);
    assert_eq!(height(&fixture, 2), metrics::CARD_HEIGHT);
    let texts = fixture.view.labels.get(id(2)).unwrap();
    assert_eq!(texts.first_names, [NAMES]);

    // Back to the first first name.
    fixture.view.set_card_display(
        fixture.document.tree(),
        &fixture.localizer,
        CardDisplay::default(),
    );
    assert_eq!(
        fixture.view.labels.get(id(2)).unwrap().first_names,
        ["Odon"]
    );
}

#[test]
fn a_title_of_nobility_has_a_line_in_the_fan_cells() {
    let mut fixture = Fixture::new();
    edit_elsewhere(&mut fixture, 2, Change::Noble(true));
    edit_elsewhere(&mut fixture, 2, Change::Title("Comte".into()));
    edit_elsewhere(&mut fixture, 2, born(1850));
    fixture.show_fan();
    let view = &fixture.view;
    let scene = fan::FanScene {
        layout: fixture.fan(),
        tree: fixture.tree(),
        camera: view.camera,
        localizer: &fixture.localizer,
        warnings: &view.warnings,
        duplicates: &view.duplicates,
        completeness: &view.completeness,
        cache: &view.fan_cache,
    };
    // Between the first name and the years.
    let lines = scene.label_texts(fixture.fan_node(2)).unwrap();
    assert_eq!(lines, ["Valbrume", "Odon", "Comte", "1850 – ?"]);
    // No title, no line.
    let lines = scene.label_texts(fixture.fan_node(3)).unwrap();
    assert_eq!(lines.len(), 2);
}
