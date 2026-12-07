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
