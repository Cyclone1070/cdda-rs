//! **A character who blocks, in a real fight**: the whole chain, from the strike's own rolls to the damage the body takes.
//!
//! Reference: `Creature::deal_melee_hit` (`creature.cpp:960-966`) calls `block_hit` on the blow **after** the hit roll says yes and **before** `deal_damage` works out the
//! armour; `Character::block_hit` (`melee.cpp:1983-2110`) rolls the reaction, spends a block, draws the limb and answers with the logistic multiplier.

#![allow(
    clippy::cast_possible_truncation,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use bevy_ecs::prelude::*;

fn styles() -> Vec<cdda_content::martial_arts::Style> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let cdda_json::Value::Object(root) = &value else {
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

fn damage_types() -> Vec<cdda_content::damage_types::DamageType> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/damage-types.json");
    let text = std::fs::read(&path).expect("the damage type dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::damage_types::load_dump(&value)
        .expect("the dump reads")
        .all
}

/// A world with the corpus's styles and damage types, and a knife in the attacker's hand.
fn a_world(seed: u32) -> (World, Entity, Entity) {
    let mut world = World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
    cdda_sim::martial_arts::install(
        &mut world,
        &cdda_content::martial_arts::Styles { all: styles() },
    );
    cdda_sim::damage_kinds::set_damage_types(&mut world, &damage_types());
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "knife_combat",
            volume_ml: 250,
            weight_g: 500,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 21.0,
            to_hit: -1,
        }],
    );
    let knife = cdda_sim::item_registry::id_of(&mut world, "knife_combat").expect("a knife");
    let attacker = cdda_sim::creature::spawn_creature(&mut world, "the attacker", (0, 0, 0));
    world
        .entity_mut(attacker)
        .insert(cdda_sim::creature::Dexterity { base: 8 })
        .insert(cdda_sim::creature::Wielding(knife));
    let defender = cdda_sim::creature::spawn_creature(&mut world, "the defender", (1, 0, 0));
    world
        .entity_mut(defender)
        .insert(cdda_sim::creature::Dexterity { base: 8 })
        .insert(cdda_sim::creature::Strength { base: 8 })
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
    cdda_sim::creature::set_health(&mut world, defender, 80);
    world
        .entity_mut(defender)
        .insert(cdda_sim::creature::Armour {
            bash: 0,
            cut: 0,
            stab: 0,
        });
    cdda_sim::skills_of::set_level(&mut world, defender, "melee", 5);
    cdda_sim::skills_of::set_level(&mut world, defender, "unarmed", 1);
    (world, attacker, defender)
}

/// **A block takes damage off a real blow and spends the block; a defender with none takes it all.**
#[test]
fn a_block_takes_damage_off_the_blow() {
    let mut blocked_total = 0;
    let mut unblocked_total = 0;
    let mut landed = 0;
    for seed in 1..=12 {
        let (mut world, attacker, defender) = a_world(seed);
        world
            .entity_mut(defender)
            .insert(cdda_sim::martial_arts::Blocks { left: 1 });
        let with_block =
            cdda_sim::creature::swing_what_the_character_holds(&mut world, attacker, defender)
                .expect("**a swing answers**");
        let spent = world
            .get::<cdda_sim::martial_arts::Blocks>(defender)
            .expect("**the defender has blocks**")
            .left;
        let (mut world, attacker, defender) = a_world(seed);
        world
            .entity_mut(defender)
            .insert(cdda_sim::martial_arts::Blocks { left: 0 });
        let without_block =
            cdda_sim::creature::swing_what_the_character_holds(&mut world, attacker, defender)
                .expect("**a swing answers**");
        assert!(
            with_block <= without_block,
            "**a block never adds damage: {with_block} against {without_block} at seed {seed}**"
        );
        // **A landed blow spends the block and a missed one does not** - the reference's `block_hit` is reached only after the hit roll has said yes, so a miss costs nothing.
        // Empty armour and a twenty-one point knife make a landed blow worth more than nothing, so the unblocked figure is the witness that it landed.
        if without_block > 0 {
            landed += 1;
            assert_eq!(spent, 0, "**the block was spent at seed {seed}**");
        } else {
            assert_eq!(spent, 1, "**a missed blow costs no block, at seed {seed}**");
        }
        blocked_total += with_block;
        unblocked_total += without_block;
    }
    assert!(
        landed > 0,
        "**the knife must land at some seed, or this proves nothing**"
    );
    assert!(
        blocked_total < unblocked_total,
        "**over twelve fights the block stops damage: {blocked_total} against {unblocked_total}**"
    );
}
