use geneiced_core::kinship::Relation;
use geneiced_core::{
    Command, CommandKind, History, Language, Operation, ParentSlot, Person, PersonId, Sex,
};
use iced_test::{selector, simulator};

use super::*;

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

/// Root 1 (Aube Valbrume) is the daughter of first cousins 2 (Odon
/// Valbrume) and 3 (Ilda Corbel). Odon's parents are 4 (Jorel Valbrume) and
/// 5 (Rosalie Dravelle); Ilda's are 6 (Marc Corbel) and 7 (Rose Belcourt).
/// Jorel and Marc are the sons of 8 (Gaspard Valbrume) and 9 (Hortense
/// Abrivard).
fn document() -> Document {
    let person = |raw, first: &str, last: &str, sex| Person {
        first_names: vec![first.to_owned()],
        last_name: last.to_owned(),
        sex,
        ..Person::new(id(raw))
    };
    let mut tree = FamilyTree::new("Valbrume", person(1, "Aube", "Valbrume", Sex::Female));
    let persons = [
        (2, "Odon", "Valbrume", Sex::Male),
        (3, "Ilda", "Corbel", Sex::Female),
        (4, "Jorel", "Valbrume", Sex::Male),
        (5, "Rosalie", "Dravelle", Sex::Female),
        (6, "Marc", "Corbel", Sex::Male),
        (7, "Rose", "Belcourt", Sex::Female),
        (8, "Gaspard", "Valbrume", Sex::Male),
        (9, "Hortense", "Abrivard", Sex::Female),
    ];
    let mut operations = Vec::new();
    for (raw, first, last, sex) in persons {
        assert_eq!(tree.new_person_id(), id(raw));
        operations.push(Operation::InsertPerson(person(raw, first, last, sex)));
    }
    let links = [
        (1, ParentSlot::First, 2),
        (1, ParentSlot::Second, 3),
        (2, ParentSlot::First, 4),
        (2, ParentSlot::Second, 5),
        (3, ParentSlot::First, 6),
        (3, ParentSlot::Second, 7),
        (4, ParentSlot::First, 8),
        (4, ParentSlot::Second, 9),
        (6, ParentSlot::First, 8),
        (6, ParentSlot::Second, 9),
    ];
    tree.apply_all(&operations).unwrap();
    for (child, slot, parent) in links {
        tree.link_parent(id(child), slot, id(parent)).unwrap();
    }
    Document::new(tree, History::DEFAULT_CAPACITY)
}

struct Fixture {
    page: KinshipView,
    document: Document,
    index: NameIndex,
    localizer: Localizer,
}

impl Fixture {
    fn new() -> Self {
        let document = document();
        Self {
            page: KinshipView::default(),
            index: NameIndex::new(document.tree()),
            document,
            localizer: Localizer::new(Language::English),
        }
    }

    fn send(&mut self, message: Message) {
        self.page
            .update(message, &self.document, &self.index, &self.localizer);
    }

    fn compare(&mut self, first: i64, second: i64) {
        self.send(Message::Choose(Side::First, id(first)));
        self.send(Message::Choose(Side::Second, id(second)));
    }

    fn shows(&self, label: &str) -> bool {
        simulator(view(&self.page, self.document.tree(), &self.localizer))
            .find(label)
            .is_ok()
    }
}

#[test]
fn the_calculator_starts_from_the_selected_person() {
    let mut fixture = Fixture::new();
    fixture
        .page
        .prefill(id(2), &fixture.document, &fixture.localizer);
    assert_eq!(fixture.page.persons(), (Some(id(2)), None));
    assert_eq!(fixture.page.first_search.query, "Odon Valbrume");
    assert!(fixture.shows("Choose two persons of the tree to see how they are related."));
    // Once chosen, the persons stay.
    fixture
        .page
        .prefill(id(5), &fixture.document, &fixture.localizer);
    assert_eq!(fixture.page.persons(), (Some(id(2)), None));
}

#[test]
fn the_search_chooses_a_person() {
    let mut fixture = Fixture::new();
    fixture.send(Message::Search(Side::Second, "ilda".into()));
    assert!(fixture.page.second_search.open);
    assert!(fixture.shows("Ilda Corbel"));
    assert!(fixture.page.move_highlight(Direction::Down));
    fixture.send(Message::Submit(Side::Second));
    assert_eq!(fixture.page.persons(), (None, Some(id(3))));
    assert!(!fixture.page.second_search.open);

    fixture.send(Message::Search(Side::First, "nobody".into()));
    assert!(fixture.shows("No person found."));
    assert!(fixture.page.escape());
    assert!(!fixture.page.escape());
    assert!(!fixture.page.move_highlight(Direction::Down));
}

