//! **Why a creature would or would not block**, answered as a thing you can look at rather than an `Option` that says nothing.
//!
//! Reference: `Character::block_hit` (`melee.cpp:1983-2110`) asks a chain of questions - is there a block left, can the body react, does the reaction roll pass, is there a shield, is there a limb
//! and what is it worth - and each answer is a branch. The port had the same chain as a run of `?`, which answers `None` for **every** reason at once; twice a test failed because a table was absent
//! and the `?` hid which absence it hit. The readiness is that chain's answers, named.

#![allow(clippy::expect_used, clippy::panic)]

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

fn a_world(with_types: bool) -> (World, Entity) {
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
    if with_types {
        let types =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/damage-types.json");
        let types_text = std::fs::read(&types).expect("the damage type dump");
        let types_value = cdda_json::parse(&types_text).expect("valid json");
        let kinds = cdda_content::damage_types::load_dump(&types_value)
            .expect("the dump reads")
            .all;
        cdda_sim::damage_kinds::set_damage_types(&mut world, &kinds);
    }
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::martial_arts::Blocks { left: 0 })
        .insert(cdda_sim::creature::Body {
            parts: vec![cdda_sim::hit_location::BodyPart {
                id: "arm_l".to_owned(),
                name: "arm_l".to_owned(),
                limb_scores: vec![
                    ("block".to_owned(), 0.8, 0.8),
                    ("reaction".to_owned(), 1.0, 1.0),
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
    cdda_sim::skills_of::set_level(&mut world, me, "melee", 5);
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 1);
    (world, me)
}

/// **A brawler's readiness names every answer**, and the block it has comes from the stance rather than the body.
#[test]
fn the_readiness_names_the_answers() {
    let (mut world, me) = a_world(true);
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_brawling"
    ));
    let ready =
        cdda_sim::martial_arts::readiness_of(&world, me, 0.0).expect("**a body that blocks**");
    assert_eq!(ready.blocks, 1, "**one block, all of it the stance's**");
    assert!(ready.can_react, "**awake and not winded**");
    assert_eq!(ready.melee, 5, "**five points of melee**");
    assert!(ready.shield.is_none(), "**and nothing in the hand**");
    assert_eq!(
        ready.limb.as_ref().map(|limb| limb.part.clone()),
        Some("arm_l".to_owned()),
        "**the arm is the limb that can block**"
    );
    assert!(ready.damage_types, "**and the table is there**");
}

/// **The absence is named**: a world with no damage-type table answers `damage_types: false` rather than a shrug, which is the fact that cost two rounds of guessing.
#[test]
fn a_missing_table_says_so() {
    let (mut world, me) = a_world(false);
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_brawling"
    ));
    let ready =
        cdda_sim::martial_arts::readiness_of(&world, me, 0.0).expect("**a body that blocks**");
    assert!(
        !ready.damage_types,
        "**nothing installed is nothing installed, and the readiness says which nothing**"
    );
    assert_eq!(ready.blocks, 1, "**the block is still there**");
}
