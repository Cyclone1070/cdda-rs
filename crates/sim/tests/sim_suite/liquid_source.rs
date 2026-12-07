//! **The water a tile holds**, which `map::ter_set` places as an item (`src/map.cpp:2277-2282`).
//!
//! This is the rule the forest chunk replay was three dice short on: the reference builds an item and rolls its charges on every square whose terrain
//! becomes a liquid, and the port placed nothing.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_core_types::rng::{Recording, Rolls};
use cdda_sim::item_registry::{Kind, set_item_types};
use cdda_sim::liquid_source::{set_liquid_sources, source_at};
use std::collections::BTreeMap;

fn world() -> World {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[Kind {
            id: "water",
            volume_ml: 10,
            weight_g: 1,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    world
}

const WATER_CODE: u32 = 5;

#[test]
fn setting_a_liquid_terrain_places_its_water() {
    let mut world = world();
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("water is registered");
    set_liquid_sources(
        &mut world,
        BTreeMap::from([(WATER_CODE, (water, (40, 240)))]),
    );
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse("int 0 2147483647 9001\nbits 42\nint 40 240 100\n")
                .expect("a recording"),
        ),
    );
    cdda_sim::square::set_terrain(&mut world, (3, 4, 0), WATER_CODE);
    let items = cdda_sim::items_at(&mut world, (3, 4));
    assert_eq!(items.len(), 1, "**the square holds its water**: {items:?}");
    let held = world
        .get::<cdda_sim::GroundItem>(items[0])
        .expect("an item");
    assert_eq!(held.kind, water);
    assert_eq!(held.charges, 100, "the die the recording gave");
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(0), "one die, spent");
}

#[test]
fn a_dry_terrain_places_nothing_and_draws_no_die() {
    let mut world = world();
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("water is registered");
    set_liquid_sources(&mut world, BTreeMap::from([(9, (water, (0, 0)))]));
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(Recording::parse("bits 7\n").expect("a recording")),
    );
    cdda_sim::square::set_terrain(&mut world, (1, 1, 0), 9);
    assert!(cdda_sim::items_at(&mut world, (1, 1)).is_empty());
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(1), "no die is drawn");
    assert!(
        source_at(&world, 9).is_none(),
        "a zero range is not a source"
    );
}

#[test]
fn a_one_value_range_draws_no_die() {
    let mut world = world();
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("water is registered");
    set_liquid_sources(
        &mut world,
        BTreeMap::from([(WATER_CODE, (water, (24, 24)))]),
    );
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse("int 0 2147483647 9003\nbits 44\n").expect("a recording"),
        ),
    );
    cdda_sim::square::set_terrain(&mut world, (2, 2, 0), WATER_CODE);
    let items = cdda_sim::items_at(&mut world, (2, 2));
    assert_eq!(items.len(), 1);
    let held = world
        .get::<cdda_sim::GroundItem>(items[0])
        .expect("an item");
    assert_eq!(held.charges, 24);
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(
        left.recording_remaining(),
        Some(0),
        "the construction's two dice, and nothing for the charge"
    );
}

/// The **second** route through `set_terrain`: a square that already has ground keeps its entity and only changes code (`map::ter_set` on a tile that
/// exists), and it must still get the water the new tile provides.
#[test]
fn changing_existing_ground_to_water_still_places_it() {
    let mut world = world();
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("water is registered");
    set_liquid_sources(
        &mut world,
        BTreeMap::from([(WATER_CODE, (water, (40, 240)))]),
    );
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse("int 0 2147483647 9002\nbits 43\nint 40 240 77\n")
                .expect("a recording"),
        ),
    );
    // Dry first, so the ground exists and the second call takes the other branch.
    cdda_sim::square::set_terrain(&mut world, (5, 6, 0), 1);
    assert!(cdda_sim::items_at(&mut world, (5, 6)).is_empty());
    cdda_sim::square::set_terrain(&mut world, (5, 6, 0), WATER_CODE);
    let items = cdda_sim::items_at(&mut world, (5, 6));
    assert_eq!(items.len(), 1, "**the water is placed on existing ground**");
    let held = world
        .get::<cdda_sim::GroundItem>(items[0])
        .expect("an item");
    assert_eq!(held.charges, 77);
}
