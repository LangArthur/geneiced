use super::*;
use crate::operation::invert_all;
use crate::person::{Person, Sex};

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn parents(first: Option<i64>, second: Option<i64>) -> Parents {
    Parents {
        first: first.map(id),
        second: second.map(id),
    }
}

/// Root 1 and their full sibling 4, children of 2 (father) and 3 (mother).
/// 5 is the only child of 2 alone. 6 is a man, 7 the child of 6 and 3. 8 is
/// the child of two women, 3 and 9.
fn tree() -> FamilyTree {
    let mut tree = FamilyTree::new("Test", Person::new(id(0)));
    let sexes = [
        (2, Sex::Male),
        (3, Sex::Female),
        (4, Sex::Unknown),
        (5, Sex::Unknown),
        (6, Sex::Male),
        (7, Sex::Unknown),
        (8, Sex::Unknown),
        (9, Sex::Female),
    ];
    let operations: Vec<Operation> = sexes
        .into_iter()
        .map(|(raw, sex)| {
            Operation::InsertPerson(Person {
                sex,
                ..Person::new(id(raw))
            })
        })
        .collect();
    tree.apply_all(&operations).unwrap();
    for (child, slot, parent) in [
        (1, ParentSlot::First, 2),
        (1, ParentSlot::Second, 3),
        (5, ParentSlot::First, 2),
        (7, ParentSlot::First, 6),
        (7, ParentSlot::Second, 3),
        (8, ParentSlot::First, 3),
        (8, ParentSlot::Second, 9),
    ] {
        tree.link_parent(id(child), slot, id(parent)).unwrap();
    }
    let family = tree.family_of(id(1)).unwrap();
    tree.apply(&Operation::SetChildFamily {
        child: id(4),
        old: None,
        new: Some(family),
    })
    .unwrap();
    tree
}

/// Applies `command`, then checks that undoing it gives `tree` back.
fn apply_and_check_undo(tree: &mut FamilyTree, command: &Command) {
    let before = tree.to_parts();
    tree.apply_all(&command.operations).unwrap();
    let mut undone = tree.clone();
    undone.apply_all(&invert_all(&command.operations)).unwrap();
    let after = undone.to_parts();
    assert_eq!(after.families, before.families);
    assert_eq!(after.family_children, before.family_children);
}

#[test]
fn a_removed_parent_leaves_the_child_only() {
    let mut tree = tree();
    let family = tree.family_of(id(1)).unwrap();
    let command = tree
        .with_ids(|tree, ids| plan_remove_parent(tree, ids, id(1), id(2)))
        .unwrap();
    assert_eq!(command.kind, CommandKind::RemoveParent);
    apply_and_check_undo(&mut tree, &command);
    // The mother stays, in her slot, in a family of her own.
    assert_eq!(tree.parents(id(1)), parents(None, Some(3)));
    assert_ne!(tree.family_of(id(1)), Some(family));
    // The full sibling keeps both parents.
    assert_eq!(tree.parents(id(4)), parents(Some(2), Some(3)));
    assert_eq!(tree.family_children(family), [id(4)]);
}

#[test]
fn removing_the_only_parent_leaves_no_family() {
    let mut tree = tree();
    let family = tree.family_of(id(5)).unwrap();
    let command = tree
        .with_ids(|tree, ids| plan_remove_parent(tree, ids, id(5), id(2)))
        .unwrap();
    apply_and_check_undo(&mut tree, &command);
    assert_eq!(tree.family_of(id(5)), None);
    assert!(tree.family(family).is_none());
    assert!(!tree.families_as_parent(id(2)).contains(&family));
}

#[test]
fn the_last_child_of_a_family_takes_it_away() {
    let mut tree = tree();
    let family = tree.family_of(id(8)).unwrap();
    let command = tree
        .with_ids(|tree, ids| plan_remove_parent(tree, ids, id(8), id(9)))
        .unwrap();
    apply_and_check_undo(&mut tree, &command);
    assert_eq!(tree.parents(id(8)), parents(Some(3), None));
    assert!(tree.family(family).is_none());
}

