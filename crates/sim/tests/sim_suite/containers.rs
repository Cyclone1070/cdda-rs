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

/// **A pocket's item-volume limit is its own number, not its capacity.**
///
/// Reference: `item_pocket::can_contain` (`item_pocket.cpp:1408-1416`): a pocket that states `max_item_volume` refuses a single thing bigger than it, whatever room the pocket has
/// left - which is how a backpack holds fifteen litres and still refuses a branch.
#[test]
fn a_pocket_s_item_volume_limit_is_its_own_number() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["bag", "rock"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: if id == "rock" { 500 } else { 15_000 },
            weight_g: 800,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let spec = cdda_content::pockets::PocketSpec {
        kind: "CONTAINER".to_owned(),
        watertight: false,
        airtight: false,
        rigid: false,
        max_volume_ml: 10_000,
        max_weight_grams: 10_000,
        max_length_mm: 0,
        min_length_mm: 0,
        min_volume_ml: 0,
        max_item_volume_ml: Some(25),
        holster: false,
        ablative: false,
        sealed: false,
        items: Vec::new(),
        flags: Vec::new(),
        materials: Vec::new(),
        ammo: Vec::new(),
    };
    let bag_kind = cdda_sim::item_registry::id_of(&mut world, "bag").expect("the bag");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let bag = cdda_sim::drop_item(&mut world, (0, 0), bag_kind, 1);
    let thing = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    let shape = cdda_sim::containment::shape_of(&spec);
    assert_eq!(
        shape.max_item_ml,
        Some(25),
        "**the limit comes from the data, not from the capacity**"
    );
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, thing, bag, 0, shape, None),
        Err(cdda_sim::pockets::Fits::TooBigForThePocket),
        "**a thing bigger than the pocket's item limit is refused by size, not by room**"
    );
    // **A spec that states no item limit says so**, rather than borrowing the capacity for it.
    let mut open = spec;
    open.max_item_volume_ml = None;
    assert_eq!(
        cdda_sim::containment::shape_of(&open).max_item_ml,
        None,
        "**no stated limit is no limit**"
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
        watertight: false,
        airtight: false,
        max_weight_g: 1_500,
        max_item_ml: None,
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, first, bag, 0, pocket, None),
        Ok(()),
        "**the first rock goes in**"
    );
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, second, bag, 0, pocket, None),
        Err(cdda_sim::pockets::Fits::TooHeavy),
        "**and the second would make it too heavy**"
    );
    // **Another pocket has its own room**, so the same rock goes there.
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, second, bag, 1, pocket, None),
        Ok(()),
        "**a second pocket is a second allowance**"
    );
    // **And the thing's own size is asked before the room**: a boulder than no pocket of this shape takes is refused for its size, not for its weight.
    let snug = cdda_sim::pockets::Pocket {
        capacity_ml: 10_000,
        watertight: false,
        airtight: false,
        max_weight_g: 100_000,
        max_item_ml: Some(1_000),
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, heavy, bag, 2, snug, None),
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

