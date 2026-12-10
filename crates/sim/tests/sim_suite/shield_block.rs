//! **Blocking with something in the hand, in the block itself**: the score a shield gives and the damage it takes off.
//!
//! Reference: `Character::block_hit` (`melee.cpp:2036-2100`): with a shield the score is `get_arm_str() + block_bonus + melee_skill` and the block is an **item** block, which is
//! what lets it divide elemental damage by five and what makes a conductive one useless against a shock.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;

fn a_world(seed: u32, with_shield: bool) -> (World, Entity) {
    let mut world = World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "wblock2",
                volume_ml: 400,
                weight_g: 700,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 10.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "plain",
                volume_ml: 400,
                weight_g: 700,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 10.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let wblock2 = cdda_sim::item_registry::id_of(&mut world, "wblock2").expect("a shield");
    let plain = cdda_sim::item_registry::id_of(&mut world, "plain").expect("a club");
    cdda_sim::item_registry::set_item_techniques(&mut world, &[(wblock2, &["WBLOCK_2"])]);
    // **The block asks the damage types for their flags**, so a world without the table answers nothing at all - which is the honest absence rather than a guess.
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/damage-types.json");
    let text = std::fs::read(&path).expect("the damage type dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let kinds = cdda_content::damage_types::load_dump(&value)
        .expect("the dump reads")
        .all;
    cdda_sim::damage_kinds::set_damage_types(&mut world, &kinds);
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Strength { base: 8 })
        .insert(cdda_sim::creature::Wielding(if with_shield {
            wblock2
        } else {
            plain
        }))
        .insert(cdda_sim::martial_arts::Blocks { left: 1 })
        // **A body with a reaction score**: the block attempt is `x_in_y( melee_skill * 20 * reaction, 100 )`, so a body without one never blocks whatever it holds.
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
    (world, me)
}

/// **A shield takes a fifth off a blunt blow that a plain club cannot touch**, and the block is spent either way.
#[test]
fn a_shield_stops_what_a_club_cannot() {
    let blow = cdda_sim::melee::Damage {
        bash: 20,
        cut: 0,
        stab: 0,
        penetration: 0,
    };
    let (mut world, me) = a_world(9, true);
    let mut rolls = cdda_sim::singletons::take_rolls(&mut world).expect("rolls");
    let blocked = cdda_sim::martial_arts::block_the_blow(&mut world, me, blow, &mut rolls)
        .expect("**a WBLOCK_2 weapon blocks**");
    assert!(
        blocked.stopped > 8.0,
        "**nineteen of score stops more than eight of twenty, and this stopped {}**",
        blocked.stopped
    );
    assert!(
        world
            .get::<cdda_sim::martial_arts::Blocks>(me)
            .expect("blocks")
            .left
            == 0,
        "**the block was spent**"
    );
    // **A plain club is no shield and this body has no unarmed skill**, so there is nothing to block with at all.
    let (mut world, me) = a_world(9, false);
    let mut rolls = cdda_sim::singletons::take_rolls(&mut world).expect("rolls");
    assert!(
        cdda_sim::martial_arts::block_the_blow(&mut world, me, blow, &mut rolls).is_none(),
        "**a club and an untrained arm block nothing**"
    );
}
