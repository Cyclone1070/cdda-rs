//! **Putting a group on the map** (`map::place_items`, `src/mapgen.cpp:7376-7440`): how many groups, where, and at what cost in
//! dice.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_core_types::rng::{Recording, Rolls};
use cdda_sim::item_registry::{Kind, set_item_types};
use cdda_sim::map_items::place_items;
use std::collections::BTreeMap;

fn world() -> World {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[Kind {
            id: "stick",
            volume_ml: 100,
            weight_g: 100,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    // A group of one item, certainly drawn: a distribution of one entry, whose probability is out of a hundred.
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

/// A 60% chance on one placement: `roll_remainder(0.6)` is **one float die**, and it places nothing when the die lands above
/// 0.6. The reference draws that die before it looks at any square (`mapgen.cpp:7396`).
#[test]
fn the_number_of_groups_is_a_remainder_roll() {
    let mut world = world();
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(Recording::parse("real 0 1 0.9\n").expect("a recording")),
    );
    let placed = place_items(&mut world, "forest_test", 60, (0, 0), (23, 23), true, 1.0);
    assert!(placed.is_empty(), "0.9 is above 0.6, so nothing is placed");
}

/// The same chance with a die below it places one group, picks one square with one draw per axis, and builds the item.
#[test]
fn a_placed_group_picks_a_square_and_builds_its_item() {
    let mut world = world();
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse(
                "real 0 1 0.1\nint 0 23 7\nint 0 23 19\nint 0 99 42\nreal 0 1 0.0\nint 0 2147483647 500\nbits 43\n",
            )
            .expect("a recording"),
        ),
    );
    let placed = place_items(&mut world, "forest_test", 60, (0, 0), (23, 23), true, 1.0);
    assert_eq!(placed.len(), 1, "one group, one item: {placed:?}");
    assert_eq!(
        placed[0].square,
        (7, 19),
        "the two axis draws pick the square"
    );
    assert_eq!(placed[0].item, "stick");
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(
        left.recording_remaining(),
        Some(0),
        "remainder, two axes, the entry's probability, its spawn-rate die, then the item's two construction dice"
    );
}

/// A chance outside `1..=100` is invalid data, and the reference refuses it without drawing (`mapgen.cpp:7382-7385`).
#[test]
fn an_invalid_chance_places_nothing_and_draws_nothing() {
    let mut world = world();
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(Recording::parse("bits 7\n").expect("a recording")),
    );
    assert!(place_items(&mut world, "forest_test", 0, (0, 0), (23, 23), true, 1.0).is_empty());
    assert!(place_items(&mut world, "forest_test", 101, (0, 0), (23, 23), true, 1.0).is_empty());
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(1), "no die is spent");
}
