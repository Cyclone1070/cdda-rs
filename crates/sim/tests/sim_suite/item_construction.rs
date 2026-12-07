//! **Building an item costs two dice before any rule about the type runs** (`src/item.cpp:311`, `src/item.h:3346`, `src/weighted_list.h:127-129`).
//!
//! The measured record is `corpus/items/measures.json`: 9,688 of 9,912 types spend exactly two dice, which is the seed and the variant pick.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_core_types::rng::{Recording, Rolls};
use cdda_sim::item_construction::{ItemSeed, construct};
use cdda_sim::item_registry::{Kind, set_item_types};
use cdda_sim::liquid_source::set_liquid_sources;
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

fn water(world: &mut World) -> cdda_sim::ItemTypeId {
    cdda_sim::item_registry::id_of(world, "water").expect("water is registered")
}

#[test]
fn building_an_item_spends_the_seed_then_the_variant_pick() {
    let mut world = world();
    let kind = water(&mut world);
    // The reference's own order: the full-range seed die, then the 32-bit variant draw.
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse("int 0 2147483647 646817120\nbits 922281357\n").expect("a recording"),
        ),
    );
    let built = construct(&mut world, kind).expect("the world has dice");
    assert_eq!(built.seed, 646_817_120, "the seed is the first draw");
    assert_eq!(built.variant, None, "no type carries variants yet");
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(
        left.recording_remaining(),
        Some(0),
        "both dice were spent, in that order"
    );
}

#[test]
fn a_world_without_dice_builds_nothing() {
    let mut world = world();
    let kind = water(&mut world);
    assert!(
        construct(&mut world, kind).is_none(),
        "a rule that rolls cannot run on no stream"
    );
}

/// **The puddle square's whole cost**, in the reference's order: build (seed, variant pick), then the charge roll from
/// `liquid_source_count` (`src/map.cpp:2279-2281`). Three dice, which is the drift the chunk replay measured.
#[test]
fn a_liquid_square_spends_three_dice_in_the_references_order() {
    let mut world = world();
    let kind = water(&mut world);
    set_liquid_sources(&mut world, BTreeMap::from([(5u32, (kind, (40, 240)))]));
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse("int 0 2147483647 646817120\nbits 922281357\nint 40 240 68\n")
                .expect("a recording"),
        ),
    );
    cdda_sim::square::set_terrain(&mut world, (10, 9, 0), 5);
    let items = cdda_sim::items_at(&mut world, (10, 9));
    assert_eq!(items.len(), 1, "the puddle holds its water");
    let held = world
        .get::<cdda_sim::GroundItem>(items[0])
        .expect("an item");
    assert_eq!(held.charges, 68, "the charge roll came last");
    let seed = world
        .get::<ItemSeed>(items[0])
        .expect("the item carries its seed");
    assert_eq!(seed.0, 646_817_120);
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(0), "three dice, all spent");
}
