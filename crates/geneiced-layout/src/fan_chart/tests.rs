use std::f32::consts::FRAC_PI_2;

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

/// The fan of `selected`, numbered from the root when `selected` is the
/// root; `request` adjusts the request.
fn fan_of(
    tree: &FamilyTree,
    selected: PersonId,
    request: impl FnOnce(&mut TreeViewRequest),
) -> FanLayout {
    let sosa = (selected == tree.root()).then_some(Sosa::ROOT);
    let mut fan_request = TreeViewRequest::new(selected, sosa);
    request(&mut fan_request);
    FanLayout::build(tree, &fan_request, FanChartConfig::default()).unwrap()
}

fn node_of(layout: &FanLayout, person: i64) -> &FanNode {
    layout.node(layout.find(id(person)).unwrap()).unwrap()
}

fn close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < EPSILON && (a.y - b.y).abs() < EPSILON
}

/// Points spread over a cell, edges excluded.
fn samples(cell: &Cell) -> Vec<Point> {
    let mut points = Vec::new();
    for radius_step in 1..4 {
        let fraction = radius_step as f32 / 4.0;
        let radius = cell.inner_radius + (cell.outer_radius - cell.inner_radius) * fraction;
        for turn_step in 1..8 {
            let turn = cell.start + (cell.end - cell.start) * f64::from(turn_step) / 8.0;
            points.push(polar(radius, turn));
        }
    }
    points
}

#[test]
fn rings_follow_each_other() {
    let config = FanChartConfig::default();
    assert_eq!(config.ring(0), (0.0, config.center_radius));
    for generation in 0..40 {
        let (inner, outer) = config.ring(generation);
        assert!(outer > inner);
        assert_eq!(config.ring(generation + 1).0, outer);
        assert_eq!(config.generation_at((inner + outer) / 2.0), generation);
        if generation > 0 {
            assert_eq!(config.generation_at(inner + 0.01), generation);
        }
        assert_eq!(config.generation_at(outer - 0.01), generation);
    }
    // Inner rings, then the wider outer rings.
    let (inner, outer) = config.ring(1);
    assert_eq!(outer - inner, config.inner_ring);
    let (inner, outer) = config.ring(config.first_radial_generation);
    assert_eq!(outer - inner, config.outer_ring);
}

#[test]
fn angles_go_clockwise_from_the_bottom() {
    assert!(close(polar(10.0, 0.0), Point::new(0.0, 10.0)));
    assert!(close(polar(10.0, 0.25), Point::new(-10.0, 0.0)));
    assert!(close(polar(10.0, 0.5), Point::new(0.0, -10.0)));
    assert!(close(polar(10.0, 0.75), Point::new(10.0, 0.0)));
    for step in 0..64 {
        let turn = f64::from(step) / 64.0;
        assert!((turn_of(polar(50.0, turn)) - turn).abs() < 1e-6);
    }
    assert!(turn_of(Point::new(0.001, 10.0)) > 0.99);
}

#[test]
fn parents_split_their_child_s_angle() {
    let tree = three_generations();
    let layout = fan_of(&tree, tree.root(), |_| {});
    assert_eq!(layout.generations(), 2);
    assert_eq!(layout.nodes().len(), 7);
    let selected = layout.node(layout.selected()).unwrap();
    assert_eq!(selected.person, tree.root());
    assert!(selected.cell.is_disc());

    // The first parent's side is the left half.
    let expected = [
        (2, 0.0, 0.5, 2),
        (3, 0.5, 1.0, 3),
        (4, 0.0, 0.25, 4),
        (5, 0.25, 0.5, 5),
        (6, 0.5, 0.75, 6),
        (7, 0.75, 1.0, 7),
    ];
    for (person, start, end, number) in expected {
        let node = node_of(&layout, person);
        assert_eq!(
            (node.cell.start, node.cell.end),
            (start, end),
            "person {person}"
        );
        assert_eq!(node.sosa, Some(sosa(number)));
        assert_eq!(node.generation, if number < 4 { 1 } else { 2 });
    }
    assert!(node_of(&layout, 2).cell.center().x < 0.0);
    assert!(node_of(&layout, 3).cell.center().x > 0.0);
    // Missing parents leave empty cells, up to the deepest generation.
    assert_eq!(layout.empty_slots().len(), 8);
    assert_eq!(layout.rings(), 3);
    assert!(
        layout
            .empty_slots()
            .iter()
            .all(|slot| slot.cell.generation == 3)
    );
}

