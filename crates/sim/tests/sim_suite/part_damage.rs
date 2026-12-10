//! **A blow lands on a main part, and never drives it below zero**: `Character::deal_damage` (`character.cpp:8299-8303`) and `is_limb_broken` (`character.cpp:2258-2261`).
//!
//! Reference: the damage goes to `hurt->main_part` - **not to the part that was hit**, so a gash on an upper arm takes the arm's hit points - and `dam_to_bodypart = std::min( dam, get_part_hp_cur(
//! part_to_damage ) )`. That clamp is what makes `is_limb_broken`'s `== 0` correct: a blow can leave a part at exactly zero and never below it.
//!
//! The two tests are **not the same comparison**, and the reference says so: `is_limb_broken` asks `== 0`, while `set_part_hp_cur`'s cache invalidation and `prevent_death` ask `<= 0`. A part driven
//! below zero by anything other than a blow - data, a debug command, a heal that subtracts too much - is treated as dying by one rule and as unbroken by the other. That is the reference's own
//! asymmetry and the port keeps it rather than tidying it up.

#![allow(clippy::expect_used, clippy::panic)]

use cdda_sim::body::part_health::{damage_part, is_limb_broken};

/// **A blow takes what the part has and no more**: ten hit points against a blow of five leave five, and a blow of twenty against ten leaves **zero**, not minus ten.
#[test]
fn a_blow_takes_what_the_part_has() {
    assert_eq!(damage_part(10, 5), (5, 5), "**five taken**");
    assert_eq!(
        damage_part(10, 20),
        (0, 10),
        "**and a killing blow takes ten, leaving the part at exactly zero**"
    );
}

/// **A part already at zero takes nothing further**, so no sequence of blows can carry it below.
#[test]
fn a_dead_part_takes_nothing_further() {
    assert_eq!(
        damage_part(0, 30),
        (0, 0),
        "**nothing taken, nothing moved**"
    );
}

/// **A broken limb is one at exactly zero**, which is the reference's `== 0` rather than the `<= 0` its neighbours use. Both halves are asserted because the asymmetry is the rule.
#[test]
fn broken_is_exactly_zero() {
    assert!(!is_limb_broken(1), "**one hit point is not broken**");
    assert!(is_limb_broken(0), "**zero is**");
    assert!(
        !is_limb_broken(-1),
        "**and a part driven below zero by something other than a blow is not 'broken' by this test - the reference's own asymmetry with `prevent_death`**"
    );
}
