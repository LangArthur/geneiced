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
    tree.apply(&Operation::InsertPerson(Person {
        sex: Sex::Male,
        ..Person::new(father)
    }))
    .unwrap();
    tree.link_parent(id(1), ParentSlot::First, father).unwrap();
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
        Change::FirstNames("  Aube ,  Marie Line , ".into()),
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
    assert_eq!(person.first_names, ["Aube", "Marie Line"]);
    assert_eq!(person.nicknames, ["La Petite", "Lili"]);
    assert_eq!(person.married_name, None);
    // Typing the same value again changes nothing.
    assert!(
        edit(
            &mut document,
            1,
            Change::FirstNames("Aube, Marie Line".into())
        )
        .is_none()
    );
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
        Participants::couple(id(2), id(1))
    );
    // Editing it from the partner's card updates it for both.
    edit(
        &mut document,
        1,
        Change::Description(EventRef::Event(marriage), "In Lyon".into()),
    );
    assert_eq!(document.tree().events_of(id(2))[0].description, "In Lyon");
    // A baptism can be shared: both partners stay linked to it, but it has
    // no partner.
    edit(
        &mut document,
        1,
        Change::Kind(marriage, KindInput::Existing(EventKind::Baptism)),
    );
    assert_eq!(
        document.tree().event(marriage).unwrap().participants,
        Participants::couple(id(2), id(1))
    );
    for partner in [Some(id(2)), None] {
        assert_eq!(
            document
                .edit(id(1), Change::Partner(marriage, partner))
                .err(),
            Some(EditError::PartnerNotAllowed)
        );
    }
    // A death is about one person: the partner becomes an other person.
    edit(
        &mut document,
        1,
        Change::Kind(marriage, KindInput::Existing(EventKind::Death)),
    );
    let death = document.tree().event(marriage).unwrap();
    assert_eq!(death.participants, Participants::single(id(1)));
    assert_eq!(death.associates, [id(2)]);
}

/// Adds a marriage to `person` from their card, returning it.
fn add_marriage(document: &mut Document, person: i64) -> Event {
    let (_, effect) = document
        .edit(
            id(person),
            Change::AddEvent(KindInput::Existing(EventKind::Marriage)),
        )
        .unwrap()
        .unwrap();
    document
        .tree()
        .event(effect.added_event.unwrap())
        .unwrap()
        .clone()
}

#[test]
fn copies_of_an_event_merge_into_the_one_chosen() {
    let mut document = document();
    let first = add_marriage(&mut document, 1);
    let second = add_marriage(&mut document, 1);
    let third = add_marriage(&mut document, 1);
    let changes = [
        (
            first.id,
            Change::Description(EventRef::Event(first.id), "Witnesses".into()),
        ),
        (
            second.id,
            Change::Source(EventRef::Event(second.id), "Register 12".into()),
        ),
        (
            second.id,
            Change::Ceremony(second.id, Some(Ceremony::Civil)),
        ),
    ];
    for (_, change) in changes {
        edit(&mut document, 1, change);
    }
    for event in [first.id, second.id, third.id] {
        edit(
            &mut document,
            1,
            Change::Date(EventRef::Event(event), date("1875-06-30")),
        );
    }

    let applied = edit(&mut document, 1, Change::MergeDuplicates(second.id)).unwrap();
    assert_eq!(applied.kind, CommandKind::MergeEvents);
    let tree = document.tree();
    assert!(tree.event(first.id).is_none() && tree.event(third.id).is_none());
    let kept = tree.event(second.id).unwrap();
    assert_eq!(kept.source, "Register 12");
    assert_eq!(kept.description, "Witnesses");
    assert_eq!(kept.ceremony, Some(Ceremony::Civil));
    assert_eq!(kept.date, date("1875-06-30"));
    // Nothing left to merge.
    assert!(edit(&mut document, 1, Change::MergeDuplicates(second.id)).is_none());

    document.undo().unwrap().unwrap();
    let tree = document.tree();
    assert!(tree.event(first.id).is_some() && tree.event(third.id).is_some());
    assert_eq!(tree.event(second.id).unwrap().description, "");
}

#[test]
fn a_new_person_joins_an_event_as_one_command() {
    let mut document = document();
    let draft = |document: &mut Document, name: &str| {
        let mut draft = PersonDraft::new(document.new_person_id(), Sex::Male);
        draft.set_last_name(name.into());
        draft
    };
    // The birth does not exist yet: it is created with its witness.
    let witness = draft(&mut document, "Ardal");
    let command = document
        .with_ids(|tree, ids| plan_add_associate(tree, ids, id(1), EventRef::Birth, &witness))
        .unwrap();
    assert_eq!(command.kind, CommandKind::AddOutsidePerson);
    document.execute(command).unwrap();
    let added = witness.record().person.id;
    let birth = document
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap();
    assert_eq!(birth.associates, [added]);
    assert_eq!(document.tree().person(added).unwrap().last_name, "Ardal");

    // An existing event keeps its other persons.
    let second = draft(&mut document, "Corbel");
    let command = document
        .with_ids(|tree, ids| plan_add_associate(tree, ids, id(1), EventRef::Birth, &second))
        .unwrap();
    document.execute(command).unwrap();
    let birth = document
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap();
    assert_eq!(birth.associates, [added, second.record().person.id]);

    // Undo removes the person with the link.
    document.undo().unwrap().unwrap();
    assert!(document.tree().person(second.record().person.id).is_none());
    let birth = document
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap();
    assert_eq!(birth.associates, [added]);
}

