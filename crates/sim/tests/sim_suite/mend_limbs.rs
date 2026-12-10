//! **Which broken limbs mend this turn, and by how much**: the loop in `Character::mend` (`suffer.cpp:1872-1906`).
//!
//! Reference: for each body part, `needs_splint` is reset to `!MEND_ALL` on **every iteration** - so a `MEND_LIMB` part does not lend its exemption to the next one - and only a broken, splinted-or-
//! exempt limb goes on. It then multiplies the **running** factor by that part's `mend_rate`, rolls `rate_multiplier * healing_factor` turns of mending, and either adds the effect or grows it.
//!
//! **The factor accumulates across limbs.** `healing_factor *= bp->mend_rate` mutates the same variable the next part reads, so the second broken limb mends `factor * rate_one * rate_two` rather
//! than `factor * rate_two`. That is the reference's arithmetic and not a transcription slip; a port that computed each limb independently would look right on any body with one broken limb.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use cdda_core_types::rng::Rolls;
use cdda_sim::regeneration::{MendStep, MendingLimb, mend_limbs};

fn a_limb() -> MendingLimb {
    MendingLimb {
        broken: true,
        splinted: false,
        mend_limb: false,
        mend_rate: 1.0,
        mending_turns: None,
        max_turns: 10,
    }
}

/// **A broken limb with no splint does not mend**, and a whole limb is not even looked at.
#[test]
fn only_a_splinted_broken_limb_mends() {
    let mut rolls = Rolls::new(1);
    let limbs = [a_limb()];
    assert_eq!(
        mend_limbs(1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Skipped],
        "**no splint, no mending**"
    );
    let whole = [MendingLimb {
        broken: false,
        ..a_limb()
    }];
    assert_eq!(
        mend_limbs(1.0, 1.0, true, &whole, &mut rolls),
        vec![MendStep::Skipped],
        "**and a whole limb is skipped, even with `MEND_ALL`**"
    );
}

/// **`MEND_ALL` exempts every limb and `MEND_LIMB` exempts its own**, which is why the reference resets the requirement inside the loop.
#[test]
fn two_ways_to_go_without_a_splint() {
    let mut rolls = Rolls::new(1);
    let limbs = [a_limb()];
    assert_eq!(
        mend_limbs(1.0, 1.0, true, &limbs, &mut rolls),
        vec![MendStep::Began(1)],
        "**`MEND_ALL` mends it**"
    );
    let exempt = [MendingLimb {
        mend_limb: true,
        ..a_limb()
    }];
    assert_eq!(
        mend_limbs(1.0, 1.0, false, &exempt, &mut rolls),
        vec![MendStep::Began(1)],
        "**and so does the part's own flag**"
    );
}

/// **The factor accumulates across limbs**: two exempt limbs of rate two and three, from a factor of one and a rate multiplier of one, mend **two** turns and then **six** - the second reading
/// `1 * 2 * 3`. Computing them independently would answer two and three, and one broken limb alone cannot tell the two apart.
#[test]
fn the_factor_accumulates() {
    let mut rolls = Rolls::new(1);
    let limbs = [
        MendingLimb {
            mend_limb: true,
            mend_rate: 2.0,
            ..a_limb()
        },
        MendingLimb {
            mend_limb: true,
            mend_rate: 3.0,
            ..a_limb()
        },
    ];
    assert_eq!(
        mend_limbs(1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Began(2), MendStep::Began(6)],
        "**two, then six**"
    );
}

/// **A limb that reaches its maximum mends**, and the answer says so rather than growing the effect past it.
#[test]
fn enough_mending_ends_it() {
    let mut rolls = Rolls::new(1);
    let limbs = [MendingLimb {
        splinted: true,
        mending_turns: Some(9),
        max_turns: 10,
        ..a_limb()
    }];
    assert_eq!(
        mend_limbs(1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Mended],
        "**nine and one is ten**"
    );
    let limbs = [MendingLimb {
        splinted: true,
        mending_turns: Some(3),
        max_turns: 10,
        ..a_limb()
    }];
    assert_eq!(
        mend_limbs(1.0, 1.0, false, &limbs, &mut rolls),
        vec![MendStep::Grew(4)],
        "**and three and one is four**"
    );
}
