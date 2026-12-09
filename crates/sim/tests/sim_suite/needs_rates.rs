//! **The three clocks a body runs on**: hunger, thirst and sleepiness, each with its own enchantment.
//!
//! Reference: `Character::calc_needs_rates` (`character.cpp:5273-5319`). The option supplies each base, and then all three run through `modify_value` in one place - `HUNGER` on the figure that
//! has **already** had `METABOLISM` applied, `SLEEPINESS` and `THIRST` on the option itself. The order matters: `METABOLISM` is a scale of the hunger base and `HUNGER` is a modifier of the
//! result, so a body with both has the two multiplied.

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

fn rates(world: &World, me: Entity) -> cdda_sim::needs::NeedsRates {
    cdda_sim::needs::needs_rates_of(world, me, 2_400, 1.0, 1.0, 1.0)
}

/// **A plain body runs at the options**, all three of them, with no mutation to move them.
#[test]
fn a_plain_body_runs_at_the_options() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let rates = rates(&world, me);
    assert_eq!(rates.hunger, 1.0, "**hunger**");
    assert_eq!(rates.thirst, 1.0, "**thirst**");
    assert_eq!(rates.sleepiness, 1.0, "**sleepiness**");
    assert_eq!(
        rates.kcal, 2_400.0,
        "**and the day's calories are the body's own**"
    );
}

/// **A sleepy body sleeps a third sooner and a wakeful one half as fast**, and neither touches hunger or thirst.
#[test]
fn the_sleep_clock_has_its_own_scale() {
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &["SLEEPY"]);
    let sleepy = rates(&world, me);
    assert!(
        (sleepy.sleepiness - 1.333).abs() < 0.001,
        "**a third more: {}**",
        sleepy.sleepiness
    );
    assert_eq!(sleepy.thirst, 1.0, "**thirst is untouched**");
    let (world, me) = a_body_holding(&pin, &["WAKEFUL3"]);
    let wakeful = rates(&world, me);
    assert!(
        (wakeful.sleepiness - 0.5).abs() < 0.001,
        "**half of it: {}**",
        wakeful.sleepiness
    );
}

/// **Thirst has its own scale too**: `THIRST3` is three times, `PLANTSKIN` is four fifths.
#[test]
fn the_thirst_clock_has_its_own_scale() {
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &["THIRST3"]);
    assert_eq!(rates(&world, me).thirst, 3.0, "**three times**");
    let (world, me) = a_body_holding(&pin, &["PLANTSKIN"]);
    assert!(
        (rates(&world, me).thirst - 0.8).abs() < 0.001,
        "**four fifths**"
    );
}

/// **`METABOLISM` and the hunger clock are two different rules**: `MET_RAT` states both, so its hunger is one and a third and its sleepiness one and a half, in the reference's order.
#[test]
fn two_hunger_rules_compose() {
    let (world, me) = a_body_holding(&the_pin(), &["MET_RAT"]);
    let rates = rates(&world, me);
    assert!(
        (rates.hunger - 1.333).abs() < 0.001,
        "**metabolism: {}**",
        rates.hunger
    );
    assert!(
        (rates.sleepiness - 1.5).abs() < 0.001,
        "**sleepiness: {}**",
        rates.sleepiness
    );
}

/// **A `HUNGER` row multiplies the metabolic figure rather than replacing it**: the pin has no `HUNGER` row at all, so this hand-built one states a half and must answer one and a half from a
/// base that is already one - which a port that ignored `HUNGER` would answer as one.
#[test]
fn the_hunger_modifier_layers_on_the_rate() {
    let text = r#"{"mutations":[{"id":"hungry_one","points":0,"visibility":0,"valid":true,"purifiable":true,"startingtrait":false,"threshold":false,"threshreq":[],"vitamin_cost":0,"enchant_values":[{"value":"HUNGER","add":0,"multiply":0.5}],"prereqs":[],"prereqs2":[],"cancels":[],"category":[]}]}"#;
    let value = cdda_json::parse(text.as_bytes()).expect("the hand-built dump");
    let Some((table, _)) = cdda_content::mutations::from_dump(&value) else {
        panic!("the hand-built dump reads");
    };
    let (world, me) = a_body_holding(&table, &["hungry_one"]);
    assert_eq!(
        cdda_sim::needs::needs_rates_of(&world, me, 2_400, 1.0, 1.0, 1.0).hunger,
        1.5,
        "**one and a half**"
    );
}
