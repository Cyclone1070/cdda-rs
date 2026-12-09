//! **A mutation changes how long a meal takes**: `CONSUME_TIME_MOD`, on the eat and drink clock.
//!
//! Reference: `Character::get_consume_time` (`consumption.cpp:1773-1841`). The modifier is asked **only** on the food, drink and chem branches, it is multiplied by the solid or liquid consume
//! modifier, and it is applied at the very end: `time = std::max( 1_seconds, time ); return time * consume_time_modifier;`. Because a `time_duration` counts **moves**, the multiplication
//! truncates at move granularity and not at second granularity, which is the difference between 3.45 seconds of moves and 3 seconds of moves.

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

/// **A hundred millilitres of food is twenty seconds, and table manners are half as long again** - the multiplier is a fraction *added* to one, so `0.5` is one and a half times.
#[test]
fn a_meal_has_a_length() {
    use cdda_sim::eating::ComestibleType;
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &[]);
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 100, 0, 1, ComestibleType::Food, false),
        2_000,
        "**twenty seconds, a hundred moves each**"
    );
    let (world, me) = a_body_holding(&pin, &["TABLEMANNERS"]);
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 100, 0, 1, ComestibleType::Food, false),
        3_000,
        "**one and a half times it**"
    );
}

/// **The multiplication happens in moves, not in seconds**: a hundred and one millilitres is 20.2 seconds, and `GOURMAND`'s three quarters of it is 1515 moves - which is 15.15 seconds, and
/// a port that rounded the seconds first would answer 1500.
#[test]
fn the_scale_is_applied_to_moves() {
    use cdda_sim::eating::ComestibleType;
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &["GOURMAND"]);
    // 101 / 5 = 20 seconds (integer division); 2 000 moves; times 0.75 is 1 500.
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 101, 0, 1, ComestibleType::Food, false),
        1_500,
        "**the floor is applied before the scale**"
    );
    // 105 / 5 = 21 seconds; 2 100 moves; times 0.75 is 1 575.
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 105, 0, 1, ComestibleType::Food, false),
        1_575,
        "**and the scale is applied to the moves**"
    );
}

/// **A drink is three times as fast and its modifier is the same one**: 250 mL in five charges is 50 mL, drunk at 15 mL/s is 3 seconds, and `WIDE_MOUTH` quarters it.
#[test]
fn a_drink_is_quick() {
    use cdda_sim::eating::ComestibleType;
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &[]);
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 250, 0, 5, ComestibleType::Drink, false),
        300,
        "**three seconds**"
    );
    let (world, me) = a_body_holding(&pin, &["WIDE_MOUTH"]);
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 250, 0, 5, ComestibleType::Drink, false),
        75,
        "**a quarter of it**"
    );
}

/// **The one-second floor comes first and the scale applies after it**: a tiny pill of one millilitre is a fifth of a second, floored to one second, and `TABLEMANNERS` halves the floor to
/// one and a half seconds - the reference's `max( 1_seconds, time ) * modifier`, not a floor after the scale.
#[test]
fn the_floor_comes_before_the_scale() {
    use cdda_sim::eating::ComestibleType;
    let pin = the_pin();
    let (world, me) = a_body_holding(&pin, &[]);
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 1, 0, 1, ComestibleType::Food, false),
        100,
        "**one second**"
    );
    let (world, me) = a_body_holding(&pin, &["TABLEMANNERS"]);
    assert_eq!(
        cdda_sim::eating::consume_moves_of(&world, me, 1, 0, 1, ComestibleType::Food, false),
        150,
        "**and a hundred and fifty moves of it**"
    );
}
