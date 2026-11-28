use super::*;
use crate::event::{Event, Participants};
use crate::generator::{GeneratorConfig, generate};
use crate::id::EventId;
use crate::person::{Person, Sex};
use crate::relationship::ParentSlot;
use crate::tree::TreeParts;

use ParentSlot::{First, Second};
use Step::{Down, Spouse, Up};

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

/// A tree of persons `1..=count` (root 1) with `(child, slot, parent)`
/// links. Persons with an even identifier are men, the others women.
fn build(count: i64, links: &[(i64, ParentSlot, i64)]) -> FamilyTree {
    tree_with_events(count, links, Vec::new())
}

fn tree_with_events(
    count: i64,
    links: &[(i64, ParentSlot, i64)],
    events: Vec<Event>,
) -> FamilyTree {
    let persons = (1..=count)
        .map(|raw| Person {
            sex: if raw % 2 == 0 { Sex::Male } else { Sex::Female },
            ..Person::new(id(raw))
        })
        .collect();
    let mut parts = TreeParts {
        name: "Test".into(),
        root: Some(id(1)),
        persons,
        events,
        ..TreeParts::default()
    };
    parts.set_parent_links(
        links
            .iter()
            .map(|(child, slot, parent)| (id(*child), *slot, id(*parent))),
    );
    FamilyTree::from_parts(parts).unwrap()
}

fn person_nodes(raw: &[i64]) -> Vec<ChainNode> {
    raw.iter().map(|raw| ChainNode::Person(id(*raw))).collect()
}

fn blood(tree: &FamilyTree, first: i64, second: i64) -> (Vec<Tie>, usize) {
    match kinship(tree, id(first), id(second)) {
        Some(Kinship::Blood { ties, omitted }) => (ties, omitted),
        other => panic!("expected blood ties, got {other:?}"),
    }
}

fn affinity_tie(tree: &FamilyTree, first: i64, second: i64) -> Tie {
    match kinship(tree, id(first), id(second)) {
        Some(Kinship::Affinity(tie)) => tie,
        other => panic!("expected a tie by marriage, got {other:?}"),
    }
}

/// Root 1 is the child of first cousins 2 and 3: 2's father 4 and 3's
/// mother 7 are the children of 8 and 9. 5 is 2's mother, 6 is 3's father.
fn cousins_married() -> FamilyTree {
    build(
        9,
        &[
            (1, First, 2),
            (1, Second, 3),
            (2, First, 4),
            (2, Second, 5),
            (3, First, 6),
            (3, Second, 7),
            (4, First, 8),
            (4, Second, 9),
            (7, First, 8),
            (7, Second, 9),
        ],
    )
}

#[test]
fn relations_follow_the_lengths_of_both_lines() {
    let cases = [
        ((0, 1), Relation::Descendant(1)),
        ((3, 0), Relation::Ancestor(3)),
        ((1, 1), Relation::Sibling { half: false }),
        (
            (1, 3),
            Relation::Nephew {
                generations: 2,
                half: false,
            },
        ),
        (
            (2, 1),
            Relation::Uncle {
                generations: 1,
                half: false,
            },
        ),
        (
            (2, 2),
            Relation::Cousin {
                degree: 1,
                removed: 0,
                older: false,
                half: false,
            },
        ),
        (
            (4, 3),
            Relation::Cousin {
                degree: 2,
                removed: 1,
                older: true,
                half: false,
            },
        ),
        (
            (3, 5),
            Relation::Cousin {
                degree: 2,
                removed: 2,
                older: false,
                half: false,
            },
        ),
    ];
    for ((up, down), relation) in cases {
        assert_eq!(Relation::from_lines(up, down, false), Some(relation));
    }
    assert_eq!(Relation::from_lines(0, 0, false), None);
}

#[test]
fn inverses_swap_the_two_persons() {
    let relations = [
        Relation::Ancestor(2),
        Relation::Descendant(5),
        Relation::Sibling { half: true },
        Relation::Uncle {
            generations: 2,
            half: false,
        },
        Relation::Cousin {
            degree: 1,
            removed: 0,
            older: false,
            half: false,
        },
        Relation::Cousin {
            degree: 3,
            removed: 2,
            older: true,
            half: true,
        },
        Relation::Partner { married: true },
        Relation::ParentInLaw(2),
        Relation::SiblingInLaw,
        Relation::StepChild(1),
    ];
    for relation in relations {
        assert_eq!(relation.inverse().inverse(), relation);
        assert_eq!(relation.inverse().is_blood(), relation.is_blood());
    }
    assert_eq!(Relation::Ancestor(2).inverse(), Relation::Descendant(2));
    assert_eq!(Relation::ParentInLaw(1).inverse(), Relation::ChildInLaw(1));
    assert_eq!(
        Relation::from_lines(4, 3, false).map(Relation::inverse),
        Relation::from_lines(3, 4, false)
    );
    assert!(!Relation::StepParent(1).is_blood());
}