#[test]
fn points_find_their_cell() {
    let tree = tree(3, &[(1, First, 2), (2, Second, 3)]);
    let layout = fan_of(&tree, tree.root(), |_| {});
    assert_eq!(
        layout.hit(Point::ORIGIN),
        Some(FanHit::Node(layout.selected()))
    );
    for node in layout.nodes() {
        for point in samples(&node.cell) {
            assert_eq!(
                layout
                    .node_at(point)
                    .map(|id| layout.node(id).unwrap().person),
                Some(node.person)
            );
        }
    }
    for (index, slot) in layout.empty_slots().iter().enumerate() {
        for point in samples(&slot.cell) {
            assert_eq!(layout.hit(point), Some(FanHit::Empty(index)));
            assert_eq!(layout.node_at(point), None);
        }
    }
    // The root's second parent, the father's first parent and the
    // grandmother's two parents are missing.
    let slots: Vec<(PersonId, ParentSlot, u32)> = layout
        .empty_slots()
        .iter()
        .map(|slot| {
            (
                layout.node(slot.child).unwrap().person,
                slot.slot,
                slot.cell.generation,
            )
        })
        .collect();
    assert_eq!(
        slots,
        [
            (id(1), Second, 1),
            (id(2), First, 2),
            (id(3), First, 3),
            (id(3), Second, 3),
        ]
    );
    // Beyond the last ring there is nothing.
    let (_, outer) = layout.config().ring(layout.rings());
    assert_eq!(layout.hit(Point::new(0.0, -(outer + 1.0))), None);
    // Under an empty cell, the next ring is empty.
    let (inner, _) = layout.config().ring(2);
    assert_eq!(layout.hit(polar(inner + 5.0, 0.6)), None);
}

#[test]
fn the_generation_limit_stops_the_fan_and_its_empty_cells() {
    let tree = three_generations();
    let layout = fan_of(&tree, tree.root(), |request| {
        request.max_generations = Some(1)
    });
    assert_eq!(layout.generations(), 1);
    assert_eq!(layout.rings(), 1);
    assert_eq!(layout.nodes().len(), 3);
    assert!(layout.empty_slots().is_empty());
    assert!(!layout.truncated());
    let (_, outer) = layout.config().ring(1);
    assert_eq!(
        layout.bounds(),
        Rect::new(-outer, -outer, 2.0 * outer, 2.0 * outer)
    );

    // A limit beyond the known ancestors shows one ring of empty cells.
    let layout = fan_of(&tree, tree.root(), |request| {
        request.max_generations = Some(5)
    });
    assert_eq!(layout.rings(), 3);
    assert_eq!(layout.generations(), 2);

    // A person without parents: one ring of two empty cells.
    let layout = fan_of(&tree, id(7), |_| {});
    assert_eq!(layout.nodes().len(), 1);
    assert_eq!(layout.empty_slots().len(), 2);
    assert_eq!(layout.node(layout.selected()).unwrap().sosa, None);
}

#[test]
fn the_node_budget_cuts_whole_generations() {
    let tree = three_generations();
    let layout = fan_of(&tree, tree.root(), |request| request.node_budget = 5);
    assert!(layout.truncated());
    assert_eq!(layout.generations(), 1);
    // Parents left out by the budget are not shown as missing.
    assert!(layout.empty_slots().is_empty());
}

#[test]
fn repeated_ancestors_are_drawn_on_each_line() {
    // Persons 2 and 3 share their father 4 (pedigree collapse).
    let tree = tree(
        3,
        &[(1, First, 2), (1, Second, 3), (2, First, 4), (3, First, 4)],
    );
    let layout = fan_of(&tree, tree.root(), |_| {});
    let occurrences = layout.occurrences(id(4));
    assert_eq!(occurrences.len(), 2);
    let numbers: Vec<_> = occurrences
        .iter()
        .map(|node| layout.node(*node).unwrap().sosa.clone())
        .collect();
    assert_eq!(numbers, [Some(sosa(4)), Some(sosa(6))]);
    assert_eq!(layout.next_occurrence(occurrences[0]), Some(occurrences[1]));
    assert_eq!(layout.next_occurrence(occurrences[1]), Some(occurrences[0]));
    assert_eq!(layout.next_occurrence(layout.selected()), None);
    assert_eq!(layout.find(id(4)), Some(occurrences[0]));
}

