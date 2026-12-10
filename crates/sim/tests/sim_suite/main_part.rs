//! **Where a blow actually lands**: `Character::deal_damage` takes `hurt->main_part` (`character.cpp:8299`), and a sub-part has no hit points of its own.
//!
//! Two sources feed the projection, and both are in the store now: a **main part is its own** main part, and a **sub-part answers its `parent`**. An id the tables do not hold is `None` - the port refuses
//! rather than guessing, because a blow that silently landed nowhere would be a body that never takes damage.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;

/// A world with one main part and one sub-part hanging off it.
fn a_world() -> World {
    let mut world = World::new();
    let parts = vec![cdda_content::body_parts::BodyPartType {
        id: "arm_r".to_owned(),
        base_hp: 60,
        ..Default::default()
    }];
    let subs = vec![cdda_content::sub_body_parts::SubBodyPart {
        id: "arm_upper_r".to_owned(),
        parent: "arm_r".to_owned(),
        side: "RIGHT".to_owned(),
        secondary: false,
        max_coverage: 40,
    }];
    cdda_sim::body_part_data::install(&mut world, parts, subs);
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "a_body".to_owned(),
            parts: vec!["arm_r".to_owned()],
        }],
    );
    world
}

/// A body with one arm, built from the store.
fn a_body(world: &World) -> cdda_sim::creature::Body {
    cdda_sim::creature::body_from_store(world, "a_body").expect("the anatomy is in the store")
}

/// **A main part is its own main part**, which is what a blow on a torso costs.
#[test]
fn a_main_part_is_its_own() {
    let world = a_world();
    assert_eq!(
        cdda_sim::body_part_data::main_part_of(&world, "arm_r"),
        Some("arm_r".to_owned()),
        "**its own**"
    );
}

/// **A sub-part answers its parent**: a cut on the upper arm costs the arm.
#[test]
fn a_sub_part_answers_its_parent() {
    let world = a_world();
    assert_eq!(
        cdda_sim::body_part_data::main_part_of(&world, "arm_upper_r"),
        Some("arm_r".to_owned()),
        "**the arm, not the upper arm**"
    );
}

/// **An id the tables do not hold is nothing**, and the caller must decide rather than damage a part that does not exist.
#[test]
fn an_unknown_part_is_nothing() {
    let world = a_world();
    assert_eq!(
        cdda_sim::body_part_data::main_part_of(&world, "tail_third"),
        None
    );
}

/// **A blow is applied to the main part and clamped there**: a cut of twenty on an upper arm takes the arm's ten hit points and no more, and the answer names the part it actually cost.
#[test]
fn a_blow_lands_on_the_main_part() {
    let world = a_world();
    let mut body = a_body(&world);
    body.part_mut("arm_r").expect("the arm").hp_cur = 10;
    assert_eq!(
        body.damage(&world, "arm_upper_r", 20),
        Some(("arm_r".to_owned(), 0, 10)),
        "**the arm, at zero, having taken ten**"
    );
    body.part_mut("arm_r").expect("the arm").hp_cur = 10;
    assert_eq!(
        body.damage(&world, "arm_r", 4),
        Some(("arm_r".to_owned(), 6, 4)),
        "**and a small cut leaves six**"
    );
}

/// **A blow on an id the tables do not hold lands nowhere**, which the caller reads as a refusal rather than as a hit that did nothing.
#[test]
fn a_blow_on_nothing_lands_nowhere() {
    let world = a_world();
    let mut body = a_body(&world);
    assert_eq!(body.damage(&world, "tail_third", 4), None);
}
