use std::collections::HashMap;

use geneiced_core::generator::{GeneratorConfig, generate};
use geneiced_core::{FamilyTree, Operation, ParentSlot, Person, PersonId, Sosa};

use super::*;

const EPSILON: f32 = 1e-3;

fn id(raw: i64) -> PersonId {
    PersonId::from_raw(raw)
}

fn sosa(value: u64) -> Sosa {
    Sosa::new(value).unwrap()
}

/// A tree whose root is person 1, with `persons` more persons (ids 2 and
/// up) and the given `(child, slot, parent)` links.
fn tree(persons: i64, links: &[(i64, ParentSlot, i64)]) -> FamilyTree {
    let mut tree = FamilyTree::new("Test", Person::new(id(0)));
    let operations: Vec<Operation> = (0..persons)
        .map(|_| Operation::InsertPerson(Person::new(tree.new_person_id())))
        .collect();
    tree.apply_all(&operations).unwrap();
    for (child, slot, parent) in links {
        tree.link_parent(id(*child), *slot, id(*parent)).unwrap();
    }
    tree
}

use ParentSlot::{First, Second};

/// Root 1, parents 2 and 3, grandparents 4 to 7 (classic numbering).
fn three_generations() -> FamilyTree {
    tree(
        6,
        &[
            (1, First, 2),
            (1, Second, 3),
            (2, First, 4),
            (2, Second, 5),
            (3, First, 6),
            (3, Second, 7),
        ],
    )
}

fn layout_of(tree: &FamilyTree, selected: PersonId, sosa_number: Option<Sosa>) -> TreeLayout {
    TreeLayout::build(
        tree,
        &TreeViewRequest::new(selected, sosa_number),
        TreeViewConfig::default(),
    )
    .unwrap()
}

fn node_of(layout: &TreeLayout, person: i64) -> &Node {
    layout.node(layout.find(id(person)).unwrap()).unwrap()
}

/// Checks the properties every layout must have.
fn check_invariants(layout: &TreeLayout, tree: &FamilyTree) {
    let config = layout.config();
    // Cards of a row never overlap and keep at least the couple gap.
    for row in &layout.rows {
        let nodes = &layout.nodes[row.nodes.clone()];
        for node in nodes {
            assert_eq!(node.rect.y, row.top);
            assert!(node.rect.height <= row.height);
        }
        for pair in nodes.windows(2) {
            let gap = pair[1].rect.x - pair[0].rect.right();
            assert!(
                gap >= config.couple_gap - EPSILON,
                "overlap in row {}: gap {gap}",
                row.top
            );
        }
    }
    // Rows go from top to bottom, the generation gap between them.
    for pair in layout.rows.windows(2) {
        let gap = pair[1].top - (pair[0].top + pair[0].height);
        assert!((gap - config.generation_gap).abs() < EPSILON, "gap {gap}");
    }
    // Sosa numbers designate the persons drawn, and ancestors sit above their
    // child: the first slot on the left, the second on the right, or right
    // above when alone.
    let by_sosa: HashMap<&Sosa, &Node> = layout
        .nodes()
        .iter()
        .filter_map(|node| node.sosa.as_ref().map(|sosa| (sosa, node)))
        .collect();
    for node in layout.nodes() {
        let Some(number) = &node.sosa else { continue };
        assert_eq!(number.resolve(tree), Some(node.person), "{number}");
        if node.role != Role::Ancestor {
            continue;
        }
        let child = by_sosa[&number.child().unwrap()];
        assert_eq!(child.generation, node.generation - 1);
        let alone = tree.parents(child.person).iter().count() == 1;
        let (x, child_x) = (node.rect.center_x(), child.rect.center_x());
        match (alone, number.slot().unwrap()) {
            (true, _) => assert!((x - child_x).abs() < EPSILON),
            (false, First) => assert!(x < child_x),
            (false, Second) => assert!(x > child_x),
        }
    }
    // Bounds contain every card.
    for node in layout.nodes() {
        assert_eq!(layout.bounds().union(&node.rect), layout.bounds());
    }
}

