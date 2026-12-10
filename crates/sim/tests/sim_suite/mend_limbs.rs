//! **Which broken limbs mend this turn, and by how much**: the loop in `Character::mend` (`suffer.cpp:1872-1906`), with the part's own figures asked of the body-part table.
//!
//! Reference: for each body part, `needs_splint` is reset to `!MEND_ALL` on **every iteration** - so a `MEND_LIMB` part does not lend its exemption to the next one - and only a broken, splinted-or-
//! exempt limb goes on. It then multiplies the **running** factor by that part's `mend_rate`, rolls `rate_multiplier * healing_factor` turns of mending, and either adds the effect or grows it.
//!
//! **The factor accumulates across limbs.** `healing_factor *= bp->mend_rate` mutates the same variable the next part reads, so the second broken limb mends `factor * rate_one * rate_two` rather
//! than `factor * rate_two`. That is the reference's arithmetic and not a transcription slip; a port that computed each limb independently would look right on any body with one broken limb.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_core_types::rng::Rolls;
use cdda_sim::regeneration::{MendStep, MendingLimb, mend_limbs};

/// A world holding a table of parts, stated as `( id, mend_rate, mend_limb )`.
fn a_body_of(parts: &[(&str, f32, bool)]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(
            |(id, rate, waives)| cdda_content::body_parts::BodyPartType {
                id: (*id).to_owned(),
                mend_rate: *rate,
                mend_limb: *waives,
                ..Default::default()
            },
        )
        .collect();
    cdda_sim::body_part_data::install(&mut world, table, Vec::new());
    world
}

fn a_limb(id: &str) -> MendingLimb {
    MendingLimb {
        id: id.to_owned(),
        broken: true,
        splinted: false,
        mending_turns: None,
        max_turns: 10,
    }
}

/// **A broken limb with no splint does not mend**, and a whole limb is skipped rather than counted.
#[test]
fn only_a_splinted_broken_limb_mends() {
    let world = a_body_of(&[("arm_r", 1.0, false)]);
    let mut rolls = Rolls::new(1);
    let limbs = [a_limb("arm_r")];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Skipped],
        "**no splint, no mending**"
    );
    let whole = [MendingLimb {
        broken: false,
        ..a_limb("arm_r")
    }];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, true, &whole, &mut rolls),
        vec![MendStep::Skipped],
        "**and a whole limb is skipped, even with `MEND_ALL`**"
    );
}

/// **`MEND_ALL` exempts every limb and `MEND_LIMB` exempts its own**, and the second is asked of the **table** - which is what makes the pin's `debug_tail` matter.
#[test]
fn two_ways_to_go_without_a_splint() {
    let world = a_body_of(&[("arm_r", 1.0, false), ("debug_tail", 1.0, true)]);
    let mut rolls = Rolls::new(1);
    let limbs = [a_limb("arm_r")];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, true, &limbs, &mut rolls),
        vec![MendStep::Began(1)],
        "**`MEND_ALL` mends it**"
    );
    let exempt = [a_limb("debug_tail")];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, false, &exempt, &mut rolls),
        vec![MendStep::Began(1)],
        "**and so does the part's own flag, read from the table**"
    );
}

/// **The factor accumulates across limbs**: two exempt limbs of rate two and three, from a factor of one and a rate multiplier of one, mend **two** turns and then **six** - the second reading
/// `1 * 2 * 3`. Computing them independently would answer two and three, and one broken limb alone cannot tell the two apart.
#[test]
fn the_factor_accumulates() {
    let world = a_body_of(&[("a", 2.0, true), ("b", 3.0, true)]);
    let mut rolls = Rolls::new(1);
    let limbs = [a_limb("a"), a_limb("b")];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Began(2), MendStep::Began(6)],
        "**two, then six**"
    );
}

/// **A part that cannot mend still goes through the loop, and mends nothing**: `leg_peg_r`'s `mend_rate` is zero in the pin, so a broken peg begins a mending that is zero turns long and never grows.
/// A port that took the rate from its caller could have handed a peg a rate of one and nobody would have seen it.
#[test]
fn a_wooden_leg_does_not_mend() {
    let world = a_body_of(&[("leg_peg_r", 0.0, false)]);
    let mut rolls = Rolls::new(1);
    let limbs = [MendingLimb {
        splinted: true,
        ..a_limb("leg_peg_r")
    }];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Began(0)],
        "**it begins, and it is nothing**"
    );
}

/// **A limb that reaches its maximum mends**, and the answer says so rather than growing the effect past it.
#[test]
fn enough_mending_ends_it() {
    let world = a_body_of(&[("arm_r", 1.0, false)]);
    let mut rolls = Rolls::new(1);
    let limbs = [MendingLimb {
        splinted: true,
        mending_turns: Some(9),
        max_turns: 10,
        ..a_limb("arm_r")
    }];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Mended],
        "**nine and one is ten**"
    );
    let limbs = [MendingLimb {
        splinted: true,
        mending_turns: Some(3),
        max_turns: 10,
        ..a_limb("arm_r")
    }];
    assert_eq!(
        mend_limbs(&world, 1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Grew(4)],
        "**and three and one is four**"
    );
}
