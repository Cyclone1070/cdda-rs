//! **A broken limb in a body, and what the body does about it**: the mending loop with its state carried on the part.
//!
//! Reference: `Character::mend` (`character.cpp:3898-3990`) walks the body's parts each turn, and a part that is healing keeps a counter (`healing_effect`) that grows until it reaches the duration the splint and the
//! rate imply. `regeneration::mend_limbs` decides one turn of that; this is the state it runs on - and the state lives **on the part**, because a limb's mending is the limb's.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;
use cdda_sim::regeneration::{MendStep, MendingLimb};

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

/// The body this world's anatomy describes.
fn a_body(world: &World) -> cdda_sim::creature::Body {
    cdda_sim::creature::body_from_store(world, "test_anatomy")
        .expect("**the anatomy is in the store**")
}

/// A body whose arm is broken and splinted, and whose part says so.
fn a_broken_arm(world: &World) -> cdda_sim::creature::Body {
    let mut body = a_body(world);
    let arm = body.part_mut("arm_r").expect("the arm");
    arm.hp_cur = 0;
    arm.mending = Some(MendingLimb {
        id: "arm_r".to_owned(),
        broken: true,
        splinted: true,
        mending_turns: None,
        max_turns: 10,
    });
    body
}

/// **A broken limb starts mending, and the part keeps the count.**
#[test]
fn a_broken_limb_starts_mending() {
    let world = a_world(&[("arm_r", 60, false)], &[], &["arm_r"]);
    let mut body = a_broken_arm(&world);
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps.len(), 1, "**one limb**");
    assert!(matches!(steps.first(), Some(MendStep::Began(_))));
    assert!(
        body.part("arm_r")
            .and_then(|part| part.mending.as_ref())
            .and_then(|limb| limb.mending_turns)
            .is_some(),
        "**and the part remembers the count**"
    );
}

/// **A limb that reaches the end of its mending is whole again**, and stops mending.
#[test]
fn a_mended_limb_is_whole_again() {
    let world = a_world(&[("arm_r", 60, false)], &[], &["arm_r"]);
    let mut body = a_broken_arm(&world);
    if let Some(limb) = body
        .part_mut("arm_r")
        .and_then(|part| part.mending.as_mut())
    {
        limb.mending_turns = Some(10);
    }
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps, vec![MendStep::Mended], "**it finished**");
    let arm = body.part("arm_r").expect("the arm");
    assert_eq!(arm.hp_cur, 60, "**back to sixty**");
    assert!(
        arm.mending.as_ref().is_some_and(|limb| !limb.broken),
        "**and no longer broken**"
    );
}

/// **A part that is not mending is left alone**, which is what keeps a whole body whole rather than resetting it every turn.
#[test]
fn a_whole_body_is_not_mended() {
    let world = a_world(&[("arm_r", 60, false)], &[], &["arm_r"]);
    let mut body = a_body(&world);
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert!(steps.is_empty(), "**nothing was even asked**");
    assert_eq!(body.part("arm_r").expect("the arm").hp_cur, 60);
}

/// **A splint is what lets a normal limb mend**, so an unsplinted arm does not begin - and the part keeps no count.
#[test]
fn an_unsplinted_limb_does_not_begin() {
    let world = a_world(&[("arm_r", 60, false)], &[], &["arm_r"]);
    let mut body = a_broken_arm(&world);
    if let Some(limb) = body
        .part_mut("arm_r")
        .and_then(|part| part.mending.as_mut())
    {
        limb.splinted = false;
    }
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps, vec![MendStep::Skipped]);
    assert_eq!(
        body.part("arm_r")
            .and_then(|part| part.mending.as_ref())
            .and_then(|limb| limb.mending_turns),
        None
    );
}