/// **A container's limits are its own data's**, not a number a caller made up.
///
/// Reference: `item_factory` gives a type its `pocket_data` (`item_factory.cpp:3350-3360`), and `item_pocket::can_contain` (`item_pocket.cpp:1435-1610`) reads the capacity and the weight
/// limit from it. The port's bridge turns the data's spec into the shape the fit rule asks about; **the length is deliberately not copied**, because the data's limit is a length and the
/// rule's field is a volume.
#[test]
fn a_container_s_limits_come_from_its_data() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["backpack", "rock", "boulder"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: match id {
                "rock" => 500,
                "boulder" => 12_000,
                _ => 15_000,
            },
            weight_g: match id {
                "rock" => 1_000,
                "boulder" => 2_000,
                _ => 800,
            },
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let spec =
        |kind: &str, capacity: i64, weight: i64, holster: bool| cdda_content::pockets::PocketSpec {
            kind: kind.to_owned(),
            watertight: false,
            airtight: false,
            rigid: false,
            max_volume_ml: capacity,
            max_weight_grams: weight,
            max_length_mm: 0,
            min_length_mm: 0,
            min_volume_ml: 0,
            holster,
            ablative: false,
            max_item_volume_ml: None,
            sealed: false,
            items: Vec::new(),
            flags: Vec::new(),
            materials: Vec::new(),
            ammo: Vec::new(),
        };
    cdda_sim::item_registry::set_pockets(
        &mut world,
        &[(
            "backpack".to_owned(),
            vec![
                spec("CONTAINER", 10_000, 1_500, false),
                spec("CONTAINER", 1_000, 3_000, false),
            ],
        )],
    );
    let backpack = cdda_sim::item_registry::id_of(&mut world, "backpack").expect("the backpack");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let specs = cdda_sim::item_registry::pocket_specs_of(&world, backpack);
    assert_eq!(
        specs.len(),
        2,
        "**a backpack's two pockets are its data's**"
    );
    assert_eq!(
        specs.get(1).map(|pocket| pocket.max_weight_grams),
        Some(3_000),
        "**and the second's weight limit is its own**"
    );
    // **The first pocket takes the rock, the second is too heavy for it**, and both limits came from the spec above.
    let bag = cdda_sim::drop_item(&mut world, (0, 0), backpack, 1);
    let first_rock = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    let tight = cdda_sim::containment::shape_of(&specs[0]);
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, first_rock, bag, 0, tight, None),
        Ok(()),
        "**the first pocket has room and weight to spare**"
    );
    // **Moving a thing to another pocket is a move, not a duplicate**: the reference's `can_contain` asks about the pocket, not about where the thing came from, so the second pocket
    // has its own room and takes it.
    assert_eq!(
        cdda_sim::containment::put_in_pocket(
            &mut world,
            first_rock,
            bag,
            1,
            cdda_sim::containment::shape_of(&specs[1]),
            None
        ),
        Ok(()),
        "**the second pocket has its own room**"
    );
    assert_eq!(
        cdda_sim::containment::contents_of(&world, bag).len(),
        1,
        "**and there is still one rock, not two**"
    );
    assert_eq!(
        world
            .get::<cdda_sim::containment::InWhichPocket>(first_rock)
            .map(|which| which.0),
        Some(1),
        "**which moved into the second pocket**"
    );
    // **And the data's own two limits are what refuse**, each on its own: a boulder is too heavy for the first pocket and too big for the second, so dropping either limit from the
    // shape turns one of these into an acceptance.
    let boulder = cdda_sim::item_registry::id_of(&mut world, "boulder").expect("the boulder");
    let heavy = cdda_sim::drop_item(&mut world, (0, 0), boulder, 1);
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, heavy, bag, 0, tight, None),
        Err(cdda_sim::pockets::Fits::TooHeavy),
        "**the first pocket's weight limit refuses it**"
    );
    assert_eq!(
        cdda_sim::containment::put_in_pocket(
            &mut world,
            heavy,
            bag,
            1,
            cdda_sim::containment::shape_of(&specs[1]),
            None
        ),
        Err(cdda_sim::pockets::Fits::NoRoom),
        "**and the second pocket's capacity refuses it**"
    );
}

