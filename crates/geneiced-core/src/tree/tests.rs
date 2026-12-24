use super::*;
use crate::date::Date;
use crate::event::{Ceremony, Participants};
use crate::person::Sex;

fn named(id: PersonId, first: &str, last: &str, sex: Sex) -> Person {
    Person {
        first_names: vec![first.to_owned()],
        last_name: last.to_owned(),
        sex,
        ..Person::new(id)
    }
}

/// Root person 1 with parents 2 (first slot) and 3 (second slot), in
/// family 1.
fn small_tree() -> FamilyTree {
    let mut tree = FamilyTree::new(
        "Test",
        named(PersonId::from_raw(0), "Léa", "Durand", Sex::Female),
    );
    let root = tree.root();
    let father = tree.new_person_id();
    let mother = tree.new_person_id();
    tree.apply_all(&[
        Operation::InsertPerson(named(father, "Paul", "Durand", Sex::Male)),
        Operation::InsertPerson(named(mother, "Anne", "Morel", Sex::Female)),
    ])
    .unwrap();
    tree.link_parent(root, ParentSlot::First, father).unwrap();
    tree.link_parent(root, ParentSlot::Second, mother).unwrap();
    tree
}

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn family(raw: i64) -> FamilyId {
    FamilyId::from_raw(raw)
}

/// Adds person `raw` as a child of family 1 (a sibling of the root).
fn add_sibling(tree: &mut FamilyTree, raw: i64) {
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(id(raw))),
        Operation::SetChildFamily {
            child: id(raw),
            old: None,
            new: Some(family(1)),
        },
    ])
    .unwrap();
}

#[test]
fn new_tree_holds_its_root_person() {
    let tree = small_tree();
    assert_eq!(tree.root(), id(1));
    assert_eq!(tree.person_count(), 3);
    assert_eq!(tree.parents(id(1)).first, Some(id(2)));
    assert_eq!(tree.parents(id(1)).second, Some(id(3)));
    assert_eq!(tree.children(id(2)), [id(1)]);
    assert_eq!(tree.family_of(id(1)), Some(family(1)));
    assert_eq!(tree.family_children(family(1)), [id(1)]);
    assert_eq!(tree.families_as_parent(id(3)), [family(1)]);
    assert!(tree.is_ancestor(id(3), id(1)));
    assert!(!tree.is_ancestor(id(1), id(3)));
    assert_eq!(
        tree.descendants_and_self(id(3)),
        HashSet::from([id(3), id(1)])
    );
    assert_eq!(tree.descendants_and_self(id(1)), HashSet::from([id(1)]));
}

#[test]
fn a_parent_of_a_family_is_the_parent_of_every_child() {
    let mut tree = small_tree();
    add_sibling(&mut tree, 4);
    let mut children = tree.children(id(2)).to_vec();
    children.sort();
    assert_eq!(children, [id(1), id(4)]);
    assert_eq!(tree.parents(id(4)), tree.parents(id(1)));
    assert_eq!(
        tree.siblings(id(1)),
        [Sibling {
            person: id(4),
            full: true
        }]
    );

    // A new parent in a slot of the family is everyone's parent.
    tree.apply(&Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::Second,
        old: Some(id(3)),
        new: None,
    })
    .unwrap();
    assert!(tree.children(id(3)).is_empty());
    assert_eq!(tree.parents(id(4)).second, None);
    tree.apply(&Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::Second,
        old: None,
        new: Some(id(3)),
    })
    .unwrap();
    assert_eq!(tree.children(id(3)).len(), 2);
}

#[test]
fn half_siblings_share_one_parent() {
    let mut tree = small_tree();
    let other = tree.new_person_id();
    let half = tree.new_person_id();
    let second_family = tree.new_family_id();
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(other)),
        Operation::InsertPerson(Person::new(half)),
        Operation::InsertFamily(Family {
            id: second_family,
            parents: Parents {
                first: Some(id(2)),
                second: Some(other),
            },
        }),
        Operation::SetChildFamily {
            child: half,
            old: None,
            new: Some(second_family),
        },
    ])
    .unwrap();
    assert_eq!(
        tree.siblings(id(1)),
        [Sibling {
            person: half,
            full: false
        }]
    );
    assert_eq!(tree.partners(id(2)), [id(3), other]);
    assert_eq!(tree.families_as_parent(id(2)), [family(1), second_family]);
}

