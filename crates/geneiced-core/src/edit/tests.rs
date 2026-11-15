use super::*;
use crate::document::{Applied, Document};
use crate::history::History;
use crate::relationship::ParentSlot;

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// Root 1 (female) with father 2 (male).
fn document() -> Document {
    let mut tree = FamilyTree::new(
        "Test",
        Person {
            sex: Sex::Female,
            ..Person::new(id(0))
        },
    );
    let father = tree.new_person_id();
    tree.apply_all(&[
        Operation::InsertPerson(Person {
            sex: Sex::Male,
            ..Person::new(father)
        }),
        Operation::SetParent {
            child: id(1),
            slot: ParentSlot::First,
            old: None,
            new: Some(father),
        },
    ])
    .unwrap();
    Document::new(tree, History::DEFAULT_CAPACITY)
}

fn edit(document: &mut Document, person: i64, change: Change) -> Option<Applied> {
    document
        .edit(id(person), change)
        .unwrap()
        .map(|(applied, _)| applied)
}

#[test]
fn name_fields_are_parsed_and_normalised() {
    let mut document = document();
    let applied = edit(
        &mut document,
        1,
        Change::FirstNames("  Aube   Line ".into()),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::EditPerson);
    edit(
        &mut document,
        1,
        Change::Nicknames("La Petite, , Lili ".into()),
    );
    edit(&mut document, 1, Change::MarriedName("  ".into()));
    let person = document.tree().person(id(1)).unwrap();
    assert_eq!(person.first_names, ["Aube", "Line"]);
    assert_eq!(person.nicknames, ["La Petite", "Lili"]);
    assert_eq!(person.married_name, None);
    // Typing the same value again changes nothing.
    assert!(edit(&mut document, 1, Change::FirstNames("Aube Line".into())).is_none());
    assert_eq!(
        document.history().next_undo().map(|c| c.kind),
        Some(CommandKind::EditPerson)
    );
}

#[test]
fn a_birth_is_created_by_its_first_value_and_removed_when_emptied() {
    let mut document = document();
    let applied = edit(
        &mut document,
        1,
        Change::Date(EventRef::Birth, date("1850-03-02")),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::AddEvent);
    let birth = document
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap()
        .clone();
    assert_eq!(birth.date, date("1850-03-02"));

    let applied = edit(
        &mut document,
        1,
        Change::Source(EventRef::Birth, " parish register ".into()),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::EditEvent);
    edit(
        &mut document,
        1,
        Change::Date(EventRef::Birth, Date::Unknown),
    );
    assert!(
        document
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .is_some()
    );
    let applied = edit(
        &mut document,
        1,
        Change::Source(EventRef::Birth, String::new()),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::DeleteEvent);
    assert!(
        document
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .is_none()
    );
    // Clearing a missing birth does nothing.
    assert!(
        edit(
            &mut document,
            1,
            Change::Date(EventRef::Death, Date::Unknown)
        )
        .is_none()
    );
}

#[test]
fn places_are_reused_and_removed_once_unused() {
    let mut document = document();
    edit(
        &mut document,
        1,
        Change::Place(EventRef::Birth, PlaceInput::New("Lyon".into())),
    );
    let lyon = document.tree().places().next().unwrap().clone();
    // A "new" place with the same name reuses the record.
    edit(
        &mut document,
        2,
        Change::Place(EventRef::Birth, PlaceInput::New(" lyön ".into())),
    );
    assert_eq!(document.tree().places().count(), 1);
    assert_eq!(
        document
            .tree()
            .unique_event(id(2), EventKind::Birth)
            .unwrap()
            .place,
        Some(EventPlace::Record(lyon.id))
    );

    edit(
        &mut document,
        1,
        Change::Place(EventRef::Birth, PlaceInput::FreeText("at sea".into())),
    );
    assert_eq!(document.tree().places().count(), 1, "still used by 2");
    edit(
        &mut document,
        2,
        Change::Place(EventRef::Birth, PlaceInput::None),
    );
    assert_eq!(document.tree().places().count(), 0);
    // Undo brings the place back with the event.
    document.undo().unwrap();
    assert_eq!(document.tree().place(lyon.id), Some(&lyon));
}