/// **A pocket's shape is a length as well as a width and a weight**, and a thing of unknown length is not measured as zero.
///
/// Reference: `item_pocket::can_contain` compares `it.length()` against `data->max_item_length` and `data->min_item_length` (`item_pocket.cpp:1418-1427`), between the item-volume
/// check and the weight check. A pocket that states a minimum refuses anything shorter, which is how a sheath refuses a toothpick; a caller who cannot measure the thing passes
/// **no** length, and then neither check runs - measuring an unknown as zero would refuse everything.
#[test]
fn a_pocket_measures_length_as_its_own_limit() {
    let pocket = cdda_sim::pockets::Pocket {
        capacity_ml: 10_000,
        watertight: false,
        airtight: false,
        max_weight_g: 10_000,
        max_item_ml: None,
        max_item_length_mm: 500,
        min_item_length_mm: 100,
        holster: false,
        ablative: false,
    };
    let room = cdda_sim::pockets::Contents::default();
    // **A thing of three hundred millimetres fits.**
    assert_eq!(
        cdda_sim::pockets::fits(pocket, room, 1_000, 1_000, Some(300)),
        cdda_sim::pockets::Fits::Yes,
        "**between the two limits it fits**"
    );
    // **Too long and too short are different refusals**, which is what the two numbers mean.
    assert_eq!(
        cdda_sim::pockets::fits(pocket, room, 1_000, 1_000, Some(900)),
        cdda_sim::pockets::Fits::TooLong,
        "**longer than the pocket is too long**"
    );
    assert_eq!(
        cdda_sim::pockets::fits(pocket, room, 1_000, 1_000, Some(50)),
        cdda_sim::pockets::Fits::TooShort,
        "**shorter than its minimum is too short**"
    );
    // **An unknown length skips both checks**, which is the difference between "not measured" and "measured as zero".
    assert_eq!(
        cdda_sim::pockets::fits(pocket, room, 1_000, 1_000, None),
        cdda_sim::pockets::Fits::Yes,
        "**what cannot be measured is not refused**"
    );
    // **And a pocket that states no limits takes any length.**
    let open = cdda_sim::pockets::Pocket {
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        ..pocket
    };
    assert_eq!(
        cdda_sim::pockets::fits(open, room, 1_000, 1_000, Some(50_000)),
        cdda_sim::pockets::Fits::Yes,
        "**no limit, no refusal**"
    );
    // **The length is asked before the weight**, as the reference orders it: a thing too long **and** too heavy is refused for its length.
    let fragile = cdda_sim::pockets::Pocket {
        max_weight_g: 100,
        ..pocket
    };
    assert_eq!(
        cdda_sim::pockets::fits(fragile, room, 1_000, 5_000, Some(900)),
        cdda_sim::pockets::Fits::TooLong,
        "**the shape is asked before the weight**"
    );
}

/// **What is inside a container is carried with it**, which is the difference between a bag of rocks and an empty bag.
///
/// Reference: `item::weight( true )` walks the contents, and the port's `containment::weight_of` carries the same switch. A survivor who could carry the bag but not the rocks would
/// be carrying the rocks for free, which is the whole reason a container has a weight.
#[test]
fn a_container_is_as_heavy_as_what_it_holds() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["backpack", "rock"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: if id == "rock" { 500 } else { 15_000 },
            weight_g: if id == "rock" { 1_000 } else { 800 },
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    let bag_kind = cdda_sim::item_registry::id_of(&mut world, "backpack").expect("the bag");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let names = cdda_sim::item_registry::snapshot(&mut world);
    let bag = cdda_sim::drop_item(&mut world, (0, 0), bag_kind, 1);
    world
        .entity_mut(bag)
        .insert(cdda_sim::creature::Carried(vlad));
    assert_eq!(
        cdda_sim::inventory::weight_carried(&mut world, vlad, &names),
        800,
        "**an empty bag weighs its own weight**"
    );
    // **The rock inside makes it heavier**, whether it was put in before or after the bag was picked up.
    let rock_entity = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    let shape = cdda_sim::pockets::Pocket {
        capacity_ml: 10_000,
        watertight: false,
        airtight: false,
        max_weight_g: 10_000,
        max_item_ml: None,
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, rock_entity, bag, 0, shape, None),
        Ok(()),
        "**the rock goes in the bag**"
    );
    assert_eq!(
        cdda_sim::inventory::weight_carried(&mut world, vlad, &names),
        1_800,
        "**and a bag of rock weighs both**"
    );
}

