//! **The armour a stance's blow goes through**: `mabuff_arpen_bonus`, per damage type.
//!
//! Reference: `melee.cpp:1350` adds `u.mabuff_arpen_bonus( dt )` to the penetration of the damage unit it is building, and `mabuff_arpen_bonus` (`martialarts.cpp:1904-1911`) sums a scaled
//! figure per type. The barbaran is `0.75 * strength` on all three physical types and the niten is `0.5 * perception`.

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
    // **Both styles that state a penetration are weapon styles** (`melee_allowed`, not unarmed), so the body must be holding something or the stance is worth nothing.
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
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Strength { base: 8 })
        .insert(cdda_sim::creature::Perception { base: 10 })
        .insert(cdda_sim::creature::Wielding(club));
    (world, me)
}

/// **The barbaran's blow goes through six points of armour at strength eight**, and the niten's through five at perception ten.
#[test]
fn a_stance_goes_through_armour() {
    let (mut world, me) = a_world();
    assert_eq!(
        cdda_sim::martial_arts::arpen_bonus(&world, me, "bash"),
        0.0,
        "**no stance, no penetration**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_barbaran"
    ));
    for kind in ["bash", "cut", "stab"] {
        assert_eq!(
            cdda_sim::martial_arts::arpen_bonus(&world, me, kind),
            6.0,
            "**three quarters of eight, on {kind}**"
        );
    }
    assert_eq!(
        cdda_sim::martial_arts::arpen_bonus(&world, me, "heat"),
        0.0,
        "**and nothing at all against heat**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_niten"
    ));
    assert_eq!(
        cdda_sim::martial_arts::arpen_bonus(&world, me, "cut"),
        5.0,
        "**the niten is half of ten**"
    );
}

/// **The blow carries it**: a barbaran's club has six points of penetration where a plain club has none, so ten points of armour answer as four.
#[test]
fn the_blow_carries_the_penetration() {
    let (mut world, me) = a_world();
    assert_eq!(
        cdda_sim::creature::blow_from_what_the_character_holds(&world, me)
            .fixed
            .penetration,
        0,
        "**a plain club goes through nothing**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_barbaran"
    ));
    assert_eq!(
        cdda_sim::creature::blow_from_what_the_character_holds(&world, me)
            .fixed
            .penetration,
        6,
        "**and the barbaran's blow goes through six**"
    );
    assert!(
        (cdda_sim::melee::effective_resist(10.0, 6.0) - 4.0).abs() < 0.001,
        "**ten of armour less six of penetration is four**"
    );
}
