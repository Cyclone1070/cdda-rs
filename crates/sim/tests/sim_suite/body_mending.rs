//! **A broken limb in a body, and what the body does about it**: the mending loop with its state carried, not just its arithmetic.
//!
//! Reference: `Character::mend` (`character.cpp:3898-3990`) walks the body's parts each turn, and a part that is healing keeps a counter (`healing_effect` intensity) that grows until it reaches the duration the splint and
//! the rate imply. `regeneration::mend_limbs` decides one turn of that; this is the state it runs on - the limb list lives **on the body**, because a limb's mending is the limb's.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;
use cdda_sim::body::part_health::BodyHealth;
use cdda_sim::regeneration::{MendStep, MendingLimb};

/// A world with one arm, at sixty.
fn an_arm() -> World {
    let mut world = World::new();
    let parts = vec![cdda_content::body_parts::BodyPartType {
        id: "arm_r".to_owned(),
        base_hp: 60,
        ..Default::default()
    }];
    cdda_sim::body_part_data::install(&mut world, parts, Vec::new());
    world
}

/// A body whose arm is broken and splinted, and whose limb list says so.
fn a_broken_arm(world: &World) -> BodyHealth {
    let mut body = BodyHealth::of(world, &["arm_r"]);
    body.part_mut("arm_r").expect("the arm").hp_cur = 0;
    body.mending.push(MendingLimb {
        id: "arm_r".to_owned(),
        broken: true,
        splinted: true,
        mending_turns: None,
        max_turns: 10,
    });
    body
}

/// **A broken limb starts mending, and the body keeps the count**: the first turn answers `Began` and the limb remembers how far along it is.
#[test]
fn a_broken_limb_starts_mending() {
    let world = an_arm();
    let mut body = a_broken_arm(&world);
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps.len(), 1, "**one limb**");
    assert!(
        matches!(steps.first(), Some(MendStep::Began(rolled)) if *rolled > 0),
        "**it began, and rolled something**"
    );
    assert!(
        body.mending
            .first()
            .is_some_and(|limb| limb.mending_turns.is_some_and(|turns| turns > 0)),
        "**and the body remembers the count**"
    );
}

/// **A limb that reaches the end of its mending is whole again**: the part goes back to the figure the table states, and it is no longer listed as broken.
#[test]
fn a_mended_limb_is_whole_again() {
    let world = an_arm();
    let mut body = a_broken_arm(&world);
    if let Some(limb) = body.mending.first_mut() {
        limb.mending_turns = Some(10);
    }
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps, vec![MendStep::Mended], "**it finished**");
    assert_eq!(
        body.part("arm_r").expect("the arm").hp_cur,
        60,
        "**back to sixty**"
    );
    assert!(
        body.mending.first().is_some_and(|limb| !limb.broken),
        "**and no longer broken**"
    );
    assert_eq!(
        body.mending.first().and_then(|limb| limb.mending_turns),
        None,
        "**and the count is dropped**"
    );
}

/// **A limb that is not broken is left alone**, which is what keeps a whole body whole rather than resetting it every turn.
#[test]
fn a_whole_limb_is_not_mended() {
    let world = an_arm();
    let mut body = BodyHealth::of(&world, &["arm_r"]);
    body.mending.push(MendingLimb {
        id: "arm_r".to_owned(),
        broken: false,
        splinted: false,
        mending_turns: None,
        max_turns: 10,
    });
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps, vec![MendStep::Skipped]);
    assert_eq!(body.part("arm_r").expect("the arm").hp_cur, 60);
}

/// **A splint is what lets a normal limb mend**, so an unsplinted arm does not begin - and the body still has its count untouched.
#[test]
fn an_unsplinted_limb_does_not_begin() {
    let world = an_arm();
    let mut body = a_broken_arm(&world);
    if let Some(limb) = body.mending.first_mut() {
        limb.splinted = false;
    }
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let steps = body.mend(&world, 1.0, 1.0, false, &mut rolls);
    assert_eq!(steps, vec![MendStep::Skipped]);
    assert_eq!(
        body.mending.first().and_then(|limb| limb.mending_turns),
        None
    );
}
