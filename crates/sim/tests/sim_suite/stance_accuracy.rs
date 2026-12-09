// **A stance that steadies the hand is worth accuracy**, from `Character::get_melee_hit_base` (`melee.cpp:383`): the base, the weapon, and `mabuff_tohit_bonus`.
//
// The data states it plainly: `style_venom_snake`'s static buff adds **one point of accuracy**, so a character practising it with an empty hand aims a point better than
// the same character with no style - and a character with the style in hand but a weapon the stance forbids aims no better at all.
#![allow(clippy::float_cmp, clippy::expect_used, clippy::panic)]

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

fn a_world() -> World {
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
    world
}

/// **A stance that steadies the hand is worth a point of accuracy**, and the blow the character swings carries it.
#[test]
fn a_stance_steadies_the_hand() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Dexterity { base: 8 });
    let plain = cdda_sim::creature::blow_from_what_the_character_holds(&world, me).accuracy_tenths;
    assert!(
        cdda_sim::martial_arts::learn_style(&mut world, me, "style_venom_snake"),
        "**the data teaches the snake style**"
    );
    assert_eq!(
        cdda_sim::martial_arts::hit_bonus(&world, me),
        1.0,
        "**one point of accuracy from the stance**"
    );
    let steady = cdda_sim::creature::blow_from_what_the_character_holds(&world, me).accuracy_tenths;
    assert_eq!(steady - plain, 10, "**a point is ten tenths in the blow**");
}

/// **A weapon the stance forbids takes the accuracy away**, which is the requirement gate and not the number.
#[test]
fn a_weapon_takes_the_steady_hand_away() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Dexterity { base: 8 });
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_venom_snake"
    ));
    let kind = cdda_sim::item_registry::id_of(&mut world, "club").expect("a club");
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Wielding(kind));
    assert_eq!(
        cdda_sim::martial_arts::hit_bonus(&world, me),
        0.0,
        "**the snake style is unarmed-only**"
    );
}
