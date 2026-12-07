//! **A forest tile is drawn by the builtin generator**, which is the reference's dispatch: `mapgen::load_and_generate` asks
//! `oter_type_t::get_builtin_mapgen()` before it looks for a JSON mapgen, and a forest answers `mapgen_forest`.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_content::overmap_special::ForestMapgen;
use cdda_core_types::rng::Rolls;
use cdda_sim::forest_mapgen::{ForestRegion, set_forest_region};
use cdda_sim::mapgen_tile::generate;
use cdda_sim::mapgen_update::set_terrain_codes;
use std::collections::BTreeMap;

const DIRT: u32 = 1;

fn biome(sparseness: i32) -> ForestMapgen {
    ForestMapgen {
        terrains: Vec::new(),
        sparseness_adjacency_factor: sparseness,
        groundcover: vec![("t_dirt".to_string(), 100)],
        components: Vec::new(),
        item_group: String::new(),
        item_group_chance: 0,
        item_spawn_iterations: 0,
        terrain_furniture: BTreeMap::new(),
    }
}

fn world() -> World {
    let mut world = World::new();
    set_terrain_codes(&mut world, BTreeMap::from([("t_dirt".to_string(), DIRT)]));
    cdda_sim::singletons::put_rolls(&mut world, Rolls::new(7));
    set_forest_region(
        &mut world,
        ForestRegion {
            biomes: BTreeMap::from([(
                "forest".to_string(),
                ForestMapgen {
                    terrains: vec!["forest".to_string()],
                    sparseness_adjacency_factor: 3,
                    groundcover: vec![("t_dirt".to_string(), 100)],
                    components: Vec::new(),
                    item_group: String::new(),
                    item_group_chance: 0,
                    item_spawn_iterations: 0,
                    terrain_furniture: BTreeMap::new(),
                },
            )]),
            palettes: BTreeMap::new(),
            default_groundcover: vec![("t_dirt".to_string(), 100)],
            max_sparseness: 4,
        },
    );
    world
}

/// The tile is a forest, so the builtin generator draws it: twenty-four squares a side, every one of them written.
#[test]
fn a_forest_tile_is_drawn_by_the_builtin_generator() {
    let mut world = world();
    let written = generate(&mut world, "forest", (0, 0, 0));
    assert_eq!(written, Some(576), "twenty-four squares a side");
    assert_eq!(
        cdda_sim::square::terrain_at(&world, (0, 0, 0)),
        Some(DIRT),
        "the ground cover reaches the first square"
    );
    assert_eq!(
        cdda_sim::square::terrain_at(&world, (23, 23, 0)),
        Some(DIRT),
        "and the last"
    );
}

/// A world with no forest settings draws no forest - and says so rather than drawing something else.
#[test]
fn without_forest_settings_a_forest_tile_draws_nothing() {
    let mut world = World::new();
    set_terrain_codes(&mut world, BTreeMap::from([("t_dirt".to_string(), DIRT)]));
    cdda_sim::singletons::put_rolls(&mut world, Rolls::new(7));
    assert_eq!(generate(&mut world, "forest", (0, 0, 0)), None);
    assert_eq!(cdda_sim::square::terrain_at(&world, (0, 0, 0)), None);
}

/// **The border comes from the tile's own corners**, not from a constant: the reference hashes each corner's absolute
/// position (`mapgen_functions.cpp:1197-1216`), so a chunk at a given place always feathers the same way.
#[test]
fn the_border_depths_are_hashed_from_the_tile_s_corners() {
    use cdda_sim::forest_mapgen::border_for;
    let depths = border_for((240, 168), 6);
    let expected = cdda_core_types::overmap::forest_border_depth(
        [(240, 168), (264, 168), (240, 192), (264, 192)],
        6,
        1.0,
    );
    assert_eq!(
        depths, expected,
        "the tile's four corners, in the reference's order"
    );
    assert_ne!(depths, [6; 8], "a constant is not a hash: {depths:?}");
    // **One corner of a near-origin tile hashes to zero** - (48, 24) is `48 ^ 48` - and that corner is the reference's own
    // degenerate case: the cosine half is infinite and clamps to the largest integer. The port reproduces it rather than guarding
    // it (`crates/core-types/tests/core_types_suite/forest_border.rs`).
    let near_origin = border_for((24, 24), 6);
    assert_eq!(near_origin[1], i32::MAX, "the zero-hash corner saturates");
}

/// **A neighbour owns a biome only when the region defines one for its terrain** - the reference's `adjacent_biomes`, in the order
/// north, east, south, west. A neighbour that does not is open ground, and the feathering treats it differently: it is not divided by
/// its own depth, so the chunk grows towards it.
#[test]
fn a_neighbour_owns_a_biome_only_when_the_region_defines_one() {
    use cdda_sim::forest_mapgen::{ForestRegion, owns_biome};
    let region = ForestRegion {
        biomes: BTreeMap::from([
            ("forest".to_string(), biome(3)),
            ("forest_thick".to_string(), biome(4)),
        ]),
        palettes: BTreeMap::new(),
        default_groundcover: Vec::new(),
        max_sparseness: 4,
    };
    let ownership = owns_biome(
        &region,
        [None, Some("forest_thick"), Some("field"), Some("forest")],
    );
    assert_eq!(
        ownership,
        [false, true, false, true],
        "a field and an unset neighbour own nothing"
    );
}

/// A forest tile told what surrounds it still draws its whole chunk: the neighbours change **which** ground is chosen, never whether
/// the chunk is drawn.
#[test]
fn a_forest_tile_draws_with_its_neighbours() {
    let mut world = world();
    let written = cdda_sim::mapgen_tile::generate_with_neighbours(
        &mut world,
        "forest",
        (0, 0, 0),
        [None, Some("forest"), Some("field"), None],
    );
    assert_eq!(written, Some(576));
}
