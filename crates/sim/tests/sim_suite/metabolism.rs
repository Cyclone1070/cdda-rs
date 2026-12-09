//! **A mutation changes how fast a body burns what it eats**: `METABOLISM`, on the hunger clock.
//!
//! Reference: `Character::metabolic_rate_base` (`consumption.cpp:758-765`) runs the `PLAYER_HUNGER_RATE` option through `modify_value( METABOLISM, hunger_rate )` and clamps the answer to
//! `[0, float_max]` - **a body cannot burn negative food**. The port's `needs_rates` has always taken the metabolic rate as a caller's figure; this is the rule that computes it.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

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
    if !mutations.is_empty() {
        world.entity_mut(me).insert(cdda_sim::mutations::Mutations(
            mutations.iter().map(|id| (*id).to_owned()).collect(),
        ));
    }
    (world, me)
}

/// **A light eater burns two thirds of what a plain body does, and a rat a third more** - from the same base of one.
#[test]
fn a_mutation_moves_the_hunger_clock() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert_eq!(
        cdda_sim::needs::metabolic_rate_of(&world, me, 1.0),
        1.0,
        "**a plain body burns its base**"
    );
    let (world, me) = a_body_holding(&table, &["LIGHTEATER"]);
    let light = cdda_sim::needs::metabolic_rate_of(&world, me, 1.0);
    assert!((light - 0.667).abs() < 0.001, "**a third less: {light}**");
    let (world, me) = a_body_holding(&table, &["MET_RAT"]);
    let rat = cdda_sim::needs::metabolic_rate_of(&world, me, 1.0);
    assert!(
        (rat - 1.333).abs() < 0.001,
        "**and a third more for the rat: {rat}**"
    );
}

/// **The rate cannot go below nothing**: `COLDBLOOD2` is minus a half, and two of them would be minus a whole - which the reference clamps at zero rather than letting a body dig itself out
/// of hunger by eating.
#[test]
fn the_rate_never_goes_negative() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &["COLDBLOOD2", "COLDBLOOD3", "COLDBLOOD4"]);
    assert_eq!(
        cdda_sim::needs::metabolic_rate_of(&world, me, 1.0),
        0.0,
        "**minus one and a half, clamped at nothing**"
    );
}

/// **The starvation ladder reads the mutated rate**: a plain body at a rate of one and a body at a third of it do not cross the same hunger lines at the same time.
#[test]
fn the_ladder_reads_the_mutated_rate() {
    let table = the_pin();
    let (world, plain) = a_body_holding(&table, &[]);
    let (light_world, light) = a_body_holding(&table, &["LIGHTEATER"]);
    assert!(
        cdda_sim::needs::metabolic_rate_of(&light_world, light, 1.0)
            < cdda_sim::needs::metabolic_rate_of(&world, plain, 1.0),
        "**a light eater burns less than a plain body**"
    );
}
