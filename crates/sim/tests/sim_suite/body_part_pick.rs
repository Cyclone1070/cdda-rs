//! **The rule that turns a blow into a hurt part**: `anatomy::select_body_part` (`anatomy.cpp:208-256`), over the pin's own thirty-five parts.
//!
//! Every number here comes from `corpus/anatomy.json`, so a change in the reference's data moves the test.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;
use cdda_sim::body::part_health::BodyHealth;

/// A world holding the pin's body-part table, and a human body.
fn a_human() -> (World, BodyHealth) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/anatomy.json");
    let text = std::fs::read(&path).expect("the anatomy dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump's root is an object");
    };
    let Some(cdda_json::Value::Array(entries)) = root.get("parts") else {
        panic!("the dump has parts");
    };
    let table = cdda_content::body_parts::load_objects(entries).expect("the dump loads");
    let mut world = World::new();
    cdda_sim::body_part_data::install(&mut world, table, Vec::new());
    let body = BodyHealth::of(
        &world,
        &[
            "eyes", "head", "mouth", "torso", "arm_l", "arm_r", "hand_l", "hand_r", "leg_l",
            "leg_r", "foot_l", "foot_r",
        ],
    );
    (world, body)
}

/// The weight table, as `( id, weight )`, which is what the pick walks.
fn weights(
    world: &World,
    body: &BodyHealth,
    min_hit: i32,
    max_hit: i32,
    can_attack_high: bool,
    hit_roll: i32,
) -> Vec<(String, f64)> {
    cdda_sim::body_part_data::hit_weights(world, body, min_hit, max_hit, can_attack_high, hit_roll)
}

/// **A part is weighed by its `hit_size`**, and the pin's torso is the biggest target on a human body at thirty-six.
#[test]
fn a_part_is_weighed_by_its_hit_size() {
    let (world, body) = a_human();
    let table = weights(&world, &body, 0, -1, true, 0);
    assert_eq!(table.len(), 12, "**all twelve parts are reachable**");
    let weight = |id: &str| {
        table
            .iter()
            .find(|(part, _)| part == id)
            .map(|(_, weight)| *weight)
    };
    assert_eq!(weight("torso"), Some(36.0), "**the pin's torso**");
    assert_eq!(weight("head"), Some(4.0));
    assert_eq!(weight("eyes"), Some(0.5));
    assert_eq!(weight("arm_l"), Some(13.0));
}

/// **`min_hit` drops the parts too small to be hit**, and `max_hit` the ones too large - the reference's own two filters.
#[test]
fn the_size_filter_drops_what_it_says() {
    let (world, body) = a_human();
    let small = weights(&world, &body, 4, -1, true, 0);
    assert!(
        !small.iter().any(|(part, _)| part == "eyes"),
        "**an eye is under four**"
    );
    assert!(
        small.iter().any(|(part, _)| part == "head"),
        "**a head is exactly four**"
    );
    let big = weights(&world, &body, 0, 4, true, 0);
    assert!(!big.iter().any(|(part, _)| part == "torso"));
    assert!(big.iter().any(|(part, _)| part == "head"));
}

/// **A short attacker cannot reach the head and hits the legs three times as often**, which is the reference's `LIMB_UPPER`/`LIMB_LOWER` adjustment.
#[test]
fn a_short_attacker_hits_the_legs() {
    let (world, body) = a_human();
    let short = weights(&world, &body, 0, -1, false, 0);
    assert!(!short.iter().any(|(part, _)| part == "head"), "**no head**");
    assert!(!short.iter().any(|(part, _)| part == "eyes"));
    let leg = short
        .iter()
        .find(|(part, _)| part == "leg_l")
        .map(|(_, weight)| *weight);
    assert_eq!(leg, Some(39.0), "**thirteen, tripled**");
}

/// **A better roll reaches the parts that are hard to hit**, because `hit_roll^hit_difficulty` scales the weight and an eye's difficulty is above one.
#[test]
fn a_better_roll_weighs_by_difficulty() {
    let (world, body) = a_human();
    let rolled = weights(&world, &body, 0, -1, true, 2);
    let weight = |id: &str| {
        rolled
            .iter()
            .find(|(part, _)| part == id)
            .map(|(_, weight)| *weight)
            .expect("the part is reachable")
    };
    assert_eq!(weight("torso"), 72.0, "**36 x 2^1.0**");
    assert!(
        (weight("head") - f64::from(4.0_f32 * 2.0_f32.powf(1.2))).abs() < 1e-12,
        "**4 x 2^1.2, in the reference's own float arithmetic**"
    );
}

/// **The pick answers a part the table weighed**, and a body with one part always answers it whatever the ticket.
#[test]
fn the_pick_answers_a_part_of_the_body() {
    let (world, body) = a_human();
    let mut rolls = cdda_core_types::rng::Rolls::new(11);
    for _ in 0..20 {
        let picked =
            cdda_sim::body_part_data::select_body_part(&world, &body, 0, -1, true, 0, &mut rolls)
                .expect("**a blow lands somewhere**");
        assert!(body.part(&picked).is_some(), "**on a part this body has**");
    }
    let (mut world, _) = a_human();
    let arm = BodyHealth::of(&world, &["arm_r"]);
    let _ = &mut world;
    let mut rolls = cdda_core_types::rng::Rolls::new(11);
    assert_eq!(
        cdda_sim::body_part_data::select_body_part(&world, &arm, 0, -1, true, 0, &mut rolls),
        Some("arm_r".to_owned()),
        "**a one-part body has one answer**"
    );
}
