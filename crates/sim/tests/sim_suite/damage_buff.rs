//! **What a stance does to the blow's damage**: the flat bonus and the multiplier, which are different arithmetic.
//!
//! Reference: `Character::mabuff_damage_bonus( type )` (`martialarts.cpp:1936-1942`) adds each buff's flat damage for the type, and `Character::mabuff_damage_mult( type )`
//! (`:1925-1935`) **multiplies** them, each as `intensity * ( mult - 1 ) + 1` - the reference's own comment says two 20% buffs make 1.4 and not 2.4. A static buff's intensity is one.
//!
//! The data states both shapes: the crane scales bash by `0.75 * dexterity - 0.75 * strength`, and the scorpion multiplies all three types by 1.15.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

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
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Dexterity { base: 10 })
        .insert(cdda_sim::creature::Strength { base: 8 });
    (world, me)
}

/// **The crane's bash is a flat figure that the body works out**: seventy-five hundredths of ten less seventy-five hundredths of eight.
#[test]
fn a_flat_damage_bonus_follows_the_body() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_crane"
    ));
    assert!(
        (cdda_sim::martial_arts::damage_bonus(&world, me, "bash") - 1.5).abs() < 0.001,
        "**7.5 of dexterity less 6 of strength is 1.5, and this answered {}**",
        cdda_sim::martial_arts::damage_bonus(&world, me, "bash")
    );
    assert_eq!(
        cdda_sim::martial_arts::damage_mult(&world, me, "bash"),
        1.0,
        "**the crane multiplies nothing**"
    );
}

/// **The scorpion multiplies all three types**, and a type it does not state is left alone.
#[test]
fn a_multiplied_damage_bonus_is_a_factor() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_scorpion"
    ));
    assert!(
        (cdda_sim::martial_arts::damage_mult(&world, me, "bash") - 1.15).abs() < 0.001,
        "**fifteen percent more, and this answered {}**",
        cdda_sim::martial_arts::damage_mult(&world, me, "bash")
    );
    assert!(
        (cdda_sim::martial_arts::damage_mult(&world, me, "cut") - 1.15).abs() < 0.001,
        "**cut too**"
    );
    assert!(
        (cdda_sim::martial_arts::damage_mult(&world, me, "stab") - 1.15).abs() < 0.001,
        "**and stabbing**"
    );
    assert_eq!(
        cdda_sim::martial_arts::damage_bonus(&world, me, "bash"),
        0.0,
        "**the scorpion adds no flat figure**"
    );
}

/// **A blow with a club carries nothing from an unarmed stance**, which is the requirement gate and not the arithmetic: every style that states a damage figure states it for an
/// empty hand, so the same character with a club in it swings exactly the club's ten whatever they have learned.
#[test]
fn the_blow_carries_the_stance() {
    let (mut world, me) = a_world();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "club",
            volume_ml: 400,
            weight_g: 700,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 10.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 1,
        }],
    );
    let club = cdda_sim::item_registry::id_of(&mut world, "club").expect("a club");
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Wielding(club));
    assert_eq!(
        cdda_sim::creature::blow_from_what_the_character_holds(&world, me)
            .fixed
            .bash,
        10,
        "**a plain club is ten**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_scorpion"
    ));
    assert_eq!(
        cdda_sim::creature::blow_from_what_the_character_holds(&world, me)
            .fixed
            .bash,
        10,
        "**an unarmed stance with a club in the hand is worth nothing**"
    );
    assert_eq!(
        cdda_sim::martial_arts::damage_mult(&world, me, "bash"),
        1.0,
        "**and its multiplier says so, because the club is not an empty hand**"
    );
}