#[test]
fn the_same_person_and_missing_persons() {
    let tree = cousins_married();
    assert_eq!(kinship(&tree, id(1), id(1)), Some(Kinship::SamePerson));
    assert_eq!(kinship(&tree, id(1), id(99)), None);
    assert_eq!(kinship(&tree, id(99), id(1)), None);
}

#[test]
fn full_siblings_share_their_parents() {
    let tree = cousins_married();
    let (ties, omitted) = blood(&tree, 4, 7);
    assert_eq!(omitted, 0);
    assert_eq!(ties.len(), 1);
    assert_eq!(ties[0].relation, Relation::Sibling { half: false });
    assert_eq!(
        ties[0].chain.nodes(),
        [
            ChainNode::Person(id(4)),
            ChainNode::Couple(id(8), id(9)),
            ChainNode::Person(id(7)),
        ]
    );
    assert_eq!(ties[0].chain.steps(), [Up, Down]);
}

#[test]
fn cousins_who_are_partners_are_named_by_blood() {
    let tree = cousins_married();
    let (ties, _) = blood(&tree, 2, 3);
    assert_eq!(ties.len(), 1);
    assert_eq!(
        ties[0].relation,
        Relation::Cousin {
            degree: 1,
            removed: 0,
            older: false,
            half: false
        }
    );
    assert_eq!(
        ties[0].chain.nodes(),
        [
            ChainNode::Person(id(2)),
            ChainNode::Person(id(4)),
            ChainNode::Couple(id(8), id(9)),
            ChainNode::Person(id(7)),
            ChainNode::Person(id(3)),
        ]
    );
    assert_eq!(ties[0].chain.steps(), [Up, Up, Down, Down]);

    // 7 is the aunt of 2, who is her nephew.
    let (ties, _) = blood(&tree, 2, 7);
    assert_eq!(
        ties[0].relation,
        Relation::Uncle {
            generations: 1,
            half: false
        }
    );
    assert_eq!(
        ties[0].inverse,
        Relation::Nephew {
            generations: 1,
            half: false
        }
    );
}

#[test]
fn a_repeated_ancestor_is_one_tie() {
    let tree = cousins_married();
    // 8 is reached from the root through both parents.
    let (ties, _) = blood(&tree, 1, 8);
    assert_eq!(ties.len(), 1);
    assert_eq!(ties[0].relation, Relation::Ancestor(3));
    assert_eq!(ties[0].chain.steps(), [Up, Up, Up]);
    assert_eq!(
        ties[0].chain.nodes().first(),
        Some(&ChainNode::Person(id(1)))
    );
    assert_eq!(
        ties[0].chain.nodes().last(),
        Some(&ChainNode::Person(id(8)))
    );

    let (ties, _) = blood(&tree, 8, 1);
    assert_eq!(ties[0].relation, Relation::Descendant(3));
    assert_eq!(ties[0].chain.steps(), [Down, Down, Down]);
}

/// Root 1 is the child of 2 and 3, the children of siblings 4 and 5, whose
/// parents 6 and 7 are themselves siblings, the children of 8 and 9.
fn double_cousins() -> FamilyTree {
    build(
        9,
        &[
            (1, First, 2),
            (1, Second, 3),
            (2, First, 4),
            (3, Second, 5),
            (4, First, 6),
            (4, Second, 7),
            (5, First, 6),
            (5, Second, 7),
            (6, First, 8),
            (6, Second, 9),
            (7, First, 8),
            (7, Second, 9),
        ],
    )
}

#[test]
fn pedigree_collapse_gives_several_ties_closest_first() {
    let tree = double_cousins();
    let (ties, omitted) = blood(&tree, 2, 3);
    assert_eq!(omitted, 0);
    let relations: Vec<Relation> = ties.iter().map(|tie| tie.relation).collect();
    assert_eq!(
        relations,
        [
            Relation::Cousin {
                degree: 1,
                removed: 0,
                older: false,
                half: false
            },
            Relation::Cousin {
                degree: 2,
                removed: 0,
                older: false,
                half: false
            },
        ]
    );
    assert_eq!(ties[0].chain.nodes()[2], ChainNode::Couple(id(6), id(7)));
    assert_eq!(ties[1].chain.nodes()[3], ChainNode::Couple(id(8), id(9)));
    // The two lines of the second tie part at once.
    let second = &ties[1].chain;
    assert_eq!(second.steps(), [Up, Up, Up, Down, Down, Down]);
    assert_ne!(second.nodes()[2], second.nodes()[4]);
}