/// The document with a mother 3 (female) for the root person 1.
fn document_with_mother() -> Document {
    let mut document = document();
    let draft = PersonDraft::new(document.new_person_id(), Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
    document.execute(command).unwrap();
    document
}

#[test]
fn a_new_marriage_is_shared_with_the_latest_partner() {
    let mut document = document_with_mother();
    // The root person has no partner: she marries nobody yet.
    assert_eq!(
        add_marriage(&mut document, 1).participants,
        Participants::single(id(1))
    );
    let civil = add_marriage(&mut document, 2);
    assert_eq!(civil.participants, Participants::couple(id(2), id(3)));
    assert_eq!(document.tree().events_of(id(3)), [&civil]);
    // A second ceremony of the same couple, from the other partner's card.
    let religious = add_marriage(&mut document, 3);
    assert_eq!(religious.participants, Participants::couple(id(3), id(2)));
    assert_eq!(document.tree().events_of(id(2)).len(), 2);

    // A later spouse becomes the latest partner.
    let spouse = document.new_person_id();
    let command =
        plan_add_outside_person(document.tree(), &PersonDraft::new(spouse, Sex::Female)).unwrap();
    document.execute(command).unwrap();
    let third = add_marriage(&mut document, 2);
    edit(&mut document, 2, Change::Partner(third.id, Some(spouse)));
    edit(
        &mut document,
        2,
        Change::Date(EventRef::Event(third.id), date("1880")),
    );
    assert_eq!(document.tree().partners_by_recency(id(2))[0], spouse);
    assert_eq!(
        add_marriage(&mut document, 2).participants,
        Participants::couple(id(2), spouse)
    );
    // Undoing the addition removes the marriage for both.
    document.undo().unwrap();
    assert_eq!(document.tree().events_of(spouse).len(), 1);
}

#[test]
fn an_event_becoming_a_marriage_is_shared_with_the_latest_partner() {
    let mut document = document_with_mother();
    let (_, effect) = document
        .edit(
            id(2),
            Change::AddEvent(KindInput::NewCustom("Engagement".into())),
        )
        .unwrap()
        .unwrap();
    let event = effect.added_event.unwrap();
    edit(
        &mut document,
        2,
        Change::AddAssociate(EventRef::Event(event), id(3)),
    );
    edit(
        &mut document,
        2,
        Change::Kind(event, KindInput::Existing(EventKind::Marriage)),
    );
    let marriage = document.tree().event(event).unwrap();
    assert_eq!(marriage.participants, Participants::couple(id(2), id(3)));
    assert!(marriage.associates.is_empty());
    assert!(document.tree().event_types().next().is_none());

    // A marriage left alone stays alone when its type is chosen again.
    edit(&mut document, 2, Change::Partner(event, None));
    assert!(
        edit(
            &mut document,
            2,
            Change::Kind(event, KindInput::Existing(EventKind::Marriage)),
        )
        .is_none()
    );
}

#[test]
fn marriages_can_be_civil_or_religious() {
    let mut document = document_with_mother();
    let marriage = add_marriage(&mut document, 2).id;
    let applied = edit(
        &mut document,
        3,
        Change::Ceremony(marriage, Some(Ceremony::Religious)),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::EditEvent);
    assert_eq!(
        document.tree().event(marriage).unwrap().ceremony,
        Some(Ceremony::Religious)
    );
    // Another type has no ceremony.
    edit(
        &mut document,
        2,
        Change::Kind(marriage, KindInput::Existing(EventKind::Baptism)),
    );
    assert_eq!(document.tree().event(marriage).unwrap().ceremony, None);
    assert_eq!(
        document
            .edit(id(2), Change::Ceremony(marriage, Some(Ceremony::Civil)))
            .err(),
        Some(EditError::Model(ModelError::CeremonyNotAllowed(marriage)))
    );
    document.undo().unwrap();
    assert_eq!(
        document.tree().event(marriage).unwrap().ceremony,
        Some(Ceremony::Religious)
    );
}

/// Adds a marriage to a draft, returning its persons.
fn add_draft_marriage(document: &mut Document, draft: &mut PersonDraft) -> Participants {
    let effect = document
        .with_ids(|tree, ids| {
            draft.apply(
                tree,
                ids,
                Change::AddEvent(KindInput::Existing(EventKind::Marriage)),
            )
        })
        .unwrap();
    let id = effect.added_event.unwrap();
    draft
        .record()
        .events
        .iter()
        .find(|event| event.id == id)
        .unwrap()
        .participants
        .clone()
}

#[test]
fn a_marriage_of_a_draft_is_shared_with_its_partners() {
    let mut document = document_with_mother();
    let new = document.new_person_id();
    let mut alone = PersonDraft::new(new, Sex::Male);
    assert_eq!(
        add_draft_marriage(&mut document, &mut alone),
        Participants::single(new)
    );
    // Partners that do not exist, or the person themselves, are skipped.
    let mut partnered =
        PersonDraft::new(new, Sex::Male).with_partners(vec![new, id(99), id(3), id(2)]);
    assert_eq!(partnered.partners(), [new, id(99), id(3), id(2)]);
    assert_eq!(
        add_draft_marriage(&mut document, &mut partnered),
        Participants::couple(new, id(3))
    );
}

#[test]
fn a_new_spouse_is_saved_with_the_marriage() {
    let mut document = document();
    let marriage = add_marriage(&mut document, 1);
    let spouse = document.new_person_id();
    let mut draft = PersonDraft::new(spouse, Sex::Male).with_partners(vec![id(1)]);
    document
        .with_ids(|tree, ids| draft.apply(tree, ids, Change::LastName("Corbel".into())))
        .unwrap();
    let command = plan_add_spouse(document.tree(), id(1), marriage.id, &draft).unwrap();
    assert_eq!(command.kind, CommandKind::AddSpouse);
    document.execute(command).unwrap();
    let tree = document.tree();
    assert_eq!(tree.person(spouse).unwrap().last_name, "Corbel");
    assert_eq!(
        tree.event(marriage.id).unwrap().participants,
        Participants::couple(id(1), spouse)
    );
    assert_eq!(tree.partners(id(1)), [spouse]);
    // Linked by the marriage only, the spouse is an outside person.
    assert!(!crate::Membership::new(tree).in_tree(spouse));
    document.undo().unwrap();
    assert!(document.tree().person(spouse).is_none());
    assert_eq!(document.tree().event(marriage.id), Some(&marriage));

    // Only a marriage of the person gets a spouse.
    let (_, effect) = document
        .edit(
            id(1),
            Change::AddEvent(KindInput::Existing(EventKind::Baptism)),
        )
        .unwrap()
        .unwrap();
    for (person, event) in [(1, effect.added_event.unwrap()), (2, marriage.id)] {
        assert_eq!(
            plan_add_spouse(document.tree(), id(person), event, &draft).err(),
            Some(EditError::PartnerNotAllowed)
        );
    }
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
    // Without a parent, or with a mother or a parent of unknown sex: a father.
    assert_eq!(suggested_parent_sex(document.tree(), id(2)), Sex::Male);
    edit(&mut document, 2, Change::Sex(Sex::Unknown));
    assert_eq!(suggested_parent_sex(document.tree(), id(1)), Sex::Male);
    edit(&mut document, 2, Change::Sex(Sex::Female));
    assert_eq!(suggested_parent_sex(document.tree(), id(1)), Sex::Male);
    edit(&mut document, 2, Change::Sex(Sex::Male));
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

    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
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
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
    document.execute(command).unwrap();
    assert_eq!(document.tree().parents(id(1)).second, Some(mother));
    let another = PersonDraft::new(document.new_person_id(), Sex::Female);
    assert_eq!(
        document
            .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &another))
            .err(),
        Some(EditError::BothParentsKnown)
    );
}

