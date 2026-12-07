//! **A forest chunk is not finished until its items are on it** (`src/mapgen_functions.cpp:1175-1183`, `1202-1205`).

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_core_types::rng::{Recording, Rolls};
use cdda_sim::forest_chunk::finish;
use cdda_sim::item_registry::{Kind, set_item_types};
use cdda_sim::liquid_source::set_liquid_sources;
use std::collections::BTreeMap;

const DIRT: u32 = 1;
const PUDDLE: u32 = 2;

fn world() -> World {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[
            Kind {
                id: "stick",
                volume_ml: 100,
                weight_g: 100,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            Kind {
                id: "water",
                volume_ml: 10,
                weight_g: 1,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("water is registered");
    set_liquid_sources(&mut world, BTreeMap::from([(PUDDLE, (water, (40, 240)))]));
    let mut groups = BTreeMap::new();
    groups.insert(
        "forest_test".to_string(),
        cdda_content::item_group_draw::Definition {
            id: "forest_test".to_string(),
            distribution: true,
            entries: vec![cdda_content::item_group_draw::Entry::Item {
                id: "stick".to_string(),
                probability: 100,
                count: (1, 1),
                charges: (-1, -1),
                container: None,
                event: None,
            }],
        },
    );
    cdda_sim::item_groups::set_groups(&mut world, groups);
    world
}

fn code_of(name: &str) -> Option<u32> {
    match name {
        "t_dirt" => Some(DIRT),
        "t_puddle" => Some(PUDDLE),
        _ => None,
    }
}

/// The chunk's terrain, then its items: the puddle square holds water (built, so seed and variant first), and the biome's
/// placement runs **after** every square.
#[test]
fn a_finished_chunk_holds_its_liquid_and_its_biome_items() {
    let mut world = world();
    let drawn = vec![
        vec![Some("t_dirt".to_string()), Some("t_puddle".to_string())],
        vec![Some("t_dirt".to_string()), Some("t_dirt".to_string())],
    ];
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse(
                "int 0 2147483647 9001\nbits 11\nint 40 240 120\n\
                 real 0 1 0.1\nint 0 1 1\nint 0 1 0\nint 0 99 10\n\
                 real 0 1 0.0\nint 0 2147483647 9002\nbits 12\n",
            )
            .expect("a recording"),
        ),
    );
    let finished = finish(
        &mut world,
        &drawn,
        (0, 0, 0),
        &code_of,
        cdda_sim::forest_chunk::ItemPlacement {
            group: "forest_test",
            chance: 60,
            iterations: 1,
            spawn_rate: 1.0,
        },
    );
    assert_eq!(finished.squares, 4, "every square of the chunk");
    assert_eq!(
        finished.items.len(),
        1,
        "one placement: {:?}",
        finished.items
    );
    assert_eq!(finished.items[0].square, (1, 0), "the axis draws name it");
    assert_eq!(finished.items[0].item, "stick");
    let water = cdda_sim::items_at(&mut world, (1, 0));
    assert_eq!(water.len(), 2, "the water and the stick: {water:?}");
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(0), "every die in order");
}

