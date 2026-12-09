//! **How fast a body heals, once its mutations have had their say**: `REGEN_HP` and `REGEN_HP_AWAKE`, read from the creature.
//!
//! Reference: `Character::healing_rate` (`character.cpp:6275-6297`): the base rate runs through `REGEN_HP`, the awake term is `( 1 - rest ) * heal_rate * ( modify_value( REGEN_HP_AWAKE, 1 ) - 1 )`,
//! the asleep term is `rest * heal_rate * ( 1 + lifestyle / 200 )`, and a final rate under `0.000007` is zero - **one hit point per day is not a rate, it is rounding**. `healing_rate` had the
//! arithmetic and no way to reach it; `healing_rate_of` is the creature's half.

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

/// **A plain body resting heals at the base rate, and one awake at nothing**: the awake term is `( 1 - rest ) * heal_rate * ( 1 - 1 )`, which is zero for a body with no `REGEN_HP_AWAKE`.
#[test]
fn rest_and_wakefulness_are_different_terms() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let resting = cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 1.0, 0.0);
    assert!(
        (resting - 0.001).abs() < 1e-9,
        "**a rest quality of one is the base rate: {resting}**"
    );
    let awake = cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 0.0, 0.0);
    assert_eq!(awake, 0.0, "**and awake is nothing at all**");
}

/// **`FASTHEALER` heals half again as fast asleep and a seventh faster awake**: the two rows are two different stats, and the awake term is the *excess* over one, not the figure itself.
#[test]
fn the_two_healing_stats_are_two_terms() {
    let (world, me) = a_body_holding(&the_pin(), &["FASTHEALER"]);
    let resting = cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 1.0, 0.0);
    assert!(
        (resting - 0.0015).abs() < 1e-9,
        "**one and a half times the base: {resting}**"
    );
    // Awake: ( 1 - 0 ) * 0.0015 * ( 1.133 - 1 ) = 0.0001995.
    let awake = cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 0.0, 0.0);
    assert!(
        (awake - 0.000_199_5).abs() < 1e-9,
        "**and a seventh of the enhanced rate awake: {awake}**"
    );
}

/// **A body that does not heal, does not heal**: `NOHEAL` is minus one, so both terms are zero and the final rate is the reference's epsilon zero.
#[test]
fn a_body_that_does_not_heal() {
    let (world, me) = a_body_holding(&the_pin(), &["NOHEAL"]);
    assert_eq!(
        cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 1.0, 0.0),
        0.0,
        "**resting, still nothing**"
    );
}

/// **A lifestyle lifts the sleeping rate**: the asleep term carries `( 1 + lifestyle / 200 )`, so a body of lifestyle one hundred heals half again as fast while it sleeps and not at all
/// while it is awake.
#[test]
fn a_good_life_heals_in_sleep() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let rested = cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 1.0, 100.0);
    assert!(
        (rested - 0.0015).abs() < 1e-9,
        "**one and a half times: {rested}**"
    );
    assert_eq!(
        cdda_sim::regeneration::healing_rate_of(&world, me, 0.001, 0.0, 100.0),
        0.0,
        "**and awake, the lifestyle lifts nothing**"
    );
}
