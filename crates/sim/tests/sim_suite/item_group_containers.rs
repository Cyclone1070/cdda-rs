//! **How many charges of a kind a container holds**, which is the capacity a charge die is bounded by.
//!
//! Reference: `item::charges_per_volume` (`item.cpp:1391-1416`) against `item::get_total_capacity` - the sum of a container's pockets.
//! The port already answers both separately; this is the rule that joins them, and it is the one an item group's `container-item`
//! entry asks for (`item_group.cpp:575-596`).

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;
use cdda_sim::item_registry::{Kind, capacity_charges, set_item_types};
use cdda_sim::pockets::Pocket;

fn pocket(capacity_ml: i32) -> Pocket {
    Pocket {
        capacity_ml,
        max_weight_g: 0,
        max_item_ml: None,
        watertight: true,
        airtight: false,
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    }
}

fn world() -> World {
    let mut world = World::new();
    let bottle = [pocket(500)];
    let kinds = [
        Kind {
            id: "bottle",
            volume_ml: 250,
            weight_g: 100,
            pockets: &bottle,
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        },
        // **A zero-volume item**, which is the case the reference answers `INFINITE_CHARGES` for and the one the chunk replay stopped on.
        Kind {
            id: "water",
            volume_ml: 0,
            weight_g: 1,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        },
    ];
    set_item_types(&mut world, &kinds);
    world
}

#[test]
fn a_zero_volume_item_fills_its_container_without_limit() {
    let world = world();
    assert_eq!(
        capacity_charges(&world, "bottle", "water"),
        i32::MAX,
        "the reference's INFINITE_CHARGES: the die the chunk replay stopped on"
    );
}

#[test]
fn a_measured_container_gives_a_finite_number_of_charges() {
    let mut world = World::new();
    let bottle = [pocket(500)];
    let kinds = [
        Kind {
            id: "bottle",
            volume_ml: 250,
            weight_g: 100,
            pockets: &bottle,
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        },
        // Ten millilitres a charge: a 500 ml bottle holds fifty.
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
    ];
    set_item_types(&mut world, &kinds);
    assert_eq!(capacity_charges(&world, "bottle", "water"), 50);
}

#[test]
fn a_container_nobody_can_measure_answers_minus_one() {
    let world = world();
    assert_eq!(
        capacity_charges(&world, "no_such_container", "water"),
        -1,
        "an unknown container is the reference's \"not measured\", not zero"
    );
    assert_eq!(capacity_charges(&world, "bottle", "no_such_item"), -1);
}

/// **The full-range die the chunk replay stopped on** (`item_group.cpp:575-596` against `item::charges_per_volume`,
/// `item.cpp:1391-1416`): a **zero-volume** item in a container rolls `rng( 0, 2147483647 )`, and every die of the recording is spent.
#[test]
fn a_zero_volume_item_in_a_container_rolls_the_full_range() {
    let mut world = world();
    let mut definitions = std::collections::BTreeMap::new();
    definitions.insert(
        "forest_loot".to_owned(),
        cdda_content::item_group_draw::Definition {
            id: "forest_loot".to_owned(),
            distribution: false,
            entries: vec![cdda_content::item_group_draw::Entry::Item {
                id: "water".to_owned(),
                probability: 100,
                count: (1, 1),
                charges: (0, -1),
                container: Some("bottle".to_owned()),
                event: None,
            }],
        },
    );
    cdda_sim::item_groups::set_groups(&mut world, definitions);
    let dice = cdda_core_types::rng::Rolls::replaying(
        cdda_core_types::rng::Recording::parse("int 0 99 0\nreal 0 1 0.5\nint 0 2147483647 42\n")
            .expect("a recording"),
    );
    cdda_sim::singletons::put_rolls(&mut world, dice);
    let drawn = cdda_sim::item_groups::draw_at_rate(&mut world, "forest_loot", 1.0)
        .expect("the group is installed and the dice are there");
    assert_eq!(drawn, vec![("water".to_owned(), 1)]);
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(
        left.recording_remaining(),
        Some(0),
        "**the full-range die was asked for**: a port that skipped it would leave it unplayed"
    );
}