/// **The production join**: a chunk whose ground pass and item placement run through one call.
///
/// The biome's ground cover is a single certain palette, so every square is `t_dirt` whatever the raffle decides - which is what
/// makes this test about the join rather than about content's raffle (that one has its own suite).
#[test]
fn a_generated_chunk_writes_its_ground_and_places_its_items() {
    let mut world = world();
    let ground = vec![("t_dirt".to_string(), 100)];
    let palettes = BTreeMap::new();
    let chunk = cdda_sim::forest_chunk::Chunk {
        side: 2,
        // Four edges of `side` squares each, which is what the raffle indexes.
        perimeter: &[1; 8],
        groundcover: &ground,
        default_groundcover: &ground,
        components: &[],
        palettes: &palettes,
        max_factor: 4.0,
        factor: 4.0,
        neighbours: [None; 4],
        terrain_furniture: &std::collections::BTreeMap::new(),
        item_group: "forest_test",
        item_chance: 60,
        item_iterations: 1,
    };
    let mut lines = String::new();
    // Every square's raffles and palette picks, all landing on ticket zero of a one-entry pool.
    for _ in 0..12 {
        lines.push_str("bits 0\n");
    }
    // The placement: remainder, x, y, entry probability, spawn-rate die, item seed, item variant.
    lines.push_str("real 0 1 0.1\nint 0 1 1\nint 0 1 0\nint 0 99 10\nreal 0 1 0.0\n");
    lines.push_str("int 0 2147483647 9002\nbits 12\n");
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(Recording::parse(&lines).expect("a recording")),
    );
    let finished = cdda_sim::forest_chunk::generate(&mut world, &chunk, (0, 0, 0), &code_of, 1.0);
    assert_eq!(finished.squares, 4, "every square of the chunk");
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        assert_eq!(
            cdda_sim::square::terrain_at(&world, (x, y, 0)),
            Some(DIRT),
            "square ({x},{y}) is dirt"
        );
    }
    assert_eq!(
        finished.items.len(),
        1,
        "one placement: {:?}",
        finished.items
    );
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(0), "every die in order");
}

/// **The pseudo terrain a biome names is resolved after the whole chunk** - `mapgen::load_and_generate` calls
/// `resolve_regional_terrain_and_furniture` once over every square after the generator returns (`src/mapgen.cpp:6020`), so a square is
/// drawn as `t_region_test` and becomes `t_dirt` only at the end.
#[test]
fn the_chunk_resolves_its_pseudo_terrains_after_the_squares() {
    let mut world = world();
    // **The sweep reads names back out of the codes**, so the table has to be installed: a square holds a number, and resolving a number
    // needs the name it was given.
    cdda_sim::mapgen_update::set_terrain_codes(
        &mut world,
        BTreeMap::from([
            ("t_dirt".to_string(), DIRT),
            ("t_region_test".to_string(), 9),
        ]),
    );
    // A palette whose name is what the biome's ground cover says, resolved to real ground afterwards.
    let mut palettes = BTreeMap::new();
    palettes.insert(
        "t_region_test".to_string(),
        vec![("t_dirt".to_string(), 100)],
    );
    let ground = vec![("t_region_test".to_string(), 100)];
    let chunk = cdda_sim::forest_chunk::Chunk {
        side: 2,
        perimeter: &[1; 8],
        groundcover: &ground,
        default_groundcover: &ground,
        components: &[],
        palettes: &palettes,
        max_factor: 4.0,
        factor: 4.0,
        neighbours: [None; 4],
        terrain_furniture: &std::collections::BTreeMap::new(),
        item_group: "forest_test",
        item_chance: 0,
        item_iterations: 0,
    };
    cdda_sim::singletons::put_rolls(&mut world, Rolls::new(7));
    let finished =
        cdda_sim::forest_chunk::generate(&mut world, &chunk, (0, 0, 0), &pseudo_codes, 1.0);
    assert_eq!(finished.squares, 4, "every square is drawn");
    assert_eq!(finished.resolved, 4, "and every square is a pseudo name");
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        assert_eq!(
            cdda_sim::square::terrain_at(&world, (x, y, 0)),
            Some(DIRT),
            "square ({x},{y}) resolved to real ground"
        );
    }
}

/// The codes for the sweep test: the pseudo name and the terrain it becomes.
fn pseudo_codes(name: &str) -> Option<u32> {
    match name {
        "t_dirt" => Some(DIRT),
        "t_region_test" => Some(9),
        _ => None,
    }
}