#[test]
fn a_direct_line_can_also_be_a_collateral_tie() {
    let tree = double_cousins();
    // 7 is 2's grandmother, and the sister of 2's grandfather 6.
    let (ties, _) = blood(&tree, 2, 7);
    let relations: Vec<Relation> = ties.iter().map(|tie| tie.relation).collect();
    assert_eq!(
        relations,
        [
            Relation::Ancestor(2),
            Relation::Uncle {
                generations: 2,
                half: false
            },
        ]
    );
    assert_eq!(ties[0].chain.nodes(), person_nodes(&[2, 4, 7]));
}

/// Root 1, parents 2 and 3; 2's parents 4 and 5; 3's parents 6 and 7; 6's
/// father 8.
fn in_laws() -> FamilyTree {
    build(
        8,
        &[
            (1, First, 2),
            (1, Second, 3),
            (2, First, 4),
            (2, Second, 5),
            (3, First, 6),
            (3, Second, 7),
            (6, First, 8),
        ],
    )
}

#[test]
fn partners_are_the_parents_of_a_child() {
    let tie = affinity_tie(&in_laws(), 2, 3);
    assert_eq!(tie.relation, Relation::Partner { married: false });
    assert_eq!(tie.chain.nodes(), person_nodes(&[2, 1, 3]));
    assert_eq!(tie.chain.steps(), [Down, Up]);

    let mut marriage = Event::new(
        EventId::from_raw(1),
        EventKind::Marriage,
        Participants::couple(id(3), id(2)),
    );
    marriage.description = "Fictional".into();
    let married = tree_with_events(8, &[(1, First, 2), (1, Second, 3)], vec![marriage]);
    let tie = affinity_tie(&married, 2, 3);
    assert_eq!(tie.relation, Relation::Partner { married: true });
}

/// 1's father 2 married 3 (not 1's mother) and 1 married 6, both without a
/// child. 3's parents are 4 and 5, also the parents of 7; 3 is the mother of
/// 8 by someone else.
fn childless_marriages() -> FamilyTree {
    let marriage = |raw, a, b| {
        Event::new(
            EventId::from_raw(raw),
            EventKind::Marriage,
            Participants::couple(id(a), id(b)),
        )
    };
    tree_with_events(
        8,
        &[
            (1, First, 2),
            (3, First, 4),
            (3, Second, 5),
            (7, First, 4),
            (7, Second, 5),
            (8, Second, 3),
        ],
        vec![marriage(1, 2, 3), marriage(2, 1, 6)],
    )
}

#[test]
fn spouses_without_a_child_are_side_by_side() {
    let tree = childless_marriages();
    for (first, second) in [(2, 3), (3, 2)] {
        let tie = affinity_tie(&tree, first, second);
        assert_eq!(tie.relation, Relation::Partner { married: true });
        assert_eq!(tie.inverse, Relation::Partner { married: true });
        assert_eq!(tie.chain.nodes(), person_nodes(&[first, second]));
        assert_eq!(tie.chain.steps(), [Spouse]);
    }
}

#[test]
fn in_laws_are_named_through_a_marriage_without_a_child() {
    let tree = childless_marriages();
    let cases = [
        // 1's father's wife, and back.
        (
            1,
            3,
            Relation::StepParent(1),
            vec![1, 2, 3],
            vec![Up, Spouse],
        ),
        (
            3,
            1,
            Relation::StepChild(1),
            vec![3, 2, 1],
            vec![Spouse, Down],
        ),
        // 2's wife's father and sister.
        (
            2,
            4,
            Relation::ParentInLaw(1),
            vec![2, 3, 4],
            vec![Spouse, Up],
        ),
        (
            2,
            7,
            Relation::SiblingInLaw,
            vec![2, 3, 4, 7],
            vec![Spouse, Up, Down],
        ),
        (
            7,
            2,
            Relation::SiblingInLaw,
            vec![7, 4, 3, 2],
            vec![Up, Down, Spouse],
        ),
        (
            4,
            2,
            Relation::ChildInLaw(1),
            vec![4, 3, 2],
            vec![Down, Spouse],
        ),
        // 2's wife's son.
        (
            2,
            8,
            Relation::StepChild(1),
            vec![2, 3, 8],
            vec![Spouse, Down],
        ),
        // 2's daughter's husband, and back.
        (
            2,
            6,
            Relation::ChildInLaw(1),
            vec![2, 1, 6],
            vec![Down, Spouse],
        ),
        (
            6,
            2,
            Relation::ParentInLaw(1),
            vec![6, 1, 2],
            vec![Spouse, Up],
        ),
    ];
    for (first, second, relation, persons, steps) in cases {
        let tie = affinity_tie(&tree, first, second);
        assert_eq!(tie.relation, relation, "{first} → {second}");
        assert_eq!(tie.chain.nodes(), person_nodes(&persons));
        assert_eq!(tie.chain.steps(), steps.as_slice());
    }
}