#[test]
fn a_lone_root_person() {
    let tree = tree(0, &[]);
    let layout = layout_of(&tree, id(1), Some(Sosa::ROOT));
    assert_eq!(layout.nodes().len(), 1);
    let node = layout.node(layout.selected()).unwrap();
    assert_eq!(node.person, id(1));
    assert_eq!(node.role, Role::Selected);
    assert_eq!(node.sosa, Some(Sosa::ROOT));
    assert_eq!(node.rect.center_x(), 0.0);
    assert_eq!(node.rect.y, 0.0);
    assert_eq!(layout.generations(), 0);
    assert!(layout.segments().is_empty());
    assert!(!layout.truncated());
}

#[test]
fn unknown_persons_have_no_layout() {
    let tree = tree(0, &[]);
    let request = TreeViewRequest::new(id(42), None);
    assert!(TreeLayout::build(&tree, &request, TreeViewConfig::default()).is_none());
}

#[test]
fn parents_are_drawn_above_with_the_first_slot_on_the_left() {
    let tree = three_generations();
    let layout = layout_of(&tree, id(1), Some(Sosa::ROOT));
    check_invariants(&layout, &tree);
    assert_eq!(layout.nodes().len(), 7);
    assert_eq!(layout.generations(), 2);
    for person in 1..=7 {
        assert_eq!(node_of(&layout, person).sosa, Some(sosa(person as u64)));
    }
    let (father, mother) = (node_of(&layout, 2), node_of(&layout, 3));
    assert!(father.rect.center_x() < 0.0 && mother.rect.center_x() > 0.0);
    assert!((father.rect.center_x() + mother.rect.center_x()).abs() < EPSILON);
    assert!(father.rect.y < 0.0);
    assert_eq!(node_of(&layout, 4).generation, 2);
    // Three families of 4 segments: two parents, one child, one bar.
    assert_eq!(layout.segments().len(), 12);
}

#[test]
fn subtrees_of_different_depths_are_packed() {
    // The father's line goes up 4 generations; the mother has no parents.
    // The father's ancestors may extend above the mother: only generation 1
    // constrains the distance between the parents.
    let tree = tree(
        6,
        &[
            (1, First, 2),
            (1, Second, 3),
            (2, First, 4),
            (2, Second, 5),
            (4, First, 6),
            (4, Second, 7),
        ],
    );
    let layout = layout_of(&tree, id(1), Some(Sosa::ROOT));
    check_invariants(&layout, &tree);
    let config = layout.config();
    let distance = node_of(&layout, 3).rect.center_x() - node_of(&layout, 2).rect.center_x();
    assert!((distance - (config.card.width + config.couple_gap)).abs() < EPSILON);
}

#[test]
fn generated_trees_keep_every_invariant() {
    for (generations, parent_probability, seed) in [(7, 100, 1), (9, 75, 2), (10, 60, 3)] {
        let tree = generate(GeneratorConfig {
            generations,
            parent_probability,
            seed,
        })
        .unwrap();
        let layout = layout_of(&tree, tree.root(), Some(Sosa::ROOT));
        assert_eq!(layout.nodes().len(), tree.person_count());
        check_invariants(&layout, &tree);
    }
}

#[test]
fn a_subtree_keeps_its_shape_whoever_is_selected() {
    let tree = generate(GeneratorConfig {
        generations: 7,
        parent_probability: 80,
        seed: 9,
    })
    .unwrap();
    let from_root = layout_of(&tree, tree.root(), Some(Sosa::ROOT));
    let father = tree.parents(tree.root()).first.unwrap();
    let from_father = layout_of(&tree, father, Some(sosa(2)));
    let shift = node_of(&from_root, father.raw()).rect.center_x()
        - node_of(&from_father, father.raw()).rect.center_x();
    for node in from_father
        .nodes()
        .iter()
        .filter(|node| node.role == Role::Ancestor)
    {
        let in_root = from_root
            .nodes()
            .iter()
            .find(|other| other.sosa == node.sosa)
            .unwrap();
        assert!((in_root.rect.center_x() - node.rect.center_x() - shift).abs() < EPSILON);
        assert_eq!(in_root.generation, node.generation + 1);
    }
}

