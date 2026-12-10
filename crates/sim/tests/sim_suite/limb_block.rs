//! **Whether a stance lets a limb block at all**, and what the limb is worth when it does.
//!
//! Reference: `character_martial_arts::can_arm_block` and `can_leg_block` (`martialarts.cpp:1652-1690`): a style states the **unarmed skill it takes** to block with an arm or a leg
//! (`arm_block`, `leg_block` in percent), and the limb itself must still be worth something - `get_limb_score( limb_score_block, type ) >= 0.5f` for a body of standard anatomy.
//!
//! The data makes the difference plain: aikido blocks with an arm at **zero** skill and never with a leg (99), while ninjutsu asks for **three**, and neither is a rule the port may guess at.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// The corpus's styles, read the way the content loader reads them.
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

/// A body with one arm and one leg that can block, and a mouth that cannot.
fn a_body(world: &mut World) -> Entity {
    let me = cdda_sim::creature::spawn_creature(world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![
            blocking("arm_l", "arm", 0.8),
            blocking("leg_l", "leg", 0.8),
            blocking("mouth", "head", 0.0),
        ],
    });
    me
}

/// One part with a block score of `figure` and a weight of one in its limb type.
fn blocking(id: &str, kind: &str, figure: f32) -> cdda_sim::hit_location::BodyPart {
    cdda_sim::hit_location::BodyPart {
        id: id.to_owned(),
        name: id.to_owned(),
        limb_scores: vec![("block".to_owned(), figure, figure)],
        limb_types: vec![(kind.to_owned(), 1.0)],
        primary_limb_type: Some(kind.to_owned()),
        base_hp: 60,
        hp_cur: 60,
        hp_max: 60,
        encumbrance_threshold: 6,
        encumbrance_limit: 100,
        ..cdda_sim::hit_location::BodyPart::default()
    }
}

fn a_world(style: &str) -> (World, Entity) {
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
    let me = a_body(&mut world);
    assert!(
        cdda_sim::martial_arts::learn_style(&mut world, me, style),
        "**the data teaches {style}**"
    );
    (world, me)
}

/// **Aikido asks nothing of a skill to block with the arm**, and its data refuses the leg outright.
#[test]
fn aikido_blocks_with_the_arm_and_never_the_leg() {
    let (world, me) = a_world("style_aikido");
    assert!(
        cdda_sim::martial_arts::can_block_with(&world, me, cdda_sim::martial_arts::Limb::Arm),
        "**an aikido stance blocks with the arm at no skill**"
    );
    assert!(
        !cdda_sim::martial_arts::can_block_with(&world, me, cdda_sim::martial_arts::Limb::Leg),
        "**and its ninety-nine says never with a leg**"
    );
}

/// **Ninjutsu asks for three points of unarmed**, so the same body answers differently at two and at three.
#[test]
fn ninjutsu_asks_for_three_points_of_unarmed() {
    let (mut world, me) = a_world("style_ninjutsu");
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 2);
    assert!(
        !cdda_sim::martial_arts::can_block_with(&world, me, cdda_sim::martial_arts::Limb::Arm),
        "**two is not three**"
    );
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 3);
    assert!(
        cdda_sim::martial_arts::can_block_with(&world, me, cdda_sim::martial_arts::Limb::Arm),
        "**three is**"
    );
}

/// **A limb that cannot block cannot block**, whatever the style says: the reference asks the limb's own score, not its permission.
#[test]
fn a_wrecked_arm_cannot_block() {
    let (mut world, me) = a_world("style_aikido");
    if let Some(mut body) = world.get_mut::<cdda_sim::creature::Body>(me)
        && let Some(arm) = body.parts.first_mut()
    {
        arm.limb_scores = vec![("block".to_owned(), 0.3, 0.3)];
    }
    assert!(
        !cdda_sim::martial_arts::can_block_with(&world, me, cdda_sim::martial_arts::Limb::Arm),
        "**a third of a block is not half**"
    );
}