#[test]
fn refuses_cycles() {
    let mut tree = small_tree();
    // The root person as a parent of their own father.
    tree.apply(&Operation::InsertFamily(Family {
        id: family(2),
        parents: Parents {
            first: Some(id(1)),
            second: None,
        },
    }))
    .unwrap();
    let result = tree.apply(&Operation::SetChildFamily {
        child: id(2),
        old: None,
        new: Some(family(2)),
    });
    assert_eq!(
        result,
        Err(ModelError::Cycle {
            child: id(2),
            parent: id(1)
        })
    );
    // A child cannot become a parent of their own family.
    let result = tree.apply(&Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::First,
        old: Some(id(2)),
        new: Some(id(1)),
    });
    assert!(matches!(result, Err(ModelError::Cycle { .. })));
}

#[test]
fn refuses_cycles_through_a_sibling() {
    let mut tree = small_tree();
    add_sibling(&mut tree, 4);
    // Person 5 is a child of the sibling 4; they cannot become a parent of
    // the family of 4.
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(id(5))),
        Operation::InsertFamily(Family {
            id: family(2),
            parents: Parents {
                first: Some(id(4)),
                second: None,
            },
        }),
        Operation::SetChildFamily {
            child: id(5),
            old: None,
            new: Some(family(2)),
        },
    ])
    .unwrap();
    let result = tree.apply(&Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::Second,
        old: Some(id(3)),
        new: Some(id(5)),
    });
    assert_eq!(
        result,
        Err(ModelError::Cycle {
            child: id(4),
            parent: id(5)
        })
    );
}

#[test]
fn refuses_the_same_parent_twice() {
    let mut tree = small_tree();
    let result = tree.apply(&Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::Second,
        old: Some(id(3)),
        new: Some(id(2)),
    });
    assert_eq!(
        result,
        Err(ModelError::DuplicateParent {
            family: family(1),
            parent: id(2)
        })
    );
    let result = tree.apply(&Operation::InsertFamily(Family {
        id: family(2),
        parents: Parents {
            first: Some(id(3)),
            second: Some(id(3)),
        },
    }));
    assert!(matches!(result, Err(ModelError::DuplicateParent { .. })));
}

#[test]
fn refuses_stale_operations() {
    let mut tree = small_tree();
    let result = tree.apply(&Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::First,
        old: None,
        new: Some(id(3)),
    });
    assert_eq!(result, Err(ModelError::Stale("family parent")));
    let result = tree.apply(&Operation::SetChildFamily {
        child: id(1),
        old: None,
        new: Some(family(1)),
    });
    assert_eq!(result, Err(ModelError::Stale("child family")));

    let wrong_old = named(id(2), "Pierre", "Durand", Sex::Male);
    let result = tree.apply(&Operation::UpdatePerson {
        old: wrong_old.clone(),
        new: wrong_old,
    });
    assert_eq!(result, Err(ModelError::Stale("person")));
}

#[test]
fn a_shared_ancestor_has_several_children() {
    let mut tree = small_tree();
    // Person 2 also becomes the father of person 3 (pedigree collapse is
    // allowed as long as nobody is their own ancestor).
    tree.link_parent(id(3), ParentSlot::First, id(2)).unwrap();
    let mut children = tree.children(id(2)).to_vec();
    children.sort();
    assert_eq!(children, [id(1), id(3)]);
}

#[test]
fn families_with_children_and_linked_persons_cannot_be_removed() {
    let mut tree = small_tree();
    let root = tree.person(id(1)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(root)),
        Err(ModelError::RootPersonRemoval)
    );
    let father = tree.person(id(2)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(father.clone())),
        Err(ModelError::PersonStillLinked(id(2)))
    );
    let record = *tree.family(family(1)).unwrap();
    assert_eq!(
        tree.apply(&Operation::RemoveFamily(record)),
        Err(ModelError::FamilyStillLinked(family(1)))
    );
    tree.apply_all(&[
        Operation::SetFamilyParent {
            family: family(1),
            slot: ParentSlot::First,
            old: Some(id(2)),
            new: None,
        },
        Operation::RemovePerson(father),
    ])
    .unwrap();
    assert!(tree.person(id(2)).is_none());
    assert!(tree.children(id(2)).is_empty());

    let record = *tree.family(family(1)).unwrap();
    tree.apply_all(&[
        Operation::SetChildFamily {
            child: id(1),
            old: Some(family(1)),
            new: None,
        },
        Operation::RemoveFamily(record),
    ])
    .unwrap();
    assert_eq!(tree.family_count(), 0);
    assert!(tree.children(id(3)).is_empty());
    assert!(tree.families_as_parent(id(3)).is_empty());
    assert_eq!(tree.parents(id(1)), Parents::default());
}