#[test]
fn a_marriage_without_a_child_is_as_close_as_one_with_a_child() {
    // 2 has a child 1 with 3, and married 4 without a child; 5 is the
    // father of both 3 and 4. 2 is 5's son-in-law through either wife: the
    // first wife, of smaller identifier, wins the tie.
    let marriage = Event::new(
        EventId::from_raw(1),
        EventKind::Marriage,
        Participants::couple(id(2), id(4)),
    );
    let tree = tree_with_events(
        5,
        &[(1, First, 2), (1, Second, 3), (3, First, 5), (4, First, 5)],
        vec![marriage],
    );
    let tie = affinity_tie(&tree, 5, 2);
    assert_eq!(tie.relation, Relation::ChildInLaw(1));
    assert_eq!(tie.chain.nodes(), person_nodes(&[5, 3, 1, 2]));
}

#[test]
fn parents_and_children_in_law() {
    let tree = in_laws();
    let tie = affinity_tie(&tree, 2, 6);
    assert_eq!(tie.relation, Relation::ParentInLaw(1));
    assert_eq!(tie.inverse, Relation::ChildInLaw(1));
    assert_eq!(tie.chain.nodes(), person_nodes(&[2, 1, 3, 6]));
    assert_eq!(tie.chain.steps(), [Down, Up, Up]);

    let tie = affinity_tie(&tree, 6, 2);
    assert_eq!(tie.relation, Relation::ChildInLaw(1));
    assert_eq!(tie.chain.nodes(), person_nodes(&[6, 3, 1, 2]));
    assert_eq!(tie.chain.steps(), [Down, Down, Up]);

    assert_eq!(affinity_tie(&tree, 2, 8).relation, Relation::ParentInLaw(2));
    assert_eq!(affinity_tie(&tree, 8, 2).relation, Relation::ChildInLaw(2));
    // 3 is the partner of 4's son.
    assert_eq!(affinity_tie(&tree, 4, 3).relation, Relation::ChildInLaw(1));
}

#[test]
fn unrelated_persons_meet_at_their_closest_common_descendant() {
    let tree = in_laws();
    let Some(Kinship::Unrelated { chain: Some(chain) }) = kinship(&tree, id(4), id(6)) else {
        panic!("4 and 6 should not be related");
    };
    assert_eq!(chain.nodes(), person_nodes(&[4, 2, 1, 3, 6]));
    assert_eq!(chain.steps(), [Down, Down, Up, Up]);

    // Two persons with no common descendant.
    let apart = build(3, &[(1, First, 2)]);
    assert_eq!(
        kinship(&apart, id(2), id(3)),
        Some(Kinship::Unrelated { chain: None })
    );
}

/// Root 1, parents 2 and 3. 2's parents are 4 and 5; 3's parents are 6 and
/// 7, and 6's parents are 4 and 8: 2 and 6 are half-brothers.
fn half_siblings() -> FamilyTree {
    build(
        8,
        &[
            (1, First, 2),
            (1, Second, 3),
            (2, First, 4),
            (2, Second, 5),
            (3, First, 6),
            (3, Second, 7),
            (6, First, 4),
            (6, Second, 8),
        ],
    )
}

#[test]
fn half_relationships_go_through_one_ancestor() {
    let tree = half_siblings();
    let (ties, _) = blood(&tree, 2, 6);
    assert_eq!(ties[0].relation, Relation::Sibling { half: true });
    assert_eq!(ties[0].chain.nodes(), person_nodes(&[2, 4, 6]));
    // 3 is 2's half-niece, and also his partner: blood ties come first.
    let (ties, _) = blood(&tree, 2, 3);
    assert_eq!(
        ties[0].relation,
        Relation::Nephew {
            generations: 1,
            half: true
        }
    );
}