#[test]
fn repeated_ancestors_are_drawn_at_each_place() {
    // Person 4 is the father of both 2 and 3: Sosa numbers 4 and 6.
    let tree = tree(
        3,
        &[(1, First, 2), (1, Second, 3), (2, First, 4), (3, First, 4)],
    );
    let layout = layout_of(&tree, id(1), Some(Sosa::ROOT));
    check_invariants(&layout, &tree);
    assert_eq!(layout.nodes().len(), 5);
    let occurrences = layout.occurrences(id(4));
    assert_eq!(occurrences.len(), 2);
    let numbers: Vec<_> = occurrences
        .iter()
        .map(|node| layout.node(*node).unwrap().sosa.clone().unwrap())
        .collect();
    assert_eq!(numbers, [sosa(4), sosa(6)]);
    assert_eq!(layout.next_occurrence(occurrences[0]), Some(occurrences[1]));
    assert_eq!(layout.next_occurrence(occurrences[1]), Some(occurrences[0]));
    assert!(layout.occurrences(id(2)).is_empty());
    assert_eq!(layout.next_occurrence(layout.find(id(2)).unwrap()), None);
}

#[test]
fn the_generation_limit_stops_the_ancestors() {
    let tree = generate(GeneratorConfig {
        generations: 6,
        parent_probability: 100,
        seed: 4,
    })
    .unwrap();
    let request = TreeViewRequest {
        max_generations: Some(2),
        ..TreeViewRequest::new(tree.root(), Some(Sosa::ROOT))
    };
    let layout = TreeLayout::build(&tree, &request, TreeViewConfig::default()).unwrap();
    check_invariants(&layout, &tree);
    assert_eq!(layout.generations(), 2);
    assert_eq!(layout.nodes().len(), 7);
    assert!(!layout.truncated());
}

#[test]
fn the_node_budget_cuts_whole_generations() {
    let tree = generate(GeneratorConfig {
        generations: 8,
        parent_probability: 100,
        seed: 5,
    })
    .unwrap();
    let request = TreeViewRequest {
        node_budget: 100,
        ..TreeViewRequest::new(tree.root(), Some(Sosa::ROOT))
    };
    let layout = TreeLayout::build(&tree, &request, TreeViewConfig::default()).unwrap();
    check_invariants(&layout, &tree);
    assert!(layout.truncated());
    // 1 + 2 + 4 + 8 + 16 + 32 = 63 nodes; the next generation would exceed.
    assert_eq!(layout.generations(), 5);
    assert_eq!(layout.nodes().len(), 63);
}

#[test]
fn taller_cards_push_the_rows_apart() {
    let tree = three_generations();
    let config = TreeViewConfig::default();
    let tall = config.card.height + 36.0;
    // The father and his father are taller; a height below the configured
    // one is not used.
    let layout = TreeLayout::build_with_heights(
        &tree,
        &TreeViewRequest::new(id(2), Some(sosa(2))),
        config,
        |person| {
            if [id(2), id(4)].contains(&person) {
                tall
            } else {
                1.0
            }
        },
    )
    .unwrap();
    check_invariants(&layout, &tree);
    let (selected, partner) = (node_of(&layout, 2), node_of(&layout, 3));
    let (grandfather, grandmother) = (node_of(&layout, 4), node_of(&layout, 5));
    let child = node_of(&layout, 1);
    assert_eq!((selected.rect.y, selected.rect.height), (0.0, tall));
    assert_eq!(
        (partner.rect.y, partner.rect.height),
        (0.0, config.card.height)
    );
    assert_eq!(child.rect.height, config.card.height);
    // The rows are as tall as their tallest card.
    assert!((child.rect.y - (tall + config.generation_gap)).abs() < EPSILON);
    assert!((grandfather.rect.y + config.generation_gap + tall).abs() < EPSILON);
    assert_eq!(grandmother.rect.y, grandfather.rect.y);
    // Each parent's line starts at the bottom of their own card, the
    // horizontal line in the middle of the gap under the row.
    let middle = tall + config.generation_gap / 2.0;
    for parent in [selected, partner] {
        let x = parent.rect.center_x();
        assert!(
            layout.segments().iter().any(|segment| segment.from
                == Point::new(x, parent.rect.bottom())
                && (segment.to.y - middle).abs() < EPSILON),
            "{:?}",
            parent.person
        );
    }
    // The bottom of a tall card is found under the pointer; the same height
    // beside a shorter card of the row is empty.
    let low = tall - 5.0;
    assert_eq!(
        layout.node_at(Point::new(selected.rect.center_x(), low)),
        layout.find(id(2))
    );
    assert_eq!(
        layout.node_at(Point::new(partner.rect.center_x(), low)),
        None
    );
    let strip = Rect::new(-1000.0, low, 2000.0, 1.0);
    let found: Vec<NodeId> = layout.nodes_in(strip).collect();
    assert!(found.contains(&layout.find(id(2)).unwrap()));
}

