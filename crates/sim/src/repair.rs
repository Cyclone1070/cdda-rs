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

/// Everything an attempt needs to know, gathered so the orchestration takes one argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// The item, its tailor and the item's size flags.
    pub target: Target,
    /// The tailor's skill in the trade the tool practises.
    pub skill: i32,
    /// The level the trade stops teaching at.
    pub trains_to: i32,
    /// The tool's quality in that trade.
    pub tool_quality: i32,
    /// The tailor's dexterity.
    pub dex: i32,
    /// The item's material difficulty (`repair_recipe_difficulty`).
    pub material_difficulty: i32,
    /// The item's damage before the attempt.
    pub damage: i32,
    /// The wear it has already taken, which is the floor a repair cannot pass.
    pub degradation: i32,
    /// The most damage the item can hold.
    pub damage_max: i32,
}

/// What an attempt came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// There was nothing this tool could do to that item (`AS_CANT`).
    Cant,
    /// The work taught but did not change the item - practice, or a refit that succeeded.
    Retry,
    /// The roll landed between the two chances: time spent, nothing changed.
    Unchanged,
    /// The item was hurt, and possibly destroyed.
    Damaged(Damaged),
    /// The item was improved.
    Repaired(Damaged),
}

/// **One repair attempt, decided and applied**: which action, what chance, how the roll landed, and what the item became.
///
/// Reference: `repair_item_actor::repair` (`iuse_actor.cpp:3480-3560`), in its own order - the action is chosen first, the chances follow from the action's difficulty
/// (`repair_chance`: material difficulty plus the action's own), the roll is taken, and **the failure arm comes before the action's**, so a failure hurts the item whatever the action
/// was. Nothing in the item is touched here: the caller applies the answer, which keeps the rule testable without a store.
///
/// **The failure arm is written first because the reference writes it first, and the order cannot change an answer**: [`chances`] clamps the success chance to `1 - damage`, so the
/// two arms are disjoint. A mutation that swaps them passes, and that is an equivalent mutation rather than an uncaught bug.
#[must_use]
pub fn attempt(facts: Facts, roll_value: f64) -> Outcome {
    let action = default_action(facts.target, facts.skill, facts.trains_to);
    if action == Action::Nothing {
        return Outcome::Cant;
    }
    // The action's own difficulty, on top of the material's (`iuse_actor.cpp:3359-3383`).
    let action_difficulty = match action {
        Action::Repair => crate::damage_level(facts.damage, facts.damage_max, false),
        Action::Refit => facts.damage_max / DAMAGE_STEP,
        Action::Practice => facts.material_difficulty,
        Action::Downsize | Action::Upsize | Action::Nothing => 0,
    };
    let chances = chances(
        facts.skill,
        facts.material_difficulty + action_difficulty,
        facts.tool_quality,
        facts.dex,
    );
    match roll(chances, roll_value) {
        Roll::Failure => Outcome::Damaged(repair_failed(
            facts.damage,
            facts.degradation,
            facts.damage_max,
        )),
        Roll::Success if action == Action::Repair => Outcome::Repaired(repair_succeeded(
            facts.damage,
            facts.degradation,
            facts.damage_max,
        )),
        // **A success on any other action teaches and does not damage**, which is the reference's `AS_RETRY` for practice and its refit/upsize arms.
        Roll::Success => Outcome::Retry,
        Roll::Neutral => Outcome::Unchanged,
    }
}

/// How many repair items a repair of a thing that size spends.
///
/// Reference: `repair_item_actor::handle_components` (`iuse_actor.cpp:3191-3193`):
///
/// ```text
/// const int items_needed = std::max<int>( 1, just_check ?
///     std::ceil( fix.base_volume() * cost_scaling / 250_ml ) :
///     roll_remainder( fix.base_volume() * cost_scaling / 250_ml ) );
/// ```
///
/// **One repair item per two hundred and fifty millilitres of the thing being repaired**, and at least one - a thimble needs as much as a one-millilitre patch, which is why the
/// maximum is there. `checking` asks for the ceiling: a caller deciding whether it **can** repair must assume the worst, while a caller spending rolls the fraction and sometimes pays
/// less. One `cost_scaling`, the tool's own (`iuse_actor.h:846`, one by default).
///
/// # Panics
///
/// Panics never: a negative volume is clamped to nothing and answers the minimum of one.
#[must_use]
pub fn repair_items_needed(base_volume_ml: i32, cost_scaling: f64, checking: bool) -> i32 {
    let wanted = f64::from(base_volume_ml.max(0)) * cost_scaling.max(0.0) / 250.0;
    let count = if checking {
        wanted.ceil()
    } else {
        // `roll_remainder` takes the fraction as a chance and rounds up when the roll comes in under it.
        wanted.floor() + if wanted.fract() > 0.5 { 1.0 } else { 0.0 }
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the count is a small item count, and the clamp keeps it in range"
    )]
    let needed = count as i32;
    needed.max(1)
}

/// **Which patch a repair spends**, and spending it.
///
/// Reference: `repair_item_actor::handle_components` (`iuse_actor.cpp:3204-3245`) builds the list of every valid patch the survivor has enough of, in the order the tool's
/// materials gave them, and hands it to `consume_items` - which, for anyone who is **not** the player being asked, takes the **first** candidate it can (`select_item_component`,
/// `crafting.cpp:1893-1912`: one candidate is that candidate, and an NPC takes `player_has[0]` without a menu). So the port's answer is "the first patch in the data's order that the
/// survivor really has enough of, carried before lying on the ground", and no roll decides it.
///
/// # Panics
///
/// Panics never: a patch that is not there is skipped.
#[must_use]
pub fn take_patch(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    patches: &[String],
    needed: i32,
) -> Option<String> {
    if needed <= 0 {
        return None;
    }
    for patch in patches {
        // **Carried first**, as the reference prefers the survivor's own inventory to the ground.
        if crate::inventory::take(world, npc, patch, needed, 0)
            || crate::inventory::take(world, npc, patch, 0, needed)
        {
            return Some(patch.clone());
        }
    }
    let square = world.get::<crate::Position>(npc).map(|at| (at.x, at.y))?;
    for patch in patches {
        let Some(kind) = crate::item_registry::id_of(world, patch) else {
            continue;
        };
        let taken = crate::consume_items(world, square, kind, needed);
        if taken.satisfied {
            return Some(patch.clone());
        }
    }
    None
}
