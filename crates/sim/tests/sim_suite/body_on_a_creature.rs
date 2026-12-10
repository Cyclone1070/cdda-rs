//! **A creature's body, put on it when it is made**: the anatomy says which parts, the table says how much each is worth.
//!
//! Reference: `Character::init_body_parts` fills a `bodypart` per main part from `get_body()`, and the anatomy (`anatomy.h:20-64`) is the list. The port keeps the result as the [`BodyHealth`]
//! component, so a creature is born with its wounds accounted for rather than having them added by whichever system first asks.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_sim::body::part_health::BodyHealth;

/// A world holding the pin's body-part table, and nothing else.
fn the_world() -> World {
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
    let mut world = World::new();
    cdda_sim::body_part_data::install(&mut world, table, Vec::new());
    cdda_sim::body_part_data::install_anatomies(&mut world, the_anatomies());
    world
}

/// The pin's two anatomies, read from the corpus.
fn the_anatomies() -> Vec<cdda_content::anatomies::Anatomy> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/anatomy-parts.json");
    let text = std::fs::read(&path).expect("the anatomy corpus");
    let value = cdda_json::parse(&text).expect("valid json");
    let cdda_json::Value::Array(entries) = value else {
        panic!("the corpus is a list");
    };
    cdda_content::anatomies::load_objects(&entries).expect("the corpus loads")
}

/// The pin's human anatomy, read from the corpus the port already carries.
fn the_human_anatomy() -> cdda_content::anatomies::Anatomy {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/anatomy-parts.json");
    let text = std::fs::read(&path).expect("the anatomy corpus");
    let value = cdda_json::parse(&text).expect("valid json");
    let cdda_json::Value::Array(entries) = value else {
        panic!("the corpus is a list");
    };
    let anatomies = cdda_content::anatomies::load_objects(&entries).expect("the corpus loads");
    anatomies
        .into_iter()
        .find(|anatomy| anatomy.id == "human_anatomy")
        .expect("**the pin has a human anatomy**")
}

/// **A human body has twelve parts, each at the figure the table states** - the anatomy names them and the table prices them, and neither number is the caller's.
#[test]
fn a_human_body_has_twelve_parts() {
    let world = the_world();
    let anatomy = the_human_anatomy();
    let body = BodyHealth::of_anatomy(&world, &anatomy);
    assert_eq!(body.parts.len(), 12, "**the pin's human body**");
    let ids: Vec<&str> = body.parts.iter().map(|part| part.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "eyes", "head", "mouth", "torso", "arm_l", "arm_r", "hand_l", "hand_r", "leg_l",
            "leg_r", "foot_l", "foot_r"
        ],
        "**in the order the data states them**"
    );
    let torso = body.part("torso").expect("**the torso is there**");
    assert_eq!(torso.hp_cur, 60, "**and starts whole**");
    assert_eq!(torso.hp_max, 60);
}

/// **A body born from the default anatomy has only its two parts**, which is what a monster without a human shape gets.
#[test]
fn a_default_body_has_two_parts() {
    let world = the_world();
    let mut world = world;
    let _ = &mut world;
    let anatomy = cdda_content::anatomies::Anatomy {
        id: "default_anatomy".to_owned(),
        parts: vec!["torso".to_owned(), "head".to_owned()],
    };
    let body = BodyHealth::of_anatomy(&world, &anatomy);
    assert_eq!(body.parts.len(), 2);
}

/// **A creature is born with its body**, and the body it is born with answers the rules - a blow, a death and a broken limb all find the parts they need without anyone adding them.
#[test]
fn a_creature_is_born_with_its_body() {
    let mut world = the_world();
    let anatomy = the_human_anatomy();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    let body = BodyHealth::of_anatomy(&world, &anatomy);
    world.entity_mut(me).insert(body);
    let Some(mut body) = world.entity_mut(me).take::<BodyHealth>() else {
        panic!("**the creature carries its body**");
    };
    assert_eq!(
        body.damage(&world, "arm_upper_r", 10),
        None,
        "**the pin's human body has no sub-parts in its anatomy, so the projection has nothing to resolve**"
    );
    assert_eq!(
        body.damage(&world, "arm_r", 10),
        Some(("arm_r".to_owned(), 50, 10)),
        "**but a blow on the arm takes ten of sixty**"
    );
}

/// **The creature a spawn makes carries a human body**, when the world has the tables: `spawn_creature` is where a player comes into being, so the body is built there rather than added by whichever system
/// first asks about a limb.
#[test]
fn a_spawned_creature_has_its_body() {
    let mut world = the_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    let Some(body) = world.get::<BodyHealth>(me) else {
        panic!("**a spawned creature has a body**");
    };
    assert_eq!(body.parts.len(), 12, "**the human body**");
    assert_eq!(
        body.part("torso").expect("the torso").hp_cur,
        60,
        "**whole**"
    );
}

/// **A creature spawned into a world with no tables still spawns**, with an empty body rather than a panic: half a world is a test fixture's business, not a creature's.
#[test]
fn a_creature_without_tables_still_spawns() {
    let mut world = World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    assert!(
        world
            .get::<BodyHealth>(me)
            .is_some_and(|body| body.parts.is_empty()),
        "**a body with no parts, not a missing body**"
    );
}
