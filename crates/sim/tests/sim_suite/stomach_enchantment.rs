//! **A mutation that changes how much a body can hold**, and the pair the food clock needs.
//!
//! Reference: `stomach_contents::capacity` (`src/stomach.cpp:362-366`) scales the stomach's stored maximum by the creature's `STOMACH_SIZE_MULTIPLIER`, which
//! `enchantment_cache::modify_value` answers from the mutations, bionics and worn items the creature carries. The port's `update_stomach` has always taken that pair as a parameter;
//! the gap was that **no stage computed it**, so the pair was a figure a test could invent and a player never had.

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

fn a_body_holding(mutation: Option<&str>) -> (World, Entity) {
    let mut world = World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    if let Some(id) = mutation {
        world
            .entity_mut(me)
            .insert(cdda_sim::mutations::Mutations(vec![id.to_owned()]));
    }
    (world, me)
}

/// **The pair is the creature's, not the caller's**: nothing for a plain body, `+50%` for a large one, and `-70%` for a tiny one.
#[test]
fn a_mutation_changes_the_stomach() {
    let table = the_pin();
    let (world, me) = a_body_holding(None);
    assert_eq!(
        cdda_sim::body::stomach_enchantment_of(&world, &table, me),
        (0.0, 0.0),
        "**a plain body's stomach is the stored maximum**"
    );
    let (world, me) = a_body_holding(Some("LARGE"));
    assert_eq!(
        cdda_sim::body::stomach_enchantment_of(&world, &table, me),
        (0.0, 0.5),
        "**the large trait is half again**"
    );
    let (world, me) = a_body_holding(Some("TINYSTOMACH"));
    let (add, multiply) = cdda_sim::body::stomach_enchantment_of(&world, &table, me);
    assert!(
        (add - 0.0).abs() < 0.000_1 && (multiply + 0.7).abs() < 0.000_1,
        "**and the tiny stomach takes away seven tenths**"
    );
}

/// **And the capacity follows**: a thousand millilitres of stomach holds fifteen hundred with the large trait and three hundred with the tiny one.
#[test]
fn the_capacity_follows_the_mutation() {
    let table = the_pin();
    let mut stomach = cdda_sim::digest::StomachContents::new(1000, true);
    let (world, me) = a_body_holding(Some("LARGE"));
    let (add, multiply) = cdda_sim::body::stomach_enchantment_of(&world, &table, me);
    assert_eq!(
        stomach.capacity_of(add, multiply),
        1500,
        "**a thousand and a half**"
    );
    let (world, me) = a_body_holding(Some("TINYSTOMACH"));
    let (add, multiply) = cdda_sim::body::stomach_enchantment_of(&world, &table, me);
    stomach.max_volume_ml = 1000;
    assert_eq!(
        stomach.capacity_of(add, multiply),
        300,
        "**and three hundred for the tiny one**"
    );
}