#[test]
fn a_replacing_parent_joins_the_family_of_the_new_couple() {
    let mut tree = tree();
    let couple = tree.family_of(id(7)).unwrap();
    let command = tree
        .with_ids(|tree, ids| plan_replace_parent(tree, ids, id(1), id(2), id(6)))
        .unwrap();
    assert_eq!(command.kind, CommandKind::ReplaceParent);
    apply_and_check_undo(&mut tree, &command);
    // 6 and 3 already have a family: 1 becomes a full sibling of 7.
    assert_eq!(tree.family_of(id(1)), Some(couple));
    assert_eq!(tree.parents(id(1)), parents(Some(6), Some(3)));
    assert_eq!(tree.parents(id(4)), parents(Some(2), Some(3)));

    // The couple 2 and 3 has a family too: 8 leaves theirs, now empty.
    let family = tree.family_of(id(8)).unwrap();
    let command = tree
        .with_ids(|tree, ids| plan_replace_parent(tree, ids, id(8), id(9), id(2)))
        .unwrap();
    apply_and_check_undo(&mut tree, &command);
    assert_eq!(tree.parents(id(8)), parents(Some(2), Some(3)));
    assert_eq!(tree.family_of(id(8)), tree.family_of(id(4)));
    assert!(tree.family(family).is_none());
}

#[test]
fn a_replacing_parent_makes_a_new_family_with_the_man_on_the_left() {
    let mut tree = tree();
    let family = tree.family_of(id(8)).unwrap();
    let man = tree.new_person_id();
    tree.apply(&Operation::InsertPerson(Person {
        sex: Sex::Male,
        ..Person::new(man)
    }))
    .unwrap();
    // 3 is in the first slot: the man replacing 9 takes it.
    let command = tree
        .with_ids(|tree, ids| plan_replace_parent(tree, ids, id(8), id(9), man))
        .unwrap();
    apply_and_check_undo(&mut tree, &command);
    assert_eq!(
        tree.parents(id(8)),
        Parents {
            first: Some(man),
            second: Some(id(3)),
        }
    );
    assert!(tree.family(family).is_none());

    // Replacing an only parent: the new one takes the slot of her sex.
    let command = tree
        .with_ids(|tree, ids| plan_replace_parent(tree, ids, id(5), id(2), id(9)))
        .unwrap();
    apply_and_check_undo(&mut tree, &command);
    assert_eq!(tree.parents(id(5)), parents(None, Some(9)));
}

#[test]
fn impossible_parent_changes_are_refused() {
    let mut tree = tree();
    let mut plan = |child: i64, old: i64, new: Option<i64>| {
        tree.with_ids(|tree, ids| match new {
            Some(new) => plan_replace_parent(tree, ids, id(child), id(old), id(new)),
            None => plan_remove_parent(tree, ids, id(child), id(old)),
        })
        .map(|command| command.kind)
    };
    assert_eq!(plan(1, 6, None), Err(EditError::NotParent));
    assert_eq!(plan(1, 6, Some(9)), Err(EditError::NotParent));
    assert_eq!(plan(1, 2, Some(3)), Err(EditError::AlreadyParent));
    assert_eq!(plan(1, 2, Some(2)), Err(EditError::AlreadyParent));
    assert_eq!(plan(1, 2, Some(1)), Err(EditError::Cycle));
    assert_eq!(plan(8, 9, Some(8)), Err(EditError::Cycle));
    assert!(matches!(
        plan(1, 2, Some(99)),
        Err(EditError::Model(ModelError::PersonNotFound(_)))
    ));
}

#[test]
fn a_descendant_never_becomes_a_parent() {
    let mut tree = tree();
    // 4 is 1's sibling, not a descendant: allowed.
    assert!(
        tree.with_ids(|tree, ids| plan_replace_parent(tree, ids, id(1), id(2), id(4)))
            .is_ok()
    );
    // 1's child cannot become 1's father.
    let grandchild = tree.new_person_id();
    tree.apply(&Operation::InsertPerson(Person::new(grandchild)))
        .unwrap();
    tree.link_parent(grandchild, ParentSlot::First, id(1))
        .unwrap();
    assert_eq!(
        tree.with_ids(|tree, ids| plan_replace_parent(tree, ids, id(1), id(2), grandchild)),
        Err(EditError::Cycle)
    );
}
