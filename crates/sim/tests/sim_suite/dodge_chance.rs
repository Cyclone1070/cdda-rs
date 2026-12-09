//! **A mutation changes how hard a body is to hit**, and the reference asks it of **zero**.
//!
//! Reference: `Character::reset_stats` (`character.cpp:3942`) - `mod_dodge_bonus( enchantment_cache->modify_value( DODGE_CHANCE, 0 ) )`. The enchantment runs on **0** and what comes
//! back is a **bonus**, not a scale of the body's own dodge. Every row in the pin is an add - a fluffy tail is +4, butterfly wings are -4 - so a multiply on its own would be worth
//! nothing, which is the kind of rule a port gets wrong by scaling the base instead.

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

/// **The dodge bonus is the summed adds**, and it is a bonus rather than a scale: a fluffy tail is four, butterfly wings minus four.
#[test]
fn a_mutation_moves_the_dodge() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert_eq!(
        cdda_sim::creature::dodge_chance_of(&world, me),
        0,
        "**nothing for a plain body**"
    );
    let (world, me) = a_body_holding(&table, &["TAIL_FLUFFY"]);
    assert_eq!(
        cdda_sim::creature::dodge_chance_of(&world, me),
        4,
        "**a fluffy tail is four**"
    );
    let (world, me) = a_body_holding(&table, &["WINGS_BUTTERFLY"]);
    assert_eq!(
        cdda_sim::creature::dodge_chance_of(&world, me),
        -4,
        "**and butterfly wings take four away**"
    );
    let (world, me) = a_body_holding(&table, &["TAIL_FLUFFY", "DENSE_BONES"]);
    assert_eq!(
        cdda_sim::creature::dodge_chance_of(&world, me),
        3,
        "**four and minus one**"
    );
}

/// **The bonus is added to the body's defence**, not multiplied into it: a fluffy-tailed body dodges four more than the same body with a plain one.
#[test]
fn the_defence_carries_it() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    let plain = cdda_sim::creature::defence_of(&world, me);
    let (world, me) = a_body_holding(&table, &["TAIL_FLUFFY"]);
    let fluffy = cdda_sim::creature::defence_of(&world, me);
    assert!(
        fluffy.dodge > plain.dodge,
        "**a fluffy tail dodges better than none: {plain:?} against {fluffy:?}**"
    );
}

/// **The enchantment runs on zero and both of its halves are felt**: the pin has no `DODGE_CHANCE` row with a multiply, so a hand-built one states `add 2` with `multiply 1.0`, which is
/// `( 0 + 2 ) * ( 1 + 1 )` and answers **four**. An implementation that only sums the adds answers two and is caught here.
#[test]
fn a_multiply_is_a_scale_of_the_add() {
    let mut text = String::from(
        "{\"mutations\":[{\"id\":\"weird\",\"points\":0,\"visibility\":0,\"valid\":true,\"purifiable\":true,\"startingtrait\":false,\"threshold\":false,\"threshreq\":[],\"vitamin_cost\":0,\"enchant_values\":[{\"value\":\"DODGE_CHANCE\",\"add\":2,\"multiply\":1}],\"prereqs\":[],\"prereqs2\":[],\"cancels\":[],\"category\":[]}]}",
    );
    text.push_str("");
    let value = cdda_json::parse(text.as_bytes()).expect("the hand-built dump");
    let Some((table, _)) = cdda_content::mutations::from_dump(&value) else {
        panic!("the hand-built dump reads");
    };
    let (world, me) = a_body_holding(&table, &["weird"]);
    assert_eq!(
        cdda_sim::creature::dodge_chance_of(&world, me),
        4,
        "**two added to zero and doubled**"
    );
}
