//! **The armour a stance is worth**: the last subtraction of `Character::passive_absorb_hit`, per damage type.
//!
//! Reference: `Character::passive_absorb_hit` (`character.cpp:7933-7947`) takes the mutation armour and the part's own resistance off a damage unit, then `du.amount -= mabuff_armor_bonus(
//! du.type )` **whatever the part**, and clamps at zero. `mabuff_armor_bonus` (`martialarts.cpp:1912-1919`) sums `intensity * armor_bonus( type )` as an `int`.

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
        .insert(cdda_sim::creature::Strength { base: 8 })
        .insert(cdda_sim::creature::Dexterity { base: 10 })
        .insert(cdda_sim::creature::Armour {
            bash: 2,
            cut: 3,
            stab: 4,
        });
    (world, me)
}

/// **The toad's armour is its strength, on all three physical types**, and it is added to what the body already has.
#[test]
fn a_toad_is_armoured_by_its_strength() {
    let (mut world, me) = a_world();
    assert_eq!(
        cdda_sim::creature::armour_on(&world, me, "torso", Some("bash")),
        2,
        "**two points of bash with no stance**"
    );
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_toad"
    ));
    assert_eq!(
        cdda_sim::martial_arts::armor_bonus(&world, me, "bash"),
        8.0,
        "**eight of strength is eight of armour**"
    );
    assert_eq!(
        cdda_sim::creature::armour_on(&world, me, "torso", Some("bash")),
        10,
        "**and the torso now resists ten of bash**"
    );
    assert_eq!(
        cdda_sim::creature::armour_on(&world, me, "torso", Some("cut")),
        11,
        "**eleven of cut**"
    );
    assert_eq!(
        cdda_sim::creature::armour_on(&world, me, "torso", Some("stab")),
        12,
        "**and twelve of stab**"
    );
    assert_eq!(
        cdda_sim::creature::armour_on(&world, me, "torso", Some("heat")),
        0,
        "**the toad says nothing about heat, and neither does the body**"
    );
}

/// **A style that scales its armour by a different stat per type keeps the types apart**: the debug style's bash follows strength and its cut follows dexterity.
///
/// Its **electric** row follows intelligence, which the port does not model yet - and that row is left out of this test rather than asserted as a zero, because a stat that does not
/// exist and a stat that is worth nothing are different claims.
#[test]
fn armour_can_follow_a_different_stat_per_type() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_debug"
    ));
    assert_eq!(
        cdda_sim::martial_arts::armor_bonus(&world, me, "bash"),
        8.0,
        "**bash follows strength**"
    );
    assert_eq!(
        cdda_sim::martial_arts::armor_bonus(&world, me, "cut"),
        10.0,
        "**cut follows dexterity**"
    );
    assert_eq!(
        cdda_sim::martial_arts::armor_bonus(&world, me, "stab"),
        0.0,
        "**and it says nothing about stabbing, which is a fact about the style rather than about the body**"
    );
}
