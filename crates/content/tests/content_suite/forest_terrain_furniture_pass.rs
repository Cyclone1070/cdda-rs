//! **Furniture that follows the ground is rolled inside the square's own iteration** (`src/mapgen_functions.cpp:1175-1181`).
//!
//! The roll belongs before the next square's raffle, not after the chunk: the reference calls `set_terrain_dependent_furniture` right
//! after it sets the terrain, and the dice are one stream.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use cdda_content::overmap_build::forest_ground_pass;
use cdda_content::overmap_special::TerrainDependentFurniture;
use cdda_core_types::rng::{Recording, Rolls};
use std::collections::BTreeMap;

#[test]
fn furniture_follows_the_terrain_it_stands_on() {
    let ground = vec![("t_grass".to_string(), 100)];
    let palettes: BTreeMap<String, Vec<(String, i32)>> = BTreeMap::new();
    let mut furniture = BTreeMap::new();
    furniture.insert(
        "t_grass".to_string(),
        TerrainDependentFurniture {
            // `one_in(1)` is certain and draws nothing; the weighted pick is the only die this piece costs.
            chance: 1,
            clear_furniture: false,
            furniture: vec![("f_shrub".to_string(), 100)],
        },
    );
    // One square: two raffles and the palette pick (three bits), then the furniture's pick (a fourth).
    let mut rolls = Rolls::replaying(
        Recording::parse("bits 0\nbits 0\nbits 0\nbits 0\n").expect("a recording"),
    );
    let squares = forest_ground_pass(
        1,
        &[1; 4],
        &ground,
        &ground,
        &[],
        &palettes,
        4.0,
        4.0,
        [None; 4],
        &furniture,
        &mut rolls,
    );
    assert_eq!(squares.len(), 1);
    assert_eq!(squares[0].terrain, "t_grass");
    assert_eq!(squares[0].furniture.as_deref(), Some("f_shrub"));
    assert_eq!(
        rolls.recording_remaining(),
        Some(0),
        "the furniture's pick is the square's last die"
    );
}

/// A terrain the map says nothing about gets no furniture and spends no die on one.
#[test]
fn a_terrain_without_furniture_spends_no_die() {
    let ground = vec![("t_dirt".to_string(), 100)];
    let palettes: BTreeMap<String, Vec<(String, i32)>> = BTreeMap::new();
    let mut rolls =
        Rolls::replaying(Recording::parse("bits 0\nbits 0\nbits 0\n").expect("a recording"));
    let squares = forest_ground_pass(
        1,
        &[1; 4],
        &ground,
        &ground,
        &[],
        &palettes,
        4.0,
        4.0,
        [None; 4],
        &BTreeMap::new(),
        &mut rolls,
    );
    assert_eq!(squares[0].furniture, None);
    assert_eq!(rolls.recording_remaining(), Some(0));
}
