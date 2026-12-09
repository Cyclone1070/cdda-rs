//! **How much a body can carry, once its mutations have said**: `CARRY_WEIGHT`.
//!
//! Reference: `Character::weight_capacity` (`character.cpp:3353-3367`) starts from `Creature::weight_capacity`, adds four kilograms a point of strength, runs the total through
//! `enchantment_cache->modify_value( CARRY_WEIGHT, ret )` and floors it at nothing - **a mutation cannot make a body carry a negative weight**. 21 mutations in the pin state one, and two
//! of them (`ANIMAL_FEET`, `RABBIT_FEET`) state two rows each, which is why the add and the multiply are summed rather than the last one winning.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

fn the_pin() -> cdda_content::mutations::Mutations {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/mutations.json");
    let text = std::fs::read(&path).expect("the mutation dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let Some((table, _)) = cdda_content::mutations::from_dump(&value) else {
        panic!("the mutation dump reads");
    };
    table
}

fn a_body_holding(
    table: &cdda_content::mutations::Mutations,
    mutations: &[&str],
) -> (World, Entity) {
    let mut world = World::new();
    cdda_sim::mutation_data::install(
        &mut world,
        table.clone(),
        cdda_content::mutations::Categories::default(),
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Strength { base: 8 });
    if !mutations.is_empty() {
        world.entity_mut(me).insert(cdda_sim::mutations::Mutations(
            mutations.iter().map(|id| (*id).to_owned()).collect(),
        ));
    }
    (world, me)
}

/// **A strong back carries a third more**: thirteen kilograms and eight points of strength are forty-five, and `STRONGBACK` makes it sixty thousand seven hundred and fifty.
#[test]
fn a_mutation_moves_the_capacity() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert_eq!(
        cdda_sim::creature::carrying_capacity(&world, me),
        45_000,
        "**thirteen kilograms and four for each of eight points of strength**"
    );
    let (world, me) = a_body_holding(&table, &["STRONGBACK"]);
    assert_eq!(
        cdda_sim::creature::carrying_capacity(&world, me),
        60_750,
        "**and a third more with the strong back**"
    );
    let (world, me) = a_body_holding(&table, &["BADBACK"]);
    assert_eq!(
        cdda_sim::creature::carrying_capacity(&world, me),
        29_250,
        "**while a bad back takes a third away**"
    );
}

/// **Two rows of one mutation both count**: `ANIMAL_FEET` states `+0.35` and `-0.2`, which sum to `+0.15`, so the capacity is a seventh and a half more rather than a fifth less.
///
/// **The last gram is the reference's own arithmetic**: `45000 * 1.15` in doubles is `51749.99999999999`, and `units::mass` truncates it. The pin is 51,749 and not 51,750 for the same
/// reason the port's own cast is a truncation - writing 51,750 here would be pinning decimal arithmetic the reference never does.
#[test]
fn two_rows_of_one_mutation_add() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &["ANIMAL_FEET"]);
    assert_eq!(
        cdda_sim::creature::carrying_capacity(&world, me),
        51_749,
        "**forty-five thousand times one point one five, and the float truncates**"
    );
}

/// **A mutation cannot make the capacity negative**: the reference floors the figure at nothing, so a body carrying a stack of cutting mutations still carries nothing rather than owing weight.
#[test]
fn the_capacity_never_goes_negative() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &["BADBACK", "HOLLOW_BONES", "SMALL2"]);
    assert_eq!(
        cdda_sim::creature::carrying_capacity(&world, me),
        0,
        "**nothing rather than a debt: ( -0.35 ) + ( -0.4 ) + ( -0.5 ) is one and a quarter off, so the product is negative and the floor answers zero**"
    );
}