#[test]
fn another_person_can_become_the_root_person() {
    let mut tree = small_tree();
    // The operation must name the current root person and an existing one.
    assert_eq!(
        tree.apply(&Operation::SetRoot {
            old: id(2),
            new: id(3),
        }),
        Err(ModelError::Stale("root person"))
    );
    assert_eq!(
        tree.apply(&Operation::SetRoot {
            old: id(1),
            new: id(9),
        }),
        Err(ModelError::PersonNotFound(id(9)))
    );
    assert_eq!(tree.root(), id(1));

    let change = Operation::SetRoot {
        old: id(1),
        new: id(2),
    };
    tree.apply(&change).unwrap();
    assert_eq!(tree.root(), id(2));
    assert_eq!(tree.to_parts().root, Some(id(2)));
    // The new root person cannot be removed; the former one is an ordinary
    // person, kept here by their parents only.
    let father = tree.person(id(2)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(father)),
        Err(ModelError::RootPersonRemoval)
    );
    let former = tree.person(id(1)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(former)),
        Err(ModelError::PersonStillLinked(id(1)))
    );
    tree.apply(&change.inverse()).unwrap();
    assert_eq!(tree.root(), id(1));
}

#[test]
fn apply_all_rolls_back_on_failure() {
    let mut tree = small_tree();
    let before = tree.to_parts();
    let new_id = tree.new_person_id();
    let result = tree.apply_all(&[
        Operation::InsertPerson(named(new_id, "Jules", "Morel", Sex::Male)),
        Operation::InsertFamily(Family {
            id: family(2),
            parents: Parents {
                first: Some(new_id),
                second: None,
            },
        }),
        Operation::SetChildFamily {
            child: id(3),
            old: None,
            new: Some(family(2)),
        },
        // Fails: person 1 is a descendant of person 3.
        Operation::SetFamilyParent {
            family: family(2),
            slot: ParentSlot::Second,
            old: None,
            new: Some(id(1)),
        },
    ]);
    assert!(matches!(result, Err(ModelError::Cycle { .. })));
    let after = tree.to_parts();
    assert_eq!(after.persons, before.persons);
    assert_eq!(after.families, before.families);
    assert_eq!(after.family_children, before.family_children);
    assert!(tree.children(new_id).is_empty());
    assert!(tree.families_as_parent(new_id).is_empty());
}

#[test]
fn a_person_has_at_most_one_birth() {
    let mut tree = small_tree();
    let first = tree.new_event_id();
    let second = tree.new_event_id();
    let birth = |event_id| Event {
        date: Date::exact(1990, 5, 2).unwrap(),
        ..Event::new(event_id, EventKind::Birth, Participants::single(id(1)))
    };
    tree.apply(&Operation::InsertEvent(birth(first))).unwrap();
    assert_eq!(
        tree.apply(&Operation::InsertEvent(birth(second))),
        Err(ModelError::DuplicateUniqueEvent {
            person: id(1),
            kind: EventKind::Birth
        })
    );
    // Updating the existing birth is fine.
    let updated = Event {
        description: "At home".into(),
        ..birth(first)
    };
    tree.apply(&Operation::UpdateEvent {
        old: birth(first),
        new: updated,
    })
    .unwrap();
    assert_eq!(
        tree.unique_event(id(1), EventKind::Birth).map(|e| e.id),
        Some(first)
    );
}

#[test]
fn shared_events_are_stored_once_for_every_person() {
    let mut tree = small_tree();
    let marriage = Event::new(
        tree.new_event_id(),
        EventKind::Marriage,
        Participants::couple(id(2), id(3)),
    );
    tree.apply(&Operation::InsertEvent(marriage.clone()))
        .unwrap();
    assert_eq!(tree.events_of(id(2)), [&marriage]);
    assert_eq!(tree.events_of(id(3)), [&marriage]);

    let invalid = Event::new(
        tree.new_event_id(),
        EventKind::Birth,
        Participants::couple(id(2), id(3)),
    );
    assert!(matches!(
        tree.apply(&Operation::InsertEvent(invalid)),
        Err(ModelError::InvalidParticipants(_))
    ));
    let crowded = Event::new(
        tree.new_event_id(),
        EventKind::Marriage,
        Participants::new(vec![id(1), id(2), id(3)]).unwrap(),
    );
    assert!(matches!(
        tree.apply(&Operation::InsertEvent(crowded)),
        Err(ModelError::InvalidParticipants(_))
    ));
    let person = tree.person(id(2)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(person)),
        Err(ModelError::PersonStillLinked(id(2)))
    );
}

