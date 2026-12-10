//! **A creature is born with its body**: the anatomy says which parts, the table says what each is worth, and a blow finds them without anyone adding them.
//!
//! Reference: `Character::init_body_parts`, which fills a `bodypart` per main part of `get_body()` - and `spawn_creature` is where a creature comes into being, so the body is built there.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;

/// A world with a store table of parts, a sub-part hanging off one of them, and one anatomy naming them.
fn a_world(parts: &[(&str, i32, bool)], sub_parts: &[(&str, &str)], anatomy: &[&str]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(|(id, hp, vital)| cdda_content::body_parts::BodyPartType {
            id: (*id).to_owned(),
            name: (*id).to_owned(),
            base_hp: *hp,
            vital: *vital,
            ..Default::default()
        })
        .collect();
    let subs = sub_parts
        .iter()
        .map(|(id, parent)| cdda_content::sub_body_parts::SubBodyPart {
            id: (*id).to_owned(),
            parent: (*parent).to_owned(),
            side: "BOTH".to_owned(),
            secondary: false,
            max_coverage: 0,
        })
        .collect();
    cdda_sim::body_part_data::install(&mut world, table, subs);
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "test_anatomy".to_owned(),
            parts: anatomy.iter().map(|id| (*id).to_owned()).collect(),
        }],
    );
    world
}

/// **A spawned creature carries the body its world can give it**, built from the human anatomy's own data.
#[test]
fn a_spawned_creature_has_its_body() {
    let mut world = a_world(
        &[
            ("torso", 60, true),
            ("head", 60, true),
            ("arm_r", 60, false),
        ],
        &[],
        &["torso", "head", "arm_r"],
    );
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "human_anatomy".to_owned(),
            parts: vec!["torso".to_owned(), "head".to_owned(), "arm_r".to_owned()],
        }],
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    let body = world
        .get::<cdda_sim::creature::Body>(me)
        .expect("**a spawned creature has a body**");
    assert_eq!(body.parts.len(), 3, "**the human body of this world**");
    assert_eq!(
        body.part("torso").expect("the torso").hp_cur,
        60,
        "**whole**"
    );
}

/// **A creature spawned into a world with no tables still spawns**, with **no body at all** - because "nothing is recorded here" and "a body with no parts" are different answers, and only the first
/// is true of a world that never loaded an anatomy.
#[test]
fn a_creature_without_tables_still_spawns() {
    let mut world = World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    assert!(
        world.get::<cdda_sim::creature::Body>(me).is_none(),
        "**no body to record, rather than an empty one**"
    );
}

/// **The pin's own human anatomy makes a twelve-part body with the torso at sixty**, read from the corpus rather than typed here.
#[test]
fn the_pins_human_body_has_twelve_parts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/anatomy.json");
    let text = std::fs::read(&path).expect("the anatomy dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump's root is an object");
    };
    let Some(cdda_json::Value::Array(entries)) = root.get("parts") else {
        panic!("the dump has parts");
    };
    let table = cdda_content::body_parts::load_objects(entries).expect("the dump loads");
    let anatomy_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/anatomy-parts.json");
    let anatomy_text = std::fs::read(&anatomy_path).expect("the anatomy corpus");
    let anatomy_value = cdda_json::parse(&anatomy_text).expect("valid json");
    let cdda_json::Value::Array(anatomy_entries) = anatomy_value else {
        panic!("the corpus is a list");
    };
    let anatomies = cdda_content::anatomies::load_objects(&anatomy_entries).expect("loads");
    let human = anatomies
        .iter()
        .find(|anatomy| anatomy.id == "human_anatomy")
        .expect("**the pin has a human anatomy**");
    let body = cdda_sim::creature::body_named("human_anatomy", &anatomies, &table)
        .expect("**the pin's parts cover its anatomy**");
    assert_eq!(body.parts.len(), human.parts.len());
    assert_eq!(body.parts.len(), 12, "**twelve parts**");
    assert_eq!(body.part("torso").expect("the torso").hp_cur, 60);
}
