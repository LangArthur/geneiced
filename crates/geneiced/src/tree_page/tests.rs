use geneiced_core::{Language, ParentSlot, Person, Sex};
use geneiced_layout::Point;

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
    let link = |child, slot, parent| Operation::SetParent {
        child,
        slot,
        old: None,
        new: Some(parent),
    };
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
        link(root, ParentSlot::First, father),
        link(root, ParentSlot::Second, mother),
        link(mother, ParentSlot::Second, grandmother),
        link(father, ParentSlot::Second, grandmother),
    ])
    .unwrap();
    tree
}

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn localizer() -> Localizer {
    Localizer::new(Language::English)
}

struct Fixture {
    tree: FamilyTree,
    localizer: Localizer,
    view: TreeView,
}

impl Fixture {
    fn new() -> Self {
        let tree = tree();
        let localizer = localizer();
        let mut view = TreeView::new(&tree, TreeSettings::default());
        view.update(
            Message::Viewport(Size::new(1000.0, 700.0)),
            &tree,
            &localizer,
        );
        Self {
            tree,
            localizer,
            view,
        }
    }

    fn send(&mut self, message: Message) {
        self.view.update(message, &self.tree, &self.localizer);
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
    let (tree, localizer) = (fixture.tree.clone(), localizer());
    fixture.view.step(Direction::Right, &tree, &localizer);
    fixture.view.step(Direction::Right, &tree, &localizer);
    fixture.finish_animation();
    assert!((fixture.view.camera.center.x - (start.x - 40.0 + 2.0 * ARROW_STEP)).abs() < 1e-3);
}

#[test]
fn fitting_shows_the_whole_tree() {
    let mut fixture = Fixture::new();
    fixture.send(Message::Fit);
    fixture.finish_animation();
    let visible = fixture
        .view
        .camera
        .visible(layout_size(Size::new(1000.0, 700.0)));
    let bounds = fixture.layout().bounds();
    assert!(visible.x <= bounds.x && visible.right() >= bounds.right());
    assert!(visible.y <= bounds.y && visible.bottom() >= bounds.bottom());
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
    assert!(fixture.view.escape());
    assert!(fixture.view.card.is_none());
    fixture.send(Message::HoverTick(since + HOVER_DELAY * 3));
    assert!(fixture.view.card.is_none());
    assert!(!fixture.view.escape());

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
    assert!(fixture.view.move_search_highlight(Direction::Down));
    assert!(fixture.view.move_search_highlight(Direction::Down));
    assert_eq!(fixture.view.search.highlighted, 1);
    fixture.send(Message::SearchSubmitted);
    assert_eq!(fixture.view.selected_person(), id(3));
    assert!(!fixture.view.search.open);

    // Escape closes the results first.
    fixture.send(Message::SearchChanged("x".into()));
    assert!(fixture.view.escape());
    assert!(!fixture.view.move_search_highlight(Direction::Down));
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
    let grandmother = fixture.tree.person(id(4)).unwrap().clone();
    let renamed = Person {
        last_name: "Brumaire".into(),
        ..grandmother.clone()
    };
    let rename = [Operation::UpdatePerson {
        old: grandmother,
        new: renamed.clone(),
    }];
    fixture.tree.apply_all(&rename).unwrap();
    let (tree, localizer) = (fixture.tree.clone(), localizer());
    fixture.view.tree_changed(&tree, &rename, &localizer);
    assert_eq!(
        fixture.view.labels.get(id(4)).unwrap().last_name,
        "Brumaire"
    );
    fixture.send(Message::SearchChanged("brumaire".into()));
    assert_eq!(fixture.view.search.results, [id(4)]);

    // The mother loses her parent: the layout follows.
    let unlink = [Operation::SetParent {
        child: id(3),
        slot: ParentSlot::Second,
        old: Some(id(4)),
        new: None,
    }];
    fixture.tree.apply_all(&unlink).unwrap();
    let tree = fixture.tree.clone();
    fixture.view.tree_changed(&tree, &unlink, &localizer);
    assert_eq!(fixture.view.selected_person(), id(3));
    assert_eq!(fixture.layout().generations(), 0);
}

#[test]
fn the_language_changes_the_card_texts() {
    let mut fixture = Fixture::new();
    let french = Localizer::new(Language::French);
    let tree = fixture.tree.clone();
    fixture.view.language_changed(&tree, &french);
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
    let unlink = [Operation::SetParent {
        child: id(3),
        slot: ParentSlot::Second,
        old: Some(id(4)),
        new: None,
    }];
    fixture.tree.apply_all(&unlink).unwrap();
    let (tree, localizer) = (fixture.tree.clone(), localizer());
    fixture.view.tree_changed(&tree, &unlink, &localizer);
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
    assert_eq!(fixture.view.card.as_ref().unwrap().node, node);
}