#[test]
fn places_can_be_renamed_for_every_event() {
    let mut document = document();
    edit(
        &mut document,
        1,
        Change::Place(EventRef::Birth, PlaceInput::New("Lyonn".into())),
    );
    let place = document.tree().places().next().unwrap().id;
    let applied = edit(&mut document, 1, Change::RenamePlace(place, "Lyon".into())).unwrap();
    assert_eq!(applied.kind, CommandKind::EditPlace);
    assert_eq!(document.tree().place(place).unwrap().name, "Lyon");
    assert!(edit(&mut document, 1, Change::RenamePlace(place, " ".into())).is_none());
}

#[test]
fn custom_events_are_added_typed_and_removed() {
    let mut document = document();
    let (applied, effect) = document
        .edit(
            id(2),
            Change::AddEvent(KindInput::NewCustom("Military service".into())),
        )
        .unwrap()
        .unwrap();
    assert_eq!(applied.kind, CommandKind::AddEvent);
    let event = effect.added_event.unwrap();
    let event_type = document.tree().event_types().next().unwrap().clone();
    assert_eq!(event_type.name, "Military service");

    // The same name reuses the type.
    document
        .edit(
            id(1),
            Change::AddEvent(KindInput::NewCustom("military SERVICE".into())),
        )
        .unwrap();
    assert_eq!(document.tree().event_types().count(), 1);

    edit(
        &mut document,
        2,
        Change::Kind(event, KindInput::Existing(EventKind::Marriage)),
    );
    assert_eq!(
        document.tree().event(event).unwrap().kind,
        EventKind::Marriage
    );
    assert_eq!(document.tree().event_types().count(), 1, "still used by 1");

    let applied = edit(
        &mut document,
        2,
        Change::RemoveEvent(EventRef::Event(event)),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::DeleteEvent);
    assert!(document.tree().event(event).is_none());
    assert_eq!(
        document
            .edit(id(2), Change::AddEvent(KindInput::NewCustom("  ".into())))
            .err(),
        Some(EditError::EmptyTypeName)
    );
}

#[test]
fn unique_events_cannot_be_doubled() {
    let mut document = document();
    edit(
        &mut document,
        1,
        Change::Date(EventRef::Birth, date("1850")),
    );
    assert_eq!(
        document
            .edit(
                id(1),
                Change::AddEvent(KindInput::Existing(EventKind::Birth))
            )
            .err(),
        Some(EditError::UniqueEvent(EventKind::Birth))
    );
    let (_, effect) = document
        .edit(
            id(1),
            Change::AddEvent(KindInput::Existing(EventKind::Baptism)),
        )
        .unwrap()
        .unwrap();
    let baptism = effect.added_event.unwrap();
    assert_eq!(
        document
            .edit(
                id(1),
                Change::Kind(baptism, KindInput::Existing(EventKind::Birth))
            )
            .err(),
        Some(EditError::UniqueEvent(EventKind::Birth))
    );
}

#[test]
fn shared_events_have_a_partner() {
    let mut document = document();
    let (_, effect) = document
        .edit(
            id(2),
            Change::AddEvent(KindInput::Existing(EventKind::Marriage)),
        )
        .unwrap()
        .unwrap();
    let marriage = effect.added_event.unwrap();
    edit(&mut document, 2, Change::Partner(marriage, Some(id(1))));
    assert_eq!(
        document.tree().event(marriage).unwrap().participants,
        Participants::Couple(id(2), id(1))
    );
    // Editing it from the partner's card updates it for both.
    edit(
        &mut document,
        1,
        Change::Description(EventRef::Event(marriage), "In Lyon".into()),
    );
    assert_eq!(document.tree().events_of(id(2))[0].description, "In Lyon");
    edit(
        &mut document,
        1,
        Change::Kind(marriage, KindInput::Existing(EventKind::Baptism)),
    );
    assert_eq!(
        document.tree().event(marriage).unwrap().participants,
        Participants::Single(id(1))
    );
    assert_eq!(
        document
            .edit(id(1), Change::Partner(marriage, Some(id(2))))
            .err(),
        Some(EditError::PartnerNotAllowed)
    );
}