#[test]
fn the_partner_and_children_are_shown_beside_and_below() {
    let tree = three_generations();
    // The father: his partner on the right, the root person below.
    let layout = layout_of(&tree, id(2), Some(sosa(2)));
    check_invariants(&layout, &tree);
    assert_eq!(layout.nodes().len(), 5);
    let selected = layout.node(layout.selected()).unwrap();
    assert_eq!((selected.person, selected.role), (id(2), Role::Selected));
    assert_eq!(selected.sosa, Some(sosa(2)));
    let partner = node_of(&layout, 3);
    assert_eq!(partner.role, Role::Partner);
    assert_eq!(partner.sosa, Some(sosa(3)));
    assert_eq!(partner.generation, 0);
    assert!(partner.rect.center_x() > 0.0);
    let child = node_of(&layout, 1);
    assert_eq!(child.role, Role::Child);
    assert_eq!(child.sosa, Some(Sosa::ROOT));
    assert_eq!(child.generation, -1);
    assert!(child.rect.y > selected.rect.bottom());
    // The child is centred under the couple.
    let couple = (selected.rect.center_x() + partner.rect.center_x()) / 2.0;
    assert!((child.rect.center_x() - couple).abs() < EPSILON);
    // The partner's own ancestors are not shown.
    assert!(layout.find(id(6)).is_none());

    // The mother: her partner on the left.
    let layout = layout_of(&tree, id(3), Some(sosa(3)));
    assert!(node_of(&layout, 2).rect.center_x() < 0.0);
    assert_eq!(node_of(&layout, 2).sosa, Some(sosa(2)));
}

#[test]
fn several_children_with_different_partners() {
    // Person 2 is the father of the root person (with 3) and of 3 (with 4):
    // two families below him.
    let tree = tree(
        3,
        &[(1, First, 2), (1, Second, 3), (3, First, 2), (3, Second, 4)],
    );
    let layout = layout_of(&tree, id(2), Some(sosa(2)));
    check_invariants(&layout, &tree);
    let children: Vec<&Node> = layout
        .nodes()
        .iter()
        .filter(|node| node.role == Role::Child)
        .collect();
    assert_eq!(children.len(), 2);
    let partners: Vec<&Node> = layout
        .nodes()
        .iter()
        .filter(|node| node.role == Role::Partner)
        .collect();
    assert_eq!(partners.len(), 2);
    // Both partners are on the right: person 2 is the first parent of both.
    assert!(partners.iter().all(|node| node.rect.center_x() > 0.0));
    // The root person is the child along the line; the other child and the
    // other partner get their smallest numbers.
    assert_eq!(node_of(&layout, 1).sosa, Some(Sosa::ROOT));
    let other_child = children.iter().find(|node| node.person == id(3)).unwrap();
    assert_eq!(other_child.sosa, Some(sosa(3)));
    assert_eq!(node_of(&layout, 4).sosa, Some(sosa(7)));
    // Person 3 appears as partner and as child.
    assert_eq!(layout.occurrences(id(3)).len(), 2);
}

#[test]
fn a_stale_line_gives_no_numbers() {
    let tree = three_generations();
    // Sosa 3 designates person 3, not person 2.
    let layout = layout_of(&tree, id(2), Some(sosa(3)));
    assert!(layout.nodes().iter().all(|node| node.sosa.is_none()));
}

