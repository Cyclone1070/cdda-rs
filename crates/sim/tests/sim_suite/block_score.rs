//! **What a block is worth**: the score the reference compares against the damage it stops.
//!
//! Reference: `Character::block_hit` (`melee.cpp:2030-2070`). A limb block is worth `get_arm_str() + unarmed_skill`, a shield block `get_arm_str() + block_bonus +
//! melee_skill`, and **the stance adds its block effectiveness on top of either** (`block_score += mabuff_block_effectiveness_bonus()`). A character that can block with
//! neither limb nor shield has no score at all - the reference returns false rather than a zero.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;

fn styles_of(value: &cdda_json::Value) -> Vec<cdda_content::martial_arts::Style> {
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump is an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("styles") else {
        panic!("the dump holds styles");
    };
    rows.iter()
        .filter_map(|row| match row {
            cdda_json::Value::Object(object) => cdda_content::martial_arts::read_style(object),
            _ => None,
        })
        .collect()
}

fn modifiers() -> Vec<cdda_content::character_modifiers::CharacterModifier> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/character-modifiers.json");
    let text = std::fs::read(&path).expect("the modifier dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::character_modifiers::load_dump(&value).expect("modifiers")
}

/// A body with an arm that can block and a lift score of a half, so the limb strength modifier is visible.
fn a_body(world: &mut World) -> Entity {
    let me = cdda_sim::creature::spawn_creature(world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![cdda_sim::hit_location::BodyPart {
            id: "arm_l".to_owned(),
            name: "arm_l".to_owned(),
            limb_scores: vec![
                ("block".to_owned(), 0.8, 0.8),
                ("lift".to_owned(), 0.5, 0.5),
            ],
            limb_types: vec![("arm".to_owned(), 1.0)],
            primary_limb_type: Some("arm".to_owned()),
            base_hp: 60,
            hp_cur: 60,
            hp_max: 60,
            encumbrance_threshold: 6,
            encumbrance_limit: 100,
            ..cdda_sim::hit_location::BodyPart::default()
        }],
    });
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Strength { base: 8 });
    me
}

fn a_world() -> (World, Entity) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let mut world = World::new();
    cdda_sim::martial_arts::install(
        &mut world,
        &cdda_content::martial_arts::Styles {
            all: styles_of(&value),
        },
    );
    cdda_sim::character_modifiers::set_character_modifiers(&mut world, &modifiers());
    let me = a_body(&mut world);
    (world, me)
}

/// **An aikido stance is worth arm strength, the unarmed skill, and its own two points of effectiveness.**
#[test]
fn a_limb_block_is_arm_strength_and_the_skill_and_the_stance() {
    let (mut world, me) = a_world();
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 3);
    assert!(
        cdda_sim::martial_arts::learn_style(&mut world, me, "style_aikido"),
        "**the data teaches aikido**"
    );
    // **The stances are a ladder**: aikido's first is free, its second asks three points of unarmed and its third five, and each adds a point more of block effectiveness.
    // Eight strength through a lift of a half is four, and three points of unarmed earns the first two stances - two points and one.
    assert_eq!(
        cdda_sim::martial_arts::block_score_of(&world, me),
        Some(10),
        "**four and three and two and one**"
    );
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 5);
    assert_eq!(
        cdda_sim::martial_arts::block_score_of(&world, me),
        Some(13),
        "**five points of unarmed earns the third stance too**"
    );
}

/// **A character with no stance has no limb block at all**, which is the reference's `return false` rather than a score of zero.
#[test]
fn no_stance_is_no_block() {
    let (world, me) = a_world();
    assert_eq!(
        cdda_sim::martial_arts::block_score_of(&world, me),
        None,
        "**nothing permits the block**"
    );
}