#[test]
fn a_stale_sosa_number_is_dropped() {
    let tree = three_generations();
    let request = TreeViewRequest::new(id(2), Some(sosa(3)));
    let layout = FanLayout::build(&tree, &request, FanChartConfig::default()).unwrap();
    assert_eq!(layout.node(layout.selected()).unwrap().sosa, None);
    assert_eq!(node_of(&layout, 4).sosa, None);
    let missing = TreeViewRequest::new(id(99), None);
    assert!(FanLayout::build(&tree, &missing, FanChartConfig::default()).is_none());
}

#[test]
fn bounds_contain_their_cell() {
    let config = FanChartConfig::default();
    for generation in 1..6 {
        let count = 1_u32 << generation;
        for slot in 0..count {
            let start = f64::from(slot) / f64::from(count);
            let end = f64::from(slot + 1) / f64::from(count);
            let cell = Cell::sector(&config, generation, start, end);
            let bounds = cell.bounds().expanded(EPSILON);
            for point in samples(&cell) {
                assert!(cell.contains(point));
                assert!(bounds.contains(point));
            }
            // The bounds are tight: the outer arc touches them.
            let outer = polar(cell.outer_radius, (start + end) / 2.0);
            assert!(outer.x >= bounds.x && outer.y >= bounds.y);
        }
    }
    let disc = Cell::disc(10.0);
    assert_eq!(disc.bounds(), Rect::new(-10.0, -10.0, 20.0, 20.0));
    assert!(disc.contains(Point::new(3.0, -4.0)));
    assert!(!disc.contains(Point::new(8.0, -8.0)));
}

#[test]
fn label_boxes_stay_inside_their_cell_and_upright() {
    let config = FanChartConfig::default();
    for generation in 1..10 {
        let count = 1_u32 << generation;
        for slot in 0..count {
            let start = f64::from(slot) / f64::from(count);
            let end = f64::from(slot + 1) / f64::from(count);
            let cell = Cell::sector(&config, generation, start, end);
            let label = cell.label(&config);
            assert!(label.rotation > -FRAC_PI_2 - EPSILON && label.rotation <= FRAC_PI_2 + EPSILON);
            let expected = if generation < config.first_radial_generation {
                Orientation::Tangential
            } else {
                Orientation::Radial
            };
            assert_eq!(label.orientation, expected);
            assert!(label.length > 0.0, "generation {generation}");
            if label.thickness <= 0.0 {
                continue;
            }
            let (half_length, half_thickness) = (label.length / 2.0, label.thickness / 2.0);
            for (x, y) in [
                (-half_length, -half_thickness),
                (half_length, -half_thickness),
                (-half_length, half_thickness),
                (half_length, half_thickness),
            ] {
                let corner = label.to_layout(Point::new(x, y));
                assert!(
                    cell.contains(corner),
                    "generation {generation}, slot {slot}"
                );
                assert!(close(label.to_local(corner), Point::new(x, y)));
            }
        }
    }
    // Texts of the first generations are long enough for a name.
    for generation in 1..config.first_radial_generation {
        let cell = Cell::sector(
            &config,
            generation,
            0.0,
            1.0 / f64::from(1_u32 << generation),
        );
        assert!(cell.label(&config).length > 150.0);
        assert!(cell.label(&config).thickness > 50.0);
    }
    let disc = Cell::disc(config.center_radius).label(&config);
    assert_eq!(disc.center, Point::ORIGIN);
    assert_eq!(disc.rotation, 0.0);
}

