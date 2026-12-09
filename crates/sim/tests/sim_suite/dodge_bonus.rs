//! **A stance that moves the body out of the way**: the dodge a martial art adds.
//!
//! Reference: `Creature::get_dodge()` is `get_dodge_base() + get_dodge_bonus()` (`creature.cpp:906`) and `avatar.cpp:1046` puts `mabuff_dodge_bonus()` into that bonus every turn. Aikido's
//! first stance states **one point of dodge**, and the data says nothing about the other two - so the number is a fact to read rather than a ladder to assume.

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
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(3));
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Dodge { points: 2 })
        .insert(cdda_sim::creature::Dexterity { base: 8 });
    (world, me)
}

/// **Aikido is one point of dodge, and the defence sees it.**
#[test]
fn a_stance_is_worth_a_point_of_dodge() {
    let (mut world, me) = a_world();
    let plain = cdda_sim::creature::defence_of(&world, me).dodge;
    assert_eq!(plain, 2, "**two points with no stance at all**");
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_aikido"
    ));
    assert_eq!(
        cdda_sim::martial_arts::dodge_bonus(&world, me),
        1.0,
        "**aikido's first stance is one point of dodge**"
    );
    assert_eq!(
        cdda_sim::creature::defence_of(&world, me).dodge,
        3,
        "**and the defence is three**"
    );
}

/// **The default style is worth nothing**: `style_none` has no stances, so a survivor who has learned nothing dodges on their own two legs alone.
#[test]
fn the_default_style_adds_nothing() {
    let (world, me) = a_world();
    assert_eq!(
        cdda_sim::martial_arts::dodge_bonus(&world, me),
        0.0,
        "**style_none states no stance and so no dodge**"
    );
}