#[test]
fn the_results_drop_over_the_page() {
    let mut fixture = Fixture::new();
    let hint = "Choose two persons of the tree to see how they are related.";
    let place = |fixture: &Fixture| {
        simulator(view(
            &fixture.page,
            fixture.document.tree(),
            &fixture.localizer,
        ))
        .find(hint)
        .unwrap()
        .bounds()
    };
    let closed = place(&fixture);
    fixture.send(Message::Search(Side::Second, "ilda".into()));
    // The result stays where it was, under the results.
    assert_eq!(place(&fixture), closed);
    let mut ui = simulator(view(
        &fixture.page,
        fixture.document.tree(),
        &fixture.localizer,
    ));
    let field = ui.find(selector::id(view::SECOND_INPUT)).unwrap().bounds();
    let entry = ui.find("Ilda Corbel").unwrap().bounds();
    assert!(entry.y > field.y + field.height && entry.x >= field.x);
    ui.click("Ilda Corbel").unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        matches!(messages.as_slice(), [Message::Choose(Side::Second, person)] if *person == id(3))
    );
    // Choosing a person moves nothing either.
    fixture.send(Message::Choose(Side::Second, id(3)));
    assert_eq!(place(&fixture), closed);
}

#[test]
fn blood_relatives_are_named_with_their_common_ancestors() {
    let mut fixture = Fixture::new();
    fixture.compare(2, 3);
    let Some(Kinship::Blood { ties, omitted: 0 }) = &fixture.page.kinship else {
        panic!("2 and 3 are cousins");
    };
    assert_eq!(ties.len(), 1);
    assert!(fixture.shows("Ilda Corbel is the first cousin of Odon Valbrume."));
    assert!(fixture.shows("Odon Valbrume is the first cousin of Ilda Corbel."));
    assert!(fixture.shows("Common ancestors: Gaspard Valbrume and Hortense Abrivard"));
    // The chain: Odon, Jorel, the couple, Marc, Ilda.
    let layout = fixture.page.layout.as_ref().unwrap();
    assert_eq!(layout.cards.len(), 5);
    assert_eq!(fixture.page.labels.len(), 6);
    assert_eq!(fixture.page.labels[&id(9)].name, "Hortense Abrivard");
    assert_eq!(fixture.page.labels[&id(9)].years, "? – ?");

    fixture.send(Message::Swap);
    assert_eq!(fixture.page.persons(), (Some(id(3)), Some(id(2))));
    assert_eq!(fixture.page.first_search.query, "Ilda Corbel");
    assert!(fixture.shows("Odon Valbrume is the first cousin of Ilda Corbel."));

    // Only existing ties can be chosen.
    fixture.send(Message::SelectTie(4));
    assert_eq!(fixture.page.selected, 0);
}

#[test]
fn in_laws_and_unrelated_persons() {
    let mut fixture = Fixture::new();
    fixture.compare(4, 7);
    let Some(Kinship::Affinity(tie)) = &fixture.page.kinship else {
        panic!("7 is 4's sister-in-law");
    };
    assert_eq!(tie.relation, Relation::SiblingInLaw);
    assert!(fixture.shows("Rose Belcourt is the sister-in-law of Jorel Valbrume."));
    assert!(fixture.shows("They are not related by blood."));

    fixture.compare(5, 7);
    assert!(matches!(
        fixture.page.kinship,
        Some(Kinship::Unrelated { chain: Some(_) })
    ));
    assert!(fixture.shows("Rosalie Dravelle and Rose Belcourt are not related."));
    assert!(fixture.shows("Closest common descendant: Aube Valbrume"));

    fixture.compare(5, 5);
    assert!(fixture.shows("These are the same person."));
    assert!(fixture.page.layout.is_none());

    // An outside person: no relationship is known yet.
    let outside = fixture.document.new_person_id();
    fixture
        .document
        .execute(Command::new(
            CommandKind::AddOutsidePerson,
            vec![Operation::InsertPerson(Person {
                first_names: vec!["Mael".into()],
                last_name: "Ardal".into(),
                ..Person::new(outside)
            })],
        ))
        .unwrap();
    fixture.page.refresh(&fixture.document, &fixture.localizer);
    fixture.compare(1, outside.raw());
    assert!(matches!(
        fixture.page.kinship,
        Some(Kinship::Unrelated { chain: None })
    ));
    assert!(fixture.shows("No relationship is known between Aube Valbrume and Mael Ardal."));
}

