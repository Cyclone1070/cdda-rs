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

/// **What a repair attempt on this item would actually be doing**, which is the reference's own choice of action.
///
/// Reference: `repair_item_actor::default_action` (`iuse_actor.cpp:3411-3445`), in its order: a damaged item is repaired, a refittable one that does not fit is refitted, one that
/// is the wrong size for the tailor is resized, and anything else is only **practice** while the tailor can still learn from it - else nothing at all. The order matters: an item
/// that is both damaged and refittable is repaired first, and practice is the last answer rather than the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Undo damage.
    Repair,
    /// Make it fit its wearer.
    Refit,
    /// Shrink it for a smaller wearer.
    Downsize,
    /// Let it out for a larger wearer.
    Upsize,
    /// Nothing to fix; the work only teaches.
    Practice,
    /// There is nothing to do at all.
    Nothing,
}

/// The facts about an item and its tailor that decide what an attempt would do.
///
/// They arrive as flags rather than as an item because the port's items are entities: the caller reads the flags off the item type and the damage off the item, and the rule then
/// answers without touching the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the reference asks six independent flags of the item and its wearer; a bitfield would hide which flag each arm reads"
)]
pub struct Target {
    /// Whether the item has more damage than the wear it has already taken (the reference's `damage() > degradation()`).
    pub damaged: bool,
    /// The `VARSIZE` flag: the item's size can be changed at all.
    pub resizable: bool,
    /// The `FIT` flag: it already fits, so there is nothing to refit.
    pub fits: bool,
    /// The `UNDERSIZE` flag.
    pub undersized: bool,
    /// The `OVERSIZE` flag.
    pub oversized: bool,
    /// Whether the item's size matters for its wearer at all (`item::get_sizing( Character )` - a rigid thing's size is not resized by refitting).
    pub sizing_matters: bool,
    /// Whether the tailor is `creature_size::tiny`.
    pub tailor_is_tiny: bool,
}

/// What an attempt would do, given the tailor's skill and the point the item stops teaching.
///
/// Reference: `default_action` (`iuse_actor.cpp:3411-3445`). The last two arms are the reference's: **practice while the skill can still rise**, nothing once it cannot.
#[must_use]
pub fn default_action(target: Target, skill: i32, trains_to: i32) -> Action {
    if target.damaged {
        return Action::Repair;
    }
    if target.resizable && !target.fits {
        return Action::Refit;
    }
    if target.tailor_is_tiny
        && !target.undersized
        && !target.oversized
        && target.resizable
        && target.sizing_matters
    {
        return Action::Downsize;
    }
    if !target.tailor_is_tiny
        && target.undersized
        && !target.oversized
        && target.resizable
        && target.sizing_matters
    {
        return Action::Upsize;
    }
    if skill <= trains_to {
        return Action::Practice;
    }
    Action::Nothing
}

/// One damage step, which is what a repair undoes and what a failed attempt adds.
///
/// Reference: `itype::damage_scale` (`itype.h:1569`) - the reference's damage is counted in thousandths of an item's health, so one step is a thousand.
pub const DAMAGE_STEP: i32 = 1_000;

/// What a damage change did to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Damaged {
    /// The item's damage after the change.
    pub damage: i32,
    /// Whether the change went past what the item could take.
    pub destroyed: bool,
}

/// Applies a damage change, in the reference's own arithmetic.
///
/// Reference: `item::mod_damage( qty )` (`item.cpp:9441-9465`):
///
/// ```text
/// if( has_flag( flag_UNBREAKABLE ) ) return false;
/// const bool destroy = ( damage_ + qty ) > max_damage();
/// set_damage( damage_ + qty );
/// return destroy;
/// ```
///
/// and `item::set_damage` (`item.cpp:964-967`), which is `std::clamp( qty, degradation_, max_damage() )`. **The floor is the degradation, not zero** - so a worn item can be repaired
/// only back to the wear it has already taken, which is the reason `repairable_levels` exists and the half a port loses by clamping to zero.
///
/// Not modelled: the charges branch (`count_by_charges` loses charges rather than health), the automatic degradation a `qty > 0` adds, and the fault a failure may set - each is a
/// separate rule with its own receiver.
#[must_use]
pub fn mod_damage(
    damage: i32,
    degradation: i32,
    damage_max: i32,
    qty: i32,
    unbreakable: bool,
) -> Damaged {
    if unbreakable {
        return Damaged {
            damage,
            destroyed: false,
        };
    }
    let destroyed = damage.saturating_add(qty) > damage_max;
    Damaged {
        damage: damage
            .saturating_add(qty)
            .clamp(degradation, damage_max.max(degradation)),
        destroyed,
    }
}

/// What a **successful** repair does: one damage step off.
///
/// Reference: `repair` (`iuse_actor.cpp:3551`) - `fix->mod_damage( -itype::damage_scale )`.
#[must_use]
pub fn repair_succeeded(damage: i32, degradation: i32, damage_max: i32) -> Damaged {
    mod_damage(damage, degradation, damage_max, -DAMAGE_STEP, false)
}

/// What a **failed** repair does: one damage step on, and the item may break.
///
/// Reference: `damage_item` (`iuse_actor.cpp:3447-3486`) - `fix->inc_damage()`, which is `mod_damage( itype::damage_scale )` (`item.cpp:9467-9470`).
#[must_use]
pub fn repair_failed(damage: i32, degradation: i32, damage_max: i32) -> Damaged {
    mod_damage(damage, degradation, damage_max, DAMAGE_STEP, false)
}