#[test]
fn taller_label_boxes_are_shorter_and_stay_inside_their_cell() {
    let config = FanChartConfig::default();
    for generation in 1..6 {
        let cell = Cell::sector(
            &config,
            generation,
            0.0,
            1.0 / f64::from(1_u32 << generation),
        );
        let usual = cell.label(&config);
        let taller = cell.label_at_least(&config, 70.0);
        if generation < config.first_radial_generation {
            assert!(close_to(taller.thickness, 70.0), "generation {generation}");
            assert!(taller.thickness > usual.thickness);
            assert!(taller.length < usual.length);
            // Still long enough for a name.
            assert!(taller.length > 150.0, "generation {generation}");
        } else {
            // Across the ring, the box keeps its size.
            assert_eq!(taller, usual);
        }
        let (half_length, half_thickness) = (taller.length / 2.0, taller.thickness / 2.0);
        for (x, y) in [
            (-half_length, -half_thickness),
            (half_length, -half_thickness),
            (-half_length, half_thickness),
            (half_length, half_thickness),
        ] {
            assert!(cell.contains(taller.to_layout(Point::new(x, y))));
        }
        // Never thicker than the ring, nor thinner than usual.
        let widest = cell.label_at_least(&config, 1000.0);
        assert!(widest.thickness <= cell.outer_radius - cell.inner_radius);
        assert_eq!(cell.label_at_least(&config, 1.0), usual);
    }
}

fn close_to(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn areas_list_the_cells_they_meet() {
    let tree = generate(GeneratorConfig {
        generations: 7,
        parent_probability: 70,
        seed: 4,
    })
    .unwrap();
    let layout = fan_of(&tree, tree.root(), |_| {});
    let area = Rect::new(-300.0, -900.0, 500.0, 400.0);
    let listed: Vec<NodeId> = layout.nodes_in(area).collect();
    let listed_empty: Vec<usize> = layout.empty_in(area).collect();
    for (index, node) in layout.nodes().iter().enumerate() {
        let inside = samples(&node.cell)
            .iter()
            .any(|point| area.contains(*point));
        if inside {
            assert!(listed.contains(&NodeId::from_index(index)));
        }
    }
    for (index, slot) in layout.empty_slots().iter().enumerate() {
        if samples(&slot.cell)
            .iter()
            .any(|point| area.contains(*point))
        {
            assert!(listed_empty.contains(&index));
        }
    }
    assert!(listed.len() < layout.nodes().len());

    // Sectors list the cells of a ring whose angles overlap.
    for generation in 1..=layout.rings() {
        let in_sector: Vec<NodeId> = layout.nodes_in_sector(generation, 0.3..0.55).collect();
        for (index, node) in layout.nodes().iter().enumerate() {
            let overlaps =
                node.generation == generation && node.cell.end > 0.3 && node.cell.start < 0.55;
            assert_eq!(in_sector.contains(&NodeId::from_index(index)), overlaps);
        }
        for index in layout.empty_in_sector(generation, 0.3..0.55) {
            let cell = &layout.empty_slots()[index].cell;
            assert_eq!(cell.generation, generation);
            assert!(cell.end > 0.3 && cell.start < 0.55);
        }
    }
    assert_eq!(layout.nodes_in_sector(99, 0.0..1.0).count(), 0);
}

#[test]
fn generated_trees_fill_the_rings_without_overlap() {
    for (generations, parent_probability, seed) in [(8, 100, 1), (9, 75, 2), (10, 60, 3)] {
        let tree = generate(GeneratorConfig {
            generations,
            parent_probability,
            seed,
        })
        .unwrap();
        let layout = fan_of(&tree, tree.root(), |_| {});
        assert_eq!(layout.nodes().len(), tree.person_count());
        assert_eq!(layout.generations(), generations - 1);
        // Each ring, nodes and empty cells together, covers the angles of
        // the previous ring's nodes exactly once.
        for generation in 1..=layout.rings() {
            let mut cells: Vec<Cell> = layout
                .nodes()
                .iter()
                .filter(|node| node.generation == generation)
                .map(|node| node.cell)
                .chain(
                    layout
                        .empty_slots()
                        .iter()
                        .filter(|slot| slot.cell.generation == generation)
                        .map(|slot| slot.cell),
                )
                .collect();
            cells.sort_by(|a, b| a.start.total_cmp(&b.start));
            let covered: f64 = cells.iter().map(|cell| cell.end - cell.start).sum();
            let previous: f64 = layout
                .nodes()
                .iter()
                .filter(|node| node.generation == generation - 1)
                .map(|node| node.cell.end - node.cell.start)
                .sum();
            assert!((covered - previous).abs() < 1e-9);
            for pair in cells.windows(2) {
                assert!(pair[0].end <= pair[1].start);
            }
        }
        for (index, node) in layout.nodes().iter().enumerate() {
            assert_eq!(
                layout.hit(node.cell.center()),
                Some(FanHit::Node(NodeId::from_index(index)))
            );
        }
    }
}