#[test]
fn an_existing_person_can_become_a_parent_again() {
    let mut document = document();
    let grandmother = document.new_person_id();
    let draft = PersonDraft::new(grandmother, Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(2), &draft))
        .unwrap();
    document.execute(command).unwrap();
    // The grandmother becomes the mother of the root too (pedigree collapse).
    let command = document
        .with_ids(|tree, ids| plan_link_parent(tree, ids, id(1), grandmother))
        .unwrap();
    assert_eq!(command.kind, CommandKind::AddParent);
    document.execute(command).unwrap();
    assert_eq!(document.tree().parents(id(1)).second, Some(grandmother));

    assert_eq!(
        document
            .with_ids(|tree, ids| plan_link_parent(tree, ids, id(2), id(1)))
            .err(),
        Some(EditError::Cycle)
    );
    assert_eq!(
        document
            .with_ids(|tree, ids| plan_link_parent(tree, ids, id(1), id(2)))
            .err(),
        Some(EditError::AlreadyParent)
    );
    assert_eq!(
        document
            .with_ids(|tree, ids| plan_link_parent(tree, ids, grandmother, grandmother))
            .err(),
        Some(EditError::Cycle)
    );
}

#[test]
fn a_recorded_death_unticks_alive() {
    let death = |text: &str| Change::Date(EventRef::Death, text.parse().unwrap());
    let alive = |document: &Document| document.tree().person(id(1)).unwrap().alive;
    let mut document = document();
    assert!(!alive(&document));
    let applied = edit(&mut document, 1, Change::Alive(true)).unwrap();
    assert_eq!(applied.kind, CommandKind::EditPerson);
    assert!(alive(&document));
    // No death is recorded by an unknown date.
    assert!(edit(&mut document, 1, death("")).is_none());
    assert!(alive(&document));

    // One action, undone as one.
    edit(&mut document, 1, death("2001")).unwrap();
    assert!(!alive(&document));
    assert!(edit(&mut document, 1, Change::Alive(true)).is_none());
    document.undo().unwrap();
    assert!(alive(&document));
    assert!(
        document
            .tree()
            .unique_event(id(1), EventKind::Death)
            .is_none()
    );

    // Any information about the death records it.
    let source = Change::Source(EventRef::Death, "Civil register".into());
    edit(&mut document, 1, source).unwrap();
    assert!(!alive(&document));

    // Without its death, the person is not marked as alive again.
    edit(&mut document, 1, Change::RemoveEvent(EventRef::Death)).unwrap();
    assert!(!alive(&document));
}

