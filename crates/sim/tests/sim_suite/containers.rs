//! Putting things into things.
//!
//! The reference's pockets each have volume, weight and length limits (`item::can_contain`); the port
//! keeps one capacity per container, which is the part every caller needs first.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;
use cdda_sim::{
    Container, InsertError, ItemFacts, ItemTypeId, contents, drop_item, insert_into, take_out,
};

/// Every test item is a 100 ml solid.
fn volume_of(_item: Entity) -> ItemFacts {
    ItemFacts::solid(100)
}

fn box_of(world: &mut World, capacity_ml: i64) -> Entity {
    let item = drop_item(world, (5, 5), ItemTypeId(9), 1);
    world.entity_mut(item).insert(Container::new(capacity_ml));
    item
}

#[test]
fn a_box_takes_what_fits_and_says_so() {
    let mut world = World::new();
    let box_entity = box_of(&mut world, 250);
    let rock = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    assert_eq!(insert_into(&mut world, box_entity, rock, volume_of), Ok(()));
    assert_eq!(contents(&mut world, box_entity), vec![rock]);
}

#[test]
fn a_full_box_refuses_and_says_how_much_room_is_left() {
    let mut world = World::new();
    let box_entity = box_of(&mut world, 250);
    for _ in 0..2 {
        let item = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
        insert_into(&mut world, box_entity, item, volume_of).expect("two fit");
    }
    let third = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let refused = insert_into(&mut world, box_entity, third, volume_of);
    assert_eq!(
        refused,
        // **"Not enough space", not "item is too big"**: the box is 250 ml and the rock is 100 ml, so the rock would fit an empty box and it is the room left that
        // refuses it - and the reference keeps a separate message for a thing bigger than the pocket outright (`src/item_pocket.cpp:1583-1598`).
        Err(InsertError::NotEnoughSpace {
            remaining_ml: 50,
            wanted_ml: 100
        })
    );
    assert!(
        contents(&mut world, box_entity).len() == 2,
        "the third stayed out"
    );
}

#[test]
fn taking_something_out_frees_the_room_again() {
    let mut world = World::new();
    let box_entity = box_of(&mut world, 100);
    let first = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    insert_into(&mut world, box_entity, first, volume_of).expect("one fits exactly");
    take_out(&mut world, first);
    assert!(contents(&mut world, box_entity).is_empty());
    let second = drop_item(&mut world, (5, 5), ItemTypeId(2), 1);
    assert_eq!(
        insert_into(&mut world, box_entity, second, volume_of),
        Ok(())
    );
}

#[test]
fn an_item_cannot_be_in_two_places_at_once() {
    let mut world = World::new();
    let first = box_of(&mut world, 1000);
    let second = box_of(&mut world, 1000);
    let rock = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    insert_into(&mut world, first, rock, volume_of).expect("goes in the first box");
    assert_eq!(
        insert_into(&mut world, second, rock, volume_of),
        Err(InsertError::AlreadyInside)
    );
}

#[test]
fn something_that_is_not_a_container_takes_nothing() {
    let mut world = World::new();
    let rock = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let other = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    assert_eq!(
        insert_into(&mut world, rock, other, volume_of),
        Err(InsertError::TooBig {
            remaining_ml: 0,
            wanted_ml: 100
        })
    );
}

/// **A pocket's own limits decide what goes in, and what it already holds changes the answer.**
///
/// Reference: `item::put_in` asks `item_pocket::can_contain` (`item_pocket.cpp:1435-1610`), whose order the port keeps in [`cdda_sim::pockets::fits`]: the one-thing pocket
/// first, then the thing's own size, then the weight, then the room left. A pocket that took a rock when it was empty refuses the rock that would exceed its weight, which is
/// the behaviour a container that only knew its capacity would miss.
#[test]
fn a_pocket_decides_what_goes_in_by_what_it_already_holds() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "rock",
                volume_ml: 500,
                weight_g: 1_000,
                pockets: &[],
                thrown_damage: 8.0,
                melee_bash: 7.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "boulder",
                volume_ml: 5_000,
                weight_g: 30_000,
                pockets: &[],
                thrown_damage: 12.0,
                melee_bash: 12.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "backpack",
                volume_ml: 2_000,
                weight_g: 500,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let boulder = cdda_sim::item_registry::id_of(&mut world, "boulder").expect("the boulder");
    let backpack = cdda_sim::item_registry::id_of(&mut world, "backpack").expect("the backpack");
    let bag = cdda_sim::drop_item(&mut world, (0, 0), backpack, 1);
    let first = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    let second = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    let heavy = cdda_sim::drop_item(&mut world, (0, 0), boulder, 1);
    // **A pocket fifteen hundred grams wide takes one rock and refuses the second**: two rocks are two thousand, and the rule refuses what would go **over**.
    let pocket = cdda_sim::pockets::Pocket {
        capacity_ml: 10_000,
        max_weight_g: 1_500,
        max_item_ml: None,
        holster: false,
    };
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, first, bag, 0, pocket),
        Ok(()),
        "**the first rock goes in**"
    );
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, second, bag, 0, pocket),
        Err(cdda_sim::pockets::Fits::TooHeavy),
        "**and the second would make it too heavy**"
    );
    // **Another pocket has its own room**, so the same rock goes there.
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, second, bag, 1, pocket),
        Ok(()),
        "**a second pocket is a second allowance**"
    );
    // **And the thing's own size is asked before the room**: a boulder than no pocket of this shape takes is refused for its size, not for its weight.
    let snug = cdda_sim::pockets::Pocket {
        capacity_ml: 10_000,
        max_weight_g: 100_000,
        max_item_ml: Some(1_000),
        holster: false,
    };
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, heavy, bag, 2, snug),
        Err(cdda_sim::pockets::Fits::TooBigForThePocket),
        "**the shape comes first**"
    );
    // **What went in is in the pocket it went into**, which is the record the refusal was built on.
    let contents = cdda_sim::containment::contents_of(&world, bag);
    assert_eq!(contents.len(), 2, "**two rocks in the bag**");
    assert_eq!(
        world
            .get::<cdda_sim::containment::InWhichPocket>(first)
            .map(|which| which.0),
        Some(0),
        "**the first in the first pocket**"
    );
    assert_eq!(
        world
            .get::<cdda_sim::containment::InWhichPocket>(second)
            .map(|which| which.0),
        Some(1),
        "**and the second in the second**"
    );
}