#[test]
fn only_marriages_have_a_ceremony() {
    let mut tree = small_tree();
    let civil = Event {
        ceremony: Some(Ceremony::Civil),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Marriage,
            Participants::couple(id(2), id(3)),
        )
    };
    tree.apply(&Operation::InsertEvent(civil.clone())).unwrap();
    let baptism = Event {
        kind: EventKind::Baptism,
        participants: Participants::single(id(2)),
        ..civil.clone()
    };
    assert_eq!(
        tree.apply(&Operation::UpdateEvent {
            old: civil.clone(),
            new: baptism,
        }),
        Err(ModelError::CeremonyNotAllowed(civil.id))
    );
    assert_eq!(tree.event(civil.id), Some(&civil));
}

/// Adds a marriage of 2 with `partner`, on `date`.
fn marry(tree: &mut FamilyTree, partner: PersonId, date: &str) {
    let marriage = Event {
        date: date.parse().unwrap(),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Marriage,
            Participants::couple(id(2), partner),
        )
    };
    tree.apply(&Operation::InsertEvent(marriage)).unwrap();
}

#[test]
fn spouses_without_children_are_partners() {
    let mut tree = small_tree();
    let (first, second) = (tree.new_person_id(), tree.new_person_id());
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(first)),
        Operation::InsertPerson(Person::new(second)),
    ])
    .unwrap();
    assert_eq!(tree.partners(id(2)), [id(3)]);
    marry(&mut tree, second, "");
    marry(&mut tree, second, "1850");
    marry(&mut tree, first, "");
    assert_eq!(tree.partners(id(2)), [id(3), first, second]);
    assert_eq!(tree.partners(second), [id(2)]);
    assert!(tree.partners(id(1)).is_empty());
}

#[test]
fn the_latest_partner_comes_first() {
    let mut tree = small_tree();
    let (first, second, child) = (
        tree.new_person_id(),
        tree.new_person_id(),
        tree.new_person_id(),
    );
    let second_family = tree.new_family_id();
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(first)),
        Operation::InsertPerson(Person::new(second)),
        Operation::InsertPerson(Person::new(child)),
        Operation::InsertFamily(Family {
            id: second_family,
            parents: Parents {
                first: Some(id(2)),
                second: Some(first),
            },
        }),
        Operation::SetChildFamily {
            child,
            old: None,
            new: Some(second_family),
        },
    ])
    .unwrap();
    // Nothing is dated: the partner recorded last comes first.
    marry(&mut tree, second, "");
    assert_eq!(tree.partners_by_recency(id(2)), [second, first, id(3)]);

    // A dated partner comes before the undated ones.
    let root_birth = Event {
        date: "1820".parse().unwrap(),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Birth,
            Participants::single(id(1)),
        )
    };
    tree.apply(&Operation::InsertEvent(root_birth)).unwrap();
    assert_eq!(tree.partners_by_recency(id(2)), [id(3), second, first]);

    // The baptism of a common child counts, even when it is shared (by
    // twins, say), and the most recent date wins.
    let baptism = Event {
        date: "1830".parse().unwrap(),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Baptism,
            Participants::couple(second, child),
        )
    };
    tree.apply(&Operation::InsertEvent(baptism)).unwrap();
    assert_eq!(tree.partners_by_recency(id(2)), [first, id(3), second]);
    marry(&mut tree, second, "1825");
    marry(&mut tree, second, "1840");
    assert_eq!(tree.partners_by_recency(id(2)), [second, first, id(3)]);
}

