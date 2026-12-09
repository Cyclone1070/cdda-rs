//! **How fast a survivor mends**, which is not the rate a monster does.
//!
//! Reference: `Character::healing_rate( at_rest_quality )` (`character.cpp:6275-6297`). The shape is unusual and easy to "fix" into being wrong: the **awake** term is
//! `( 1 - rest ) * heal_rate * ( modify_value( REGEN_HP_AWAKE, 1 ) - 1 )`, so a body with no `REGEN_HP_AWAKE` enchantment heals **nothing while awake** - the multiplier is one, and one
//! minus one is zero. Sleeping is the term that heals, and the two mutate the same base rate before they split.

#![allow(clippy::float_cmp, clippy::panic)]

/// **A body with nothing special heals only in its sleep**, and then at the base rate times one plus a two-hundredth of its lifestyle.
#[test]
fn a_plain_body_heals_in_its_sleep() {
    assert_eq!(
        cdda_sim::regeneration::healing_rate(0.01, 0.0, (0.0, 0.0), (0.0, 0.0), 0.0),
        0.0,
        "**awake, it mends nothing: the awake term is multiplied by one minus one**"
    );
    assert_eq!(
        cdda_sim::regeneration::healing_rate(0.01, 1.0, (0.0, 0.0), (0.0, 0.0), 0.0),
        0.01,
        "**asleep, it mends at the base rate**"
    );
    assert_eq!(
        cdda_sim::regeneration::healing_rate(0.01, 1.0, (0.0, 0.0), (0.0, 0.0), 200.0),
        0.02,
        "**and a lifestyle of two hundred doubles it**"
    );
}

/// **The two enchantments split the same base**: `REGEN_HP` scales the rate a sleep heals at, and `REGEN_HP_AWAKE` is what a waking body needs before it heals at all.
#[test]
fn the_two_enchantments_split_the_rate() {
    // **`FASTHEALER`: plus a half on the base, and thirteen per cent of waking mending.**
    let awake = cdda_sim::regeneration::healing_rate(0.01, 0.0, (0.0, 0.5), (0.0, 0.133), 0.0);
    assert!(
        (awake - 0.01 * 1.5 * 0.133).abs() < 0.000_001,
        "**( 1 - 0 ) * 0.015 * ( 1.133 - 1 ), and not a point more**"
    );
    let asleep = cdda_sim::regeneration::healing_rate(0.01, 1.0, (0.0, 0.5), (0.0, 0.133), 0.0);
    assert!(
        (asleep - 0.015).abs() < 0.000_001,
        "**and the base is half again in sleep, where the awake term does not reach**"
    );
}

/// **A rate too small to see is nothing**: the reference answers zero below `7e-6`, which is one hit point a day, so a body mending one point a century is not a body mending slowly.
#[test]
fn a_rate_too_small_is_nothing() {
    assert_eq!(
        cdda_sim::regeneration::healing_rate(0.000_006, 1.0, (0.0, 0.0), (0.0, 0.0), 0.0),
        0.0,
        "**six millionths is below the reference's floor**"
    );
    assert_eq!(
        cdda_sim::regeneration::healing_rate(0.000_02, 1.0, (0.0, 0.0), (0.0, 0.0), 0.0),
        0.000_02,
        "**and twenty millionths is a rate**"
    );
}