#[test]
fn step_parents_and_step_children() {
    let tree = half_siblings();
    // 8 is the partner of 2's father, but not 2's mother.
    let tie = affinity_tie(&tree, 2, 8);
    assert_eq!(tie.relation, Relation::StepParent(1));
    assert_eq!(tie.chain.nodes(), person_nodes(&[2, 4, 6, 8]));
    assert_eq!(tie.chain.steps(), [Up, Down, Up]);
    assert_eq!(affinity_tie(&tree, 8, 2).relation, Relation::StepChild(1));
    // 6 is the son of 5's partner 4, but not her son.
    let tie = affinity_tie(&tree, 5, 6);
    assert_eq!(tie.relation, Relation::StepChild(1));
    assert_eq!(tie.chain.steps(), [Down, Up, Down]);
}

#[test]
fn the_closest_tie_by_marriage_wins() {
    let tree = half_siblings();
    // 7 is the partner of 2's half-brother 6, and the mother of 2's
    // partner 3: mother-in-law is closer.
    let tie = affinity_tie(&tree, 2, 7);
    assert_eq!(tie.relation, Relation::ParentInLaw(1));
}

#[test]
fn siblings_in_law_from_both_sides() {
    // 3 and 4 are the children of 2; 4 and 5 are the parents of 1.
    let tree = build(
        5,
        &[(1, First, 4), (1, Second, 5), (3, First, 2), (4, First, 2)],
    );
    // 3 is the sister of 5's partner 4.
    let tie = affinity_tie(&tree, 5, 3);
    assert_eq!(tie.relation, Relation::SiblingInLaw);
    assert_eq!(tie.chain.nodes(), person_nodes(&[5, 1, 4, 2, 3]));
    assert_eq!(tie.chain.steps(), [Down, Up, Up, Down]);
    // 5 is the partner of 3's brother 4.
    let tie = affinity_tie(&tree, 3, 5);
    assert_eq!(tie.relation, Relation::SiblingInLaw);
    assert_eq!(tie.chain.nodes(), person_nodes(&[3, 2, 4, 1, 5]));
    assert_eq!(tie.chain.steps(), [Up, Down, Down, Up]);
}

#[test]
fn ties_beyond_the_limit_are_counted() {
    // 1 and 2 each have a line of fathers, 3.. and 33..; the k-th father on
    // both lines has the same mother: a tie per mother.
    let depth = 25_i64;
    let mut links = Vec::new();
    let first_line = |k: i64| if k == 0 { 1 } else { 2 + k };
    let second_line = |k: i64| if k == 0 { 2 } else { 2 + depth + k };
    let mother = |k: i64| 2 + 2 * depth + k;
    for k in 0..depth {
        links.push((first_line(k), First, first_line(k + 1)));
        links.push((second_line(k), First, second_line(k + 1)));
    }
    for k in 1..=depth {
        links.push((first_line(k), Second, mother(k)));
        links.push((second_line(k), Second, mother(k)));
    }
    let tree = build(2 + 3 * depth, &links);
    let (ties, omitted) = blood(&tree, 1, 2);
    assert_eq!(ties.len(), MAX_TIES);
    assert_eq!(omitted, usize::try_from(depth).unwrap() - MAX_TIES);
    // Closest first: half first cousins, then half second cousins...
    for (index, tie) in ties.iter().enumerate() {
        assert_eq!(
            tie.relation,
            Relation::Cousin {
                degree: u32::try_from(index + 1).unwrap(),
                removed: 0,
                older: false,
                half: true
            }
        );
    }
}

#[test]
fn the_calculator_is_fast_on_large_trees() {
    let tree = generate(GeneratorConfig {
        generations: 15,
        parent_probability: 100,
        ..GeneratorConfig::default()
    })
    .unwrap();
    let root = tree.root();
    // The deepest ancestor of the first line, and one of the other side.
    let deepest = std::iter::successors(Some(root), |person| tree.parents(*person).first)
        .last()
        .unwrap();
    let other = std::iter::successors(tree.parents(root).second, |person| {
        tree.parents(*person).second
    })
    .last()
    .unwrap();
    let start = std::time::Instant::now();
    let (ties, _) = blood(&tree, root.raw(), deepest.raw());
    assert_eq!(ties[0].relation, Relation::Ancestor(14));
    assert!(matches!(
        kinship(&tree, deepest, other),
        Some(Kinship::Unrelated { chain: Some(_) })
    ));
    let elapsed = start.elapsed();
    // Generous bound: debug builds are much slower than release builds.
    assert!(
        elapsed.as_millis() < 2_000,
        "the calculator took {elapsed:?}"
    );
}