#[test]
fn events_have_other_persons_who_are_not_their_participants() {
    let mut tree = small_tree();
    let event_type = CustomEventType {
        id: tree.new_event_type_id(),
        name: "Census".into(),
    };
    let census = Event {
        associates: vec![id(3), id(1)],
        ..Event::new(
            tree.new_event_id(),
            EventKind::Custom(event_type.id),
            Participants::single(id(2)),
        )
    };
    tree.apply_all(&[
        Operation::InsertEventType(event_type.clone()),
        Operation::InsertEvent(census.clone()),
    ])
    .unwrap();
    assert_eq!(tree.events_of(id(2)), [&census]);
    for person in [1, 3] {
        assert!(tree.events_of(id(person)).is_empty());
        assert_eq!(tree.events_with_associate(id(person)), [&census]);
    }
    // A person present at an event cannot be removed.
    let person = tree.person(id(3)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(person)),
        Err(ModelError::PersonStillLinked(id(3)))
    );
    // Updating the event follows its other persons.
    let fewer = Event {
        associates: vec![id(1)],
        ..census.clone()
    };
    tree.apply(&Operation::UpdateEvent {
        old: census.clone(),
        new: fewer.clone(),
    })
    .unwrap();
    assert!(tree.events_with_associate(id(3)).is_empty());
    assert_eq!(tree.events_with_associate(id(1)), [&fewer]);

    // A custom event is about one or several persons, each once; other
    // persons are listed once, exist and are not its participants.
    let custom = |participants: Participants, associates: Vec<PersonId>| Event {
        associates,
        ..Event::new(
            EventId::from_raw(99),
            EventKind::Custom(event_type.id),
            participants,
        )
    };
    for invalid in [
        custom(Participants::couple(id(2), id(2)), Vec::new()),
        custom(Participants::single(id(2)), vec![id(3), id(3)]),
        custom(Participants::single(id(2)), vec![id(2)]),
        custom(Participants::couple(id(1), id(2)), vec![id(2)]),
    ] {
        assert!(matches!(
            tree.apply(&Operation::InsertEvent(invalid)),
            Err(ModelError::InvalidParticipants(_))
        ));
    }
    assert_eq!(
        tree.apply(&Operation::InsertEvent(custom(
            Participants::single(id(2)),
            vec![id(42)]
        ))),
        Err(ModelError::PersonNotFound(id(42)))
    );
    // Linked to several persons, it is part of the life of each of them.
    let shared = custom(
        Participants::new(vec![id(2), id(3), id(1)]).unwrap(),
        Vec::new(),
    );
    tree.apply(&Operation::InsertEvent(shared.clone())).unwrap();
    for person in [1, 2, 3] {
        assert!(tree.events_of(id(person)).contains(&&shared));
    }
}

#[test]
fn places_and_event_types_in_use_are_kept() {
    let mut tree = small_tree();
    let place = Place {
        id: tree.new_place_id(),
        name: "Lyon".into(),
    };
    let event_type = CustomEventType {
        id: tree.new_event_type_id(),
        name: "Military service".into(),
    };
    let event = Event {
        place: Some(EventPlace::Record(place.id)),
        ..Event::new(
            tree.new_event_id(),
            EventKind::Custom(event_type.id),
            Participants::single(id(2)),
        )
    };
    tree.apply_all(&[
        Operation::InsertPlace(place.clone()),
        Operation::InsertEventType(event_type.clone()),
        Operation::InsertEvent(event.clone()),
    ])
    .unwrap();
    assert_eq!(
        tree.apply(&Operation::RemovePlace(place.clone())),
        Err(ModelError::PlaceInUse(place.id))
    );
    assert_eq!(
        tree.apply(&Operation::RemoveEventType(event_type.clone())),
        Err(ModelError::EventTypeInUse(event_type.id))
    );
    tree.apply_all(&[
        Operation::RemoveEvent(event),
        Operation::RemovePlace(place),
        Operation::RemoveEventType(event_type),
    ])
    .unwrap();
    assert_eq!(tree.places().count(), 0);
    assert_eq!(tree.event_types().count(), 0);
}

#[test]
fn distinct_marks_link_existing_persons() {
    let mut tree = small_tree();
    let pair = DistinctPair::new(id(2), id(3)).unwrap();
    tree.apply(&Operation::MarkDistinct(pair)).unwrap();
    assert!(tree.is_distinct(id(3), id(2)));
    assert_eq!(tree.distinct_pairs_of(id(2)), [pair]);
    assert_eq!(
        tree.apply(&Operation::MarkDistinct(pair)),
        Err(ModelError::Stale("distinct pair"))
    );
    let missing = DistinctPair::new(id(2), id(99)).unwrap();
    assert_eq!(
        tree.apply(&Operation::MarkDistinct(missing)),
        Err(ModelError::PersonNotFound(id(99)))
    );
    // A marked person cannot be removed until the mark is.
    tree.apply_all(&[Operation::SetFamilyParent {
        family: family(1),
        slot: ParentSlot::Second,
        old: Some(id(3)),
        new: None,
    }])
    .unwrap();
    let mother = tree.person(id(3)).unwrap().clone();
    assert_eq!(
        tree.apply(&Operation::RemovePerson(mother.clone())),
        Err(ModelError::PersonStillLinked(id(3)))
    );
    tree.apply_all(&[
        Operation::UnmarkDistinct(pair),
        Operation::RemovePerson(mother),
    ])
    .unwrap();
    assert!(!tree.is_distinct(id(2), id(3)));
    assert_eq!(
        tree.apply(&Operation::UnmarkDistinct(pair)),
        Err(ModelError::Stale("distinct pair"))
    );
}

