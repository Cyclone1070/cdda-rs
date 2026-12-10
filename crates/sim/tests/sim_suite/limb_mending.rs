//! **How fast a broken limb mends**: `Character::mend`'s healing factor (`suffer.cpp:1803-1870`).
//!
//! Reference: the factor starts at one and is multiplied by every circumstance in the reference's order - cigarettes or the nicotine withdrawal scale, drink or the alcohol one, radiation,
//! sleep at four times or dead tiredness at three quarters or rest at `1 + rest_quality`, lifestyle, the square root of stored over healthy calories, and the thirst slide - and only then
//! runs through `MENDING_MODIFIER`. **A factor of zero or less mends nothing**, which is the reference's early return rather than a rate of zero spread over the limb.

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

/// A body with nothing wrong with it: no smoke, no drink, no radiation, awake and rested, well fed and watered.
fn well() -> cdda_sim::regeneration::LimbMending {
    cdda_sim::regeneration::LimbMending {
        smoking: false,
        nicotine_addiction: 0,
        drunk: false,
        alcohol_addiction: 0,
        rad: 0,
        radiogenic: false,
        sleeping: false,
        sleepiness: 0,
        rest_quality: 0.0,
        lifestyle: 0.0,
        stored_kcal: 100_000,
        healthy_kcal: 100_000,
        thirst: 0.0,
    }
}

/// **A healthy body mends at the base rate**, and the factor is exactly one when nothing is wrong.
#[test]
fn a_healthy_body_mends_at_one() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &well()),
        1.0,
        "**no circumstance, no change**"
    );
}

/// **Sleeping quadruples the mending and dead tiredness cuts it to three quarters**, and resting awake lands between them at `1 + rest_quality`.
#[test]
fn sleep_speeds_it_and_tiredness_slows_it() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let sleeping = cdda_sim::regeneration::LimbMending {
        sleeping: true,
        ..well()
    };
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &sleeping),
        4.0,
        "**four times**"
    );
    let dead_tired = cdda_sim::regeneration::LimbMending {
        sleepiness: 400,
        ..well()
    };
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &dead_tired),
        0.75,
        "**three quarters**"
    );
    let resting = cdda_sim::regeneration::LimbMending {
        rest_quality: 0.5,
        ..well()
    };
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &resting),
        1.5,
        "**and one and a half when resting**"
    );
}

/// **Smoke and drink halve it, and an addiction without the effect scales between a quarter and three quarters**: the reference splits the two, and the split is the whole rule.
#[test]
fn smoke_and_drink_slow_it() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let smoking = cdda_sim::regeneration::LimbMending {
        smoking: true,
        ..well()
    };
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &smoking),
        0.5,
        "**half while smoking**"
    );
    let craving = cdda_sim::regeneration::LimbMending {
        nicotine_addiction: 3,
        ..well()
    };
    // The floor of the scale is a quarter, at the minimum addiction level.
    assert!(
        (cdda_sim::regeneration::limb_mending_factor(&world, me, &craving) - 0.25).abs() < 0.001,
        "**a quarter at the first level of addiction**"
    );
    let badly_hooked = cdda_sim::regeneration::LimbMending {
        nicotine_addiction: 20,
        ..well()
    };
    assert!(
        (cdda_sim::regeneration::limb_mending_factor(&world, me, &badly_hooked) - 0.75).abs()
            < 0.001,
        "**and three quarters at the last**"
    );
}

/// **Radiation slows it and a radiogenic body ignores it**: a thousand rads stops mending entirely, which the factor shows as zero and the caller reads as nothing.
#[test]
fn radiation_slows_it() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let radiated = cdda_sim::regeneration::LimbMending { rad: 500, ..well() };
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &radiated),
        0.5,
        "**half at five hundred rads**"
    );
    let immune = cdda_sim::regeneration::LimbMending {
        rad: 500,
        radiogenic: true,
        ..well()
    };
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &immune),
        1.0,
        "**and nothing at all for a body that lives on it**"
    );
}

/// **The mutation is applied last and it can stop the mending**: `SLOWHEALER3` is a tenth, and a body with `NOHEAL` mends not at all.
#[test]
fn the_mutation_is_applied_last() {
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &["SLOWHEALER3"]);
    assert!(
        (cdda_sim::regeneration::limb_mending_factor(&world, me, &well()) - 0.1).abs() < 0.001,
        "**a tenth**"
    );
    let (world, me) = a_body_holding(&pin, &["NOHEAL"]);
    assert_eq!(
        cdda_sim::regeneration::limb_mending_factor(&world, me, &well()),
        0.0,
        "**and nothing at all**"
    );
}
