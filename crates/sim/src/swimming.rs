//! **How fast a body swims**: the reference's `Character::swim_speed` (`character.cpp:1493-1562`) as one rule with one place to state each input.
//!
//! The order is the rule. The `MOVECOST_SWIM_MOD` multiplier scales the **base and the burden together** (`60_gram / multiplier` is the divisor, so a slower swimmer carries more per gram),
//! every bonus afterwards is subtracted **unscaled**, the swimming skill is scaled by the character modifier, and each float result is truncated back to an integer exactly where the
//! reference's compound assignment does it.
//!
//! **Declared:** the mounted branch is the caller's (a mount is its own creature here), and `worn.swim_modifier` has no data in the pin, so worn items contribute nothing.

use bevy_ecs::prelude::*;

/// Everything `Character::swim_speed` reads that is not the creature's own enchantments.
///
/// The flags are kept as the fields the rule actually asks for rather than as a bundle: the lints say a struct of many bare bools invites a caller to swap two of them, and the named
/// fields are what stops that.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the reference reads eight separate flags here, and naming them is what keeps two of them from being swapped"
)]
#[derive(Debug, Clone, Copy)]
pub struct Swimmer {
    /// Whether each hand can be used for a natural attack, left then right - the reference's `exclusive_flag_coverage( flag_ALLOWS_NATURAL_ATTACKS )` test on the two hands.
    pub hands_usable: (bool, bool),
    /// What the body is carrying, in grams: `weight_carried()`.
    pub carried_grams: i64,
    /// The swimming skill level, which is subtracted fifty per level.
    pub swimming_skill: i32,
    /// Whether the body has `PAWS`.
    pub paws: bool,
    /// Whether the body has `PAWS_LARGE`.
    pub paws_large: bool,
    /// Whether each foot wears a fin, left then right.
    pub fins: (bool, bool),
    /// The `WEBBED_HANDS` flag.
    pub webbed_hands: bool,
    /// The `WEBBED_FEET` flag, which only helps a barefoot body.
    pub webbed_feet: bool,
    /// Whether the body is barefoot, which is the reference's `is_barefoot()`.
    pub barefoot: bool,
    /// The `swim_mod` character modifier.
    pub swim_mod: f32,
    /// Current strength.
    pub strength: i32,
    /// Current dexterity.
    pub dexterity: i32,
    /// Whether anything worn carries `FLOTATION`, which clamps the answer into `[200, 400]`.
    pub flotation: bool,
    /// Whether the body is underwater, which is worth fifty when the answer is under five hundred.
    pub underwater: bool,
    /// What the movement mode adds: `move_mode->swim_speed_mod()`.
    pub mode_swim_mod: i32,
}

/// A float truncated towards zero into an integer, which is what a C++ compound assignment does.
fn whole(value: f64) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference converts a double to an int and keeps the truncation, which is the rule"
    )]
    {
        value as i32
    }
}

/// **How fast a creature swims**, with its `MOVECOST_SWIM_MOD` mutations on it.
///
/// Reference: `Character::swim_speed` (`character.cpp:1493-1562`). The steps are the reference's, in its order: the multiplier on base and burden, the paws and fins and webbing bonuses,
/// the `swim_mod` modifier, the strength and dexterity subtraction, the flotation clamp, the underwater fifty, the mode's own figure, and the floor of thirty.
#[must_use]
pub fn swim_speed_of(world: &World, creature: Entity, swimmer: &Swimmer) -> i32 {
    let (add, multiply) =
        crate::mutations::enchantment_values_in(world, creature, "MOVECOST_SWIM_MOD")
            .unwrap_or((0.0, 0.0));
    let multiplier = crate::mutations::apply_enchantments(1.0, add, multiply);
    let hand_bonus = f64::from(u8::from(swimmer.hands_usable.0)) * 0.5
        + f64::from(u8::from(swimmer.hands_usable.1)) * 0.5;
    // `60_gram / swim_speed_mult` is a mass: a divisor in grams, truncated towards zero, so a slower swimmer's burden counts for more.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "units::mass keeps whole grams, so the reference's division by a float truncates too"
    )]
    let divisor = (60.0 / multiplier) as i64;
    let divisor = divisor.max(1);
    let burden = if swimmer.carried_grams >= 0 {
        swimmer.carried_grams / divisor
    } else {
        0
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a carrying weight in grams is well inside a double's exact range, and the reference adds it to a float"
    )]
    let burden = burden as f64;
    let mut speed = whole(440.0 * multiplier + burden - f64::from(50 * swimmer.swimming_skill));
    // The paws, the fins and the webbing all scale by the usable hands, and all are subtracted unscaled by the multiplier.
    if swimmer.paws {
        speed = whole(f64::from(speed) - hand_bonus * f64::from(20 + swimmer.strength * 3));
    }
    if swimmer.paws_large {
        speed = whole(f64::from(speed) - hand_bonus * f64::from(20 + swimmer.strength * 4));
    }
    match (swimmer.fins.0, swimmer.fins.1) {
        (true, true) => speed -= 15 * swimmer.strength,
        (true, false) | (false, true) => speed -= (15 * swimmer.strength) / 2,
        (false, false) => {}
    }
    let webbing = f64::from(60 + swimmer.strength * 5);
    if swimmer.webbed_hands {
        speed = whole(f64::from(speed) - hand_bonus * webbing * 0.5);
    }
    if swimmer.webbed_feet && swimmer.barefoot {
        speed = whole(f64::from(speed) - webbing * 0.5);
    }
    // The swimming modifier, then the worn items' figure, which the pin has no data for.
    speed = whole(f64::from(speed) * f64::from(swimmer.swim_mod));
    // Strength and dexterity are what a body brings that no gear changes.
    speed -= swimmer.strength * 6 + swimmer.dexterity * 4;
    if swimmer.flotation {
        speed = speed.clamp(200, 400);
    }
    if swimmer.underwater && speed < 500 {
        speed -= 50;
    }
    speed += swimmer.mode_swim_mod;
    speed.max(30)
}
