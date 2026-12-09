//! **How much of a beating a body can take, once its mutations have said**: `MAX_HP`.
//!
//! Reference: `Character::get_max_hp( base )` (`src/character.cpp:5290-5300`) is `hp_max( base )`, and `hp_max` (`:5270-5290`) runs the figure through
//! `enchantment_cache::modify_value( enchant_vals::mod::MAX_HP, base )` before flooring it at one. The port stored `Health { hp, max_hp }` with the figure the caller handed it, which is the same
//! shape as the stomach's gap: a rule written, and nobody computing what it should be given.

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

fn a_body_holding(mutations: &[&str]) -> (World, Entity) {
    let mut world = World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::mutations::Mutations(
        mutations.iter().map(|id| (*id).to_owned()).collect(),
    ));
    (world, me)
}

/// **A tough body is a fifth more**, and a flimsy one a quarter less - of the same hundred points of base.
#[test]
fn a_mutation_moves_the_maximum() {
    let table = the_pin();
    let (world, me) = a_body_holding(&[]);
    assert_eq!(
        cdda_sim::creature::hp_max_of(&world, &table, me, 100),
        100,
        "**a plain body is its base**"
    );
    let (world, me) = a_body_holding(&["TOUGH"]);
    assert_eq!(
        cdda_sim::creature::hp_max_of(&world, &table, me, 100),
        120,
        "**a fifth more**"
    );
    let (world, me) = a_body_holding(&["FLIMSY"]);
    assert_eq!(
        cdda_sim::creature::hp_max_of(&world, &table, me, 100),
        75,
        "**and a quarter less**"
    );
}

/// **Mutually exclusive mutations do not stack, but held ones add and multiply together**: `TOUGH2` and `DENSE_BONES` are `( 100 * 1.3 ) + 4`.
#[test]
fn two_states_run_together() {
    let table = the_pin();
    let (world, me) = a_body_holding(&["TOUGH2", "DENSE_BONES"]);
    assert_eq!(
        cdda_sim::creature::hp_max_of(&world, &table, me, 100),
        135,
        "**( 100 + 4 ) * 1.3 is 135.2, and the reference truncates it**"
    );
}