#[test]
fn hit_testing_and_visible_queries() {
    let tree = generate(GeneratorConfig {
        generations: 7,
        parent_probability: 85,
        seed: 6,
    })
    .unwrap();
    let layout = layout_of(&tree, tree.root(), Some(Sosa::ROOT));
    for (index, node) in layout.nodes().iter().enumerate() {
        assert_eq!(
            layout.node_at(node.rect.center()),
            Some(NodeId::from_index(index))
        );
    }
    let selected = layout.node(layout.selected()).unwrap().rect;
    assert_eq!(
        layout.node_at(Point::new(0.0, selected.bottom() + 5.0)),
        None
    );
    assert_eq!(
        layout.node_at(Point::new(selected.right() + 1.0, 10.0)),
        None
    );

    let bounds = layout.bounds();
    let areas = [
        Rect::new(-400.0, -600.0, 800.0, 500.0),
        Rect::new(bounds.x, bounds.y, 300.0, 300.0),
        bounds,
        Rect::new(bounds.right() + 10.0, 0.0, 100.0, 100.0),
    ];
    for area in areas {
        let mut found: Vec<NodeId> = layout.nodes_in(area).collect();
        found.sort();
        let expected: Vec<NodeId> = (0..layout.nodes().len())
            .map(NodeId::from_index)
            .filter(|id| layout.node(*id).unwrap().rect.intersects(&area))
            .collect();
        assert_eq!(found, expected);

        let segments = layout.segments_in(area).count();
        let expected = layout
            .segments()
            .iter()
            .filter(|segment| segment.bounds().intersects(&area))
            .count();
        assert_eq!(segments, expected);
    }
}

#[test]
fn large_trees_are_laid_out_quickly() {
    let tree = generate(GeneratorConfig {
        generations: 16,
        parent_probability: 100,
        seed: 7,
    })
    .unwrap();
    let start = std::time::Instant::now();
    let layout = layout_of(&tree, tree.root(), Some(Sosa::ROOT));
    let elapsed = start.elapsed();
    assert_eq!(layout.nodes().len(), tree.person_count());
    // Generous bound: debug builds are much slower than release builds.
    assert!(elapsed.as_secs() < 10, "layout took {elapsed:?}");
}

#[test]
fn very_deep_lines_do_not_overflow() {
    let depth = 5_000;
    let links: Vec<(i64, ParentSlot, i64)> =
        (1..depth).map(|child| (child, First, child + 1)).collect();
    let tree = tree(depth - 1, &links);
    let layout = layout_of(&tree, id(1), Some(Sosa::ROOT));
    assert_eq!(layout.generations(), u32::try_from(depth - 1).unwrap());
    let top = node_of(&layout, depth);
    assert_eq!(top.sosa.as_ref().unwrap().generation(), 4_999);
    assert!((top.rect.center_x()).abs() < EPSILON);
}

/// Root 1 with parents 2 and 3; full siblings 4 (born before the root) and
/// 5 (born after); 6, a child of 2 alone born first, is a half-sibling.
fn siblings_tree() -> FamilyTree {
    let mut tree = tree(5, &[(1, First, 2), (1, Second, 3)]);
    let family = tree.family_of(id(1));
    for raw in [4, 5] {
        tree.apply(&Operation::SetChildFamily {
            child: id(raw),
            old: None,
            new: family,
        })
        .unwrap();
    }
    tree.link_parent(id(6), First, id(2)).unwrap();
    for (raw, year) in [(1, 1850), (4, 1848), (5, 1853), (6, 1840)] {
        let event = geneiced_core::Event {
            date: Date::exact(year, 1, 1).unwrap(),
            ..geneiced_core::Event::new(
                tree.new_event_id(),
                EventKind::Birth,
                geneiced_core::Participants::single(id(raw)),
            )
        };
        tree.apply(&Operation::InsertEvent(event)).unwrap();
    }
    tree
}

#[test]
fn siblings_are_drawn_beside_the_selected_person_in_birth_order() {
    let tree = siblings_tree();
    let hidden = TreeLayout::build(
        &tree,
        &TreeViewRequest::new(id(1), Some(Sosa::ROOT)),
        TreeViewConfig::default(),
    )
    .unwrap();
    assert!(hidden.find(id(4)).is_none());

    let request = TreeViewRequest {
        show_close_relatives: true,
        ..TreeViewRequest::new(id(1), Some(Sosa::ROOT))
    };
    let layout = TreeLayout::build(&tree, &request, TreeViewConfig::default()).unwrap();
    let node = |raw| layout.node(layout.find(id(raw)).unwrap()).unwrap();
    for raw in [4, 5, 6] {
        assert_eq!(node(raw).role, Role::Sibling);
        assert_eq!(node(raw).generation, 0);
        assert_eq!(node(raw).sosa, None);
    }
    let x = |raw| node(raw).rect.center_x();
    assert!(x(6) < x(4) && x(4) < x(1) && x(1) < x(5));
    // Every sibling is reached by a connector from above.
    for raw in [4, 5, 6] {
        let card = node(raw).rect;
        assert!(
            layout
                .segments()
                .iter()
                .any(|segment| segment.to == Point::new(card.center_x(), card.y)),
            "{raw}"
        );
    }
}

