//! **The blocks a stance grants**: aikido's second stance is worth a block the body did not have.
//!
//! Reference: `ma_buff::apply_character` (`martialarts.cpp:995-999`) adds `blocks_bonus` to the creature's block pool and `dodges_bonus` to its dodge pool, and `ma_static_effects` runs it for
//! every static buff whose requirement holds. `Creature::get_num_blocks` (`creature.cpp:2296-2299`) is `num_blocks + num_blocks_bonus`, and `block_hit` spends from `num_blocks` - so a
//! creature whose base pool is spent borrows from its stance until the stance is spent too.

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

fn a_world(unarmed: i32) -> (World, Entity) {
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
    // **The block asks the damage types for their flags**, so a world without the table answers nothing at all rather than guessing.
    let types =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/damage-types.json");
    let types_text = std::fs::read(&types).expect("the damage type dump");
    let types_value = cdda_json::parse(&types_text).expect("valid json");
    let kinds = cdda_content::damage_types::load_dump(&types_value)
        .expect("the dump reads")
        .all;
    cdda_sim::damage_kinds::set_damage_types(&mut world, &kinds);
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", unarmed);
    (world, me)
}

/// **Aikido's second stance is one block and one dodge, and its third is another of each** - but the second needs three points of unarmed and the third five.
#[test]
fn a_stance_grants_a_block_and_a_dodge() {
    let (mut world, me) = a_world(3);
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        0,
        "**no stance, no blocks**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_aikido"
    ));
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        1,
        "**the second stance is one block**"
    );
    assert_eq!(
        cdda_sim::martial_arts::dodges_bonus(&world, me),
        1,
        "**and one dodge**"
    );
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 5);
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        2,
        "**five points of unarmed opens the third, for two of each**"
    );
}

/// **The stance's block is a second pool, spent before it is lost**: a brawler whose own pool is empty blocks once on the stance's block, and a second blow finds nothing left.
#[test]
fn a_stance_block_is_borrowed_and_spent() {
    let (mut world, me) = a_world(1);
    cdda_sim::skills_of::set_level(&mut world, me, "melee", 5);
    world
        .entity_mut(me)
        .insert(cdda_sim::martial_arts::Blocks { left: 0 })
        // **A body with an arm that can block and a reaction to spend**: the attempt is `x_in_y( melee * 20 * reaction, 100 )`, so five of melee and a whole reaction always pass it.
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
    assert_eq!(
        cdda_sim::martial_arts::blocks_available(&world, me),
        0,
        "**nothing to block with at all**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_brawling"
    ));
    assert_eq!(
        cdda_sim::martial_arts::blocks_available(&world, me),
        1,
        "**and the stance gives one**"
    );
    let blow = cdda_sim::melee::Damage {
        bash: 10,
        cut: 0,
        stab: 0,
        penetration: 0,
    };
    let mut rolls = cdda_core_types::rng::Rolls::new(5);
    assert!(
        cdda_sim::martial_arts::block_the_blow(&mut world, me, blow, &mut rolls).is_some(),
        "**the stance's block is available even with no pool of the body's own**"
    );
    assert_eq!(
        cdda_sim::martial_arts::blocks_available(&world, me),
        0,
        "**and it is spent: one of the body's gone into the stance's**"
    );
    let mut rolls = cdda_core_types::rng::Rolls::new(5);
    assert!(
        cdda_sim::martial_arts::block_the_blow(&mut world, me, blow, &mut rolls).is_none(),
        "**a second blow finds nothing left to block with**"
    );
}
