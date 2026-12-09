//! **How loud a body's footsteps are**, which is the sound the monsters walk towards.
//!
//! Reference: `Character::footstep_noise` (`character.cpp:2296-2337`): a walking body makes **six**, a stealthy one **three**, the movement mode scales it, a mounted rider's
//! mount overrides the figure entirely, and an **unmounted** body then runs it through `calculate_by_enchantment( volume, FOOTSTEP_NOISE )` and rounds. The debug-silent trait answers zero
//! before any of that.
//!
//! The port has never made a footstep sound, so this is the rule and its numbers first; the emission is the caller's and `sounds::make_sound` is what it will call.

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

/// **A walking body is six and a sneaking one three**, before any trait.
#[test]
fn a_step_is_six_or_three() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, false, 1.0),
        6,
        "**a walk**"
    );
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, true, 1.0),
        3,
        "**and a sneak**"
    );
}

/// **A light step is two point four and a clumsy one ten**, from a walk of six: the trait multiplies, and the answer is **rounded**, not truncated.
#[test]
fn a_mutation_moves_the_step() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &["LIGHTSTEP"]);
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, false, 1.0),
        2,
        "**six times four tenths is two point four, rounded to two**"
    );
    let (world, me) = a_body_holding(&table, &["CLUMSY"]);
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, false, 1.0),
        10,
        "**six times one and seven tenths is ten point two, rounded to ten**"
    );
}

/// **The trait can silence a body completely**: `SMALL2` is minus one, so a walking body of six makes nothing at all.
#[test]
fn a_mutation_can_silence_a_step() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &["SMALL2"]);
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, false, 1.0),
        0,
        "**six times nothing**"
    );
}

/// **The movement mode scales the step before the trait does**: a run at one and a half times makes a plain body nine and a light one three point six, rounded three.
#[test]
fn the_mode_scales_the_step() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, false, 1.5),
        9,
        "**six and a half times more**"
    );
    let (world, me) = a_body_holding(&table, &["LIGHTSTEP"]);
    assert_eq!(
        cdda_sim::creature::footstep_noise_of(&world, me, false, 1.5),
        4,
        "**six times one and a half is nine, times four tenths is three point six, rounded to four**"
    );
}