#[test]
fn a_marriage_without_a_child_links_in_laws() {
    let mut fixture = Fixture::new();
    // Odon married Maëlle, an outside person, without a child.
    let spouse = fixture.document.new_person_id();
    let marriage = fixture.document.new_event_id();
    fixture
        .document
        .execute(Command::new(
            CommandKind::AddSpouse,
            vec![
                Operation::InsertPerson(Person {
                    first_names: vec!["Maëlle".into()],
                    last_name: "Ardal".into(),
                    sex: Sex::Female,
                    ..Person::new(spouse)
                }),
                Operation::InsertEvent(geneiced_core::Event::new(
                    marriage,
                    EventKind::Marriage,
                    geneiced_core::Participants::couple(id(2), spouse),
                )),
            ],
        ))
        .unwrap();
    fixture.index = NameIndex::new(fixture.document.tree());
    fixture.page.refresh(&fixture.document, &fixture.localizer);

    fixture.compare(2, spouse.raw());
    assert!(fixture.shows("Maëlle Ardal is the wife of Odon Valbrume."));
    // The two cards side by side, on the same row.
    let layout = fixture.page.layout.as_ref().unwrap();
    assert_eq!(layout.cards.len(), 2);
    assert_eq!(layout.cards[0].y, layout.cards[1].y);
    assert!(layout.cards[0].right() < layout.cards[1].x);

    fixture.compare(1, spouse.raw());
    assert!(fixture.shows("Maëlle Ardal is the stepmother of Aube Valbrume."));
    assert!(fixture.shows("Aube Valbrume is the stepdaughter of Maëlle Ardal."));
    let layout = fixture.page.layout.as_ref().unwrap();
    assert_eq!(layout.cards.len(), 3);
    // Odon above his daughter, his wife beside him.
    assert!(layout.cards[1].y < layout.cards[0].y);
    assert_eq!(layout.cards[1].y, layout.cards[2].y);
}

#[test]
fn the_calculator_follows_the_tree() {
    let mut fixture = Fixture::new();
    fixture.compare(1, 7);
    assert!(fixture.shows("Rose Belcourt is the grandmother of Aube Valbrume."));

    // Rose is deleted elsewhere.
    let rose = fixture.document.tree().person(id(7)).unwrap().clone();
    fixture
        .document
        .execute(Command::new(
            CommandKind::DeletePersons,
            vec![
                Operation::SetFamilyParent {
                    family: fixture.document.tree().family_of(id(3)).unwrap(),
                    slot: ParentSlot::Second,
                    old: Some(id(7)),
                    new: None,
                },
                Operation::RemovePerson(rose),
            ],
        ))
        .unwrap();
    fixture.page.refresh(&fixture.document, &fixture.localizer);
    assert_eq!(fixture.page.persons(), (Some(id(1)), None));
    assert_eq!(fixture.page.second_search.query, "");
    assert!(fixture.page.kinship.is_none());
    assert!(fixture.shows("Choose two persons of the tree to see how they are related."));
}

#[test]
fn texts_follow_the_language() {
    let mut fixture = Fixture::new();
    fixture.compare(1, 8);
    fixture.localizer = Localizer::new(Language::French);
    fixture
        .page
        .language_changed(fixture.document.tree(), &fixture.localizer);
    assert!(fixture.shows("Gaspard Valbrume est l’arrière-grand-père d’Aube Valbrume."));
}

#[test]
fn the_persons_and_the_chain_are_centred_under_the_title() {
    let mut fixture = Fixture::new();
    fixture.compare(2, 3);
    // Wider than the page's content, which stays centred.
    let size = iced::Size::new(1400.0, 900.0);
    let mut ui = simulator::Simulator::with_size(
        iced::Settings::default(),
        size,
        view(&fixture.page, fixture.document.tree(), &fixture.localizer),
    );
    let middle = size.width / 2.0;
    let title = ui.find("Relationship calculator").unwrap().bounds();
    assert_eq!(title.x, 32.0);
    let first = ui.find(selector::id(view::FIRST_INPUT)).unwrap().bounds();
    let second = ui.find(selector::id(view::SECOND_INPUT)).unwrap().bounds();
    assert!(((first.x + second.x + second.width) / 2.0 - middle).abs() < 1.0);
    let diagram = ui.find(selector::id(view::DIAGRAM)).unwrap().bounds();
    assert!(diagram.width < 800.0);
    assert!((diagram.center_x() - middle).abs() < 1.0);
    drop(ui);

    // Wider than the result, it starts at its left and scrolls.
    let narrow = iced::Size::new(diagram.width, 900.0);
    let mut ui = simulator::Simulator::with_size(
        iced::Settings::default(),
        narrow,
        view(&fixture.page, fixture.document.tree(), &fixture.localizer),
    );
    let scrolled = ui.find(selector::id(view::DIAGRAM)).unwrap().bounds();
    assert_eq!(scrolled.width, diagram.width);
    assert!(scrolled.x > 32.0 && scrolled.x < 60.0, "{scrolled:?}");
}
