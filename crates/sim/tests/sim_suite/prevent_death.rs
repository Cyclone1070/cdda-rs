//! **A body that should have died is pulled back to one hit point**: `Character::prevent_death` (`character.cpp:3745-3754`).
//!
//! Reference: the loop walks `get_all_body_parts( only_main )`, and for each **vital** part whose current hit points are at or below zero, sets them to one. Three filters, and all three matter:
//! only main parts are visited, only vital ones are raised, and the test is `<= 0` rather than `== 0` - a part driven well past zero comes back to one exactly as a part sitting at zero does.
//!
//! **Both of the first two are the table's answer now.** `vital` is `body_part_data::vital_of`, and "is it a main part" is "does the body-part table hold it" - the table holds `body_part`
//! prototypes, and a sub-part is a different prototype type the reference never returns from `body_part_type::get_all()`.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_sim::creature::Body;

/// A world holding a table of parts, stated as `( id, vital )`.
fn a_body_of(parts: &[(&str, bool)]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(|(id, vital)| cdda_content::body_parts::BodyPartType {
            id: (*id).to_owned(),
            vital: *vital,
            ..Default::default()
        })
        .collect();
    cdda_sim::body_part_data::install(&mut world, table, Vec::new());
    world
}

fn a_part(id: &str, hp_cur: i32) -> cdda_sim::hit_location::BodyPart {
    cdda_sim::hit_location::BodyPart {
        id: id.to_owned(),
        name: id.to_owned(),
        hp_cur,
        hp_max: 60,
        ..Default::default()
    }
}

/// **A vital main part at zero is raised to one**, and one that is still above zero is left alone.
#[test]
fn a_dying_body_is_pulled_back() {
    let world = a_body_of(&[("torso", true)]);
    let mut body = Body::default();
    body.parts.push(a_part("torso", 0));
    body.parts.push(a_part("torso", 5));
    assert_eq!(body.prevent_death(&world), 1, "**one part was dying**");
    assert_eq!(
        body.parts.first().expect("a part").hp_cur,
        1,
        "**and it is at one**"
    );
    assert_eq!(
        body.parts.get(1).expect("a part").hp_cur,
        5,
        "**while the healthy one is untouched**"
    );
}

/// **A part driven past zero comes back to one, not to zero**: the reference tests `<= 0`, so a limb at minus ten is as dying as one at zero and lands in the same place.
#[test]
fn past_zero_is_the_same_as_zero() {
    let world = a_body_of(&[("torso", true)]);
    let mut body = Body::default();
    body.parts.push(a_part("torso", -10));
    assert_eq!(body.prevent_death(&world), 1);
    assert_eq!(
        body.parts.first().expect("a part").hp_cur,
        1,
        "**one, not minus nine**"
    );
}

/// **A sub-part is not a main part**: it is not in the body-part table at all, so the loop never sees it.
#[test]
fn a_sub_part_is_not_the_body() {
    let world = a_body_of(&[("torso", true)]);
    let mut body = Body::default();
    body.parts.push(a_part("arm_upper_r", 0));
    assert_eq!(body.prevent_death(&world), 0, "**nothing was raised**");
    assert_eq!(
        body.parts.first().expect("a part").hp_cur,
        0,
        "**and it stays where it was**"
    );
}

/// **Only a vital part is raised**: a main part that is not vital can sit at zero without the body being lost.
#[test]
fn an_unimportant_part_can_be_lost() {
    let world = a_body_of(&[("leg_l", false)]);
    let mut body = Body::default();
    body.parts.push(a_part("leg_l", 0));
    assert_eq!(body.prevent_death(&world), 0);
    assert_eq!(body.parts.first().expect("a part").hp_cur, 0);
}

/// **The pin's own three vitals are the ones that save a body**, and a leg at zero beside them changes nothing.
#[test]
fn the_pins_vitals_are_what_saves_a_body() {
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
    let mut body = Body::default();
    for id in ["torso", "head", "big_head", "leg_l", "arm_r"] {
        body.parts.push(a_part(id, 0));
    }
    assert_eq!(
        body.prevent_death(&world),
        3,
        "**the pin's three vitals: torso, head and big_head**"
    );
    assert_eq!(
        body.parts.get(3).expect("a part").hp_cur,
        0,
        "**a leg stays lost**"
    );
}
