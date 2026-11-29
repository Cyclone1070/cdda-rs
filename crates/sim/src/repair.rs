//! Whether a repair attempt succeeds, fails, or teaches nothing.
//!
//! Reference: `repair_item_actor::repair` (`iuse_actor.cpp:3480-3530`) and the chances it rolls against, `repair_item_actor::repair_chance` (`:3353-3408`). The port keeps the
//! arithmetic and the roll's three-way answer; what it does not keep is the actor's plumbing - which tool was used, whether the target can be repaired at all - because those are the
//! activity's questions and the port asks them where the activity is.

/// The two chances a repair attempt rolls between, as fractions of one.
///
/// Reference: `repair_chance` returns a `std::pair<float, float>` of `(success, damage)`; the order matters and so does the fact that they may **overlap**, which is why the roll's
/// three-way answer is not simply "success or failure".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chances {
    /// The chance of a success: the roll must land **below** it.
    pub success: f64,
    /// The chance of damaging the item: the roll must land **above** `1 - damage`.
    pub damage: f64,
}

/// Why an attempt did or did not work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roll {
    /// The item was improved.
    Success,
    /// The item was hurt, and may have been destroyed.
    Failure,
    /// Neither: the attempt cost time and taught nothing.
    Neutral,
}

/// The chances of a repair attempt.
///
/// Reference: `repair_chance` (`iuse_actor.cpp:3406-3407`):
///
/// ```text
/// float success_chance = ( 10 + 2 * skill - 2 * difficulty + tool_quality / 5.0f ) / 100.0f;
/// float damage_chance  = ( difficulty - skill - ( tool_quality + dex ) / 5.0f ) / 100.0f;
/// ```
///
/// The clamps are the part a port loses by reading the two lines alone: `damage_chance` is clamped to `[0, 1]` **first**, and `success_chance` is then clamped to
/// `[0, 1 - damage_chance]` - so the two can never both be certain, and a hopeless attempt is not a guaranteed break either. `difficulty` is the item's material difficulty plus
/// the action's own (`repair_recipe_difficulty` + `damage_level` for a repair, the type's whole damage scale for a refit, `:3359-3383`).
#[must_use]
pub fn chances(skill: i32, difficulty: i32, tool_quality: i32, dex: i32) -> Chances {
    let quality = f64::from(tool_quality);
    // **The two lines use different skill terms** - `2 * skill` in the success line and `- skill` in the damage line - which is the sort of thing one shared binding welds together
    // by accident. They are kept apart on purpose.
    let trained = f64::from(skill) * 2.0;
    let practiced = f64::from(skill);
    let success = (10.0 + trained - f64::from(difficulty) * 2.0 + quality / 5.0) / 100.0;
    let damage = (f64::from(difficulty) - practiced - (quality + f64::from(dex)) / 5.0) / 100.0;
    let damage = damage.clamp(0.0, 1.0);
    let success = success.clamp(0.0, 1.0 - damage);
    Chances { success, damage }
}

/// What a roll of `value` - a real in `[0, 1)` - does.
///
/// Reference: `repair` (`iuse_actor.cpp:3514-3520`): the **failure** arm is tested first, against `1 - chance.second`, and the success arm second, against `chance.first`.
///
/// **The order cannot change an answer, and saying so is worth more than a test that pretends otherwise.** [`chances`] clamps the success chance to `1 - damage`, so
/// `success + damage <= 1` always: the two arms are disjoint and an overlapping pair is not merely unlikely but impossible. The mutation that swaps the arms therefore **passes**,
/// and that is the correct result - it is an equivalent mutation, not an uncaught bug.
#[must_use]
pub fn roll(chances: Chances, value: f64) -> Roll {
    if value > 1.0 - chances.damage {
        Roll::Failure
    } else if value < chances.success {
        Roll::Success
    } else {
        Roll::Neutral
    }
}
