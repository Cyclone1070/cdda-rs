//! **A body carries its own wounds**: the parts a creature has, and what each of them is worth.
//!
//! Reference: `Character::get_body()` holds one `bodypart` per main part, each with the `hp_cur` and `hp_max` (`bodypart.h:502-503`), and `Character::init_body_parts` fills them from the anatomy.
//! The port keeps the same thing as a **component on the creature**: a list of parts with their hit points, not an array beside the store and not a global.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_sim::body::part_health::BodyHealth;

/// A world holding a table of parts, stated as `( id, base_hp, vital )`.
fn a_table(parts: &[(&str, i32, bool)]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(|(id, hp, vital)| cdda_content::body_parts::BodyPartType {
            id: (*id).to_owned(),
            base_hp: *hp,
            vital: *vital,
            ..Default::default()
        })
        .collect();
    let subs = vec![cdda_content::sub_body_parts::SubBodyPart {
        id: "arm_upper_r".to_owned(),
        parent: "arm_r".to_owned(),
        side: "RIGHT".to_owned(),
        secondary: false,
        max_coverage: 40,
    }];
    cdda_sim::body_part_data::install(&mut world, table, subs);
    world
}

/// **A body's parts start full**, at the figure the table states for each - which is `base_hp` and not a number the caller passes.
#[test]
fn a_body_starts_whole() {
    let world = a_table(&[("torso", 60, true), ("leg_l", 60, false)]);
    let body = BodyHealth::of(&world, &["torso", "leg_l"]);
    assert_eq!(body.parts.len(), 2, "**two parts**");
    assert_eq!(body.part("torso").expect("the torso").hp_cur, 60);
    assert_eq!(body.part("torso").expect("the torso").hp_max, 60);
    assert_eq!(body.part("leg_l").expect("the leg").hp_cur, 60);
}

/// **A part the table does not hold is not on the body at all**: the anatomy is data, and an id that has no prototype is a corpus that drifted rather than a limb with zero health.
#[test]
fn an_unknown_part_is_not_on_the_body() {
    let world = a_table(&[("torso", 60, true)]);
    let body = BodyHealth::of(&world, &["torso", "tail_third"]);
    assert_eq!(body.parts.len(), 1, "**only the part the game defines**");
    assert_eq!(body.part("torso").expect("the torso").id, "torso");
}

/// **A blow on a sub-part takes the arm's hit points**, and the body is where they are actually lost.
#[test]
fn a_blow_is_held_by_the_body() {
    let world = a_table(&[("arm_r", 60, false)]);
    let mut body = BodyHealth::of(&world, &["arm_r"]);
    assert_eq!(
        body.damage(&world, "arm_upper_r", 20),
        Some(("arm_r".to_owned(), 40, 20)),
        "**twenty taken from the arm**"
    );
    assert_eq!(
        body.part("arm_r").expect("the arm").hp_cur,
        40,
        "**and the body remembers it**"
    );
    assert_eq!(
        body.damage(&world, "arm_upper_r", 40),
        Some(("arm_r".to_owned(), 0, 40)),
        "**a killing blow stops at zero**"
    );
    assert_eq!(body.part("arm_r").expect("the arm").hp_cur, 0);
}

/// **A blow on a part this body does not have lands nowhere**: an arm is not a leg, and the refusal is the caller's to read.
#[test]
fn a_blow_on_a_part_this_body_lacks() {
    let world = a_table(&[("arm_r", 60, false), ("leg_l", 60, false)]);
    let mut body = BodyHealth::of(&world, &["leg_l"]);
    assert_eq!(body.damage(&world, "arm_upper_r", 20), None);
    assert_eq!(
        body.part("leg_l").expect("the leg").hp_cur,
        60,
        "**and nothing moved**"
    );
}

/// **A body that should have died is pulled back through the body itself**: the vital part comes back to one and the others are left where they are.
#[test]
fn a_dying_body_is_pulled_back() {
    let world = a_table(&[("torso", 60, true), ("leg_l", 60, false)]);
    let mut body = BodyHealth::of(&world, &["torso", "leg_l"]);
    body.part_mut("torso").expect("the torso").hp_cur = -5;
    body.part_mut("leg_l").expect("the leg").hp_cur = 0;
    assert_eq!(body.prevent_death(&world), 1, "**the torso alone**");
    assert_eq!(
        body.part("torso").expect("the torso").hp_cur,
        1,
        "**back to one**"
    );
    assert_eq!(
        body.part("leg_l").expect("the leg").hp_cur,
        0,
        "**and the leg stays lost**"
    );
}

/// **A broken limb is one at exactly zero, asked of the body by name**, which is what the mending loop reads.
#[test]
fn a_broken_limb_is_asked_of_the_body() {
    let world = a_table(&[("arm_r", 60, false), ("leg_l", 60, false)]);
    let mut body = BodyHealth::of(&world, &["arm_r", "leg_l"]);
    assert!(!body.is_limb_broken("arm_r"), "**whole**");
    body.part_mut("arm_r").expect("the arm").hp_cur = 0;
    assert!(
        body.is_limb_broken("arm_r"),
        "**and broken once it is at zero**"
    );
    assert!(
        !body.is_limb_broken("tail_third"),
        "**a part it does not have is not broken**"
    );
}

/// **The body is a component**, so a creature can carry it in the store rather than beside it.
#[test]
fn a_body_is_a_component() {
    let world = a_table(&[("torso", 60, true)]);
    let mut store = World::new();
    let creature = store.spawn_empty().id();
    store
        .entity_mut(creature)
        .insert(BodyHealth::of(&world, &["torso"]));
    let carried = store
        .get::<BodyHealth>(creature)
        .expect("**the body is on the creature**");
    assert_eq!(carried.parts.len(), 1);
}