#[test]
fn a_sex_change_moves_the_parent_to_the_matching_free_slot() {
    let mut document = document();
    let applied = edit(&mut document, 2, Change::Sex(Sex::Female)).unwrap();
    assert_eq!(applied.kind, CommandKind::EditPerson);
    let parents = document.tree().parents(id(1));
    assert_eq!((parents.first, parents.second), (None, Some(id(2))));
    document.undo().unwrap();
    let parents = document.tree().parents(id(1));
    assert_eq!((parents.first, parents.second), (Some(id(2)), None));
}

#[test]
fn the_draft_of_a_new_parent_is_saved_as_one_command() {
    let mut document = document();
    let sex = suggested_parent_sex(document.tree(), id(1));
    assert_eq!(sex, Sex::Female);
    let new = document.new_person_id();
    let mut draft = PersonDraft::new(new, sex);
    let changes = [
        Change::FirstNames("Ilda".into()),
        Change::LastName("Corbel".into()),
        Change::Date(EventRef::Birth, date("1830")),
        Change::Place(EventRef::Birth, PlaceInput::New("Nantes".into())),
        Change::Place(EventRef::Birth, PlaceInput::New("Rennes".into())),
        Change::AddEvent(KindInput::Existing(EventKind::Marriage)),
    ];
    let mut marriage = None;
    for change in changes {
        let effect = document
            .with_ids(|tree, ids| draft.apply(tree, ids, change))
            .unwrap();
        marriage = marriage.or(effect.added_event);
    }
    let marriage = marriage.unwrap();
    document
        .with_ids(|tree, ids| draft.apply(tree, ids, Change::Partner(marriage, Some(id(2)))))
        .unwrap();
    // A failed change leaves the draft untouched.
    let before = draft.clone();
    assert!(
        document
            .with_ids(|tree, ids| draft.apply(tree, ids, Change::Partner(marriage, Some(id(99)))))
            .is_err()
    );
    assert_eq!(draft, before);
    assert_eq!(draft.new_places().count(), 1, "Nantes is no longer used");
    assert!(document.tree().person(new).is_none());

    let command = plan_add_parent(document.tree(), id(1), &draft).unwrap();
    assert_eq!(command.kind, CommandKind::AddParent);
    document.execute(command).unwrap();
    let tree = document.tree();
    assert_eq!(tree.parents(id(1)).second, Some(new));
    assert_eq!(tree.person(new).unwrap().last_name, "Corbel");
    assert_eq!(
        tree.places().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Rennes"]
    );
    assert_eq!(tree.events_of(id(2)).len(), 1);
    assert_eq!(tree.events_of(new).len(), 2);

    document.undo().unwrap();
    assert!(document.tree().person(new).is_none());
    assert_eq!(document.tree().places().count(), 0);
    assert_eq!(document.tree().events().count(), 0);
}

#[test]
fn a_third_parent_is_refused() {
    let mut document = document();
    let mother = document.new_person_id();
    let draft = PersonDraft::new(mother, Sex::Male);
    // Two fathers are allowed: the second takes the free slot.
    let command = plan_add_parent(document.tree(), id(1), &draft).unwrap();
    document.execute(command).unwrap();
    assert_eq!(document.tree().parents(id(1)).second, Some(mother));
    let another = PersonDraft::new(document.new_person_id(), Sex::Female);
    assert_eq!(
        plan_add_parent(document.tree(), id(1), &another).err(),
        Some(EditError::BothParentsKnown)
    );
}

#[test]
fn an_existing_person_can_become_a_parent_again() {
    let mut document = document();
    let grandmother = document.new_person_id();
    let draft = PersonDraft::new(grandmother, Sex::Female);
    document
        .execute(plan_add_parent(document.tree(), id(2), &draft).unwrap())
        .unwrap();
    // The grandmother becomes the mother of the root too (pedigree collapse).
    let command = plan_link_parent(document.tree(), id(1), grandmother).unwrap();
    assert_eq!(command.kind, CommandKind::AddParent);
    document.execute(command).unwrap();
    assert_eq!(document.tree().parents(id(1)).second, Some(grandmother));

    assert_eq!(
        plan_link_parent(document.tree(), id(2), id(1)).err(),
        Some(EditError::Cycle)
    );
    assert_eq!(
        plan_link_parent(document.tree(), id(1), id(2)).err(),
        Some(EditError::AlreadyParent)
    );
    assert_eq!(
        plan_link_parent(document.tree(), grandmother, grandmother).err(),
        Some(EditError::Cycle)
    );
}