#[test]
fn partners_are_placed_past_the_siblings() {
    let mut tree = siblings_tree();
    // A child of the root person with partner 7.
    tree.apply_all(&[
        Operation::InsertPerson(Person::new(id(7))),
        Operation::InsertPerson(Person::new(id(8))),
    ])
    .unwrap();
    tree.link_parent(id(8), First, id(1)).unwrap();
    tree.link_parent(id(8), Second, id(7)).unwrap();
    let request = TreeViewRequest {
        show_close_relatives: true,
        ..TreeViewRequest::new(id(1), Some(Sosa::ROOT))
    };
    let layout = TreeLayout::build(&tree, &request, TreeViewConfig::default()).unwrap();
    let x = |raw| {
        layout
            .node(layout.find(id(raw)).unwrap())
            .unwrap()
            .rect
            .center_x()
    };
    // The root person is in the first slot: the partner is on the right,
    // past the sibling born after them.
    assert!(x(7) > x(5));
    let rows_overlap = layout.nodes().windows(2).any(|pair| {
        pair[0].generation == pair[1].generation && pair[0].rect.intersects(&pair[1].rect)
    });
    assert!(!rows_overlap);
}

#[test]
fn uncles_and_aunts_are_drawn_beside_the_parents() {
    let mut tree = siblings_tree();
    // The father 2 has a father 7; 8 is his full brother, 9 his
    // half-sister through 7. The mother 3 has a sister 10, their parents
    // unknown.
    for raw in 7..=10 {
        tree.apply(&Operation::InsertPerson(Person::new(id(raw))))
            .unwrap();
    }
    tree.link_parent(id(2), First, id(7)).unwrap();
    tree.apply(&Operation::SetChildFamily {
        child: id(8),
        old: None,
        new: tree.family_of(id(2)),
    })
    .unwrap();
    tree.link_parent(id(9), First, id(7)).unwrap();
    let sisters = geneiced_core::Family::new(tree.new_family_id());
    tree.apply_all(&[
        Operation::InsertFamily(sisters),
        Operation::SetChildFamily {
            child: id(3),
            old: None,
            new: Some(sisters.id),
        },
        Operation::SetChildFamily {
            child: id(10),
            old: None,
            new: Some(sisters.id),
        },
    ])
    .unwrap();
    for (raw, year) in [(8, 1820), (9, 1825)] {
        let event = geneiced_core::Event {
            date: Date::exact(year, 1, 1).unwrap(),
            ..geneiced_core::Event::new(
                tree.new_event_id(),
                EventKind::Birth,
                geneiced_core::Participants::single(id(raw)),
            )
        };
        tree.apply(&Operation::InsertEvent(event)).unwrap();
    }

    let hidden = TreeLayout::build(
        &tree,
        &TreeViewRequest::new(id(1), Some(Sosa::ROOT)),
        TreeViewConfig::default(),
    )
    .unwrap();
    assert!(hidden.find(id(8)).is_none());

    let request = TreeViewRequest {
        show_close_relatives: true,
        ..TreeViewRequest::new(id(1), Some(Sosa::ROOT))
    };
    let layout = TreeLayout::build(&tree, &request, TreeViewConfig::default()).unwrap();
    let node = |raw| layout.node(layout.find(id(raw)).unwrap()).unwrap();
    for raw in [8, 9, 10] {
        assert_eq!(node(raw).role, Role::ParentSibling, "{raw}");
        assert_eq!(node(raw).generation, 1);
    }
    let x = |raw| node(raw).rect.center_x();
    // The father's siblings on his left in birth order, the mother's on
    // her right.
    assert!(x(8) < x(9) && x(9) < x(2));
    assert!(x(10) > x(3));
    // The full brother shares the grandfather's connector, the
    // half-sister hangs from him.
    for raw in [8, 9] {
        let card = node(raw).rect;
        assert!(
            layout
                .segments()
                .iter()
                .any(|segment| segment.to == Point::new(card.center_x(), card.y)),
            "{raw}"
        );
    }
    let rows_overlap = layout.nodes().windows(2).any(|pair| {
        pair[0].generation == pair[1].generation && pair[0].rect.intersects(&pair[1].rect)
    });
    assert!(!rows_overlap);
}