/// **A chunk's item group is placed after its squares**, the tail of `mapgen_forest`: the reference calls
/// `m->place_items( item_group, item_group_chance, whole chunk )` once per `item_spawn_iterations` after every square is drawn. A forest
/// chunk that draws terrain and no items is a generator that stopped before its last step - and the items were decided but never spawned in
/// an earlier round, which is why this test asks for them rather than for the call.
#[test]
fn the_chunk_places_its_item_group_after_the_squares() {
    let mut world = world();
    cdda_sim::mapgen_update::set_terrain_codes(
        &mut world,
        BTreeMap::from([("t_dirt".to_string(), DIRT)]),
    );
    let ground = vec![("t_dirt".to_string(), 100)];
    let chunk = cdda_sim::forest_chunk::Chunk {
        side: 2,
        perimeter: &[1; 8],
        groundcover: &ground,
        default_groundcover: &ground,
        components: &[],
        palettes: &BTreeMap::new(),
        max_factor: 4.0,
        factor: 4.0,
        neighbours: [None; 4],
        terrain_furniture: &std::collections::BTreeMap::new(),
        // A certain group, once: one batch, on one square.
        item_group: "forest_test",
        item_chance: 100,
        item_iterations: 1,
    };
    cdda_sim::singletons::put_rolls(&mut world, Rolls::new(7));
    let finished = cdda_sim::forest_chunk::generate(&mut world, &chunk, (0, 0, 0), &code_of, 1.0);
    assert_eq!(finished.squares, 4, "every square is drawn");
    assert_eq!(
        finished.items.len(),
        1,
        "one batch for a certain chance, and it has a square"
    );
    let placed = finished.items.first().expect("a placed batch");
    assert_eq!(placed.item, "stick", "the group's only entry");
    assert!(
        (0..2).contains(&placed.square.0) && (0..2).contains(&placed.square.1),
        "the batch landed inside the chunk: {:?}",
        placed.square
    );
    // **The item is a real entity**, which is what this catches: the batch was decided and then never spawned once before, and a count of
    // decisions cannot tell that apart from a count of items.
    let mut query = world.query::<&cdda_sim::item_construction::ItemSeed>();
    assert_eq!(
        query.iter(&world).count(),
        1,
        "one item entity carries a seed"
    );
}

/// **A square the sweep resolves to itself is not written again**, which is the reference's own guard - `if( tid_after != tid_before )`
/// (`src/mapgen_functions.cpp:2253`). Writing it anyway is not inert: `set_terrain` places the square's liquid, so a puddle that resolves to
/// itself would hold its water twice.
#[test]
fn the_sweep_does_not_rewrite_a_square_that_resolves_to_itself() {
    let mut world = world();
    cdda_sim::mapgen_update::set_terrain_codes(
        &mut world,
        BTreeMap::from([
            ("t_dirt".to_string(), DIRT),
            ("t_puddle".to_string(), PUDDLE),
        ]),
    );
    let ground = vec![("t_puddle".to_string(), 100)];
    let chunk = cdda_sim::forest_chunk::Chunk {
        side: 2,
        perimeter: &[1; 8],
        groundcover: &ground,
        default_groundcover: &ground,
        components: &[],
        // No palettes at all: nothing to resolve, so every square is already what it is.
        palettes: &BTreeMap::new(),
        max_factor: 4.0,
        factor: 4.0,
        neighbours: [None; 4],
        terrain_furniture: &std::collections::BTreeMap::new(),
        item_group: "forest_test",
        item_chance: 0,
        item_iterations: 0,
    };
    cdda_sim::singletons::put_rolls(&mut world, Rolls::new(7));
    let finished =
        cdda_sim::forest_chunk::generate(&mut world, &chunk, (0, 0, 0), &puddle_codes, 1.0);
    assert_eq!(finished.squares, 4, "every square is drawn");
    assert_eq!(
        finished.resolved, 0,
        "and none of them had anything to resolve"
    );
    // One water per square from `set_terrain`, and **not** a second from the sweep.
    let mut query = world.query::<&cdda_sim::item_construction::ItemSeed>();
    assert_eq!(
        query.iter(&world).count(),
        4,
        "a puddle holds its water once, not once per write"
    );
}

/// The codes for the guard test: plain ground and the puddle that provides water.
fn puddle_codes(name: &str) -> Option<u32> {
    match name {
        "t_dirt" => Some(DIRT),
        "t_puddle" => Some(PUDDLE),
        _ => None,
    }
}