#[test]
fn the_noble_status_carries_a_title() {
    let mut document = document();
    edit(&mut document, 1, Change::Noble(true)).unwrap();
    let person = document.tree().person(id(1)).unwrap();
    assert!(person.is_noble());
    assert_eq!(person.title(), None);

    let applied = edit(&mut document, 1, Change::Title(" Comtesse ".into())).unwrap();
    assert_eq!(applied.kind, CommandKind::EditPerson);
    assert_eq!(
        document.tree().person(id(1)).unwrap().title(),
        Some("Comtesse")
    );
    // Ticking again keeps the title.
    assert!(edit(&mut document, 1, Change::Noble(true)).is_none());

    // Leaving the nobility clears the title; undo restores it.
    edit(&mut document, 1, Change::Noble(false)).unwrap();
    assert_eq!(document.tree().person(id(1)).unwrap().noble_title, None);
    document.undo().unwrap();
    assert_eq!(
        document.tree().person(id(1)).unwrap().title(),
        Some("Comtesse")
    );
}

/// Adds a woman (the returned person) as the second parent of the root.
fn add_mother(document: &mut Document) -> PersonId {
    let mother = document.new_person_id();
    let draft = PersonDraft::new(mother, Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
    document.execute(command).unwrap();
    mother
}

#[test]
fn swapping_the_sexes_of_a_couple_keeps_the_man_on_the_left() {
    let mut document = document();
    let mother = add_mother(&mut document);
    let slots = |document: &Document| {
        let parents = document.tree().parents(id(1));
        (parents.first, parents.second)
    };
    assert_eq!(slots(&document), (Some(id(2)), Some(mother)));

    // Two women: their order is kept.
    edit(&mut document, 2, Change::Sex(Sex::Female)).unwrap();
    assert_eq!(slots(&document), (Some(id(2)), Some(mother)));
    // The second becomes a man: he moves to the left, in the same action.
    edit(&mut document, mother.raw(), Change::Sex(Sex::Male)).unwrap();
    assert_eq!(slots(&document), (Some(mother), Some(id(2))));
    document.undo().unwrap();
    assert_eq!(slots(&document), (Some(id(2)), Some(mother)));
    assert_eq!(
        document.tree().person(mother).unwrap().sex,
        Sex::Female,
        "the sex change and the swap are one action"
    );
}

#[test]
fn a_man_added_beside_a_woman_on_the_left_takes_her_slot() {
    let mut document = document();
    let mother = add_mother(&mut document);
    // The father leaves and the mother is alone on the left, as an older
    // version could leave her.
    let family = document.tree().family_of(id(1)).unwrap();
    document
        .execute(Command::new(
            CommandKind::EditPerson,
            vec![
                Operation::SetFamilyParent {
                    family,
                    slot: ParentSlot::First,
                    old: Some(id(2)),
                    new: None,
                },
                Operation::SetFamilyParent {
                    family,
                    slot: ParentSlot::Second,
                    old: Some(mother),
                    new: None,
                },
                Operation::SetFamilyParent {
                    family,
                    slot: ParentSlot::First,
                    old: None,
                    new: Some(mother),
                },
            ],
        ))
        .unwrap();

    let father = document.new_person_id();
    let draft = PersonDraft::new(father, Sex::Male);
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
    document.execute(command).unwrap();
    let parents = document.tree().parents(id(1));
    assert_eq!(
        (parents.first, parents.second),
        (Some(father), Some(mother))
    );

    // The same when an existing man becomes the parent.
    document.undo().unwrap();
    let command = document
        .with_ids(|tree, ids| plan_link_parent(tree, ids, id(1), id(2)))
        .unwrap();
    document.execute(command).unwrap();
    let parents = document.tree().parents(id(1));
    assert_eq!((parents.first, parents.second), (Some(id(2)), Some(mother)));
}

#[test]
fn the_life_lists_events_between_the_birth_and_the_death() {
    let owner = id(1);
    let dated = |raw: i64, kind: EventKind, text: &str| Event {
        date: if text.is_empty() {
            Date::Unknown
        } else {
            date(text)
        },
        ..Event::new(EventId::from_raw(raw), kind, Participants::single(owner))
    };
    let custom = EventKind::Custom(EventTypeId::from_raw(1));
    let burial = dated(1, custom, "1901-03-16");
    let undated = dated(2, EventKind::Marriage, "");
    let marriage = dated(3, EventKind::Marriage, "1872");
    let death = dated(4, EventKind::Death, "1901-03-14");
    let baptism = dated(5, EventKind::Baptism, "1850");
    let birth = dated(6, EventKind::Birth, "1850");
    let record = PersonRecord {
        person: Person::new(owner),
        // In the order they were added, as in the add-parent form.
        events: vec![
            burial.clone(),
            undated.clone(),
            marriage.clone(),
            death,
            baptism.clone(),
            birth,
        ],
    };
    assert_eq!(
        record.life(),
        [
            LifeEntry::Birth,
            LifeEntry::Event(&baptism),
            LifeEntry::Event(&marriage),
            LifeEntry::Event(&undated),
            LifeEntry::Death,
            LifeEntry::Event(&burial),
        ]
    );

    // Without a death date, every event comes before the death.
    let record = PersonRecord {
        person: Person::new(owner),
        events: vec![burial.clone(), undated.clone()],
    };
    assert_eq!(
        record.life(),
        [
            LifeEntry::Birth,
            LifeEntry::Event(&burial),
            LifeEntry::Event(&undated),
            LifeEntry::Death,
        ]
    );
}

#[test]
fn a_new_child_of_a_couple_joins_their_family() {
    let mut document = document();
    let mother = add_mother(&mut document);
    let family = document.tree().family_of(id(1)).unwrap();
    let child = document.new_person_id();
    let draft = PersonDraft::new(child, Sex::Male);
    let command = document
        .with_ids(|tree, ids| plan_add_child(tree, ids, mother, Some(id(2)), &draft))
        .unwrap();
    assert_eq!(command.kind, CommandKind::AddChild);
    document.execute(command).unwrap();
    let tree = document.tree();
    assert_eq!(tree.family_of(child), Some(family));
    assert_eq!(tree.siblings(id(1)).len(), 1);
    assert!(tree.siblings(id(1))[0].full);
    document.undo().unwrap();
    assert!(document.tree().person(child).is_none());
}

#[test]
fn a_child_with_an_unknown_other_parent_gets_a_family_of_their_own() {
    let mut document = document();
    add_mother(&mut document);
    let families = document.tree().family_count();
    let first = document.new_person_id();
    let draft = PersonDraft::new(first, Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_child(tree, ids, id(2), None, &draft))
        .unwrap();
    document.execute(command).unwrap();
    let tree = document.tree();
    assert_eq!(tree.family_count(), families + 1);
    let new_family = tree.family_of(first).unwrap();
    assert_eq!(tree.family(new_family).unwrap().parents.first, Some(id(2)));
    assert_eq!(tree.family(new_family).unwrap().parents.second, None);
    // A half-sibling of the root person.
    assert_eq!(
        tree.siblings(id(1)),
        [crate::tree::Sibling {
            person: first,
            full: false
        }]
    );
    // A second child with an unknown other parent joins the same family.
    let second = document.new_person_id();
    let draft = PersonDraft::new(second, Sex::Female);
    let command = document
        .with_ids(|tree, ids| plan_add_child(tree, ids, id(2), None, &draft))
        .unwrap();
    document.execute(command).unwrap();
    assert_eq!(document.tree().family_of(second), Some(new_family));
    assert_eq!(
        document
            .with_ids(|tree, ids| plan_add_child(tree, ids, id(2), Some(id(2)), &draft))
            .err(),
        Some(EditError::SameParent)
    );
}

#[test]
fn a_new_parent_is_the_parent_of_every_full_sibling() {
    let mut document = document();
    let sibling = document.new_person_id();
    let draft = PersonDraft::new(sibling, Sex::Unknown);
    let command = document
        .with_ids(|tree, ids| plan_add_child(tree, ids, id(2), None, &draft))
        .unwrap();
    document.execute(command).unwrap();
    // The root person and the sibling are both children of 2 alone: one
    // family.
    assert_eq!(
        document.tree().family_of(sibling),
        document.tree().family_of(id(1))
    );
    let mother = add_mother(&mut document);
    assert_eq!(document.tree().parents(sibling).second, Some(mother));
}

#[test]
fn existing_persons_become_children() {
    let mut document = document();
    let mother = add_mother(&mut document);
    // An outside person, linked as a child of the couple.
    let outside = document.new_person_id();
    let draft = PersonDraft::new(outside, Sex::Male);
    let command = plan_add_outside_person(document.tree(), &draft).unwrap();
    assert_eq!(command.kind, CommandKind::AddOutsidePerson);
    document.execute(command).unwrap();
    assert!(!crate::membership::Membership::new(document.tree()).in_tree(outside));
    let command = document
        .with_ids(|tree, ids| plan_link_child(tree, ids, id(2), Some(mother), outside))
        .unwrap();
    document.execute(command).unwrap();
    assert_eq!(
        document.tree().family_of(outside),
        document.tree().family_of(id(1))
    );
    assert!(crate::membership::Membership::new(document.tree()).in_tree(outside));
    assert_eq!(
        document
            .with_ids(|tree, ids| plan_link_child(tree, ids, id(2), None, outside))
            .err(),
        Some(EditError::AlreadyParent)
    );
    // An ancestor cannot become a child of their descendant.
    assert_eq!(
        document
            .with_ids(|tree, ids| plan_link_child(tree, ids, id(1), None, id(2)))
            .err(),
        Some(EditError::Cycle)
    );
}

#[test]
fn a_child_with_one_parent_gets_the_other_one_in_their_family() {
    let mut document = document();
    let mother = add_mother(&mut document);
    // A child of the mother alone.
    let child = document.new_person_id();
    let draft = PersonDraft::new(child, Sex::Unknown);
    let command = document
        .with_ids(|tree, ids| plan_add_child(tree, ids, mother, None, &draft))
        .unwrap();
    document.execute(command).unwrap();
    let alone = document.tree().family_of(child).unwrap();
    // Linking them to the father too: the couple already has a family,
    // which the child joins.
    let command = document
        .with_ids(|tree, ids| plan_link_child(tree, ids, id(2), None, child))
        .unwrap();
    document.execute(command).unwrap();
    let tree = document.tree();
    assert_eq!(tree.family_of(child), tree.family_of(id(1)));
    assert!(tree.family(alone).is_none());
    document.undo().unwrap();
    assert_eq!(document.tree().family_of(child), Some(alone));
}

#[test]
fn every_event_takes_other_persons() {
    let mut document = document();
    let mother = add_mother(&mut document);
    let applied = edit(
        &mut document,
        1,
        Change::AddEvent(KindInput::NewCustom("Census".into())),
    )
    .unwrap();
    let event = match &applied.operations[..] {
        [.., Operation::InsertEvent(event)] => event.id,
        other => panic!("unexpected operations {other:?}"),
    };
    let target = EventRef::Event(event);
    edit(&mut document, 1, Change::AddAssociate(target, id(2))).unwrap();
    edit(&mut document, 1, Change::AddAssociate(target, mother)).unwrap();
    let persons = |document: &Document| {
        let event = document.tree().event(event).unwrap();
        (
            event.participants.as_slice().to_vec(),
            event.associates.clone(),
        )
    };
    assert_eq!(persons(&document), (vec![id(1)], vec![id(2), mother]));
    // The event is in the life of its person only.
    assert!(document.tree().events_of(id(2)).is_empty());
    assert_eq!(
        document
            .tree()
            .events_with_associate(id(2))
            .iter()
            .map(|event| event.id)
            .collect::<Vec<_>>(),
        [event]
    );
    // Adding someone twice changes nothing; the person concerned cannot be
    // one of the other persons.
    assert!(edit(&mut document, 1, Change::AddAssociate(target, id(2))).is_none());
    assert_eq!(
        document
            .edit(id(1), Change::AddAssociate(target, id(1)))
            .err(),
        Some(EditError::AlreadyInEvent)
    );
    edit(&mut document, 1, Change::RemoveAssociate(target, id(2))).unwrap();
    assert_eq!(persons(&document), (vec![id(1)], vec![mother]));
    document.undo().unwrap();
    assert_eq!(persons(&document), (vec![id(1)], vec![id(2), mother]));

    // An other person chosen as the partner of a marriage stops being one.
    edit(
        &mut document,
        1,
        Change::Kind(event, KindInput::Existing(EventKind::Marriage)),
    )
    .unwrap();
    edit(&mut document, 1, Change::Partner(event, Some(mother))).unwrap();
    assert_eq!(persons(&document), (vec![id(1), mother], vec![id(2)]));
    assert_eq!(
        document
            .edit(id(1), Change::AddAssociate(target, mother))
            .err(),
        Some(EditError::AlreadyInEvent)
    );
    // A kind about a single person keeps the partner as an other person.
    edit(
        &mut document,
        1,
        Change::Kind(event, KindInput::Existing(EventKind::Death)),
    )
    .unwrap();
    assert_eq!(persons(&document), (vec![id(1)], vec![mother, id(2)]));
}

#[test]
fn a_birth_is_created_by_its_first_other_person_and_removed_without_them() {
    let mut document = document();
    let applied = edit(
        &mut document,
        1,
        Change::AddAssociate(EventRef::Birth, id(2)),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::AddEvent);
    let birth = document
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap();
    assert_eq!(birth.associates, [id(2)]);
    // The other persons keep it while it has no other information.
    edit(
        &mut document,
        1,
        Change::Date(EventRef::Birth, date("1850")),
    )
    .unwrap();
    edit(
        &mut document,
        1,
        Change::Date(EventRef::Birth, Date::Unknown),
    )
    .unwrap();
    assert!(
        document
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .is_some()
    );
    let applied = edit(
        &mut document,
        1,
        Change::RemoveAssociate(EventRef::Birth, id(2)),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::DeleteEvent);
    assert!(
        document
            .tree()
            .unique_event(id(1), EventKind::Birth)
            .is_none()
    );
    // Removing a person from a birth that does not exist changes nothing.
    assert!(
        edit(
            &mut document,
            1,
            Change::RemoveAssociate(EventRef::Birth, id(2))
        )
        .is_none()
    );
    // A person who does not exist cannot be added.
    assert_eq!(
        document
            .edit(id(1), Change::AddAssociate(EventRef::Death, id(9)))
            .err(),
        Some(EditError::Model(ModelError::PersonNotFound(id(9))))
    );
}

#[test]
fn the_new_person_of_a_form_can_have_other_persons_at_their_events() {
    let mut document = document();
    let parent = document.new_person_id();
    let mut draft = PersonDraft::new(parent, Sex::Female);
    document.with_ids(|tree, ids| {
        draft
            .apply(tree, ids, Change::AddAssociate(EventRef::Birth, id(2)))
            .unwrap();
    });
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
    document.execute(command).unwrap();
    let birth = document
        .tree()
        .unique_event(parent, EventKind::Birth)
        .unwrap();
    assert_eq!(birth.associates, [id(2)]);
}

/// Adds a custom event "Divorce" to `person` with `others` as its other
/// persons, returning its identifier.
fn add_shared_event(document: &mut Document, person: i64, others: &[PersonId]) -> EventId {
    let (_, effect) = document
        .edit(
            id(person),
            Change::AddEvent(KindInput::NewCustom("Divorce".into())),
        )
        .unwrap()
        .unwrap();
    let event = effect.added_event.unwrap();
    for other in others {
        edit(
            document,
            person,
            Change::AddAssociate(EventRef::Event(event), *other),
        )
        .unwrap();
    }
    event
}

/// The persons an event is about and its other persons.
fn persons_of(document: &Document, event: EventId) -> (Vec<PersonId>, Vec<PersonId>) {
    let event = document.tree().event(event).unwrap();
    (
        event.participants.as_slice().to_vec(),
        event.associates.clone(),
    )
}

#[test]
fn linked_persons_share_the_event() {
    let mut document = document();
    let mother = add_mother(&mut document);
    let event = add_shared_event(&mut document, 1, &[id(2), mother]);

    let applied = edit(&mut document, 1, Change::Link(event, mother)).unwrap();
    assert_eq!(applied.kind, CommandKind::EditEvent);
    assert_eq!(
        persons_of(&document, event),
        (vec![id(1), mother], vec![id(2)])
    );
    assert_eq!(document.tree().events_of(mother).len(), 1);
    assert!(document.tree().events_with_associate(mother).is_empty());

    // Edited from the card of either of them, it changes for both.
    edit(
        &mut document,
        mother.raw(),
        Change::Date(EventRef::Event(event), date("1871")),
    )
    .unwrap();
    assert_eq!(
        PersonRecord::of(document.tree(), id(1)).unwrap().events[0].date,
        date("1871")
    );
    // Any number of persons can be linked, in the order they are linked.
    edit(&mut document, mother.raw(), Change::Link(event, id(2))).unwrap();
    assert_eq!(
        persons_of(&document, event),
        (vec![id(1), mother, id(2)], vec![])
    );
    document.undo().unwrap();

    // Unlinked from the mother's card, the first person becomes one of the
    // other persons again, after the others.
    edit(&mut document, mother.raw(), Change::Unlink(event, id(1))).unwrap();
    assert_eq!(
        persons_of(&document, event),
        (vec![mother], vec![id(2), id(1)])
    );
    assert!(document.tree().events_of(id(1)).is_empty());
    document.undo().unwrap();
    assert_eq!(
        persons_of(&document, event),
        (vec![id(1), mother], vec![id(2)])
    );

    // Removed, a linked person leaves the event.
    edit(&mut document, 1, Change::RemoveLinked(event, mother)).unwrap();
    assert_eq!(persons_of(&document, event), (vec![id(1)], vec![id(2)]));
    assert!(document.tree().events_of(mother).is_empty());
    assert!(document.tree().events_with_associate(mother).is_empty());
    document.undo().unwrap();

    // The bin deletes it for everybody, whoever's card it is used from.
    let applied = edit(
        &mut document,
        mother.raw(),
        Change::RemoveEvent(EventRef::Event(event)),
    )
    .unwrap();
    assert_eq!(applied.kind, CommandKind::DeleteEvent);
    assert!(document.tree().event(event).is_none());
    assert!(document.tree().events_of(id(1)).is_empty());
    document.undo().unwrap();
    assert_eq!(
        persons_of(&document, event),
        (vec![id(1), mother], vec![id(2)])
    );
}

#[test]
fn only_the_other_persons_of_baptisms_and_custom_events_are_linked() {
    let mut document = document();
    let mother = add_mother(&mut document);
    let event = add_shared_event(&mut document, 1, &[id(2)]);
    let refused = |document: &mut Document, change: Change| document.edit(id(1), change).err();
    // Only the other persons can be linked, and only the persons linked
    // besides the person of the card can be unlinked or removed.
    for change in [
        Change::Link(event, mother),
        Change::Unlink(event, id(1)),
        Change::Unlink(event, id(2)),
        Change::RemoveLinked(event, id(1)),
        Change::RemoveLinked(event, mother),
    ] {
        assert_eq!(refused(&mut document, change), Some(EditError::NotInEvent));
    }
    // A baptism can be linked; a marriage has a partner instead, and a
    // birth or a death is about one person.
    edit(
        &mut document,
        1,
        Change::Kind(event, KindInput::Existing(EventKind::Baptism)),
    )
    .unwrap();
    edit(&mut document, 1, Change::Link(event, id(2))).unwrap();
    assert_eq!(persons_of(&document, event), (vec![id(1), id(2)], vec![]));
    edit(&mut document, 1, Change::Unlink(event, id(2))).unwrap();
    edit(
        &mut document,
        1,
        Change::Kind(event, KindInput::Existing(EventKind::Marriage)),
    )
    .unwrap();
    for change in [Change::Link(event, id(2)), Change::Unlink(event, mother)] {
        assert_eq!(
            refused(&mut document, change),
            Some(EditError::LinkNotAllowed)
        );
    }
    edit(
        &mut document,
        1,
        Change::AddAssociate(EventRef::Birth, id(2)),
    )
    .unwrap();
    let birth = document
        .tree()
        .unique_event(id(1), EventKind::Birth)
        .unwrap()
        .id;
    assert_eq!(
        refused(&mut document, Change::Link(birth, id(2))),
        Some(EditError::LinkNotAllowed)
    );
    let missing = EventId::from_raw(99);
    assert_eq!(
        refused(&mut document, Change::Link(missing, id(2))),
        Some(EditError::Model(ModelError::EventNotFound(missing)))
    );
}

#[test]
fn a_kind_change_keeps_the_linked_persons_the_new_kind_allows() {
    let mut document = document();
    let mother = add_mother(&mut document);
    let event = add_shared_event(&mut document, 1, &[mother, id(2)]);
    edit(&mut document, 1, Change::Link(event, mother)).unwrap();
    edit(&mut document, 1, Change::Link(event, id(2))).unwrap();
    // Changed from the mother's card into a marriage: the first linked
    // person is her partner, the others become other persons.
    edit(
        &mut document,
        mother.raw(),
        Change::Kind(event, KindInput::Existing(EventKind::Marriage)),
    )
    .unwrap();
    assert_eq!(
        persons_of(&document, event),
        (vec![mother, id(1)], vec![id(2)])
    );
    // A marriage turned into a custom event (a divorce...) stays shared.
    edit(
        &mut document,
        1,
        Change::Kind(event, KindInput::NewCustom("Divorce".into())),
    )
    .unwrap();
    assert_eq!(
        persons_of(&document, event),
        (vec![mother, id(1)], vec![id(2)])
    );
}

#[test]
fn the_new_person_of_a_form_can_share_an_event() {
    let mut document = document();
    let parent = document.new_person_id();
    let mut draft = PersonDraft::new(parent, Sex::Female);
    document.with_ids(|tree, ids| {
        let event = draft
            .apply(
                tree,
                ids,
                Change::AddEvent(KindInput::NewCustom("Census".into())),
            )
            .unwrap()
            .added_event
            .unwrap();
        draft
            .apply(
                tree,
                ids,
                Change::AddAssociate(EventRef::Event(event), id(2)),
            )
            .unwrap();
        draft.apply(tree, ids, Change::Link(event, id(2))).unwrap();
    });
    let command = document
        .with_ids(|tree, ids| plan_add_parent(tree, ids, id(1), &draft))
        .unwrap();
    document.execute(command).unwrap();
    let tree = document.tree();
    let shared = tree.events_of(id(2));
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].participants.as_slice(), [parent, id(2)]);
    assert_eq!(tree.events_of(parent), shared);
}