#[test]
fn parts_round_trip() {
    let mut tree = small_tree();
    add_sibling(&mut tree, 4);
    let rebuilt = FamilyTree::from_parts(tree.to_parts()).unwrap();
    assert_eq!(rebuilt.to_parts().persons, tree.to_parts().persons);
    assert_eq!(rebuilt.to_parts().families, tree.to_parts().families);
    assert_eq!(
        rebuilt.to_parts().family_children,
        tree.to_parts().family_children
    );
    let mut links: Vec<_> = rebuilt.parent_links().collect();
    links.sort();
    assert_eq!(
        links,
        [
            (id(1), ParentSlot::First, id(2)),
            (id(1), ParentSlot::Second, id(3)),
            (id(4), ParentSlot::First, id(2)),
            (id(4), ParentSlot::Second, id(3)),
        ]
    );
    assert_eq!(rebuilt.name(), "Test");
    let mut marked = small_tree();
    let pair = DistinctPair::new(id(2), id(3)).unwrap();
    marked.apply(&Operation::MarkDistinct(pair)).unwrap();
    let rebuilt_marked = FamilyTree::from_parts(marked.to_parts()).unwrap();
    assert_eq!(rebuilt_marked.to_parts().distinct_pairs, [pair]);
    // New identifiers never collide with loaded ones.
    let mut rebuilt = rebuilt;
    assert_eq!(rebuilt.new_person_id(), id(5));
    assert_eq!(rebuilt.new_family_id(), family(2));
}

#[test]
fn from_parts_rejects_cycles_and_dangling_links() {
    // Person 2 as a child of a family of person 1, their own child.
    let mut parts = small_tree().to_parts();
    parts.families.push(Family {
        id: family(2),
        parents: Parents {
            first: Some(id(1)),
            second: None,
        },
    });
    parts.family_children.push((id(2), family(2)));
    assert!(matches!(
        FamilyTree::from_parts(parts),
        Err(ModelError::Cycle { .. })
    ));

    let mut parts = small_tree().to_parts();
    parts.family_children.push((id(2), family(99)));
    assert_eq!(
        FamilyTree::from_parts(parts).err(),
        Some(ModelError::FamilyNotFound(family(99)))
    );

    let mut parts = small_tree().to_parts();
    parts.families[0].parents.first = Some(id(99));
    assert_eq!(
        FamilyTree::from_parts(parts).err(),
        Some(ModelError::PersonNotFound(id(99)))
    );

    let mut parts = small_tree().to_parts();
    parts.family_children.push((id(1), family(1)));
    assert!(FamilyTree::from_parts(parts).is_err());

    let mut parts = small_tree().to_parts();
    parts.root = Some(id(99));
    assert_eq!(
        FamilyTree::from_parts(parts).err(),
        Some(ModelError::PersonNotFound(id(99)))
    );
}

#[test]
fn cycle_detection_handles_very_deep_trees() {
    let mut parts = TreeParts {
        name: "Deep".into(),
        root: Some(id(1)),
        ..TreeParts::default()
    };
    let depth = 100_000;
    for raw in 1..=depth {
        parts.persons.push(Person::new(id(raw)));
        if raw > 1 {
            // Family n holds child n with parent n + 1.
            parts.families.push(Family {
                id: family(raw - 1),
                parents: Parents {
                    first: Some(id(raw)),
                    second: None,
                },
            });
            parts.family_children.push((id(raw - 1), family(raw - 1)));
        }
    }
    let tree = FamilyTree::from_parts(parts.clone()).unwrap();
    assert!(tree.is_ancestor(id(depth), id(1)));

    parts.families.push(Family {
        id: family(depth),
        parents: Parents {
            first: Some(id(1)),
            second: None,
        },
    });
    parts.family_children.push((id(depth), family(depth)));
    assert!(matches!(
        FamilyTree::from_parts(parts),
        Err(ModelError::Cycle { .. })
    ));
}