/// **A liquid or a gas is exempt from a pocket's item-volume limit, and from nothing else.**
///
/// Reference: `item_pocket::can_contain` asks `!it.made_of( phase_id::LIQUID ) && !it.made_of( phase_id::GAS ) && !it.is_frozen_liquid()` before the `max_item_volume` test
/// (`item_pocket.cpp:1408-1416`). So water goes into a pocket that would refuse a solid of the same volume, while the pocket's **room** and its **weight** still apply to both.
#[test]
fn a_liquid_is_exempt_from_a_pocket_s_item_volume() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["bottle", "water", "rock"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: match id {
                "bottle" => 15_000,
                _ => 250,
            },
            weight_g: match id {
                "rock" => 1_000,
                _ => 800,
            },
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let bottle_kind = cdda_sim::item_registry::id_of(&mut world, "bottle").expect("the bottle");
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("the water");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    // **The data says which is liquid**, and a kind the data said nothing about is solid.
    cdda_sim::item_registry::set_phases(
        &mut world,
        &[
            (water, cdda_sim::item_registry::Phase::Liquid),
            (rock, cdda_sim::item_registry::Phase::Solid),
        ],
    );
    assert_eq!(
        cdda_sim::item_registry::phase_of(&world, water),
        cdda_sim::item_registry::Phase::Liquid,
        "**water is a liquid**"
    );
    assert_eq!(
        cdda_sim::item_registry::phase_of(&world, bottle_kind),
        cdda_sim::item_registry::Phase::Solid,
        "**and a kind the data did not mention is solid, which is the reference's default**"
    );
    let bottle = cdda_sim::drop_item(&mut world, (0, 0), bottle_kind, 1);
    let dropped_water = cdda_sim::drop_item(&mut world, (0, 0), water, 1);
    let solid = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    // **A pocket that refuses a solid of two hundred and fifty millilitres takes the same volume of water.**
    // **Watertight**, because a leaky pocket would refuse the water for a different reason than the one this test is about.
    let strict = cdda_sim::pockets::Pocket {
        capacity_ml: 10_000,
        watertight: true,
        airtight: false,
        max_weight_g: 10_000,
        max_item_ml: Some(25),
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, solid, bottle, 0, strict, None),
        Err(cdda_sim::pockets::Fits::TooBigForThePocket),
        "**the solid is refused by the item limit**"
    );
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, dropped_water, bottle, 0, strict, None),
        Ok(()),
        "**and the liquid is exempt from it**"
    );
    // **But the pocket's room still applies**: a liquid bigger than the pocket is refused by room, not by the item limit.
    let tiny = cdda_sim::pockets::Pocket {
        capacity_ml: 10,
        ..strict
    };
    let more_water = cdda_sim::drop_item(&mut world, (0, 0), water, 1);
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, more_water, bottle, 1, tiny, None),
        Err(cdda_sim::pockets::Fits::NoRoom),
        "**the exemption is from the item limit, not from the pocket**"
    );
}

/// **A leaky pocket refuses water and a sealed one refuses gas**, and that answer comes before its room.
///
/// Reference: `item_pocket::can_contain` (`item_pocket.cpp:1398-1406`) asks `watertight` for a liquid and `airtight` for a gas, and asks it **before** the holster, the size and the
/// weight. So a pocket with a thousand litres to spare still refuses water if it leaks, which is a different refusal from being full.
#[test]
fn a_pocket_holds_a_liquid_only_if_it_is_watertight() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["bottle", "water", "fumes"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: if id == "bottle" { 15_000 } else { 250 },
            weight_g: 800,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let bottle_kind = cdda_sim::item_registry::id_of(&mut world, "bottle").expect("the bottle");
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("the water");
    let fumes = cdda_sim::item_registry::id_of(&mut world, "fumes").expect("the fumes");
    cdda_sim::item_registry::set_phases(
        &mut world,
        &[
            (water, cdda_sim::item_registry::Phase::Liquid),
            (fumes, cdda_sim::item_registry::Phase::Gas),
        ],
    );
    let bottle = cdda_sim::drop_item(&mut world, (0, 0), bottle_kind, 1);
    let tight = cdda_sim::pockets::Pocket {
        capacity_ml: 1_000_000,
        watertight: true,
        airtight: false,
        max_weight_g: 1_000_000,
        max_item_ml: None,
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    let leaky = cdda_sim::pockets::Pocket {
        watertight: false,
        ..tight
    };
    // **Water into a watertight pocket is fine; into a leaky one it is a character refusal, not a size one.**
    let first = cdda_sim::drop_item(&mut world, (0, 0), water, 1);
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, first, bottle, 0, tight, None),
        Ok(()),
        "**a watertight pocket holds water**"
    );
    let second = cdda_sim::drop_item(&mut world, (0, 0), water, 1);
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, second, bottle, 1, leaky, None),
        Err(cdda_sim::pockets::Fits::WontHoldLiquid),
        "**and a leaky one refuses it however much room it has**"
    );
    // **Air is the same question with its own flag**: a watertight pocket that is not airtight still refuses a gas.
    let air = cdda_sim::drop_item(&mut world, (0, 0), fumes, 1);
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, air, bottle, 2, tight, None),
        Err(cdda_sim::pockets::Fits::WontHoldGas),
        "**watertight is not airtight**"
    );
    // **And a solid does not care about either flag.**
    let solid = cdda_sim::drop_item(&mut world, (0, 0), water, 1);
    cdda_sim::item_registry::set_phases(
        &mut world,
        &[(water, cdda_sim::item_registry::Phase::Solid)],
    );
    assert_eq!(
        cdda_sim::containment::put_in_pocket(&mut world, solid, bottle, 3, leaky, None),
        Ok(()),
        "**a solid goes into a leaky pocket**"
    );
}

