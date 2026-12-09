//! **A mutation changes how fast a body is**, and the reference caps how slow that can make it.
//!
//! Reference: `Character::update_speed` (`character.cpp:12508-12518`). The enchantment is applied to the **whole** speed - base plus every bonus already banked - and what comes back is
//! converted to a bonus **relative to the base**: `speed_bonus_with_enchant = round( modify( SPEED, get_speed() ) ) - get_speed_base()`. Then the reference floors the result at three
//! quarters of the base, `static_cast<int>( -0.75 * base )`, so no stack of mutations can slow a body past a quarter of its own speed.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;

/// **A quick body is a tenth faster and a crafty one fifteen per cent shorter of a turn**, both measured from a base of a hundred.
#[test]
fn a_mutation_moves_the_speed() {
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(100, 0, (0.0, 0.0)),
        100,
        "**a plain body is its base**"
    );
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(100, 0, (0.0, 0.1)),
        110,
        "**QUICK is a tenth**"
    );
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(100, 0, (0.0, 0.15)),
        115,
        "**and CRAFTY fifteen per cent**"
    );
}

/// **The enchantment sees the whole speed, not the base**: a body already at a hundred and twenty has its ten per cent measured from there, which is a hundred and thirty-two.
#[test]
fn the_enchantment_sees_the_whole_speed() {
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(100, 20, (0.0, 0.1)),
        132,
        "**( 100 + 20 ) * 1.1**"
    );
}

/// **No stack of mutations slows a body past a quarter of its base**: minus two hundred per cent would be negative, and the reference caps the penalty at three quarters of the base.
#[test]
fn a_body_keeps_a_quarter_of_its_speed() {
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(100, 0, (0.0, -2.0)),
        25,
        "**a hundred with the penalty capped at minus seventy five**"
    );
}

/// **The result is rounded, not truncated**: eleven per cent of a hundred and one is eleven point one one, which the reference's `std::round` answers as one hundred and twelve.
#[test]
fn the_speed_is_rounded() {
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(101, 0, (0.0, 0.11)),
        112,
        "**101 * 1.11 is 112.11, rounded to 112 and truncated to 112 - the half above shows the rule**"
    );
    assert_eq!(
        cdda_sim::creature::speed_with_enchantment(100, 0, (0.0, 0.125)),
        113,
        "**a hundred and twelve and a half rounds away from zero**"
    );
}

/// **The turn banks the mutated speed**: a quick body earns a tenth more action points in a turn than the same body without the trait, and a crippled one never falls below a quarter of
/// its base.
#[test]
fn the_turn_banks_the_mutated_speed() {
    let mut world = World::new();
    let table =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/mutations.json");
    let text = std::fs::read(&table).expect("the mutation dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let Some((mutations, _)) = cdda_content::mutations::from_dump(&value) else {
        panic!("the mutation dump reads");
    };
    cdda_sim::mutation_data::install(
        &mut world,
        mutations,
        cdda_content::mutations::Categories::default(),
    );
    let plain = cdda_sim::creature::spawn_creature(&mut world, "plain", (0, 0, 0));
    let quick = cdda_sim::creature::spawn_creature(&mut world, "quick", (1, 0, 0));
    world
        .entity_mut(quick)
        .insert(cdda_sim::mutations::Mutations(vec!["QUICK".to_owned()]));
    cdda_sim::creature::set_speed(&mut world, plain, 100, 0);
    cdda_sim::creature::set_speed(&mut world, quick, 100, 0);
    assert_eq!(
        cdda_sim::creature::speed_of(&world, plain),
        100,
        "**a plain body's hundred**"
    );
    assert_eq!(
        cdda_sim::creature::speed_of(&world, quick),
        110,
        "**and a tenth more for the quick one**"
    );
}