/// **What a container holds takes room with it**, which is the twin of the weight rule.
///
/// Reference: `item::volume( integral, ignore_contents )` (`item.cpp:7511-7590`) adds `item_contents::item_size_modifier` (`item_contents.cpp:2673-2680`) unless it is told not
/// to, so a full bag is bigger than an empty one.
#[test]
fn a_container_takes_the_room_of_what_it_holds() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["backpack", "rock"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: if id == "rock" { 500 } else { 15_000 },
            weight_g: if id == "rock" { 1_000 } else { 800 },
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let names = cdda_sim::item_registry::snapshot(&mut world);
    let bag_kind = cdda_sim::item_registry::id_of(&mut world, "backpack").expect("the bag");
    let rock_kind = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let bag = cdda_sim::drop_item(&mut world, (0, 0), bag_kind, 1);
    let rock = cdda_sim::drop_item(&mut world, (0, 0), rock_kind, 1);
    assert!(cdda_sim::containment::put_inside(&mut world, rock, bag));
    assert_eq!(
        cdda_sim::containment::volume_of(&world, bag, &names, false),
        15_000,
        "**the bag alone**"
    );
    assert_eq!(
        cdda_sim::containment::volume_of(&world, bag, &names, true),
        15_500,
        "**and the rock inside takes its room with it**"
    );
}

/// **A box that holds a rock takes the rock's room too.** Reference: `item::volume( integral, ignore_contents )` (`item.cpp:7511-7590`): the room a thing asks for
/// when it is put away is its own volume **plus what it holds**, so a hundred-millilitre box carrying a hundred-millilitre rock needs two hundred.
#[test]
fn a_box_holding_a_rock_takes_the_rock_s_room_too() {
    let mut world = World::new();
    let box_entity = box_of(&mut world, 250);
    let rock = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    insert_into(&mut world, box_entity, rock, volume_of).expect("the rock fits");
    // **Not "too big": the room left refuses it**, so the box is put in one with a hundred already inside - the reference keeps two messages, and a payload that
    // fits an empty pocket but not the room left is the second one.
    let tight = box_of(&mut world, 250);
    let first = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    insert_into(&mut world, tight, first, volume_of).expect("the first leaves a hundred and fifty");
    assert_eq!(
        insert_into(&mut world, tight, box_entity, volume_of),
        Err(InsertError::NotEnoughSpace {
            remaining_ml: 150,
            wanted_ml: 200
        }),
        "the box is a hundred, and the rock inside takes another hundred"
    );
    let roomy = box_of(&mut world, 250);
    assert_eq!(
        insert_into(&mut world, roomy, box_entity, volume_of),
        Ok(()),
        "two hundred fit in two hundred and fifty"
    );
}

/// **A box that holds a rock weighs the rock too.** Reference: `item::weight` (`item.cpp:7229`) sums the contents, and the pocket's weight check asks that number, so a
/// box carrying a rock is a hundred grams and not fifty.
#[test]
fn a_box_that_holds_a_rock_weighs_the_rock_too() {
    let mut world = World::new();
    let weighed = |_: Entity| ItemFacts::solid_weighing(100, 50);
    let box_entity = box_of(&mut world, 250);
    let rock = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    insert_into(&mut world, box_entity, rock, weighed).expect("the rock fits");
    let mut tight = Container::new(250);
    tight.pockets = vec![cdda_sim::PocketData {
        weight_capacity_grams: 75,
        ..cdda_sim::PocketData::of(250)
    }];
    let tight_entity = drop_item(&mut world, (5, 5), ItemTypeId(9), 1);
    world.entity_mut(tight_entity).insert(tight);
    assert_eq!(
        insert_into(&mut world, tight_entity, box_entity, weighed),
        Err(InsertError::TooHeavy {
            capacity_grams: 75,
            wanted_grams: 100
        }),
        "the box is fifty grams, and the rock inside another fifty"
    );
}
