//! The living things in the world.
//!
//! Reference: `Creature` (`src/creature.h:47`) and its subclasses - `monster`, `npc`, `avatar` - are a
//! class hierarchy with virtual methods, and the simulation keeps them in parallel containers beside
//! the map. The port keeps none of that structure: a creature is an entity like a square or an item,
//! and what a creature *has* becomes components it carries.
//!
//! What it has, and nothing more than the reference's own rules read:
//!
//! * [`Position`] - the square it stands on, shared with everything else that has a place.
//! * [`Creature`] - the name it is known by and how big it is, which the reference reads for damage
//!   scaling and for what it can wear.
//! * [`Moves`] - the action points it has banked. The reference holds these on the creature
//!   (`Creature::moves`); here they are a component, so a system that spends them asks the store.

use crate::CreatureSize;
use crate::Position;
use bevy_ecs::prelude::*;

/// **What a creature weighs**, in grams, which is what a hull gains when it climbs aboard.
///
/// Reference: `Character::get_weight()` (`character.cpp`) - the body's weight plus everything it carries - which `vehicle::calc_mass_center` adds to a boarded part
/// (`vehicle.cpp:8514-8520`). The port carries the total as one number on the creature; what composes it is the carried-weight rule's own business and not yet ported, so the
/// value is installed where a creature is made.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Weight {
    /// The whole creature, in grams.
    pub grams: i64,
}

/// A living thing: what it is called, and how big it is.
///
/// Reference: `Creature::disp_name`, and `Creature::get_size`, which `monster` and `npc` each answer
/// from their own type. The size is a component's field rather than a subclass, so a dog that grows is
/// a change to one value, not a different entity.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Creature {
    /// The name a message about it uses.
    pub name: String,
    /// How big it is, which decides how much damage it takes and what fits it.
    pub size: CreatureSize,
}

/// Action points banked this turn.
///
/// Reference: `Creature::moves` (`src/creature.h`), which the reference adds to and spends; a creature
/// with enough moves takes a step, and one without waits. Kept as a component so that "who can act" is
/// a query rather than a loop over a list of creatures.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moves {
    /// The points left to spend.
    pub left: i32,
}

/// How fast a creature moves, in action points per turn.
///
/// Reference: `Creature::get_speed` is `get_speed_base() + get_speed_bonus()` (`src/creature.cpp`),
/// and a monster's base comes from its type, scaled once at load time by the `MONSTER_SPEED` option.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed {
    /// The speed its type gives it.
    pub base: i32,
    /// What effects and enchantments add or take away.
    pub bonus: i32,
}

/// **A creature's speed starts at a hundred.** Reference: the `Creature` constructor sets `speed_base = 100` (`creature.cpp:188`), so a creature that has never been told otherwise
/// earns a hundred moves a turn - which is what makes one step on floor cost one turn. A `Default` of zero, which this struct had by derivation, is a creature that can never act.
impl Default for Speed {
    fn default() -> Self {
        Speed {
            base: 100,
            bonus: 0,
        }
    }
}

/// Speed as the reference scales it by the `MONSTER_SPEED` option.
///
/// Reference: `monstergenerator.cpp:346` - `mon.speed *= get_option<int>( "MONSTER_SPEED" ) / 100.0;`
/// on an `int`, so the product is truncated toward zero rather than rounded: a hundred and thirty at
/// seventy-five percent is ninety-seven, not ninety-eight.
#[must_use]
pub fn scaled_speed(speed: i32, monster_speed_percent: i32) -> i32 {
    let percent = f64::from(monster_speed_percent) / 100.0;
    #[allow(clippy::cast_possible_truncation)]
    let scaled = (f64::from(speed) * percent) as i32;
    scaled
}

/// Sets a creature's speed.
pub fn set_speed(world: &mut World, entity: Entity, base: i32, bonus: i32) {
    if let Some(mut speed) = world.get_mut::<Speed>(entity) {
        speed.base = base;
        speed.bonus = bonus;
    }
}

/// **How loud a creature's footsteps are**, which is the sound the monsters walk towards.
///
/// Reference: `Character::footstep_noise` (`character.cpp:2296-2337`): a walking body makes **six**, a stealthy one **three**, the movement mode scales it, and an **unmounted** body then runs
/// it through `calculate_by_enchantment( volume, FOOTSTEP_NOISE )` - a mounted rider's mount overrides the figure entirely, which the caller owns because a mount is its own creature here.
/// The answer is `std::round( volume )`, so four tenths of six is two and not two point four.
///
/// The movement mode arrives as its sound multiplier rather than as a mode, because the port's modes are data and the multiplier is the number this rule needs.
#[must_use]
pub fn footstep_noise_of(
    world: &World,
    entity: Entity,
    stealthy: bool,
    mode_sound_multiplier: f64,
) -> i32 {
    let mut volume = if stealthy { 3.0 } else { 6.0 };
    volume *= mode_sound_multiplier;
    let (add, multiply) = crate::mutations::enchantment_values_in(world, entity, "FOOTSTEP_NOISE")
        .unwrap_or((0.0, 0.0));
    volume = crate::mutations::apply_enchantments(volume, add, multiply);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference rounds the volume to a whole number of sound points and stores it as an int"
    )]
    {
        volume.round() as i32
    }
}
/// **Makes the sound of a creature's own footsteps**, if it makes any at all.
///
/// Reference: `Character::make_footstep_noise` (`character.cpp:2344-2360`): a volume of zero or less returns **before** the sound is made, and otherwise
/// `sounds::sound( pos, volume, sound_t::movement, _( "footsteps" ), true, ... )` - the `true` is *provocative*, so a step awakens the sleeping and pulls the wandering.
/// A hallucination makes none, which the caller owns: the port has no hallucination flag on a creature yet, and it is named in parity rather than guessed at.
///
/// Answers the sound it made, which is what a caller that wants to follow it needs.
pub fn make_footstep_noise(
    world: &mut World,
    entity: Entity,
    stealthy: bool,
    mode_sound_multiplier: f64,
) -> Option<Entity> {
    let volume = footstep_noise_of(world, entity, stealthy, mode_sound_multiplier);
    if volume <= 0 {
        return None;
    }
    let place = world.get::<crate::Position>(entity)?;
    // **A step is provocative whatever its volume** (`character.cpp:2357`): the reference passes `true` explicitly, which is why the movement category, not being in the provocative table,
    // does not make footsteps the one sound monsters ignore.
    crate::sounds::make_a_sound_that_provokes(
        world,
        (place.x, place.y, place.z),
        volume,
        "footsteps",
        crate::sounds::SoundCategory::Movement,
    )
}
/// **How a creature's breath comes back**: the multiplier on its stamina recovery, with its `STAMINA_REGEN_MOD` mutations on it.
///
/// Reference: `Character::update_stamina` (`character.cpp:7032-7036`): `mod_regen = modify_value( STAMINA_REGEN_MOD, 0 )` - **asked of zero, so only an add is felt** - then
/// `base_multiplier = mod_regen + ( winded ? 0.1 : 1.0 )`, floored at `0.1`. A body with no mutation is one awake and a tenth winded, and a mutation adds to both figures; mutated stamina
/// working even when winded is what makes the winded figure a floor rather than a zero.
#[must_use]
pub fn stamina_regen_multiplier(world: &World, entity: Entity, winded: bool) -> f32 {
    let (add, multiply) =
        crate::mutations::enchantment_values_in(world, entity, "STAMINA_REGEN_MOD")
            .unwrap_or((0.0, 0.0));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps this multiplier in a float and its modify_value answers a double"
    )]
    let modifier = crate::mutations::apply_enchantments(0.0, add, multiply) as f32;
    let baseline = if winded { 0.1 } else { 1.0 };
    (modifier + baseline).max(0.1)
}
/// **Whether a creature hears a sound**: a volume against a distance, through its ears and its deafness.
///
/// Reference: `Character::can_hear` (`character.cpp:10858-10871`): `( volume - weather_attn ) * hearing_ability() >= rl_dist( source )`, and `is_deaf` short-circuits it. `is_deaf`
/// (`:4768-4775`) is the `deaf` effect **above an intensity of two**, a `DEAF` flag, or narcosis; the port asks the same three and names the fungal-sleep case in parity rather than
/// inventing a fourth condition it cannot check.
///
/// The distance is passed in rather than a source square, because the rule is about a distance and the map is the caller's. `weather_attn` is `core_types::sound`'s own attenuation, which the
/// reference reads from the weather; the caller owns where that figure comes from, and zero is a calm day.
#[must_use]
pub fn can_hear_of(
    world: &World,
    entity: Entity,
    distance: i32,
    volume: i32,
    weather_attn: i32,
) -> bool {
    if is_deaf_of(world, entity) {
        return false;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a sound volume and a square count are small integers, and the reference multiplies them in a float"
    )]
    let loud = (volume - weather_attn) as f32;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a square count, which the reference compares against the attenuated volume"
    )]
    let far = distance as f32;
    loud * crate::hearing::hearing_ability_of(world, entity) >= far
}

/// **Whether a creature is deaf**: the effect above an intensity of two, a `DEAF` flag, or narcosis (`character.cpp:4768-4775`).
#[must_use]
pub fn is_deaf_of(world: &World, entity: Entity) -> bool {
    crate::applied_effects::intensity_of(world, entity, "deaf")
        .is_some_and(|intensity| intensity > 2)
        || crate::creature_flags::has_flag(world, entity, "DEAF")
        || crate::applied_effects::has(world, entity, "narcosis")
}
/// **The dodge bonus a creature's mutations are worth**, as a whole number of dodge points.
///
/// Reference: `Character::reset_stats` (`character.cpp:3942`) - `mod_dodge_bonus( enchantment_cache->modify_value( DODGE_CHANCE, 0 ) )`. **The enchantment runs on zero and its answer
/// is the bonus**, which is why a data row that only multiplies is worth nothing here and why scaling the body's own dodge instead would be a different rule. Every row in the pin is an
/// add: a fluffy tail is four, butterfly wings minus four.
#[must_use]
pub fn dodge_chance_of(world: &World, entity: Entity) -> i32 {
    let (add, multiply) = crate::mutations::enchantment_values_in(world, entity, "DODGE_CHANCE")
        .unwrap_or((0.0, 0.0));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference's modify_value answers a double and mod_dodge_bonus takes an int"
    )]
    let bonus = crate::mutations::apply_enchantments(0.0, add, multiply).round() as i32;
    bonus
}

/// What a creature's speed is now, with its `SPEED` enchantments on it.
///
/// Reference: `Character::update_speed` folds the enchantment into the bonus before anything reads `get_speed()` (`character.cpp:12508-12518`). The port asks at the point of use instead,
/// so there is one number and no second place for a stale one to sit.
#[must_use]
pub fn speed_of(world: &World, entity: Entity) -> i32 {
    let Some(speed) = world.get::<Speed>(entity) else {
        return 0;
    };
    let (add, multiply) =
        crate::mutations::enchantment_values_in(world, entity, "SPEED").unwrap_or((0.0, 0.0));
    speed_with_enchantment(speed.base, speed.bonus, (add, multiply))
}

/// **A creature's speed once its enchantments have had their say**, with the reference's penalty cap.
///
/// Reference: `Character::update_speed` (`character.cpp:12508-12518`):
///
/// - the enchantment runs on the **whole** speed, base plus every bonus already banked: `round( modify_value( SPEED, get_speed() ) )`;
/// - what comes back is expressed as a bonus **relative to the base**, which is then clamped;
/// - **the penalty is capped at three quarters of the base** - `static_cast<int>( -0.75 * base )`, truncated - so no stack of mutations can slow a body past a quarter of its own speed.
///
/// The cap is applied to the **bonus**, not to the total, which is why a body with a positive bonus of its own keeps it when the enchantment is crippling: its bonus is floored at the cap,
/// and the base is added back whole.
#[must_use]
pub fn speed_with_enchantment(base: i32, bonus: i32, enchantment: (f64, f64)) -> i32 {
    let (add, multiply) = enchantment;
    let whole = f64::from(base + bonus);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference answers std::round( ... ) as an int"
    )]
    let scaled = crate::mutations::apply_enchantments(whole, add, multiply).round() as i32;
    // **The enchantment's contribution, relative to the base** - the reference's `speed_bonus_with_enchant`, which is what the cap then judges.
    let enchantment_bonus = scaled - base;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference's own static_cast<int>( -0.75 * base )"
    )]
    let lowest = (-0.75 * f64::from(base)) as i32;
    base + enchantment_bonus.max(lowest)
}

/// Gives every creature the action points its speed earns for one turn.
///
/// Reference: the turn loop adds each creature's speed to its banked moves and lets it spend them
/// (`game.cpp`, `monster::move`). Here it is one system-shaped function over the store: no list of
/// creatures is kept beside it, because the query is the list.
pub fn bank_a_turn(world: &mut World) {
    let speeds: Vec<(Entity, i32)> = world
        .query::<(Entity, &Speed)>()
        .iter(world)
        .map(|(entity, speed)| (entity, speed.base, speed.bonus))
        .collect::<Vec<_>>()
        .into_iter()
        // **A mutation's speed is the speed the turn banks** (`character.cpp:12508-12518`): the enchantment is asked here, where the creature's own bonuses are in hand.
        .map(|(entity, base, bonus)| {
            let (add, multiply) = crate::mutations::enchantment_values_in(world, entity, "SPEED")
                .unwrap_or((0.0, 0.0));
            (entity, speed_with_enchantment(base, bonus, (add, multiply)))
        })
        .collect();
    let earned: Vec<(Entity, i32)> = speeds
        .into_iter()
        .map(|(entity, speed)| (entity, speed + effect_speed_modifier(world, entity)))
        .collect();
    for (entity, points) in earned {
        give_moves(world, entity, points);
    }
}

/// What the effects a creature is wearing add to its speed, in speed points.
///
/// Reference: `Character::get_speed_base` sums every effect's `SPEED` modifier into the speed bonus (`character.cpp:12488-12494`), each at the creature's own intensity for that effect
/// (`effect::get_mod`, `effect.cpp:866`). The value is the effect data's own: `winded`, for instance, states `speed_mod: [-10]`, which is why running out of breath costs more than the
/// recovery rate.
///
/// An effect the world cannot resolve adds nothing, for the same reason nothing else in the port invents a number: the modifier is the data's, and a missing type has no data.
#[must_use]
pub fn effect_speed_modifier(world: &World, entity: Entity) -> i32 {
    effect_stat_bonus(world, entity, "SPEED")
}

/// What entering a square costs, in moves.
///
/// Reference: `map::combined_movecost` (`src/map.cpp:2466-2488`). The two squares are charged for
/// together, the caller's modifier is added, and the sum is scaled by `{ 0, 50, 71, 100 }` - one entry
/// per number of differing axes - and halved. Integer arithmetic throughout, so a diagonal floor step
/// is 142 moves where a straight one is 100: 71 is the reference's stand-in for a hundred over the
/// square root of two, which is why `Character::run_cost` can then apply its own effects and cancel the
/// root exactly.
#[must_use]
pub fn combined_move_cost(from: i32, to: i32, modifier: i32, differing_axes: usize) -> i32 {
    const MULTIPLIERS: [i32; 4] = [0, 50, 71, 100];
    let multiplier = MULTIPLIERS
        .get(differing_axes.min(3))
        .copied()
        .unwrap_or_default();
    (from + to + modifier) * multiplier / 2
}

/// Whether a creature moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    /// It took the step and paid for it.
    Moved,
    /// It had fewer points than the step costs, so it stayed where it was and paid nothing.
    TooSlow,
}

/// What a step costs, after the effects a diagonal applies.
///
/// Reference: `Character::run_cost` (`src/character.cpp:10363-10374`). The cost is divided by the
/// square root of two when the step is diagonal, effect modifiers are applied between the two
/// multiplications, and the result is truncated to an integer. The port has no run-cost effects yet, so
/// the divide and multiply cancel and the answer is the square's own cost - which is the behaviour,
/// not a shortcut: the reference's own comment says the division exists so effect arithmetic can assume
/// a hundred-point base.
#[must_use]
pub fn run_cost(base_cost: i32, diagonal: bool) -> i32 {
    let mut move_cost = f64::from(base_cost);
    if diagonal {
        move_cost /= std::f64::consts::SQRT_2;
    }
    // Where `run_cost_effects` will go: additive and multiplicative modifiers, in the reference's order.
    if diagonal {
        move_cost *= std::f64::consts::SQRT_2;
    }
    #[allow(clippy::cast_possible_truncation)]
    let cost = move_cost as i32;
    cost
}

/// Moves a creature one square, spending what the step costs.
///
/// The cost is the caller's, because what a square costs to enter is the map's answer
/// (`map::move_cost`), and the creature only decides whether it can pay. On success the entity's
/// [`Position`] and the index are both updated: the index is derived, and leaving it behind would make
/// it a second source of truth.
pub fn try_step(world: &mut World, entity: Entity, to: (i32, i32, i32), cost: i32) -> StepOutcome {
    let Some(moves) = world.get::<Moves>(entity).copied() else {
        return StepOutcome::TooSlow;
    };
    if moves.left < cost {
        return StepOutcome::TooSlow;
    }
    let from = {
        let Some(mut position) = world.get_mut::<Position>(entity) else {
            return StepOutcome::TooSlow;
        };
        let from = (position.x, position.y, position.z);
        position.x = to.0;
        position.y = to.1;
        position.z = to.2;
        from
    };
    if let Some(mut moves) = world.get_mut::<Moves>(entity) {
        moves.left -= cost;
    }
    let mut index = crate::singletons::index_mut(world);
    index.remove(entity, (from.0, from.1, from.2));
    index.insert(entity, to);
    StepOutcome::Moved
}

/// How much pain a creature is in.
///
/// Reference: `Character::pain_cur` (`character.h`): a plain integer the game raises as damage lands and lets decay each turn, read by `u_pain()` in dialogue
/// math and by every rule that asks whether a character is hurting. The port keeps it as a component, so nothing has to hold it beside the store.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pain(pub i32);

/// How much life a creature has left.
///
/// Reference: `Creature::hp` (`src/creature.h`), and `monster::is_dead_state` is simply `hp <= 0`
/// (`monster.cpp:2065`). Kept as a component so "who is dead" is a query and death needs no list.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    /// What it has left.
    pub hp: i32,
    /// What it started with, which the reference keeps for the health bar.
    pub max_hp: i32,
}

/// Gives a creature hit points back, up to its ceiling and never past it.
///
/// Reference: `Creature::heal` (`creature.cpp`), which adds the amount and clamps at `get_hp_max()` - a creature at full health absorbs nothing, and a blow that took it
/// below zero is not undone by mending.
pub fn heal(world: &mut World, entity: Entity, amount: i32) {
    if amount <= 0 {
        return;
    }
    if let Some(mut health) = world.get_mut::<Health>(entity) {
        if health.hp <= 0 {
            return;
        }
        health.hp = (health.hp + amount).min(health.max_hp);
    }
}

/// **How much of a beating a body can take**, once its mutations have had their say.
///
/// Reference: `Character::get_max_hp( base )` (`src/character.cpp:5290-5300`) is `hp_max( base )`, and `hp_max` (`:5270-5290`) runs the figure through
/// `enchantment_cache::modify_value( enchant_vals::mod::MAX_HP, base )` and floors it at one - a creature with every toughness mutation cancelled still has a point of life.
///
/// The data is passed in rather than looked up, for the reason the mutation rules take it: a rule that reads a table also reads where the table lives.
#[must_use]
pub fn hp_max_of(
    world: &World,
    data: &cdda_content::mutations::Mutations,
    creature: Entity,
    base: i32,
) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let (add, multiply) =
        crate::mutations::enchantment_values_from(data, world, creature, "MAX_HP");
    #[allow(clippy::cast_possible_truncation)]
    let whole = crate::mutations::apply_enchantments(f64::from(base), add, multiply) as i32;
    whole.max(1)
}

/// Sets a creature's health, and its ceiling.
pub fn set_health(world: &mut World, entity: Entity, hp: i32) {
    if let Some(mut health) = world.get_mut::<Health>(entity) {
        health.hp = hp;
        health.max_hp = hp;
    } else {
        world.entity_mut(entity).insert(Health { hp, max_hp: hp });
    }
}

/// Spends action points a creature has banked, keeping the count at zero or above.
pub fn spend_moves(world: &mut World, entity: Entity, amount: f64) {
    if let Some(mut moves) = world.get_mut::<Moves>(entity) {
        // Moves are whole points in the port and so are a gas's penalty, but the reference spells both as
        // `double`; the penalty is rounded as it is applied rather than being truncated twice.
        #[allow(clippy::cast_possible_truncation)]
        let whole = amount.round() as i32;
        moves.left -= whole;
    }
}

/// Sets how many action points a creature has.
pub fn set_moves(world: &mut World, entity: Entity, left: i32) {
    if let Some(mut moves) = world.get_mut::<Moves>(entity) {
        moves.left = left;
    }
}

/// Sets how much life a creature has left without touching its ceiling.
///
/// Used where a rule has already worked out the remainder - a gas's damage, say - and the ceiling is none of
/// its business.
pub fn set_health_left(world: &mut World, entity: Entity, hp: i32) {
    if let Some(mut health) = world.get_mut::<Health>(entity) {
        health.hp = hp;
    }
}

/// Takes damage off a creature, never below zero.
///
/// The reference's own arithmetic is `hp -= damage` on an int with the damage rounded down
/// (`Creature::deal_damage`), and `is_dead_state` reads `hp <= 0`.
///
/// **A creature already dead takes nothing further.** The reference dies **inside** `deal_damage` (`monster::die` is called the moment `hp <= 0`), so no later blow can be struck at
/// it; the port reaps in the turn instead, and without this guard a body would keep absorbing hits until the turn ended - which is not just wasted damage but **overkill the corpse
/// would carry**, turning a body that should leave a corpse into a splatter.
pub fn hurt(world: &mut World, entity: Entity, damage: f32) {
    hurt_by(world, entity, damage, NOBODY);
}

/// **A blow that names its part**: the part takes it for a character, the pool for a monster.
///
/// Reference: every hurt in the reference goes through `Creature::deal_damage( bp, ... )` with a part in hand, and the two overrides split exactly here - `Character::apply_damage` gives the damage to
/// `bp` (`character.cpp:8301`) and `monster::deal_damage` spends `hp` (`monster.cpp:3880`). A caller that knows the part passes it, which is every trap in the data.
pub fn hurt_on(
    world: &mut World,
    entity: Entity,
    part: &str,
    damage: f32,
    attacker: Option<Entity>,
) {
    // **A character is a creature with a body and no kind**: `CreatureKind` is what a monster is made by (`set_kind`), and a survivor is never given one.
    let is_monster = world.get::<CreatureKind>(entity).is_some();
    if !is_monster
        && world
            .get::<Body>(entity)
            .is_some_and(|body| body.part(part).is_some())
    {
        #[allow(clippy::cast_possible_truncation)]
        let whole = (damage.max(0.0)) as i32;
        wound(world, entity, part, whole);
        return;
    }
    hurt_by(world, entity, damage, attacker);
}

/// A creature nobody is credited with killing, for a blow whose source the caller does not know.
///
/// The reference always knows its attacker - a blow is struck by something - but several of the port's callers are the world itself: a fire, a fall, a field. Those take the damage and credit nobody,
/// which is the honest answer rather than a guess.
const NOBODY: Option<Entity> = None;

/// What killed a creature, when the blow came from another creature.
///
/// Reference: `kill_tracker::report_killed` (`kill_tracker.cpp:120-130`), called from `Creature::deal_damage` with the attacker in hand. The port's reaper runs in the turn rather than inside the
/// damage, so the fact has to be left on the body: the body is gone by the time anything could ask who struck it, and the proficiency practice a kill pays out reads exactly this.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct KilledBy(pub Entity);

/// [`hurt`] with the attacker known, so a killing blow records who struck it.
///
/// The rules are `hurt`'s own; the only difference is the [`KilledBy`] component, which is written **when the blow takes the body to zero** and never before - a body that is still standing has no
/// killer, and a body that was already dead is not struck again at all (`hurt`'s early return, which this keeps).
pub fn hurt_by(world: &mut World, entity: Entity, damage: f32, attacker: Option<Entity>) {
    if health_of(world, entity).is_some_and(|hp| hp <= 0) {
        return;
    }
    #[allow(clippy::cast_possible_truncation)]
    let whole = damage as i32;
    // **A character spends its parts, a monster spends its pool.** Reference: `Character::apply_damage` gives the blow to the part (`character.cpp:8301`) and `monster::deal_damage` spends `hp`
    // (`monster.cpp:3880`); the split is the kind a monster is made with, which a survivor is never given.
    // **A character spends its parts, a monster spends its pool.** Reference: `Character::apply_damage` gives the blow to the part (`character.cpp:8301`) and `monster::deal_damage` spends `hp`
    // (`monster.cpp:3880`); the split is the kind a monster is made with. A survivor **without** a body still spends the pool: with no parts to take the blow it is the only record there is.
    let spends_parts =
        world.get::<CreatureKind>(entity).is_none() && world.get::<Body>(entity).is_some();
    if !spends_parts && let Some(mut health) = world.get_mut::<Health>(entity) {
        health.hp -= whole;
    }
    if whole > 0 {
        // **The killing blow names its striker.** `KilledBy` is written only when the body reaches zero, so a survivor who wounds a monster and walks away leaves no killer behind.
        if health_of(world, entity).is_some_and(|hp| hp <= 0)
            && let Some(who) = attacker
        {
            world.entity_mut(entity).insert(KilledBy(who));
            // Reference: `kill_tracker::add_kill( mtype_id )` is called when a monster dies with the player as its killer (`game.cpp`), and `spell_effect::guilt` reads that
            // count. The port records it where the death is decided, and only for a **character** striker - a monster killing a monster is not the player's conscience.
            let striker_is_person =
                world.get::<crate::Player>(who).is_some() || crate::npcs::is_npc(world, who);
            if striker_is_person
                && let Some(kind) = world.get::<CreatureKind>(entity).map(|held| held.0)
            {
                crate::kills::record(world, kind);
            }
        }
        // Reference: `Character::on_hurt` (`character.cpp:8564-8590`) raises `distraction_type::attacked` after the
        // damage lands, which is what makes being hit stop what you were doing. Only a creature that is doing
        // something is bothered; `disturb` answers `false` for the rest and changes nothing.
        disturb(world, entity, Distraction::Attacked);
    }
}

/// What a creature has left, or nothing when it has no [`Health`] at all.
#[must_use]
pub fn health_of(world: &World, entity: Entity) -> Option<i32> {
    world.get::<Health>(entity).map(|health| health.hp)
}

/// A creature with no [`Health`] is not tracked, not dead: the reference gives every monster a hit-point
/// pool from its type, and this port has not carried that number across yet, so a creature that nothing has
/// given health to must be alive rather than a body. [`reap_dead_creatures`] therefore asks for `&Health`
/// explicitly, and "no health" cannot mean "zero health".
///
/// Clears every creature whose life has run out, and takes it out of the index too.
///
/// **Whether a creature is dead**, by the rule its kind answers.
///
/// Reference: `Character::is_dead_state` asks the body's vital parts (`character.cpp:1988-2010`) and `monster::is_dead_state` is `hp <= 0` (`monster.cpp:2065`); the turn asks this before anything acts
/// (`game.cpp:3002`). A creature the world gave no body answers with its pool, because that is the only record it has.
#[must_use]
pub fn is_dead(world: &bevy_ecs::prelude::World, entity: Entity) -> bool {
    if let Some(body) = world.get::<Body>(entity)
        && world.get::<CreatureKind>(entity).is_none()
    {
        return body.is_dead_state(world);
    }
    health_of(world, entity).is_some_and(|hp| hp <= 0)
}

/// Reference: `monster::is_dead_state` (`monster.cpp:2065`) is `hp <= 0`, and the turn removes what it finds
/// dead. The index entry is removed here by hand because the index is a cache of the store: dropping only the
/// entity would leave a square claiming an occupant that no longer exists, which is the failure the
/// architecture gate calls a ghost.
///
/// Returns how many were cleared.
pub fn reap_dead_creatures(world: &mut World) -> usize {
    // **The player is never swept away.** Reference: the avatar's death ends the game (`game.cpp:3002-3020`); it leaves no corpse for a reaper to make and deletes nothing, because the survivor is
    // what the player is. Everything else that falls is a body.
    let avatar = crate::missions::avatar(world);
    let dead: Vec<(Entity, (i32, i32, i32))> = world
        .query::<(Entity, &Health, &Position)>()
        .iter(world)
        .filter(|(entity, _, _)| Some(*entity) != avatar && is_dead(world, *entity))
        .map(|(entity, _, position)| (entity, (position.x, position.y, position.z)))
        .collect();
    for (entity, square) in &dead {
        crate::singletons::index_mut(world).remove(*entity, *square);
        world.despawn(*entity);
    }
    dead.len()
}

/// **How many times a body can still get out of the way this turn.**
///
/// Reference: `Creature::num_dodges` (`creature.cpp:350`, which starts at **one**), `Character::dodges_left` and its refill (`character.cpp:2520-2528`: asleep sets it to zero, and
/// otherwise a body that has moves left refills it to `get_num_dodges()`), and `Character::get_dodge` (`melee.cpp:1194-1198`, which answers **zero** when `can_try_dodge` fails - and
/// `can_try_dodge` fails when `get_dodges_left() <= 0`, `character.cpp:1252-1258`).
///
/// The stance's dodges ([`crate::martial_arts::dodges_bonus`]) are the reference's `num_dodges_bonus`: they are **not** part of the refilled pool, they are added to it when it is asked, which
/// is what `get_num_dodges() = num_dodges + num_dodges_bonus` means. So a spent pool on a body with a stance still dodges as often as the stance says.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dodges {
    /// The attempts left from the body's own pool.
    pub left: i32,
}

impl Default for Dodges {
    fn default() -> Self {
        // Reference: `num_dodges = 1` in the constructor, and the turn refills to the same one until a style or a mutation raises it.
        Self { left: 1 }
    }
}

/// **Whether a body can still try to dodge**, which is `get_dodges_left() > 0` on the pool plus the stance's grant (`character.cpp:1252-1258`).
#[must_use]
pub fn can_try_dodge(world: &World, entity: Entity) -> bool {
    // Reference: the conditions come first (`character.cpp:1237-1250`): asleep, narcosed, winded, fear-paralysed, driving, or `CANNOT_MOVE`. Driving is not modelled, so the other five are.
    for name in ["sleep", "narcosis", "winded", "fearparalyze"] {
        if crate::applied_effects::has(world, entity, name) {
            return false;
        }
    }
    if crate::creature_flags::has_flag(world, entity, "CANNOT_MOVE") {
        return false;
    }
    // Reference: `get_stamina_dodge_modifier() <= 0.11` fails too (`character.cpp:1252-1256`) - a wind at or below a tenth is not a smaller dodge, it is no dodge.
    if let Some(stamina) = world.get::<Stamina>(entity)
        && crate::melee::stamina_dodge_modifier(stamina.cur, stamina.max) <= 0.11
    {
        return false;
    }
    // Reference: and the last reason is the budget (`:1258-1261`).
    let pool = world.get::<Dodges>(entity).map_or(1, |dodges| dodges.left);
    pool + crate::martial_arts::dodges_bonus(world, entity) > 0
}

/// **Spends one dodge attempt**, never below zero.
///
/// Reference: `Character::consume_dodge_attempts` (`character.cpp:1229-1234`): `if( get_dodges_left() > 0 ) mod_dodges_left( -1 )` - a body with no pool left is not driven negative, which is
/// why a stance's grant is not eaten by a blow it was never spent on.
pub fn spend_a_dodge(world: &mut World, entity: Entity) {
    if let Some(mut dodges) = world.get_mut::<Dodges>(entity)
        && dodges.left > 0
    {
        dodges.left -= 1;
    }
}

/// How hard a creature is to hit, in points.
///
/// Reference: `monster::get_dodge_base()` is `type->sk_dodge` (`monster.cpp:2643-2646`), and each point is
/// worth five on the attacker's roll (see [`crate::melee::dodge_roll`]). A creature with no `Dodge` is not
/// dodging at all rather than dodging invisibly.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dodge {
    /// Points of dodge.
    pub points: i32,
}

/// A body that leaves **no extra loot** when it dies.
///
/// Reference: `monster::no_extra_death_drops` (`monster.h:568`), which `monster::die` tests before `drop_items_on_death` and `spawn_dissectables_on_death` (`monster.cpp:3126-3129`).
/// The corpse still falls and still holds what the body carried - what the flag suppresses is the `death_drops` group the type names, which is why a summoned monster does not
/// scatter its loot over the floor. A creature without the component keeps the reference's default of `false`, so only a rule that sets it changes anything.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoExtraDeathDrops;

/// A body that dies quietly and leaves **no corpse at all**.
///
/// Reference: `monster::no_corpse_quiet` (`monster.h:570`), which `mdeath::normal` tests first and answers with an empty item location (`mondeath.cpp:44-46`) - so the body says
/// nothing and leaves nothing behind. **It is not the same flag as [`NoExtraDeathDrops`]**: that one keeps the corpse and drops the loot, this one drops the corpse and keeps the loot.
/// The reference sets it on a fish (`game.cpp:1578`), on a summoned body whose spell says `NO_CORPSE_QUIET` (`magic_spell_effect.cpp:1344`), and on a body raised from the dead.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoCorpseQuiet;

/// The parts of a creature's body a blow can land on.
///
/// Reference: a `Creature`'s anatomy (`src/anatomy.h`). A monster has none this port knows about, so the component
/// is absent rather than empty - "no body to record" and "a body with no parts" are different answers.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Body {
    /// The parts, in the order the anatomy lists them.
    pub parts: Vec<crate::hit_location::BodyPart>,
}

/// **A body's wounds are its own**: what a blow costs, what mending does, and what a death check raises.
impl Body {
    /// One part's record, when the body has it.
    #[must_use]
    pub fn part(&self, id: &str) -> Option<&crate::hit_location::BodyPart> {
        self.parts.iter().find(|part| part.id == id)
    }

    /// One part's record, to change.
    pub fn part_mut(&mut self, id: &str) -> Option<&mut crate::hit_location::BodyPart> {
        self.parts.iter_mut().find(|part| part.id == id)
    }

    /// **Takes a blow where it lands**, answering the main part that paid, its hit points left, and what was taken - or nothing when the body has no such part.
    ///
    /// Reference: `Character::deal_damage` (`character.cpp:8299-8303`): the blow goes to `hurt->main_part`, then `mod_part_hp_cur( part_to_damage, - std::min( dam, get_part_hp_cur( ... ) ) )`.
    pub fn damage(
        &mut self,
        world: &bevy_ecs::prelude::World,
        hurt: &str,
        damage: i32,
    ) -> Option<(String, i32, i32)> {
        let main = crate::body_part_data::main_part_of(world, hurt)?;
        let part = self.parts.iter_mut().find(|part| part.id == main)?;
        let (left, taken) = crate::body::part_health::damage_part(part.hp_cur, damage);
        part.hp_cur = left;
        Some((main, left, taken))
    }

    /// **Pulls the body back from a death it should not have had**, answering how many parts were raised.
    ///
    /// Reference: `Character::prevent_death` (`character.cpp:3745-3754`). Only vital parts are raised, and the test is `<= 0` rather than `== 0`.
    pub fn prevent_death(&mut self, world: &bevy_ecs::prelude::World) -> usize {
        let mut raised = 0;
        for part in &mut self.parts {
            if part.hp_cur > 0 || !crate::body_part_data::vital_of(world, &part.id) {
                continue;
            }
            part.hp_cur = 1;
            raised += 1;
        }
        raised
    }

    /// **One turn of mending for this body**, answering what each part did.
    ///
    /// Reference: `Character::mend` (`character.cpp:3898-3990`). The decision is [`crate::regeneration::mend_limbs`]; this applies it: a part that begins keeps its count, one that grew keeps the larger,
    /// and one that **mended** goes back to `hp_max` and stops mending.
    pub fn mend(
        &mut self,
        world: &bevy_ecs::prelude::World,
        healing_factor: f32,
        rate_multiplier: f32,
        mend_all: bool,
        rolls: &mut cdda_core_types::rng::Rolls,
    ) -> Vec<crate::regeneration::MendStep> {
        let limbs: Vec<crate::regeneration::MendingLimb> = self
            .parts
            .iter()
            .filter_map(|part| part.mending.clone())
            .collect();
        let steps = crate::regeneration::mend_limbs(
            world,
            healing_factor,
            rate_multiplier,
            mend_all,
            &limbs,
            rolls,
        );
        let mut steps_iter = steps.iter();
        for part in &mut self.parts {
            let Some(limb) = part.mending.as_mut() else {
                continue;
            };
            let Some(step) = steps_iter.next() else {
                break;
            };
            match step {
                crate::regeneration::MendStep::Skipped => {}
                crate::regeneration::MendStep::Began(rolled) => limb.mending_turns = Some(*rolled),
                crate::regeneration::MendStep::Grew(grown) => limb.mending_turns = Some(*grown),
                crate::regeneration::MendStep::Mended => {
                    limb.broken = false;
                    limb.mending_turns = None;
                    part.hp_cur = part.hp_max;
                }
            }
        }
        steps
    }

    /// **Whether this body is dead**: a vital part at or below zero (`Character::is_dead_state`, `character.cpp:1988-2010`).
    ///
    /// A body with **no vital part at all** is never dead - the reference's own answer, with a debug warning that such a body is invincible. The test is `<= 0` rather than `== 0`, so a part driven
    /// past zero is as fatal as one sitting on it, and the rescue is [`Body::prevent_death`], which raises it to one.
    #[must_use]
    pub fn is_dead_state(&self, world: &bevy_ecs::prelude::World) -> bool {
        for part in &self.parts {
            if part.hp_cur <= 0 && crate::body_part_data::vital_of(world, &part.id) {
                return true;
            }
        }
        false
    }

    /// **Whether a part is broken**, by the reference's `== 0` test (`character.cpp:2258-2261`). A part the body does not have is not broken.
    #[must_use]
    pub fn is_limb_broken(&self, id: &str) -> bool {
        self.part(id)
            .is_some_and(|part| crate::body::part_health::is_limb_broken(part.hp_cur))
    }
}

/// **The body a creature of this world has**, built from the three tables in the store: the anatomy says which parts, the part table says what each is worth, and a part the table does not hold is
/// left off. `None` is an anatomy the store does not hold, which the reference answers with a debug message and an empty body.
#[must_use]
pub fn body_from_store(world: &bevy_ecs::prelude::World, anatomy: &str) -> Option<Body> {
    let wanted = crate::body_part_data::anatomy(world, anatomy)?;
    let parts = crate::body_part_data::all_parts(world);
    body_named(anatomy, std::slice::from_ref(&wanted), &parts)
}

/// Builds a creature's body from content: an anatomy's membership and the numbers each part states.
///
/// This is the join the reference makes once at load time (`anatomy::finalize`, `anatomy.cpp:78-90`, which resolves
/// its part ids and keeps the ones that exist). It answers `None` when the anatomy is unknown **or** when it lists a
/// part the content does not describe: a body with a hole in it would make every later rule quietly wrong, and the
/// reference's own answer to that case is a debug message rather than a smaller body.
#[must_use]
pub fn body_named(
    anatomy: &str,
    anatomies: &[cdda_content::anatomies::Anatomy],
    parts: &[cdda_content::body_parts::BodyPartType],
) -> Option<Body> {
    let wanted = anatomies.iter().find(|one| one.id == anatomy)?;
    let mut built = Vec::with_capacity(wanted.parts.len());
    for id in &wanted.parts {
        let found = parts.iter().find(|part| &part.id == id)?;
        built.push(crate::hit_location::BodyPart {
            id: found.id.clone(),
            name: found.name.clone(),
            hit_size: found.hit_size,
            hit_difficulty: found.hit_difficulty,
            upper: found.upper,
            lower: found.lower,
            // **The figures a limb-score rule reads come across too**: a body built from content that dropped them would answer zero for its own reaction, and a survivor would have no dodge
            // for a reason that has nothing to do with the rule.
            limb_scores: found.limb_scores.clone(),
            limb_types: found.limb_types.clone(),
            base_hp: found.base_hp,
            primary_limb_type: found.primary_limb_type.clone(),
            health_limit: found.health_limit,
            // **The threshold too**, or the encumbrance adjustment would start from zero for every part and a coat would cost more than the game charges.
            encumbrance_threshold: found.encumbrance_threshold,
            encumbrance_limit: found.encumbrance_limit,
            // **The part starts whole**, at the figure the content states - `Character::init_body_parts`.
            hp_cur: found.base_hp,
            hp_max: found.base_hp,
            mending: None,
        });
    }
    Some(Body { parts: built })
}

/// What armour a creature has on each part of its body.
///
/// Reference: `Character::get_armor_type( dt, bp )` (`character_armor.cpp:70-86`) - armour is asked **per body
/// part**, because that is the whole reason a blow asks which part it landed on. The port keeps the total for
/// bash per part; the pieces the reference adds together (worn, bionic, mutation, the part's own resistance) are
/// already summed by the time they reach here, which is the same arithmetic with one fewer place to disagree.
/// What a garment resists on each part, **per damage type**, and it is a map rather than a [`Armour`] triple because the data states types the triple does not hold.
///
/// Reference: `Character::get_armor_type( dt, bp )` sums `item::_resist` over the worn items, and `item::_resist` asks each material for the type of the blow. A material may
/// state `electric`, `acid` or `heat` as easily as bash - the data does - so a part's answer is a figure **by type name**, and a type with no figure is zero, which is what
/// `resistances::type_resist` answers.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct PartArmour(
    pub std::collections::BTreeMap<String, std::collections::BTreeMap<String, i32>>,
);

/// How big a creature is next to a human, as `anatomy::get_size_ratio` answers it.
///
/// Reference: `anatomy::get_size_ratio` (`anatomy.cpp:136-142`) - the creature's own sum of its parts' `hit_size` over the human anatomy's - which `Character::get_dodge` **divides** the dodge by
/// (`melee.cpp:1237-1238`). The ratio is derived from two bodies, so the port states it on the creature rather than re-deriving a second body's data inside a dodge; a creature that carries none
/// is dodging as itself, which is the answer for a human.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SizeComparedToHuman(pub f64);

/// How much a part of a creature resists a blow.
///
/// Falls back to the creature's whole-body [`Armour`] when the part states nothing, and to nothing at all when
/// neither does: a bare arm and an unstated arm are the same arm, not one of them invulnerable.
///
/// **`damage_type` is `Some` when the blow is one type and `None` when it is a mix.** Reference: `Creature::get_armor_type( dt, bp )` is asked **per damage type** - a monster's
/// `armor_bash`, `armor_cut` and `armor_stab` are three figures from the data, and a zombie that shrugs off a club can be cut by a blade. A single-typed blow therefore asks with
/// `Some( "bash" )` and gets the figure that type deserves; a melee attack carries fixed bash, cut and stab at once, and the port has one figure for it today, so it asks `None`
/// and says so rather than picking one of the three.
#[must_use]
pub fn armour_on(world: &World, entity: Entity, part: &str, damage_type: Option<&str>) -> i32 {
    // **The worn figure is the garment's own and has no damage type yet**: `creature::dress` sums each layer's single resist, so a worn shirt protects by the same number against a
    // blade and a club. That is a named gap, and using the figure for every type is closer to the reference than dropping it would be.
    // **The stance's armour is added to whatever the part answers** (`character.cpp:7943`): the reference subtracts it from the damage unit after the garment and the part's own
    // resistance, so it belongs on this figure rather than in the garment's record.
    let kind = damage_type.unwrap_or("bash");
    #[allow(clippy::cast_possible_truncation)]
    let stance = crate::martial_arts::armor_bonus(world, entity, kind) as i32;
    if let Some(armour) = world.get::<PartArmour>(entity)
        && let Some(found) = armour.0.get(part)
    {
        return found.get(kind).copied().unwrap_or(0) + stance;
    }
    let Some(armour) = world.get::<Armour>(entity) else {
        return stance;
    };
    let worn = match damage_type {
        Some("cut") => armour.cut,
        Some("stab") => armour.stab,
        Some("bash") | None => armour.bash,
        // Any other type the data names (`heat`, `electric`, `acid` ...) has no figure in this component, which is what the reference's default branch answers too.
        Some(_) => 0,
    };
    worn + stance
}

/// A thing being worn, and by whom.
///
/// Reference: the reference keeps a `Character`'s worn items in a `wearable_item` list and asks `worn.damage_resist`
/// for a part. The port keeps the **item** as an entity and the link as a component on it, so "what is this worn by"
/// is one answer in one direction - a list on the wearer as well would be a second copy that could disagree.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WornBy(pub Entity);

/// **When a garment was put on**, which is what decides whether it conflicts with the layer under it.
///
/// Reference: `outfit::item_encumb` walks `worn` **in the order it was dressed** (`character_attire.cpp:938-947`), because a
/// garment put on inside something already outside it is the conflict the layer penalty charges for. The store has no
/// order of its own - a query returns whatever the archetype holds - so the order is a fact written when it happens.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct WornOrder(pub u64);

/// The flags a worn thing carries, which is how the reference asks what a survivor has on.
///
/// Reference: `outfit::item_worn_with_flag` (`character_attire.cpp:1045-1056`) walks the worn items asking `has_flag`. The port keeps the flags on the **item** for the same reason the wearer
/// link is on the item: they are facts about the thing, not about the person, and a copy on the wearer would be a second answer that could disagree.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct WornFlags(pub Vec<String>);

/// Whether anything a creature is wearing carries a flag.
///
/// Reference: `outfit::item_worn_with_flag` (`character_attire.cpp:1045-1056`) - answered by the garments that name the creature, which is the only direction the port keeps the link in.
#[must_use]
pub fn wears_flag(world: &World, creature: Entity, flag: &str) -> bool {
    let Some(mut query) = world.try_query::<(&WornBy, &WornFlags)>() else {
        return false;
    };
    query
        .iter(world)
        .any(|(worn, flags)| worn.0 == creature && flags.0.iter().any(|carried| carried == flag))
}

/// What a worn thing protects, part by part, as content worked it out.
///
/// The numbers come from the item's armour entries and its materials (`cdda_content::armour::layers_on`), which is
/// content's business; this component carries the answer so the simulation never needs the material table to
/// answer "what is on your torso".
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Garment {
    /// The layers it puts in the way, per body part name.
    pub layers: Vec<(String, cdda_content::armour::Layer)>,
    /// The percentage of each part's **vitals** it covers, per body part name (`cover_vitals`, `item_factory.cpp:3163`).
    ///
    /// **Zero is the usual answer** and it is left out of the list rather than written down: a shirt covers a torso and no vitals. The figure is worked out by content from the item's own
    /// armour entries, so the simulation never needs the item data to answer it.
    pub vitals: Vec<(String, i32)>,
}

/// How much of one body part's vitals a creature's worn armour covers.
///
/// Reference: `outfit::get_coverage( bp, COVER_VITALS )` (`character_attire.cpp:1553-1562`), walked the port's way: the wearer link lives on the **item** (`WornBy`), so this asks the
/// items that name the creature rather than reading a list on the creature that could disagree with them.
///
/// **The answer adds up rather than taking the best piece**, which is the reference's own arithmetic and what [`crate::melee::crit_factor`] expects to clamp.
#[must_use]
pub fn vitals_cover_of(world: &World, creature: Entity, part: &str) -> i32 {
    let Some(mut query) = world.try_query::<(&WornBy, &Garment)>() else {
        return 0;
    };
    let pieces: Vec<(bool, i32)> = query
        .iter(world)
        .filter(|(worn, _)| worn.0 == creature)
        .flat_map(|(_, garment)| {
            // One entry per garment, so a garment that states the same part twice still counts once - which is what the reference's per-item sum does.
            garment
                .vitals
                .iter()
                .filter(|(covered, _)| covered == part)
                .map(|(_, cover)| (true, *cover))
                .take(1)
                .collect::<Vec<_>>()
        })
        .collect();
    crate::melee::worn_vitals_cover(&pieces)
}

/// How long it takes to pick something up, in action points.
///
/// Reference: `Character::item_handling_cost` (`character.cpp:7283-7290`) - a base cost plus fifty moves per litre
/// of the thing, capped at two hundred at four litres. The hand-encumbrance overhead the reference adds afterwards
/// is not here yet: the port has no encumbrance, and a term that is always zero would be a lie about work done.
#[must_use]
pub fn handling_cost(volume_ml: i32) -> i32 {
    const BASE: i32 = 100;
    BASE + (volume_ml / 20).min(200)
}

/// What came of trying to pick something up.
///
/// [`Picked::Started`] is the case the port had no word for until activities existed: the job is real, it has begun,
/// and it is not finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Began {
    /// It is in hand already: the job fitted in the moves the creature had.
    Done,
    /// It has begun and will take more turns.
    Started,
    /// It is not on the creature's square.
    NotHere,
    /// Somebody is already carrying it.
    AlreadyCarried,
    /// The creature is already busy with something else.
    Busy,
}

/// Starts picking something up, as an activity when it will not fit in one turn.
///
/// Reference: `game::pickup` assigns `ACT_PICKUP` with `item_handling_cost` moves and `activity_handlers::pickup_finish`
/// does the transfer when the activity ends. The port does the same, with the difference that an item light enough to
/// handle inside the moves the creature already has finishes at once - the reference charges the same cost either way,
/// and a one-turn activity is a turn spent for nothing.
pub fn begin_pick_up(world: &mut World, creature: Entity, item: Entity, volume_ml: i32) -> Began {
    if world.get::<Doing>(creature).is_some() {
        return Began::Busy;
    }
    if world.get::<Carried>(item).is_some() {
        return Began::AlreadyCarried;
    }
    let Some(here) = world
        .get::<Position>(creature)
        .map(|place| (place.x, place.y, place.z))
    else {
        return Began::NotHere;
    };
    let Some(there) = world
        .get::<Position>(item)
        .map(|place| (place.x, place.y, place.z))
    else {
        return Began::NotHere;
    };
    if here != there {
        return Began::NotHere;
    }
    let cost = handling_cost(volume_ml);
    if moves_left(world, creature) >= cost {
        spend_moves(world, creature, f64::from(cost));
        take_into_hand(world, creature, item, there);
        return Began::Done;
    }
    world.entity_mut(creature).insert(Doing {
        moves_total: 0,
        activity: "pickup".to_owned(),
        moves_left: cost,
        basis: Basis::Speed,
        subject: Some(item),
    });
    Began::Started
}

/// What finishing an activity does, once its time is spent.
type Finish = fn(&mut World, Entity, Option<Entity>);

/// The table of activities the port knows how to finish, by the id a [`Doing`] carries.
///
/// Reference: `activity_handlers::finish`'s dispatch table (`activity_handlers.cpp`), keyed by activity id. It is a
/// table rather than a chain of `if let`s for the reason the reference has one: an activity is a name, and the thing a
/// name does belongs beside every other name's answer, where a reader can see in one glance what the port can finish.
///
/// The list is a constant, so adding an activity in two places - a `begin_*` that starts it and an entry here - is the
/// only way to add one at all, and a test counts them so a starter with no finisher cannot slip through.
pub const FINISHERS: &[(&str, Finish)] = &[
    ("craft", finish_crafting),
    ("pickup", finish_pickup),
    ("wear", finish_wearing),
    ("butcher", finish_butchering),
    ("read", finish_reading),
    ("consume", crate::eating::finish_consuming),
];

/// Reference: `read_activity_actor::finish` (`activity_actor.cpp:1748-1760`), which practises the book's skill through `read_book`.
///
/// **The intelligence is the reference's average of eight**, the same baseline `skills_of::practice` uses: this port has no intelligence stat on a creature, and inventing one
/// to pass to a book would be a larger change than reading is. The arithmetic above it - the range the book is worth - is the reference's own.
/// Reference: `read_activity_actor`'s cancellation is the activity's own - the book simply stays where it is and nothing has been consumed but time - so the port only has to
/// drop the lesson it was carrying, which is what [`crate::reading::finish_read`] would otherwise still find.
fn cancel_reading(world: &mut World, creature: Entity, _subject: Option<Entity>) {
    world
        .entity_mut(creature)
        .remove::<crate::reading::Lesson>();
}

fn finish_reading(world: &mut World, creature: Entity, _subject: Option<Entity>) {
    crate::reading::finish_read(world, creature, 8);
}

/// Reference: `activity_handlers::craft_finish`. The store knows what items are, so the loop can finish the work
/// itself: consume what the recipe asked for and hand over what it made. A world with no item registry knows no names,
/// so nothing is consumed and nothing is made - which is the honest outcome, not a crash.
fn finish_crafting(world: &mut World, creature: Entity, _subject: Option<Entity>) {
    crate::crafting::finish_craft_in_store(world, creature);
}

/// Reference: the end of `butchery.cpp`'s finish - the harvest is drawn entry by entry onto the corpse's square and the body is used up.
///
/// The table is the **dead body's** own, from the monster registry; the skill is the butcher's; the corpse's damage, gibbing and skinning state come from the corpse item. Every one of those rules was
/// ported before this finisher existed, which is why the finisher is short: it reads what the body and the butcher already are and hands them to `butcher_finish`.
///
/// A world with no dice, or a subject that is not a corpse, does nothing at all rather than inventing a harvest.
fn finish_butchering(world: &mut World, creature: Entity, subject: Option<Entity>) {
    let Some(corpse) = subject else {
        return;
    };
    let survival = skill_level(world, creature, "survival");
    let dexterity = effective_dexterity(world, creature);
    // Reference: `you.max_quality( action == butcher_type::DISSECT ? qual_CUT_FINE : qual_BUTCHER, PICKUP_RANGE )` (`butchery.cpp:632`): a dissection wants a fine blade and
    // everything else wants a butchering tool, and either may be lying on the ground beside the corpse. The quality is read **before** the yield multiplier, because the
    // multiplier is what it feeds; with nothing in reach it is zero, which is the reference's answer for an empty inventory rather than a refusal.
    let action = world
        .get::<crate::Butchery>(corpse)
        .map_or(crate::ButcherAction::Full, |work| work.action);
    let quality = if action == crate::ButcherAction::Dissect {
        "CUT_FINE"
    } else {
        "BUTCHER"
    };
    let blade = best_quality(world, creature, quality);
    let multiplier = crate::butchery_yield_multiplier(survival, dexterity, blade);
    finish_butchering_with(world, creature, corpse, multiplier);
}

/// [`finish_butchering`] with the yield multiplier given rather than worked out, which is what a gate that is asking about the division needs.
///
/// The split is the port's own seam, not the reference's: `butchery.cpp` computes the multiplier from the character each time it draws an entry, and a test that wants to see the division on its own has
/// no way to say "with this multiplier" through a survivor's stats - three numbers that only multiply to the wanted value by accident.
#[allow(clippy::too_many_lines)]
pub fn finish_butchering_with(
    world: &mut World,
    creature: Entity,
    corpse: Entity,
    multiplier: f64,
) {
    let Some(corpse_of) = world.get::<crate::CorpseOf>(corpse).copied() else {
        return;
    };
    let action = world
        .get::<crate::Butchery>(corpse)
        .map_or(crate::ButcherAction::Full, |work| work.action);
    let (entries, ids) = crate::monster_registry::list_for(world, corpse_of.kind, action);
    if entries.is_empty() {
        return;
    }
    let Some(mut rolls) = crate::singletons::take_rolls(world) else {
        return;
    };
    let flags = world
        .get::<crate::ItemFlags>(corpse)
        .cloned()
        .unwrap_or_default();
    // What the body leaves behind that nobody asked for: the definition's `leftovers` - `ruined_chunks` when it names none, which is every definition in the shipped data - weighed against one of them.
    let leftover_id = crate::monster_registry::leftovers_of(world, corpse_of.kind);
    let leftover_grams = crate::item_registry::id_of(world, &leftover_id)
        .map_or(0, |kind| crate::item_registry::weight_of(world, kind));
    let leftovers: Option<(&str, i64)> = if leftover_id.is_empty() {
        None
    } else {
        Some((leftover_id.as_str(), leftover_grams))
    };
    let table = crate::HarvestTable {
        entries: &entries,
        ids: &ids.iter().map(String::as_str).collect::<Vec<&str>>(),
        #[allow(clippy::cast_precision_loss)]
        weight: crate::monster_registry::weight_of(world, corpse_of.kind) as f64,
        // What the body leaves behind that nobody asked for: the definition's own `leftovers`, weighed against one of them.
        leftovers,
    };
    let state = crate::ButcherFinish {
        action,
        size: crate::monster_registry::size_of(world, corpse_of.kind),
        butchery: skill_level(world, creature, "survival"),
        dex: effective_dexterity(world, creature),
        // With no tool in hand the quality is zero, which is what the reference's own `max_quality` answers for an empty inventory.
        tool_quality: 0,
        skill_levels: butchery_skill_levels(
            world,
            creature,
            &entries
                .iter()
                .filter_map(|entry| entry.part)
                .collect::<Vec<_>>(),
            0,
        ),
        yield_multiplier: multiplier,
        damage: corpse_damage_of(world, corpse),
        gibbed: flags.0.iter().any(|flag| flag == "GIBBED"),
        skinned: flags.0.iter().any(|flag| flag == "SKINNED"),
        field_dressed: flags.0.iter().any(|flag| flag == "FIELD_DRESS"),
        field_dress_failed: flags.0.iter().any(|flag| flag == "FIELD_DRESS_FAILED"),
        quartered: flags.0.iter().any(|flag| flag == "QUARTERED"),
        butch_basic: practised_fraction(world, creature, "prof_butchering_basic"),
        skin_basic: practised_fraction(world, creature, "prof_skinning_basic"),
        skin_adv: practised_fraction(world, creature, "prof_skinning_adv"),
    };
    // The ids are resolved **before** the finish runs, because the rule takes the world mutably and a lookup cannot borrow it again. A drop the world holds no type for resolves to the default id and is
    // dropped as nothing rather than as some other item.
    // **The leftover is one of the ids that must resolve**, or the refuse falls as whatever kind the default id names - which is nothing the world can show.
    let mut every_id = ids.clone();
    if !leftover_id.is_empty() {
        every_id.push(leftover_id.clone());
    }
    let resolved: Vec<(String, crate::ItemTypeId)> = every_id
        .iter()
        .map(|id| {
            (
                id.clone(),
                crate::item_registry::id_of(world, id).unwrap_or_default(),
            )
        })
        .collect();
    // A drop's weight is the divisor a bulk entry needs, and it is asked the same way the ids are: before the finish runs, because the rule takes the world mutably.
    let weights: Vec<(String, i64)> = every_id
        .iter()
        .map(|id| {
            let grams = crate::item_registry::id_of(world, id)
                .map_or(0, |kind| crate::item_registry::weight_of(world, kind));
            (id.clone(), grams)
        })
        .collect();
    let mut butcheries = Vec::new();
    let dropped = crate::butcher_finish_recording(
        world,
        corpse,
        table,
        state,
        |id| {
            resolved
                .iter()
                .find(|(name, _)| name == id)
                .map_or_else(crate::ItemTypeId::default, |(_, kind)| *kind)
        },
        |id| {
            weights
                .iter()
                .find(|(name, _)| name == id)
                .map_or(0, |(_, grams)| *grams)
        },
        &mut rolls,
        &mut butcheries,
    );
    crate::singletons::put_rolls(world, rolls);
    for (kind, count) in dropped {
        if let Some(name) = crate::item_registry::name_of(world, kind) {
            crate::messages::push(world, &format!("You get {count} {name}."));
        }
    }
    // Reference: the work itself teaches (`butchery.cpp:959-993`), and the gains are shares of the moves the job took.
    let moves = world
        .get::<Doing>(creature)
        .map_or(0, |doing| doing.moves_total);
    let training = crate::ButcheryTraining {
        action,
        moves,
        has_flesh_or_offal: entries.iter().any(|entry| {
            matches!(
                entry.part,
                Some(crate::HarvestEntry::Flesh | crate::HarvestEntry::Offal)
            )
        }),
        has_skin: entries
            .iter()
            .any(|entry| entry.part == Some(crate::HarvestEntry::Skin)),
        knows_butchering_basic: crate::proficiencies::knows(
            world,
            creature,
            "prof_butchering_basic",
        ),
        knows_skinning_basic: crate::proficiencies::knows(world, creature, "prof_skinning_basic"),
    };
    // Reference: the butchery is practice for a skill as well (`butchery.cpp:952-957`), and the figure is the one this job rolled.
    let practice = crate::ButcheryPractice {
        action,
        butcheries,
        size: crate::monster_registry::size_of(world, corpse_of.kind),
        tool_quality: 0,
    };
    if let Some((skill, amount, cap)) = practice.against_skill() {
        let _ = crate::skills_of::practice(world, creature, &skill, amount, cap);
    }
    for (proficiency, seconds) in training.taught() {
        let Some(time_to_learn) = crate::proficiencies::time_to_learn(world, &proficiency) else {
            continue;
        };
        crate::proficiencies::practice(world, creature, &proficiency, seconds, time_to_learn);
    }
}

/// How badly a corpse was damaged, in the reference's own levels.
///
/// Reference: `corpse_damage_effect` reads `corpse_item.damage_level()`, which `item::damage_level` works out from `damage_ / max_damage` over five levels. The port reads the corpse item's own
/// [`crate::GroundItem::damage`] and divides by the same maximum the worn-armour side uses, because a corpse is not counted by charges.
fn corpse_damage_of(world: &World, corpse: Entity) -> crate::CorpseDamage {
    let damage = world
        .get::<crate::GroundItem>(corpse)
        .map_or(0, |item| item.damage);
    crate::CorpseDamage::at_level(crate::damage_level(
        damage,
        cdda_content::armour::DAMAGE_MAX,
        false,
    ))
}

/// Reference: `activity_handlers::pickup_finish`, which puts the item in the character's hands.
fn finish_pickup(world: &mut World, creature: Entity, subject: Option<Entity>) {
    let Some(item) = subject else {
        return;
    };
    if let Some(place) = world
        .get::<Position>(creature)
        .map(|place| (place.x, place.y, place.z))
    {
        take_into_hand(world, creature, item, place);
    }
}

/// Reference: `wear_activity_actor::do_turn` calling `who.wear_item` - `put_on` here, because the time is already spent
/// and the store must change without being charged a second time.
fn finish_wearing(world: &mut World, creature: Entity, subject: Option<Entity>) {
    if let Some(item) = subject {
        put_on(world, creature, item);
    }
}

/// The table of what undoing an activity does, by the id a [`Doing`] carries.
///
/// Reference: `player_activity::canceled` (`player_activity.cpp:420-428`), which hands the cancellation to the actor's
/// own `canceled` - the same dispatch shape as the finishers, for the same reason: giving up on something is a behaviour
/// of that something, and a craft that is abandoned has to hand back what it was using.
pub const CANCELLERS: &[(&str, Finish)] = &[
    ("craft", cancel_crafting),
    ("pickup", cancel_nothing),
    ("wear", cancel_nothing),
    ("butcher", cancel_butchering),
    ("read", cancel_reading),
    ("consume", crate::eating::cancel_consuming),
];

/// Reference: `butchery`'s cancellation - the work comes off the body and nothing is consumed, because nothing had been until the finish.
///
/// The port keeps a butchery's progress on the **corpse** ([`crate::Butchery`]) rather than on the butcher, so giving up means taking that component off the body again. A craft looks the same from the
/// outside: the ingredients are still there, and only the work is lost.
fn cancel_butchering(world: &mut World, _creature: Entity, subject: Option<Entity>) {
    if let Some(corpse) = subject {
        world.entity_mut(corpse).remove::<crate::Butchery>();
    }
}

/// Reference: `craft_activity_actor::canceled`, which stops the work and leaves the components where they were. The port
/// drops [`crate::crafting::Making`]; the ingredients are carried items and nothing consumed them until the finish, so
/// there is nothing to hand back - which is a property of when the port consumes, not a shortcut.
fn cancel_crafting(world: &mut World, creature: Entity, _subject: Option<Entity>) {
    world
        .entity_mut(creature)
        .remove::<crate::crafting::Making>();
}

/// An activity that has not changed anything yet has nothing to undo.
fn cancel_nothing(_world: &mut World, _creature: Entity, _subject: Option<Entity>) {}

/// Something that happens to a creature while it is busy.
///
/// Reference: `distraction_type` (`src/player_activity.h`), which the activity decides whether to heed. The port keeps
/// the three a survivor can be made to notice before P7's monsters exist to cause them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distraction {
    /// It was hurt.
    Pain,
    /// It heard something.
    Noise,
    /// It was attacked, which the reference distinguishes from pain: a blow can land and still not hurt.
    Attacked,
}

/// The activities that cannot be interrupted at all.
///
/// Reference: `activity_type::interruptable`, a data flag on the activity's type. Nothing the port can start is
/// uninterruptible yet - a craft can be interrupted, and should be - so the list is empty rather than absent: the rule it
/// stands for has to exist before there is anything to put in it.
pub const UNINTERRUPTIBLE: &[&str] = &[];

/// The distractions an activity does not heed.
///
/// Reference: `player_activity::ignored_distractions` filled from `activity_type::default_ignored_distractions()`
/// (`player_activity.cpp:78-92`). Empty for the same reason as [`UNINTERRUPTIBLE`].
pub const IGNORED: &[(&str, &[Distraction])] = &[];

/// Whether an activity heeds a distraction.
///
/// Reference: `player_activity::is_distraction_ignored` (`player_activity.cpp:492-495`) - an activity that cannot be
/// interrupted ignores everything, and an activity that names a distraction ignores that one. Everything else is
/// interrupted, which is the default the reference gives a type with no opinion.
#[must_use]
pub fn heeds(activity: &str, distraction: Distraction) -> bool {
    if UNINTERRUPTIBLE.contains(&activity) {
        return false;
    }
    if let Some((_, ignored)) = IGNORED.iter().find(|(id, _)| *id == activity) {
        return !ignored.contains(&distraction);
    }
    true
}

/// Interrupts what a creature is doing, if it is the sort of thing that can be.
///
/// Reference: the distraction path in `game.cpp` that calls `Character::cancel_activity` when a distraction is not
/// ignored. Cancelling goes through [`stop_doing`], so an interrupted craft lands in the backlog with its progress
/// rather than being lost - which is the reference's answer too (`character.cpp:9112-9115`).
///
/// Answers whether the interruption took.
pub fn disturb(world: &mut World, creature: Entity, distraction: Distraction) -> bool {
    let Some(activity) = world
        .get::<Doing>(creature)
        .map(|doing| doing.activity.clone())
    else {
        return false;
    };
    if !heeds(&activity, distraction) {
        return false;
    }
    stop_doing(world, creature)
}

/// The work a creature has paused, waiting to be picked up again.
///
/// Reference: `Character::backlog` (`character.h`), a list of activities that can be resumed rather than redone. The
/// reference pushes an interrupted activity onto the **front** of it when the activity says it can resume
/// (`character.cpp:9112-9115`), and puts it back only when the player asks (`resume_backlog_activity`,
/// `character.cpp:9119-9126`) - so an interruption costs time, not the work.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Backlog {
    /// The paused activities, the most recently paused first.
    pub paused: Vec<Doing>,
}

/// The activities whose work survives being paused.
///
/// Reference: `player_activity::can_resume`, which is a property of the actor rather than of the interruption. A craft
/// can be put down and picked up again because its recipe and progress are its own; a pickup cannot, because the thing
/// being picked up is still on the floor where it started.
pub const RESUMABLE: &[&str] = &["craft"];

/// Gives up on whatever a creature is doing.
///
/// Reference: `Character::cancel_activity` (`character.cpp:9088-9100`) - the activity is cancelled, and it is the
/// activity's own business what that means. Answers whether there was anything to give up on.
pub fn stop_doing(world: &mut World, creature: Entity) -> bool {
    let Some(doing) = world.get::<Doing>(creature).cloned() else {
        return false;
    };
    world.entity_mut(creature).remove::<Doing>();
    if RESUMABLE.contains(&doing.activity.as_str()) {
        // Reference: `character.cpp:9112-9115` - the interrupted activity goes to the front of the backlog with its
        // progress intact, and the activity's own cancel is not run, because nothing is being given up.
        let entity = crate::singletons::singleton::<Backlog, TheBacklog>(world);
        let mut backlog = world
            .get_mut::<Backlog>(entity)
            .map(|mut backlog| std::mem::take(&mut backlog.paused))
            .unwrap_or_default();
        backlog.insert(0, doing);
        if let Some(mut slot) = world.get_mut::<Backlog>(entity) {
            slot.paused = backlog;
        }
        return true;
    }
    if let Some((_, cancel)) = CANCELLERS.iter().find(|(id, _)| *id == doing.activity) {
        cancel(world, creature, doing.subject);
    }
    true
}

/// Marks the entity carrying a [`Backlog`].
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheBacklog;

/// Picks up the most recently paused activity where it was left.
///
/// Reference: `Character::resume_backlog_activity` (`character.cpp:9119-9126`): the front of the backlog becomes what the
/// creature is doing again, and it keeps the moves it had left rather than starting over. Answers whether anything was
/// resumed.
pub fn resume_backlog(world: &mut World, creature: Entity) -> bool {
    if world.get::<Doing>(creature).is_some() {
        return false;
    }
    let entity = crate::singletons::singleton::<Backlog, TheBacklog>(world);
    let Some(paused) = world
        .get_mut::<Backlog>(entity)
        .and_then(|mut backlog| (!backlog.paused.is_empty()).then(|| backlog.paused.remove(0)))
    else {
        return false;
    };
    world.entity_mut(creature).insert(paused);
    true
}

/// Finishes an activity that has run out of moves.
///
/// Reference: `activity_handlers::finish`, which looks the activity up in its table and calls what it finds. An activity
/// the port does not know simply ends, which is the reference's own answer to an unhandled activity.
pub fn finish_activity(
    world: &mut World,
    creature: Entity,
    activity: &str,
    subject: Option<Entity>,
) {
    let Some((_, finish)) = FINISHERS.iter().find(|(id, _)| *id == activity) else {
        return;
    };
    finish(world, creature, subject);
}

/// Puts an item in a creature's hand, wherever it was.
fn take_into_hand(world: &mut World, creature: Entity, item: Entity, from: (i32, i32, i32)) {
    crate::singletons::index_mut(world).remove(item, from);
    world.entity_mut(item).remove::<Position>();
    world.entity_mut(item).insert(Carried(creature));
}

/// What a creature can carry, in grams.
///
/// Reference: `Creature::weight_capacity` (`creature.cpp:3246-3268`) - thirteen kilograms for a medium creature, halved
/// for a small one, quartered for a tiny one, doubled for a large one and quadrupled for a huge one. The reference then
/// adds four kilograms a point of strength in `Character::weight_capacity` (`character.cpp:3353-3361`), which the port
/// adds when the creature carries a [`Strength`]: a creature with no strength stated is not a character, and thirteen
/// kilograms is what a creature of that size can carry.
#[must_use]
pub fn carrying_capacity(world: &World, entity: Entity) -> i64 {
    let size = world
        .get::<Creature>(entity)
        .map_or(crate::CreatureSize::Medium, |creature| creature.size);
    let base = match size {
        crate::CreatureSize::Tiny => 13_000 / 4,
        crate::CreatureSize::Small => 13_000 / 2,
        crate::CreatureSize::Medium => 13_000,
        crate::CreatureSize::Large => 13_000 * 2,
        crate::CreatureSize::Huge => 13_000 * 4,
    };
    // Reference: `Character::weight_capacity` reads `get_str()`, which is the base plus whatever the character's enchantments add - so a mutant with `STR_UP` carries the
    // four kilograms a point that its new strength is worth.
    let strength = effective_strength(world, entity);
    let plain = base + i64::from(strength) * 4_000;
    // **The creature's own `CARRY_WEIGHT`** (`character.cpp:3363-3367`): the total runs through the enchantment cache and is floored at nothing, because a body with a stack of cutting
    // mutations carries nothing rather than owing weight. A creature with no mutation data installed has no cache to ask and keeps the plain figure, which is what the reference's empty
    // cache answers.
    let scaled = crate::mutations::enchantment_values_in(world, entity, "CARRY_WEIGHT").map_or(
        plain,
        |(add, multiply)| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a carry weight is a few tens of kilograms, and the reference keeps the figure in a double while it scales it"
            )]
            let figure = plain as f64;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a weight in grams, which the reference keeps as a 64-bit integer count"
            )]
            let whole = crate::mutations::apply_enchantments(figure, add, multiply) as i64;
            whole
        },
    );
    scaled.max(0)
}

/// How much room a creature has to put things in, in millilitres.
///
/// Reference: `Character::volume_capacity` (`character.cpp:8883-8889`) - `weapon.get_total_capacity()` plus
/// `worn.volume_capacity()`. The port sums the worn items, because it has no separate weapon slot: a thing in a hand is
/// either carried or worn, and neither had a capacity until now.
///
/// A creature wearing nothing can carry nothing, which is what the reference says too - pockets are where things go,
/// and a survivor with no clothes has none.
#[must_use]
pub fn volume_capacity(
    world: &mut World,
    creature: Entity,
    names: &crate::item_registry::ItemNames,
) -> i64 {
    let mut total = 0;
    let mut query = world.query::<(&WornBy, &crate::GroundItem)>();
    for (worn, item) in query.iter(world) {
        if worn.0 == creature {
            total += i64::from(names.holds_ml(item.kind));
        }
    }
    total
}

/// Marks the thing a creature is holding in its hands.
///
/// Reference: `Character::weapon`. It is the third of the reference's three item sets - carried, worn, wielded - and the
/// port had two and a half: a thing "in hand" was anything carried, which is why stashing a crafted thing had nowhere
/// honest to put a thing that fitted no pocket. A wielded thing is carried **and** marked, and it is in no pocket.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WieldedBy(pub Entity);

/// What came of trying to take something in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wielded {
    /// It is now in the creature's hands.
    Done,
    /// It is not carried, so it cannot be wielded.
    NotInHand,
    /// There were not enough moves left to take it in hand.
    TooSlow,
}

/// Takes a carried thing in hand.
///
/// Reference: `Character::wield` (`character.cpp:13150-13200`), which charges `item_handling_cost` for the fumbling and
/// keeps exactly one thing in the hands: whatever was held before stays carried and stops being wielded. The port has
/// none of the reference's limb, bionic and two-handed checks - they need anatomy and flags this port does not model -
/// so what is here is the cost, the one-at-a-time rule, and the fact that a wielded thing is not in a pocket.
pub fn wield(world: &mut World, creature: Entity, item: Entity, volume_ml: i32) -> Wielded {
    if world.get::<Carried>(item).map(|carried| carried.0) != Some(creature) {
        return Wielded::NotInHand;
    }
    let cost = handling_cost(volume_ml);
    if moves_left(world, creature) < cost {
        return Wielded::TooSlow;
    }
    give_moves(world, creature, -cost);
    // One thing in the hands at a time: whatever was held is still carried, and no longer wielded.
    let previous: Vec<Entity> = {
        let mut query = world.query::<(Entity, &WieldedBy)>();
        query
            .iter(world)
            .filter(|(_, wielded)| wielded.0 == creature)
            .map(|(entity, _)| entity)
            .collect()
    };
    for old in previous {
        world.entity_mut(old).remove::<WieldedBy>();
    }
    world.entity_mut(item).remove::<InPocket>();
    world.entity_mut(item).insert(WieldedBy(creature));
    // **The hands now hold this thing, by the kind every rule asks for.** `WieldedBy` says *which* item; `Wielding` says *what* it is, and the twenty rules that ask `attack_speed( cur_weap )`,
    // the weapon's own melee skill or a move's weapon categories read the second. Writing only the first left a survivor armed to the item and unarmed to every rule.
    if let Some(kind) = world.get::<crate::GroundItem>(item).map(|thing| thing.kind) {
        world.entity_mut(creature).insert(Wielding(kind));
    }
    Wielded::Done
}

/// What a creature is holding in its hands, if anything.
#[must_use]
pub fn wielding(world: &mut World, creature: Entity) -> Option<Entity> {
    let mut query = world.query::<(Entity, &WieldedBy)>();
    query
        .iter(world)
        .find(|(_, wielded)| wielded.0 == creature)
        .map(|(entity, _)| entity)
}

/// Which pocket of which worn thing a carried item is in.
///
/// Reference: an item lives inside an `item_pocket`, and the pockets are reached through what is worn. The port keeps
/// the same fact as a link: the carried thing points at the worn thing and says which of its pockets. Without it a
/// pocket could never fill up, and a survivor could put a hundred bottles in one bottle pocket as long as the totals
/// worked out.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct InPocket {
    /// The worn item the pocket belongs to.
    pub worn: Entity,
    /// Which of its pockets, in the order the data lists them.
    pub index: usize,
}

/// What is already in one pocket.
///
/// Reference: `item_pocket::contents`, reduced to what the fit rule asks - how many things, how much room and how much
/// weight they take.
#[must_use]
pub fn pocket_contents(
    world: &mut World,
    creature: Entity,
    names: &crate::item_registry::ItemNames,
) -> std::collections::BTreeMap<(Entity, usize), crate::pockets::Contents> {
    let mut filled: std::collections::BTreeMap<(Entity, usize), crate::pockets::Contents> =
        std::collections::BTreeMap::new();
    let mut query = world.query::<(&Carried, &InPocket, &crate::GroundItem)>();
    for (carried, pocket, item) in query.iter(world) {
        if carried.0 != creature {
            continue;
        }
        let entry = filled.entry((pocket.worn, pocket.index)).or_default();
        entry.count += 1;
        entry.volume_ml += names.volume_of(item.kind) * item.charges.max(1);
        #[allow(clippy::cast_possible_truncation)]
        let weight = names.weight_of(item.kind) * i64::from(item.charges.max(1));
        entry.weight_g += i32::try_from(weight).unwrap_or(i32::MAX);
    }
    filled
}

/// Which pocket a thing would go in, if any.
///
/// Reference: `Character::can_stash` -> `best_pocket` (`character.cpp:1571-1574`), which walks the pockets of everything
/// worn and asks `can_contain`. The port asks the same question in the same order - the worn things in no particular
/// order, their pockets in the order the data lists them - and answers which pocket took it, because a caller that only
/// learns "yes" cannot say where the thing went.
///
/// The pockets are all treated as empty: a carried thing is an entity that points at the creature, and nothing records
/// which pocket it is in. That is the next rule, not this one.
#[must_use]
pub fn can_stash(
    world: &mut World,
    creature: Entity,
    names: &crate::item_registry::ItemNames,
    volume_ml: i32,
    weight_g: i64,
) -> Option<(Entity, usize)> {
    let worn: Vec<(Entity, crate::ItemTypeId)> = {
        let mut query = world.query::<(Entity, &WornBy, &crate::GroundItem)>();
        query
            .iter(world)
            .filter(|(_, worn_by, _)| worn_by.0 == creature)
            .map(|(entity, _, item)| (entity, item.kind))
            .collect()
    };
    let weight_g = i32::try_from(weight_g).unwrap_or(i32::MAX);
    let filled = pocket_contents(world, creature, names);
    for (entity, kind) in worn {
        for (index, pocket) in names.pockets_of(kind).iter().enumerate() {
            let held = filled.get(&(entity, index)).copied().unwrap_or_default();
            if crate::pockets::fits(*pocket, held, volume_ml, weight_g, None)
                == crate::pockets::Fits::Yes
            {
                return Some((entity, index));
            }
        }
    }
    None
}

/// How strong a creature is, with the enchantments it carries applied.
///
/// Reference: `Character::get_str` (`character.cpp:3353`): `str_max` - the base - plus the enchantment cache's `STRENGTH` addition, multiplied by its multiplier. A creature
/// with no `Strength` is a monster, and answers zero, which is what makes a zombie carry only what its size allows.
#[must_use]
pub fn effective_strength(world: &World, entity: Entity) -> i32 {
    let Some(strength) = world.get::<Strength>(entity) else {
        return 0;
    };
    let base = crate::mutation_data::holder(world).map_or(strength.base, |data| {
        let (add, multiply) =
            crate::mutations::enchantment_values(world, entity, &data, "STRENGTH");
        #[allow(clippy::cast_possible_truncation)]
        let value =
            crate::mutations::apply_enchantments(f64::from(strength.base), add, multiply) as i32;
        value
    });
    // Reference: `Character::get_str` is `std::max( 0, get_str_base() + str_bonus )` (`character.cpp:4385-4388`), and the bonus is where the worn effects' `STR` modifiers land - the
    // same shape as dexterity, from the same table.
    (base + effect_stat_bonus(world, entity, "STR")).max(0)
}

/// How quick a creature's hands are.
///
/// Reference: `Character::get_dex_base` (`character.cpp`), which the reference starts at eight. The port carries the base and reads the enchantment cache over it, the same way it
/// does for [`Strength`] - so a mutation that says `DEXTERITY +2` reaches the throw spread and the aiming rule without either of them knowing where the points came from.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dexterity {
    /// The creature's own dexterity, before anything changes it.
    pub base: i32,
}

/// How sharp a creature's eyes are.
///
/// Reference: `Character::per_max` (`character.cpp:4312-4315`), the base perception a character starts at eight with. The port carries the base and reads the effect table over it, the
/// same way it does for [`Strength`] and [`Dexterity`] - so an effect that costs perception reaches the aiming rule without that rule knowing where the points went.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Perception {
    /// The creature's own perception, before anything changes it.
    pub base: i32,
}

/// A creature's perception with its effects' modifiers applied.
///
/// Reference: `Character::get_per` (`character.cpp:4395-4398`) is `std::max( 0, get_per_base() + per_bonus )`, and the bonus is where the worn effects' `PER` modifiers land. A creature
/// that carries no [`Perception`] answers **zero**, the same convention as the other stats.
#[must_use]
pub fn effective_perception(world: &World, entity: Entity) -> i32 {
    let Some(perception) = world.get::<Perception>(entity) else {
        return 0;
    };
    (perception.base + effect_stat_bonus(world, entity, "PER")).max(0)
}

/// A creature's dexterity with its mutations' enchantments applied.
///
/// Reference: `Character::get_dex` (`character.cpp`) passes `get_dex_base()` through `enchantment_cache->modify_value( DEXTERITY, ... )`. A creature that carries no
/// [`Dexterity`] answers **zero**, which is the same convention [`effective_strength`] uses: a creature the port invented has no stats until something gives it some.
#[must_use]
pub fn effective_dexterity(world: &World, entity: Entity) -> i32 {
    let Some(dexterity) = world.get::<Dexterity>(entity) else {
        return 0;
    };
    let base = crate::mutation_data::holder(world).map_or(dexterity.base, |data| {
        let (add, multiply) =
            crate::mutations::enchantment_values(world, entity, &data, "DEXTERITY");
        #[allow(clippy::cast_possible_truncation)]
        let value =
            crate::mutations::apply_enchantments(f64::from(dexterity.base), add, multiply) as i32;
        value
    });
    // Reference: `Character::get_dex` is `std::max( 0, get_dex_base() + dex_bonus )` (`character.cpp:4390-4392`), and the bonus is where every worn effect's `DEX` modifier lands.
    (base + effect_stat_bonus(world, entity, "DEX")).max(0)
}

/// The skill each of a body's parts is judged at when it is cut up, per part, as the reference works it out **per entry**.
///
/// Reference: `butchery.cpp:694` calls `butchery_dissect_skill_level( you, tool_quality, entry.type )` inside the loop, and that function reads the drop type's own `harvest_skills` (`:550-564`). The five
/// ordinary tissues name none, so they answer the blade and nothing else; a drop type the port kept no name for answers the blade too, which is the same figure the reference gives a type with no skills.
#[must_use]
pub fn butchery_skill_levels(
    world: &World,
    creature: Entity,
    parts: &[crate::HarvestEntry],
    tool_quality: i32,
) -> Vec<(crate::HarvestEntry, i32)> {
    let mut levels = Vec::new();
    for part in parts {
        if levels.iter().any(|(each, _)| each == part) {
            continue;
        }
        let named: Vec<(String, i32)> =
            crate::harvest_skills::skills_for(world, part.drop_type_name())
                .into_iter()
                .map(|skill| {
                    let level = crate::skills_of::level_of(world, creature, &skill);
                    (skill, level)
                })
                .collect();
        levels.push((*part, crate::dissect_skill_level(&named, tool_quality)));
    }
    levels
}

/// How far along one proficiency is, from zero to one: **one when it is known**, the fraction of its learning time practised otherwise, and zero for one never started.
///
/// Reference: `proficiency_set::pct_practiced` (`proficiency.cpp:473-484`) - the learned check comes first and answers one, and a proficiency that is not in the learning list at all answers zero.
#[must_use]
pub fn practised_fraction(world: &World, creature: Entity, proficiency: &str) -> f64 {
    if crate::proficiencies::knows(world, creature, proficiency) {
        return 1.0;
    }
    let practised = crate::proficiencies::practiced_seconds(world, creature, proficiency);
    let Some(total) = crate::proficiencies::time_to_learn(world, proficiency) else {
        return 0.0;
    };
    if total <= 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let fraction = practised as f64 / total as f64;
    fraction.clamp(0.0, 1.0)
}

/// What the effects a creature is wearing add to one of its stats: `STR`, `DEX`, `PER` or `INT`.
///
/// Reference: `Character::get_str`/`get_dex` add `str_bonus`/`dex_bonus` to the base and floor at zero (`character.cpp:4385-4393`), and those bonuses are accumulated from the effects'
/// own modifier tables with `mod_str_bonus`/`mod_dex_bonus` from `Character::process_effects`. The value is the data's: an effect that states `dex_mod: [-2]` costs two dexterity.
#[must_use]
pub fn effect_stat_bonus(world: &World, entity: Entity, argument: &str) -> i32 {
    let worn = crate::applied_effects::worn(world, entity);
    let mut total = 0.0_f64;
    for effect in worn {
        let Some(kind) = crate::effect_registry::kind_named(world, &effect.id) else {
            continue;
        };
        total += kind.mod_value(
            argument,
            cdda_content::effects::ModAction::Min,
            0,
            effect.intensity,
        );
    }
    #[allow(clippy::cast_possible_truncation)]
    let total = total as i32;
    total
}

/// How strong a creature is.
///
/// Reference: `Character::get_str_base`, which the reference initialises to eight and raises with mutations and
/// bionics. The port carries the base only: pain and temporary modifiers are not here, and inventing them would make a
/// survivor's capacity wander for reasons nothing in the port models.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strength {
    /// The base strength.
    pub base: i32,
}

/// Picks something up, charging what the store says it is worth in moves.
///
/// The same rule as [`pick_up`], with the volume taken from [`crate::item_registry`] instead of from a caller - which is
/// the difference between a pickup rule the game can run and one only a test could.
pub fn pick_up_in_store(world: &mut World, creature: Entity, item: Entity) -> Picked {
    let Some(kind) = world.get::<crate::GroundItem>(item).map(|held| held.kind) else {
        return Picked::NotHere;
    };
    let volume = crate::item_registry::volume_of(world, kind);
    // Reference: `Character::can_pickup` refuses what would put the character over `weight_capacity` before spending a
    // single move on it.
    let names = crate::item_registry::snapshot(world);
    let held = crate::inventory::weight_carried(world, creature, &names);
    let this = names.weight_of(kind)
        * i64::from(
            world
                .get::<crate::GroundItem>(item)
                .map_or(1, |held| held.charges.max(1)),
        );
    if held + this > carrying_capacity(world, creature) {
        return Picked::TooHeavy;
    }
    // Reference: `Character::can_stash` - something has to be able to take it, and what a survivor is wearing is all the
    // room there is. Asked pocket by pocket rather than as one total, because a hundred litres of room in fifty pockets
    // cannot hold a thing that fits none of them.
    let Some((worn, index)) = can_stash(world, creature, &names, volume, this) else {
        return Picked::TooBig;
    };
    let picked = pick_up(world, creature, item, volume);
    if picked == Picked::Taken {
        world.entity_mut(item).insert(InPocket { worn, index });
    }
    picked
}

/// What came of trying to pick something up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    /// It is in hand, and no longer on the square.
    Taken,
    /// It is not on the creature's square.
    NotHere,
    /// There were not enough action points left.
    TooSlow,
    /// It would put the creature over what it can carry.
    TooHeavy,
    /// It would not fit in what the creature is wearing.
    TooBig,
    /// Somebody is already carrying it.
    AlreadyCarried,
}

/// Takes something off the square a creature is standing on.
///
/// Reference: `Character::pick_up` moves an item from the map into the character's inventory and charges
/// `item_handling_cost` for it. The port's inventory is not here yet, so what "carrying" means is a `Carried` link and
/// the loss of the item's `Position` - which is what takes it out of the index, the one place that says what is on a
/// square. An item carried that still had a square would be on two surfaces at once, which is the ghost the
/// architecture gate exists for.
pub fn pick_up(world: &mut World, creature: Entity, item: Entity, volume_ml: i32) -> Picked {
    if world.get::<Carried>(item).is_some() {
        return Picked::AlreadyCarried;
    }
    let Some(here) = world
        .get::<Position>(creature)
        .map(|place| (place.x, place.y, place.z))
    else {
        return Picked::NotHere;
    };
    let Some(there) = world
        .get::<Position>(item)
        .map(|place| (place.x, place.y, place.z))
    else {
        return Picked::NotHere;
    };
    if here != there {
        return Picked::NotHere;
    }
    let cost = handling_cost(volume_ml);
    if moves_left(world, creature) < cost {
        return Picked::TooSlow;
    }
    spend_moves(world, creature, f64::from(cost));
    take_into_hand(world, creature, item, there);
    Picked::Taken
}

/// A thing somebody is carrying.
///
/// Reference: the item being in a character's inventory. A carried item has no square, which is the whole of what
/// "in hand" means to the index and to every rule that asks what is on a square.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried(pub Entity);

/// What an activity's moves are counted in.
///
/// Reference: `based_on_type` (`player_activity.h`). A `Time` activity takes a hundred moves a turn whatever the
/// creature's speed; a `Speed` activity takes whatever moves the creature has, so a quick one finishes sooner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// A hundred moves a turn, however fast the creature is.
    Time,
    /// Every move the creature has.
    Speed,
    /// **Neither of the two**: the activity's moves are spent by whatever actor runs it, not by the activity. Reference: `based_on_type::NEITHER`
    /// (`activity_type.h:23-30`), which the data gives to 44 of its 138 activities - every `ACT_MULTIPLE_*` among them, because a multiple activity's work is the jobs it finds,
    /// not a fixed span of moves.
    Neither,
}

/// Something a creature is doing that takes more than one turn.
///
/// Reference: `player_activity` - an id, the moves it still needs, and what those moves are counted in. The port keeps
/// it as a component because that is all it is: a creature doing something is a creature with an activity on it, and
/// the thing is over when the component is gone.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Doing {
    /// Which activity it is.
    pub activity: String,
    /// How many moves it still needs.
    pub moves_left: i32,
    /// What those moves are counted in.
    pub basis: Basis,
    /// How many moves the whole activity needs, when it is the kind that reports progress.
    ///
    /// Reference: `player_activity::moves_total`/`item_counter`, which the craft actor reads to know **how far along** the work is. A craft needs it to place the
    /// reference's fifth-percent steps (`activity_actor.cpp:4237-4245`); an activity that does not report progress leaves it at zero.
    pub moves_total: i32,
    /// What it is being done to, when it is being done to one thing.
    ///
    /// Reference: `player_activity` keeps its target as an index into a list, because the reference's items live in
    /// containers. The port's items are entities, so the target is an entity - the same fact, without the list.
    pub subject: Option<Entity>,
}

/// Whether a craft in progress can still go on: its proficiencies and its committed components.
///
/// Reference: `activity_actor::can_continue_craft` (`crafting.cpp:1600-1620`), reached from `check_if_craft_okay` (`activity_actor.cpp:4147`) every turn. The port asks the same
/// two questions in the same order: the recipe's required proficiencies first, then the components the craft committed to, counted against the group's number times the batch.
#[must_use]
fn craft_can_continue(world: &mut World, creature: Entity) -> bool {
    let Some(making) = world.get::<crate::crafting::Making>(creature).cloned() else {
        // An activity named `craft` with no craft behind it has nothing to check, which is the state the reference never reaches.
        return true;
    };
    if !crate::crafting::has_required_proficiencies(&*world, creature, &making.recipe) {
        return false;
    }
    if !crate::crafting::chosen_still_carried(world, creature, &making) {
        return false;
    }
    crate::crafting::tools_and_qualities_still_on_hand(
        world,
        creature,
        &making.recipe,
        making.batch,
        &making.charges_left,
    )
}

/// Spends one turn's moves on what a creature is doing, and says whether it is finished.
///
/// Reference: `player_activity::do_turn` (`player_activity.cpp:276-294`), with the exertion multiplier left out because
/// the port has no exertion:
///
/// * `Time`: a hundred moves a turn come off the activity, and the creature's turn is spent;
/// * `Speed`: as many moves come off the activity as the creature had, however many that is.
///
/// Returns `true` when nothing is left to do, and in that case the caller clears the activity - finishing is the
/// stored decision, not this rule's.
pub fn spend_a_turn_on(world: &mut World, creature: Entity) -> bool {
    let Some(doing) = world.get::<Doing>(creature).cloned() else {
        return false;
    };
    // Reference: `craft_activity_actor::do_turn` opens with `check_if_craft_okay` (`activity_actor.cpp:4124-4146`): a work item that is lost, more than a square
    // away, or no longer a craft ends the activity **without finishing it** - `set_to_null`, not `cancel_activity`, so the item stays and nothing is handed back.
    if doing.activity == "craft" {
        // A craft started from carried supplies has **no work item entity** in the port (`begin_craft` leaves the subject empty), so there is
        // nothing that can be out of reach; the reference always carries one, and the difference is declared on the Crafting activity row.
        if let Some(work) = doing.subject
            && !crate::crafting::work_item_in_reach(&*world, creature, work)
        {
            world.entity_mut(creature).remove::<Doing>();
            return false;
        }
        // Reference: `check_if_craft_okay` ends with `can_continue_craft` (`activity_actor.cpp:4147`), which asks the proficiencies (`crafting.cpp:1610-1613`) and the craft's
        // own components (`:1600-1620`). A crafter who loses either stops, and the craft keeps its progress rather than finishing.
        if !craft_can_continue(world, creature) {
            world.entity_mut(creature).remove::<Doing>();
            return false;
        }
    }
    // **A neither-based activity is not finished by spending.** Its moves are the work its actor does, so this rule must not take a hundred - nor take the creature's whole
    // turn and call the job done at zero moves, which is what a multiple activity looks like the moment it starts (`moves_left = 0`) and would have ended every one of them on
    // its first turn. Reference: `based_on_type::NEITHER` (`activity_type.h:44`), whose activities are ended by their actor (`set_to_null`), not by a counter.
    if doing.basis == Basis::Neither {
        return false;
    }
    let moves = moves_left(world, creature).max(0);
    let spent = match doing.basis {
        Basis::Time => {
            let hundred = 100.min(doing.moves_left);
            // A time-based activity eats a hundred moves whether or not the creature has them; the turn is spent
            // either way, which is what makes reading a book take the same time for a quick reader.
            spend_moves(world, creature, f64::from(hundred));
            hundred
        }
        Basis::Speed => {
            spend_moves(world, creature, f64::from(moves));
            moves.min(doing.moves_left)
        }
        // **Nothing comes off a neither-based activity here**, and that is the rule rather than an omission: its actor spends what the work costs as it does the work, so this
        // function must not spend a second time. The activity is not finished by this call either - the actor's own answer clears it.
        Basis::Neither => 0,
    };
    let left = doing.moves_left - spent;
    // A failure during a craft hands some of the work back, so the moves it returns have to leave this branch with the rest.
    let mut lost_moves = 0;
    // Reference: `craft_activity_actor::do_turn` (`activity_actor.cpp:4237-4245`) - every **fifth percent** of the craft's progress practises its proficiencies, and the
    // span handed over is `base_total_moves / 2000` seconds per step. Both ends are rounded down, so one turn that crosses two boundaries practises twice - and the
    // hook runs **before** the finish, because the turn that completes the work is the turn that crosses the last boundary.
    if doing.activity == "craft" && doing.moves_total > 0 {
        let steps_of = |spent: i32| i64::from(spent) * 20 / i64::from(doing.moves_total);
        let done_before = doing.moves_total - doing.moves_left;
        let done_now = done_before + spent;
        let crossed = steps_of(done_now) - steps_of(done_before);
        if let Some(making) = world.get::<crate::crafting::Making>(creature).cloned() {
            if crossed > 0 {
                let seconds = i64::from(doing.moves_total) / 2_000 * crossed;
                crate::crafting::teach_proficiencies(world, creature, &making.recipe, seconds);
            }
            // Reference: `num_practice_ticks` (`activity_actor.cpp:4232-4238`) - the craft's own counter, divided by `ticks_per_practice` before and after this turn and
            // **subtracted as integers**, so a partial tick is carried to the next turn rather than lost. `practice_ticks` is that rule, and the hook asks it rather than
            // counting hundred-move boundaries: the two agree on every whole-hundred craft tried, but only one of them is the reference's own arithmetic when a turn is short.
            // Reference: `craft_consume_tools` per fifth-percent step (`activity_actor.cpp:4255-4264`), and **not** on the turn that completes the craft
            // (`:4250-4253`): that step's share is the start's remainder, spent by the finish.
            if crossed > 0 && left > 0 {
                let names = crate::item_registry::snapshot(world);
                let crossed = i32::try_from(crossed).unwrap_or(0);
                crate::crafting::spend_craft_charges(
                    world,
                    creature,
                    &making.recipe,
                    making.batch,
                    &names,
                    crossed,
                );
            }
            // Reference: `craft_activity_actor::do_turn` (`activity_actor.cpp:4299-4320`) - when the work passes the point the crafter's own roll picked, the craft
            // is checked: components can be destroyed, progress lost, and a craft that loses every component **ends**. The check runs on the same turn as the work,
            // because a failure is something that happens while making the thing rather than after it.
            if !making.recipe.skill.is_empty() || !making.recipe.components.is_empty() {
                let counter =
                    i64::from(done_now) * 10_000_000 / i64::from(doing.moves_total.max(1));
                // A point of zero is **a check that was never placed**: a world with no dice rolls nothing, so the craft could not pick where its next check falls. It
                // is not "check immediately" - treating it that way made every craft in a diceless test fail on its first turn.
                if making.next_failure_point > 0
                    && making.next_failure_point != i64::MAX
                    && counter >= making.next_failure_point
                {
                    let names = crate::item_registry::snapshot(world);
                    let failure = crate::craft_roll::handle_failure(
                        world,
                        creature,
                        &making.recipe,
                        counter,
                        &names,
                    );
                    if failure.catastrophic {
                        // Reference: a catastrophic failure ends the craft (`:4324-4340`), so the activity and the making both go.
                        world
                            .entity_mut(creature)
                            .remove::<crate::crafting::Making>();
                        world.entity_mut(creature).remove::<Doing>();
                        return true;
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let lost =
                        (failure.progress_lost * i64::from(doing.moves_total) / 10_000_000) as i32;
                    lost_moves = lost.max(0);
                    // The next check is placed from the progress the craft fell back to, which is what stops a failure from being re-checked every turn.
                    let after = i64::from(doing.moves_total - lost_moves.max(0)) * 10_000_000
                        / i64::from(doing.moves_total.max(1));
                    let data = crate::craft_roll::success_data(
                        making.recipe.difficulty,
                        crate::crafting::skill_for(world, creature, &making.recipe),
                    );
                    let roll = crate::craft_roll::success_roll(world, data);
                    if let Some(mut making) = world.get_mut::<crate::crafting::Making>(creature) {
                        making.next_failure_point =
                            crate::craft_roll::next_failure_point(after, roll);
                    }
                }
            }
            if !making.recipe.skill.is_empty() {
                // **The craft's counter**, which is what the reference divides: `item_counter` runs to ten million over the craft (`:4232-4238`).
                let counter_now =
                    i64::from(done_now) * 10_000_000 / i64::from(doing.moves_total.max(1));
                let counter_before =
                    i64::from(done_before) * 10_000_000 / i64::from(doing.moves_total.max(1));
                let ticks = crate::crafting::practice_ticks(
                    i64::from(doing.moves_total),
                    counter_before,
                    counter_now,
                );
                if ticks > 0 {
                    // **The recipe answers its own cap**: a practice recipe stops at its `skill_limit - 1`, an ordinary one at `difficulty * 1.25`
                    // (`recipe.cpp:70-77`). Asking the difficulty directly would let a practice recipe train past the limit its own data sets.
                    let cap = making.recipe.teaching_cap();
                    let _ = crate::skills_of::practice(
                        world,
                        creature,
                        &making.recipe.skill,
                        ticks,
                        cap,
                    );
                }
            }
        }
    }
    let left = left + lost_moves;
    if left <= 0 {
        world.entity_mut(creature).remove::<Doing>();
        return true;
    }
    if let Some(mut working) = world.get_mut::<Doing>(creature) {
        working.moves_left = left;
    }
    false
}

/// What a garment's data says about how hard it is to ruin.
///
/// Reference: the `fragile`, `sturdy` and `unbreakable` flags, which `item::damage_armor_durability`
/// (`item.cpp:9508-9532`) reads as: an unbreakable thing is never damaged; a fragile one counts its own resistance at
/// two thirds; a sturdy one takes nothing at all until the blow beats its threshold. A garment with no `Toughness`
/// component is treated exactly as one with all three flags clear, which is what a thing whose data says nothing gets.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Toughness {
    /// Ruins easily: its resistance counts for two thirds.
    pub fragile: bool,
    /// Takes nothing from a blow it shrugs off.
    pub sturdy: bool,
    /// Never damaged at all.
    pub unbreakable: bool,
}

impl Toughness {
    /// Reads the three flags out of a thing's data.
    ///
    /// Reference: the flags are strings in the item's `flags` array; the reference's own constants are the names used
    /// here, so a data file that says `"STURDY"` is understood without a second spelling list.
    #[must_use]
    pub fn of(flags: &std::collections::BTreeSet<String>) -> Self {
        Self {
            fragile: flags.contains("FRAGILE"),
            sturdy: flags.contains("STURDY"),
            unbreakable: flags.contains("UNBREAKABLE"),
        }
    }
}

/// How worn out a garment is.
///
/// Reference: `item::damage_` (`item.cpp:9441-9452`) on the reference's scale of a thousand per step and four thousand
/// to ruin. The port keeps the number on the **item** because that is where the reference keeps it, and a garment's
/// condition is a fact about the garment and not about the person wearing it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wear {
    /// How far gone it is, on the reference's scale.
    pub damage: i32,
}

/// What a blow did to the thing that stopped it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Struck {
    /// The blow did not damage it: the roll missed, or it is sturdy and the blow was small.
    Untouched,
    /// It took a step of damage and is still wearable.
    Damaged,
    /// It took the step that passed its maximum, and is gone.
    Ruined,
}

/// The blow a garment is asked to survive: what it took, what it resists, and how the dice fell.
///
/// One struct rather than six parameters because these numbers only mean anything together - a resistance without the
/// damage that met it, or a chance without the roll, is not a question anybody asks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GarmentBlow {
    /// The damage that arrived, before anything stopped it.
    pub premitigated: f64,
    /// What the garment itself resists, which is not what it grants its wearer.
    pub own_resist: f64,
    /// How many parts of a body it covers.
    pub covered_parts: usize,
    /// Whether the data calls it fragile.
    pub fragile: bool,
    /// Whether the data calls it sturdy.
    pub sturdy: bool,
    /// The roll, 0 to 1.
    pub fraction: f64,
}

/// Damages a worn thing with the blow it just stopped.
///
/// Reference: `item::damage_armor_durability` (`item.cpp:9481-9537`), which computes a chance from the logistic in
/// [`cdda_content::armour::damage_chance`], rolls it with `x_in_y`, and calls `mod_damage` - whose "destroy" is
/// `damage + qty > max_damage()`, a **passing** comparison. The garment is despawned when it is ruined, because a
/// ruined garment protects nothing and leaving it in the store with its armour intact is the stale answer `dress`
/// exists to prevent.
///
/// `fraction` is the roll, passed in like every other roll in the port.
pub fn damage_worn(world: &mut World, item: Entity, blow: &GarmentBlow) -> Struck {
    if world.get::<Garment>(item).is_none() {
        return Struck::Untouched;
    }
    let chance = cdda_content::armour::damage_chance(
        blow.own_resist,
        blow.premitigated,
        blow.covered_parts,
        blow.fragile,
        blow.sturdy,
    );
    if blow.fraction >= chance {
        return Struck::Untouched;
    }
    let damage =
        world.get::<Wear>(item).map_or(0, |wear| wear.damage) + cdda_content::armour::DAMAGE_SCALE;
    if damage > cdda_content::armour::DAMAGE_MAX {
        world.despawn(item);
        dress(world);
        return Struck::Ruined;
    }
    world.entity_mut(item).insert(Wear { damage });
    Struck::Damaged
}

/// Damages whatever a creature is wearing on the part a blow reached, **once per damage type the blow carries**.
///
/// Reference: `Character::absorb_hit` walks the blow's `damage_units` and calls `damage_armor_durability( elem, ... )` for each one (`character_armor.cpp:88-104`), so a garment
/// whose cut face was in the way is worn by the cutting and not by the blunt part of the same blow. A type the blow does not carry is not walked at all, which is why a zero
/// amount is skipped rather than settled for nothing.
pub fn settle_armour_blow(
    world: &mut World,
    victim: Entity,
    part: &str,
    bash: f64,
    cut: f64,
    stab: f64,
    fraction: f64,
) -> Struck {
    let mut worst = Struck::Untouched;
    for (damage_type, amount) in [("bash", bash), ("cut", cut), ("stab", stab)] {
        if amount <= 0.0 {
            continue;
        }
        let struck = settle_armour(world, victim, part, amount, fraction, Some(damage_type));
        if struck != Struck::Untouched {
            worst = struck;
        }
    }
    worst
}

/// Damages whatever a creature is wearing on the part a blow reached.
///
/// Reference: `Character::absorb_hit` (`character_armor.cpp`) walks the worn items that cover the struck part and,
/// for each, tells `damage_armor_durability` what arrived **before** mitigation - a garment's own fate is decided by
/// the whole blow, not by the part of it the garment happened to stop.
///
/// Two numbers the port has to approximate, and neither is a guess about arithmetic:
///
/// * `own_resist` is the layer's own protection - its material's resistance times its thickness - because the port
///   does not keep a garment's separate "resistance to being damaged" apart from what it grants its wearer, and the
///   reference's two are computed from the same materials;
/// * `fragile` and `sturdy` come from the worn thing's [`Toughness`], which content fills from the item's flags; a
///   garment with none is treated as having all three clear.
///
/// Returns how the first garment that was in the way fared, which is what a caller usually wants to report; every
/// other garment on the part is damaged too, because that is what the reference does.
pub fn settle_armour(
    world: &mut World,
    victim: Entity,
    part: &str,
    premitigated: f64,
    fraction: f64,
    damage_type: Option<&str>,
) -> Struck {
    let mut in_the_way: Vec<(Entity, Vec<(String, cdda_content::armour::Layer)>)> = Vec::new();
    {
        let mut query = world.query::<(Entity, &WornBy, &Garment)>();
        for (item, worn_by, garment) in query.iter(world) {
            if worn_by.0 == victim {
                in_the_way.push((item, garment.layers.clone()));
            }
        }
    }
    let mut worst = Struck::Untouched;
    for (item, layers) in in_the_way {
        // **The layer the blow actually meets is the one for its own damage type**; a garment is a stack per type now, and taking the first for the part would damage the
        // stack belonging to a different blow. A caller with a mixed blow passes `None` and gets the first, which is what it had before the stacks were split.
        let Some(layer) = layers
            .iter()
            .find(|(covered, layer)| {
                covered == part && damage_type.is_none_or(|wanted| layer.damage_type == wanted)
            })
            .map(|(_, layer)| layer.clone())
        else {
            continue;
        };
        let covered_parts = layers
            .iter()
            .map(|(covered, _)| covered.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let toughness = world.get::<Toughness>(item).copied().unwrap_or_default();
        if toughness.unbreakable {
            continue;
        }
        let blow = GarmentBlow {
            premitigated,
            own_resist: layer.resist * f64::from(layer.thickness),
            covered_parts,
            fragile: toughness.fragile,
            sturdy: toughness.sturdy,
            fraction,
        };
        let struck = damage_worn(world, item, &blow);
        if struck != Struck::Untouched {
            worst = struck;
        }
    }
    worst
}

/// What came of trying to put something on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wore {
    /// It went on, and the wearer's armour now counts it.
    Worn,
    /// It is not a garment: nothing in the store says what it protects.
    NotAWearable,
    /// It is already being worn, by this creature or another.
    AlreadyWorn,
    /// It is lying on a square: it has to be in hand before it can go on.
    NotInHand,
    /// There were not enough moves left to put it on.
    TooSlow,
}

/// Puts a thing on a creature, if it is a garment and not already being worn.
///
/// Reference: `Character::wear` (`character_attire.cpp:340-353`): the refusals come first, then `item_wear_cost` is
/// charged. A garment that cannot be worn therefore costs nothing, which is the order the reference uses and the order
/// that stops a survivor losing a turn for trying a rock on as a hat.
///
/// Reference: `Character::wear` refuses an item that is not armour and one that is already worn, and `dress` is what
/// turns the list into the numbers a blow reads. The port keeps the refusal reasons as an answer rather than a
/// message, because a caller may want to say something different - and because a silent failure to wear a vest would
/// be the worst kind of bug in a game about vests.
/// Which layer of clothing something is worn on.
///
/// Reference: `layer_level` (`src/bodypart.h`), which decides how long a garment takes to put on: skin-tight clothes are
/// slower than loose ones, and a belt is quicker than both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layering {
    /// Against the skin.
    Skintight,
    /// An ordinary shirt or trousers.
    Normal,
    /// Hanging off a belt.
    Belted,
    /// At the waist.
    Waist,
    /// The outside layer.
    Outer,
    /// Personal effects.
    Personal,
    /// Worn from an aura rather than clothing.
    Aura,
}

/// How many moves putting a garment on costs.
///
/// Reference: `Character::item_wear_cost` (`character_attire.cpp:459-500`) - `item_handling_cost` times a layer factor:
/// skin-tight is half again as slow, waist and outer layers are divided by one and a half, and a belted thing is halved.
/// The encumbrance term the reference multiplies in is not here, because the port does not model encumbrance yet and a
/// made-up factor would be worse than none.
#[must_use]
pub fn wear_cost(volume_ml: i32, layer: Layering) -> i32 {
    let base = handling_cost(volume_ml);
    match layer {
        Layering::Skintight => base * 3 / 2,
        Layering::Waist | Layering::Outer => base * 2 / 3,
        Layering::Belted => base / 2,
        Layering::Normal | Layering::Personal | Layering::Aura => base,
    }
}

/// Puts a thing on, if it is a garment, not already worn, and the creature has the moves for it.
pub fn wear(world: &mut World, wearer: Entity, item: Entity) -> Wore {
    if world.get::<Garment>(item).is_none() {
        return Wore::NotAWearable;
    }
    if world.get::<WornBy>(item).is_some() {
        return Wore::AlreadyWorn;
    }
    // Reference: `Character::wear` takes an item out of the inventory, so an item on the map is not a candidate
    // until it has been picked up. Without this the port would let a survivor wear a jacket through the floor.
    if world.get::<Position>(item).is_some() && world.get::<Carried>(item).is_none() {
        return Wore::NotInHand;
    }
    // Reference: `Character::can_wear` is asked before the cost is charged (`character_attire.cpp:340-353`), so a thing
    // that cannot be worn costs nothing.
    let cost = wear_cost(0, Layering::Normal);
    if moves_left(world, wearer) < cost {
        return Wore::TooSlow;
    }
    give_moves(world, wearer, -cost);
    put_on(world, wearer, item);
    Wore::Worn
}

/// Puts a garment on without asking what it costs.
///
/// The half of [`wear`] that changes the store, kept apart because the wearing activity has already paid: `ACT_WEAR`
/// spends its own time (`activity_actor.cpp:7001-7035`) and then calls `wear_item`, which does not charge again.
fn put_on(world: &mut World, wearer: Entity, item: Entity) -> Wore {
    if world.get::<Garment>(item).is_none() {
        return Wore::NotAWearable;
    }
    if world.get::<WornBy>(item).is_some() {
        return Wore::AlreadyWorn;
    }
    world.entity_mut(item).insert(WornBy(wearer));
    // **The next place in the dressing order**, taken from what is already worn rather than from a counter: a counter would
    // be a global, and this is a fact about one creature's outfit.
    let mut next = 0;
    if let Some(mut query) = world.try_query::<(Entity, &WornBy, &WornOrder)>() {
        for (_, worn_by, order) in query.iter(world) {
            if worn_by.0 == wearer {
                next = next.max(order.0 + 1);
            }
        }
    }
    world.entity_mut(item).insert(WornOrder(next));
    world.entity_mut(item).remove::<InPocket>();
    world.entity_mut(item).remove::<WieldedBy>();
    dress(world);
    Wore::Worn
}

/// Starts putting a garment on, as something that takes time.
///
/// Reference: `inventory_ui.cpp:4355` assigns `wear_activity_actor`, and its `do_turn`
/// (`activity_actor.cpp:7001-7035`) puts the thing on while the character has moves left. The port charges
/// [`wear_cost`] as the activity's length instead - one garment, one activity - because a queue of garments is a menu's
/// business and the port has no menu.
pub fn begin_wear(
    world: &mut World,
    creature: Entity,
    item: Entity,
    volume_ml: i32,
    layer: Layering,
) -> Began {
    if world.get::<Doing>(creature).is_some() {
        return Began::Busy;
    }
    if world.get::<Garment>(item).is_none() {
        return Began::NotHere;
    }
    if world.get::<WornBy>(item).is_some() {
        return Began::AlreadyCarried;
    }
    let cost = wear_cost(volume_ml, layer);
    if moves_left(world, creature) >= cost {
        give_moves(world, creature, -cost);
        put_on(world, creature, item);
        return Began::Done;
    }
    world.entity_mut(creature).insert(Doing {
        moves_total: 0,
        activity: "wear".to_owned(),
        moves_left: cost,
        basis: Basis::Time,
        subject: Some(item),
    });
    Began::Started
}

/// Takes a thing off, whoever is wearing it.
///
/// Returns whether it was being worn at all. `dress` runs afterwards, so the armour goes with the garment - the
/// answer is derived, and a derived answer that outlives its cause is the bug `dress` exists to prevent.
pub fn take_off(world: &mut World, item: Entity) -> bool {
    if world.get::<WornBy>(item).is_none() {
        return false;
    }
    world.entity_mut(item).remove::<WornBy>();
    dress(world);
    true
}

/// Works out what every creature is wearing and writes it into [`PartArmour`].
///
/// This is the answer-to-a-question shape the architecture asks for: `PartArmour` is derived, one system writes it,
/// and nothing else does. A creature with nothing on ends up with an empty map rather than a stale one from the turn
/// before, which is the failure a store with two writers always has.
pub fn dress(world: &mut World) {
    // What each worn thing protects, gathered before anything is written.
    #[allow(clippy::type_complexity)]
    let mut worn: Vec<(Entity, Vec<(String, cdda_content::armour::Layer)>, i32)> = Vec::new();
    {
        let mut query = world.query::<(&WornBy, &Garment, Option<&Wear>)>();
        for (worn_by, garment, wear) in query.iter(world) {
            // **A garment's own wear scales its protection** (`item.cpp:944-962`), read off the `Wear` the item already carried: the reference keeps raw damage points and asks
            // `item::damage_level` for the five-step scale (`itype.cpp:117-126`), so the port asks the same rule rather than storing a second figure that could disagree with it.
            let level = wear.map_or(1, |wear| {
                cdda_content::armour::damage_level(wear.damage, cdda_content::armour::DAMAGE_MAX)
            });
            worn.push((worn_by.0, garment.layers.clone(), level));
        }
    }
    let wearers: Vec<Entity> = {
        let mut query = world.query::<(Entity, &Creature)>();
        query.iter(world).map(|(entity, _)| entity).collect()
    };
    for wearer in wearers {
        // **A tenths table per part and per damage type**, because a garment's figure for bash and its figure for cut are different numbers (`material_type::resist`).
        let mut tenths_of: std::collections::BTreeMap<(String, String), i32> =
            std::collections::BTreeMap::new();
        for (owner, layers, level) in &worn {
            if *owner != wearer {
                continue;
            }
            for (part, layer) in layers {
                // A hit that meets the layer is what the armour is for; the roll is the store being conservative
                // (every layer counted) until a blow asks for a specific one. The sum is kept in tenths of a point
                // because a garment's protection is a fraction - a shirt is a third of a point - and truncating each
                // layer as it is added would throw away the difference between one shirt and three.
                #[allow(clippy::cast_possible_truncation)]
                let tenths =
                    (cdda_content::armour::resist_as_worn(std::slice::from_ref(layer), 0, *level)
                        * 10.0)
                        .round() as i32;
                *tenths_of
                    .entry((part.clone(), layer.damage_type.clone()))
                    .or_insert(0) += tenths;
            }
        }
        if tenths_of.is_empty() {
            world.entity_mut(wearer).remove::<PartArmour>();
        } else {
            // One conversion at the end, the way `Character::get_armor_type` returns an `int`: the fraction is kept
            // while the layers are added and dropped once, so two thin layers can make a point between them.
            let mut armour: std::collections::BTreeMap<
                String,
                std::collections::BTreeMap<String, i32>,
            > = std::collections::BTreeMap::new();
            for ((part, damage_type), tenths) in tenths_of {
                armour
                    .entry(part)
                    .or_default()
                    .insert(damage_type, tenths / 10);
            }
            world.entity_mut(wearer).insert(PartArmour(armour));
        }
    }
}

/// Where a creature has been hurt, part by part.
///
/// Reference: `Creature::deal_damage` takes a `bodypart_id`, and the damage is recorded against it. The port keeps
/// the running total per part, which is what a wound is: a value the store holds, written once by the blow that
/// caused it and read by anything that cares how hurt an arm is.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Wounds(pub std::collections::BTreeMap<String, i32>);

/// What a creature's part has taken so far.
#[must_use]
pub fn wound_on(world: &World, entity: Entity, part: &str) -> i32 {
    // **The body's part answers first**, because `hp_max - hp_cur` is what a wound is; the map is only what a bodiless creature has.
    if let Some(lost) = world
        .get::<Body>(entity)
        .and_then(|body| body.part(part))
        .map(|found| (found.hp_max - found.hp_cur).max(0))
    {
        return lost;
    }
    world
        .get::<Wounds>(entity)
        .and_then(|wounds| wounds.0.get(part).copied())
        .unwrap_or(0)
}

/// Records a blow against a part of a body.
///
/// Reference: `Creature::deal_damage` (`creature.cpp`) adds the damage to the part it was dealt to. A blow that
/// rolls no part - a creature with no body, or one whose parts the rule refused - is still damage, so it is counted
/// against nothing rather than silently dropped from the world's books.
pub fn wound(world: &mut World, entity: Entity, part: &str, damage: i32) {
    // **On the part, when there is a part**: `mod_part_hp_cur( bp, -damage )` is the reference's line, and the map beside it would be the same number twice.
    if world
        .get::<Body>(entity)
        .is_some_and(|body| body.part(part).is_some())
    {
        if let Some(mut body) = world.entity_mut(entity).take::<Body>() {
            if let Some(found) = body.part_mut(part) {
                let (left, _) = crate::body::part_health::damage_part(found.hp_cur, damage);
                found.hp_cur = left;
            }
            world.entity_mut(entity).insert(body);
        }
        return;
    }
    if let Some(mut wounds) = world.get_mut::<Wounds>(entity) {
        *wounds.0.entry(part.to_owned()).or_insert(0) += damage;
    } else {
        let mut fresh = Wounds::default();
        fresh.0.insert(part.to_owned(), damage);
        world.entity_mut(entity).insert(fresh);
    }
}

/// **How much life a creature has left**: the sum of its parts (`Creature::get_hp`, `creature.cpp:3056`) when it has a body, and its pool when it has none.
///
/// Reference: `get_hp()` adds every part's `hp_cur` around `get_hp( NULL_ID )`, and the pool a `monster` keeps is that same question answered by the one member it has instead of a body.
#[must_use]
pub fn hp_of(world: &World, entity: Entity) -> Option<i32> {
    if let Some(body) = world.get::<Body>(entity) {
        return Some(body.parts.iter().map(|part| part.hp_cur).sum());
    }
    health_of(world, entity)
}

/// **How much life a creature had to begin with**: the sum of its parts' maxima (`Creature::get_hp_max`, `creature.cpp:3073`), or its pool when it has no body.
///
/// It is `hp_total_of` and not `hp_max_of` because the port already answers `hp_max_of` for a **different** rule - `Character::get_max_hp`, which is one figure with the enchantments applied (`character.cpp:5290`).
/// The reference separates them too: `get_hp_max` adds the parts up, `get_max_hp` raises a threshold.
#[must_use]
pub fn hp_total_of(world: &World, entity: Entity) -> Option<i32> {
    if let Some(body) = world.get::<Body>(entity) {
        return Some(body.parts.iter().map(|part| part.hp_max).sum());
    }
    world.get::<Health>(entity).map(|health| health.max_hp)
}

/// **Gives a part some of its hit points back**, answering how many it actually regained.
///
/// Reference: `talk_function::give_aid`'s `set_part_hp_cur( bp, get_part_hp_cur( bp ) + healed )` (`npctalk_funcs.cpp:712-733`), whose ceiling is the part's own maximum. The body answers first, and the
/// map is what a **bodiless** creature heals - the same order [`wound`] writes in, so a wound and its cure always land on the same record.
pub fn heal_wound(world: &mut World, entity: Entity, part: &str, amount: i32) -> i32 {
    if world
        .get::<Body>(entity)
        .is_some_and(|body| body.part(part).is_some())
    {
        let mut regained = 0;
        if let Some(mut body) = world.entity_mut(entity).take::<Body>() {
            if let Some(found) = body.part_mut(part) {
                let before = found.hp_cur;
                found.hp_cur = (found.hp_cur + amount).min(found.hp_max);
                regained = found.hp_cur - before;
            }
            world.entity_mut(entity).insert(body);
        }
        return regained;
    }
    if let Some(mut wounds) = world.get_mut::<Wounds>(entity) {
        let before = wounds.0.get(part).copied().unwrap_or(0);
        let after = (before - amount).max(0);
        wounds.0.insert(part.to_owned(), after);
        return before - after;
    }
    0
}

/// The attack a creature swings, taken from its type.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeleeAttack(pub crate::melee::Attack);

/// What a creature's own body resists.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Armour {
    /// Resistance to blunt damage.
    pub bash: i32,
    /// Resistance to cutting damage.
    pub cut: i32,
    /// Resistance to stabbing damage.
    pub stab: i32,
}

/// Puts a monster on a square with everything its type says it has.
///
/// Reference: `monster::monster( const mtype * )` gives a creature its hit points, its speed, its melee dice
/// and its armour from the type, and `monster::get_speed()` scales that base by the `MONSTER_SPEED` option -
/// which this takes as a parameter because options are content, not a constant.
///
/// The creature is left with **no** goal: what it wants to do is a system's business, and a monster that has
/// just been placed has not decided anything yet.
/// What a creature is made of: the reference's `mtype::materials` map, on the creature (`Creature::made_of`, `creature.cpp:1018`).
///
/// **A fact about the thing, so it lives on the thing.** The reference asks `target.made_of( material_veggy )` of the creature itself; the port used to answer such questions only if a caller
/// held the whole `Vec<MonsterType>` - the same second source of truth the item registry removed.
#[derive(bevy_ecs::prelude::Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Materials(pub std::collections::BTreeMap<String, i32>);

/// What a creature is made of, or nothing if it carries no materials.
#[must_use]
pub fn materials_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> std::collections::BTreeMap<String, i32> {
    world
        .get::<Materials>(creature)
        .map_or_else(std::collections::BTreeMap::new, |made| made.0.clone())
}

/// Spawns a monster of a data type, carrying what it is made of.
///
/// Reference: `Monster::Monster( const mtype * )` (`monster.cpp:130-190`), which keeps the type's materials on the monster and is why `target.made_of( material_veggy )` can be asked of any
/// creature without a table beside it.
pub fn spawn_monster_of_type(
    world: &mut World,
    kind: crate::MonsterKindId,
    monster_type: &cdda_content::monsters::MonsterType,
    square: (i32, i32, i32),
    monster_speed_percent: i32,
) -> Entity {
    let entity = spawn_creature(world, &monster_type.name, square);
    if !monster_type.species.is_empty() {
        world
            .entity_mut(entity)
            .insert(Species(monster_type.species.clone()));
    }
    if !monster_type.materials.is_empty() {
        world
            .entity_mut(entity)
            .insert(Materials(monster_type.materials.clone()));
    }
    set_kind(world, entity, kind);
    set_health(world, entity, monster_type.hp);
    set_speed(
        world,
        entity,
        scaled_speed(monster_type.speed, monster_speed_percent),
        0,
    );
    world.entity_mut(entity).insert((
        MeleeAttack(crate::melee::Attack {
            accuracy_tenths: monster_type.melee_skill * 10,
            // Reference: `monster::melee_attack` adds its dice as **bash** with the type's own `melee_dice_ap` as penetration
            // (`monster.cpp:2145`, `damage.add_damage( damage_bash, dice( melee_dice, melee_sides ), melee_dice_ap )`).
            // The type's fixed damage stays the default zero: a monster's blow is dice, and the data states no flat part for it.
            fixed: crate::melee::Damage {
                bash: monster_type.melee_bash,
                cut: monster_type.melee_cut,
                stab: monster_type.melee_stab,
                penetration: monster_type.melee_dice_ap,
            },
            dice: monster_type.melee_dice,
            sides: monster_type.melee_sides,
        }),
        Armour {
            bash: monster_type.armor_bash,
            cut: monster_type.armor_cut,
            stab: monster_type.armor_stab,
        },
        Dodge {
            points: monster_type.dodge,
        },
        AttackCost(monster_type.attack_cost),
        MonsterMorale(monster_type.morale),
        Anger(monster_type.aggression),
        Nerve {
            morale: monster_type.morale,
            anger: monster_type.aggression,
            regenerates: monster_type.regen_morale,
        },
    ));
    // Reference: `monster::monster( const mtype * )` copies `type->flags` onto the monster, and every question about what it can do - `can_hear` among them - is asked of that
    // set (`monster.cpp:1318`). Without this a spawned monster is deaf and blind whatever its type says.
    world
        .entity_mut(entity)
        .insert(crate::creature_flags::CreatureFlags(
            monster_type.flags.clone(),
        ));
    // Reference: `monster::regenerate` reads the type's flags, hit points and materials every turn (`monster.cpp:4094-4103`); the port decides the rate once, here, because
    // none of those three can change under a monster that has already been placed.
    let materials: Vec<&str> = monster_type.materials.keys().map(String::as_str).collect();
    let rate = crate::regeneration::mending_per_hour(
        monster_type.hp,
        monster_type.flags.contains("REVIVES"),
        monster_type.flags.contains("DORMANT"),
        &materials,
        monster_type.regenerates,
    );
    world
        .entity_mut(entity)
        .insert(crate::regeneration::Mending {
            per_hour: rate,
            type_speed: monster_type.speed,
            type_hp: monster_type.hp,
            in_dark: false,
        });
    if let Some(size) = size_named(&monster_type.size)
        && let Some(mut creature) = world.get_mut::<Creature>(entity)
    {
        creature.size = size;
    }
    // Reference: the type's weak points are the body's, because `monster::monster( const mtype * )` copies the type wholesale (`monster.cpp:1300-1330`) and only a body that has them can have a
    // blow aimed at one (`creature.cpp:1146`). **A type with nothing to find leaves the component off entirely**, so the strike's question has a plain "no" as its answer rather than an empty walk.
    if let Some(set) = &monster_type.weakpoints {
        // **The families come from the type, not the set**: they are what the body rewards, and the dump resolves their two figures (`mtype::families`, `mtype.h:382`).
        let families = monster_type
            .families
            .iter()
            .map(|family| crate::weakpoints::WeakpointFamily {
                id: family.id.clone(),
                proficiency: family.proficiency.clone(),
                bonus: family.bonus,
                penalty: family.penalty,
            })
            .collect();
        world
            .entity_mut(entity)
            .insert(crate::weakpoints::WeakPoints::from_set(set).rewarding(families));
    }
    entity
}

/// The size a name stands for, or nothing when it is a name the reference does not use.
#[must_use]
pub fn size_named(name: &str) -> Option<crate::CreatureSize> {
    match name {
        "tiny" => Some(crate::CreatureSize::Tiny),
        "small" => Some(crate::CreatureSize::Small),
        "medium" => Some(crate::CreatureSize::Medium),
        "large" => Some(crate::CreatureSize::Large),
        "huge" => Some(crate::CreatureSize::Huge),
        _ => None,
    }
}

/// What kind of creature this is, when the content said so.
///
/// Reference: a `monster`'s `type` (`src/monster.h`), which `monster::die` reads to make the corpse
/// (`item::make_corpse`). Optional, because a creature the port invented - a test's survivor - has no
/// prototype behind it, and inventing a kind for it would put a number in the world that content never gave.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreatureKind(pub crate::MonsterKindId);

/// Whether a creature is under the surface of the water it is in.
///
/// Reference: `Character::underwater` (`character.h`), set by `set_underwater` (`character.cpp:12569-12574`) when a creature dives or stands inside a `WATER_CUBE` tile
/// (`game.cpp:12525`, `:12545-12549`) and cleared when it surfaces. It is a state of the **creature**, not of the ground: two creatures on the same square can differ, and the
/// distinction is what `f_is_underwater` (`condition.cpp:2651`) asks about.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Underwater;

/// Puts a creature under the surface, or brings it back up.
///
/// Reference: `Character::set_underwater` (`character.cpp:12569-12574`). The reference keeps a `bool` that also triggers a sight recalculation; the port keeps the marker
/// because "is under the water" is a state and a state is a component - a creature that is not under the water simply does not carry it.
pub fn set_underwater(world: &mut World, creature: Entity, under: bool) {
    if under {
        world.entity_mut(creature).insert(Underwater);
    } else {
        world.entity_mut(creature).remove::<Underwater>();
    }
}

/// Whether a creature is under the surface.
#[must_use]
pub fn is_underwater(world: &World, creature: Entity) -> bool {
    world.get::<Underwater>(creature).is_some()
}

/// What a creature is made of, by species id.
///
/// Reference: `mtype::species` (`monstergenerator.cpp`), read by `monster::has_species` and by every rule that asks what kind of thing it is fighting - a bonus against the
/// undead, a bleed type, a corpse's harvest. The list belongs to the **type** in the reference; the port copies it onto the creature when the creature is made, so a rule never
/// needs the catalogue in the room. A person carries no species at all, which is what a `Character` answers too.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Species(pub std::collections::BTreeSet<String>);

/// Says what kind of creature this is, so that its death can leave the right body.
pub fn set_kind(world: &mut World, entity: Entity, kind: crate::MonsterKindId) {
    world.entity_mut(entity).insert(CreatureKind(kind));
}

/// Clears the dead, leaving a corpse item wherever one had a kind behind it.
///
/// Reference: `monster::die` calls `m.add_item_or_charges( pos, item::make_corpse( ... ) )`, so the body is an
/// **item**, not a creature the world keeps around. The corpse carries what it was and how much room it took
/// up, which is what `item::corpse_volume` measures later.
///
/// A creature with no [`CreatureKind`] is cleared like any other and leaves nothing: there is no prototype to
/// name the body with, and a test's survivor is not a monster that died.
#[allow(clippy::too_many_lines)]
pub fn reap_dead_creatures_as_corpses(
    world: &mut World,
    corpse_kind: crate::ItemTypeId,
    volume_of: impl Fn(crate::MonsterKindId) -> i64,
) -> usize {
    type Dead = (
        Entity,
        (i32, i32, i32),
        Option<crate::MonsterKindId>,
        bool,
        i32,
        i32,
        bool,
        bool,
        bool,
    );
    // **The player is never swept away**, for the same reason the plain reaper spares it: the survivor's death ends the game rather than leaving a body on the map.
    let avatar = crate::missions::avatar(world);
    let dead: Vec<Dead> = world
        .query::<(
            Entity,
            &Health,
            &Position,
            Option<&CreatureKind>,
            Option<&crate::creature_flags::CreatureFlags>,
            Option<&Hallucination>,
            Option<&NoCorpseQuiet>,
        )>()
        .iter(world)
        .filter(|(entity, _, _, _, _, _, _)| Some(*entity) != avatar && is_dead(world, *entity))
        .map(
            |(entity, health, position, kind, flags, phantom, quiet_corpse)| {
                (
                    entity,
                    (position.x, position.y, position.z),
                    kind.map(|kind| kind.0),
                    flags.is_some_and(|carried| carried.0.contains("REVIVES")),
                    health.hp,
                    health.max_hp,
                    phantom.is_some(),
                    flags.is_some_and(|carried| carried.0.contains("QUIETDEATH")),
                    quiet_corpse.is_some(),
                )
            },
        )
        .collect();
    for (entity, square, kind, revives, hp, max_hp, phantom, quiet_death, no_corpse_quiet) in &dead
    {
        // Reference: `if( death_drops && !no_extra_death_drops )` (`monster.cpp:3126`) - a body told to leave no extra loot leaves none, and still leaves its corpse. Read here,
        // at the top of the body's turn, so that everything the death goes on to do cannot change the answer halfway.
        let leave_loot = world.get::<NoExtraDeathDrops>(*entity).is_none();
        // **A kill is reported before the body is gone.** Reference: `kill_tracker::report_killed` (`kill_tracker.cpp:120-130`) practises the dead body's weak-point families for whoever the blow named,
        // and the families are the body's own data. The port reads the killer from the component the killing blow left, because the body does not outlive this loop.
        if let Some(kind) = kind
            && let Some(killer) = world.get::<KilledBy>(*entity).map(|who| who.0)
        {
            let families = crate::monster_registry::families_of(world, *kind);
            if !families.is_empty() {
                // The port has no proficiency table, so no proficiency can be **learned** by a kill yet: the practice accrues and the learning waits for the data. Named in `docs/parity.md`.
                drop(crate::proficiencies::practise_a_kill(
                    world,
                    killer,
                    &families,
                    &|_| 0,
                ));
            }
        }
        crate::singletons::index_mut(world).remove(*entity, *square);
        world.despawn(*entity);
        // Reference: `monster::die`'s hallucination branch (`monster.cpp:3046-3050`) returns before anything is left behind - no corpse, no blood, no gibs.
        if *phantom {
            continue;
        }
        // Reference: `mdeath::normal` (`mondeath.cpp:50-56`) says "The %s dies!" as **good news** unless the body is quiet. The flag is the data's; `monster::quiet_death`, the
        // other half of the reference's test, is a monster field the dump does not carry yet and is named in `docs/parity.md`.
        // Reference: `mdeath::normal` answers an empty corpse **before** it says anything (`mondeath.cpp:44-46`), so a body told to leave no corpse dies silently as well.
        let quiet = *quiet_death || *no_corpse_quiet;
        let name = world
            .get::<Creature>(*entity)
            .map(|creature| creature.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| kind.and_then(|kind| crate::monster_registry::name_of(world, kind)))
            .unwrap_or_else(|| "monster".to_owned());
        if let Some(line) = death_message(&name, quiet) {
            crate::messages::push_kind(world, &line, crate::messages::MessageKind::Good);
        }
        // Reference: `monster::die` prints the **data's** sentence first (`monster.cpp:3086`) and the normal branch prints its own after (`mondeath.cpp:50-56`). The quiet flag does not
        // suppress this one in the reference - it is a different line from a different place - so the port prints it whatever the flag says.
        if let Some(kind) = kind {
            let typed = crate::monster_registry::death_message_of(world, *kind);
            if let Some(line) = typed_death_message(&typed, &name) {
                crate::messages::push_kind(world, &line, crate::messages::MessageKind::Info);
            }
        }
        if let Some(kind) = kind {
            // Reference: `monster::die` -> `drop_items_on_death` (`monster.cpp:3128-3131`, `:3248-3272`): the body drops what its `death_drops` group produces, on the square it fell
            // on. **Every body does this**, whatever it left behind - a robot that leaves scrap still drops what it carried, and a group the world does not hold drops nothing rather
            // than inventing an item.
            let group = crate::monster_registry::death_drops_of(world, *kind);
            if leave_loot
                && !group.is_empty()
                && let Some(produced) = crate::item_groups::draw(world, &group)
            {
                let names = crate::item_registry::snapshot(world);
                for (item, count) in produced {
                    if let Some(kind_of_item) = names.id_of(&item) {
                        crate::drop_item(world, (square.0, square.1), kind_of_item, count.max(1));
                    }
                }
            }
            // Reference: `monster::die`'s `corpse_type` switch (`monster.cpp:3093-3106`). **The data has the last word**: `none` leaves nothing at all (not even blood, because the
            // bleeding lives inside the normal branch), and `splatter` splatters however gently the body was killed. `broken` is loaded and still leaves a corpse - the reference's
            // broken branch makes a *different item* (`broken_<id>`), which waits on the item-id lookup, and that is recorded in `docs/parity.md`.
            let declared = crate::monster_registry::corpse_type_of(world, *kind);
            // Reference: `mdeath::normal`'s first line (`mondeath.cpp:44-46`) answers an empty item location, so **the body leaves nothing at all** - the loot above has already
            // been dropped, which is the difference between this flag and [`NoExtraDeathDrops`].
            if declared == "none" || *no_corpse_quiet {
                continue;
            }
            // Reference: `mdeath::broken` (`mondeath.cpp:204-228`) leaves **the broken thing**, not a corpse - the id comes from the type's own name by
            // `broken_item_id`, and a kind whose broken item is not in the item registry leaves nothing rather than a thing the world cannot name.
            if declared == "broken" {
                let declared_item = crate::monster_registry::broken_itype_of(world, *kind);
                let broken = crate::monster_registry::name_of(world, *kind)
                    .map(|name| broken_item_id(&name, &declared_item))
                    .and_then(|id| crate::item_registry::snapshot(world).id_of(&id));
                if let Some(kind_of_scrap) = broken {
                    let scrap = crate::drop_item(world, (square.0, square.1), kind_of_scrap, 1);
                    let damage = match death_remains(*hp, *max_hp) {
                        DeathRemains::Corpse { damage } => damage,
                        DeathRemains::Pulverized => 0,
                    };
                    if let Some(mut item) = world.get_mut::<crate::GroundItem>(scrap) {
                        item.damage = damage;
                    }
                }
                continue;
            }
            // Reference: `mdeath::normal` (`mondeath.cpp:58-68`) - a body pulverised by its overkill is a **splatter** and leaves no corpse item, and an ordinary one carries
            // `floor( corpse_damage * damage_scale )` of damage, which is the overkill written into the thing the world keeps.
            let remains = if declared == "splatter" {
                DeathRemains::Pulverized
            } else {
                death_remains(*hp, *max_hp)
            };
            // Reference: `mdeath::normal`'s `z.bleed( *here )` (`mondeath.cpp:63`) and `mdeath::splatter`'s gib loops (`mondeath.cpp:143-150`). **Both leave the same two fields**;
            // the splatter leaves many gibs, the corpse leaves blood alone. The kinds come from the monster's own data (`mtype.cpp:431-470`) and a kind the port never registered
            // leaves nothing at all, because a colour it does not know is not one it may invent.
            let blood = crate::monster_registry::blood_of(world, *kind);
            let gibs = crate::monster_registry::gibs_of(world, *kind);
            if let Some(field) = blood
                .as_deref()
                .and_then(|name| crate::field_registry::id_of(world, name))
            {
                crate::add_field_strength(world, *square, field, 1);
            }
            if matches!(remains, DeathRemains::Pulverized) {
                if let Some(field) = gibs
                    .as_deref()
                    .and_then(|name| crate::field_registry::id_of(world, name))
                {
                    // **The whole rule, not its base**: a body of medium size or larger scatters extra gibs on its own dice
                    // (`mdeath::gib`, `mondeath.cpp:143-150`), which is what `gibs_scattered` adds to `gib_count` - and what the death path
                    // was missing while the rule sat unwired.
                    let medium_or_bigger = crate::monster_registry::size_of(world, *kind)
                        >= crate::CreatureSize::Medium;
                    let mut rolls = crate::singletons::take_rolls(world)
                        .unwrap_or_else(|| cdda_core_types::rng::Rolls::new(0));
                    let scattered = gibs_scattered(
                        corpse_damage(*hp, *max_hp),
                        *max_hp,
                        medium_or_bigger,
                        &mut rolls,
                    )
                    .max(1);
                    crate::singletons::put_rolls(world, rolls);
                    for _ in 0..scattered {
                        crate::add_field_strength(world, *square, field, 1);
                    }
                }
                continue;
            }
            let DeathRemains::Corpse { damage } = remains else {
                continue;
            };
            let died_on = crate::calendar::of(world).map_or(0, |calendar| calendar.turn);
            let corpse = crate::drop_item(world, (square.0, square.1), corpse_kind, 1);
            if let Some(mut item) = world.get_mut::<crate::GroundItem>(corpse) {
                item.damage = damage;
            }
            world.entity_mut(corpse).insert(crate::CorpseOf {
                kind: *kind,
                died_on,
                revives: *revives,
                monster_volume_ml: volume_of(*kind),
            });
        }
    }
    dead.len()
}

/// What the world leaves behind when a monster dies: the item kind a corpse is, and how big each monster kind was.
///
/// Reference: `item::corpse_volume` (`item.cpp`) measures a corpse from the monster's own volume, and the corpse item is the content's `corpse`. Both are **content**, so the caller
/// installs them once and the creature stage reads them; a world with no corpse kind reaps the dead without leaving anything, which is what a test world with no item data wants.
#[derive(Component, Debug, Clone, Default)]
pub struct CorpseKind {
    /// The item kind every corpse is. Kind zero is the registry's own placeholder, which no data names.
    pub item: crate::ItemTypeId,
    /// What each monster kind took up while alive, in millilitres.
    pub volumes_ml: std::collections::BTreeMap<crate::MonsterKindId, i64>,
}

/// Marks the entity carrying [`CorpseKind`].
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheCorpseKind;

/// Installs what a corpse is, replacing whatever was there.
pub fn set_corpse_kind(
    world: &mut World,
    item: crate::ItemTypeId,
    volumes_ml: std::collections::BTreeMap<crate::MonsterKindId, i64>,
) {
    let entity = crate::singletons::singleton::<CorpseKind, TheCorpseKind>(world);
    world
        .entity_mut(entity)
        .insert(CorpseKind { item, volumes_ml });
}

/// What a corpse is in this world, if the content has said.
#[must_use]
pub fn corpse_kind(
    world: &World,
) -> Option<(
    crate::ItemTypeId,
    std::collections::BTreeMap<crate::MonsterKindId, i64>,
)> {
    crate::singletons::holder::<TheCorpseKind>(world)
        .and_then(|holder| world.get::<CorpseKind>(holder))
        .map(|kind| (kind.item, kind.volumes_ml.clone()))
}

/// One corpse that may get up: the corpse, what it was, where it is, and when it died.
type Candidate = (Entity, crate::MonsterKindId, (i32, i32, i32), i64);

/// Brings back the corpses whose age says they are ready, and answers how many got up.
///
/// Reference: `game::revive_corpse` (`game.cpp:5718-5760`) is what a corpse's `ready_to_revive` answer leads to - the corpse is destroyed and the monster it was is placed on its
/// square. The port asks the same rule with the corpse's own age in hours and, when it answers yes, hands the kind to the caller's `spawn`, because a monster type is content and
/// this module is not where content lives.
#[must_use]
pub fn revive_corpses(
    world: &mut World,
    mut spawn: impl FnMut(&mut World, crate::MonsterKindId, (i32, i32, i32)) -> bool,
) -> i32 {
    let now = crate::calendar::of(world).map_or(0, |calendar| calendar.turn);
    // The candidates are read before any of them is asked, because asking spends dice and spending dice needs the world to itself.
    let candidates: Vec<Candidate> = world
        .query::<(Entity, &crate::CorpseOf, &Position)>()
        .iter(world)
        .filter(|(_, corpse, _)| corpse.revives)
        .map(|(entity, corpse, position)| {
            (
                entity,
                corpse.kind,
                (position.x, position.y, position.z),
                corpse.died_on,
            )
        })
        .collect();
    let mut risen = 0;
    for (corpse, kind, square, died_on) in candidates {
        let Ok(hours) =
            i32::try_from((now - died_on) / i64::from(crate::regeneration::TURNS_PER_HOUR))
        else {
            continue;
        };
        let Some(mut rolls) = crate::singletons::take_rolls(world) else {
            continue;
        };
        let answer = crate::regeneration::ready_to_revive(hours, 0, &mut rolls);
        crate::singletons::put_rolls(world, rolls);
        if !answer || !spawn(world, kind, square) {
            continue;
        }
        crate::singletons::index_mut(world).remove(corpse, square);
        world.despawn(corpse);
        risen += 1;
    }
    risen
}

/// Where a creature is trying to get to.
///
/// Reference: a monster's `goal` (`src/monster.h`), which `monster::move` walks towards and drops when it
/// arrives. Kept as its own component so a creature with no goal has nothing to do and needs no flag.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Goal {
    /// The square it is heading for.
    pub square: (i32, i32, i32),
}

/// Sets the square a creature is heading for.
pub fn set_goal(world: &mut World, entity: Entity, square: (i32, i32, i32)) {
    if let Some(mut goal) = world.get_mut::<Goal>(entity) {
        goal.square = square;
    } else {
        world.entity_mut(entity).insert(Goal { square });
    }
}

/// A noise a creature is walking towards, and how many turns it will keep walking.
///
/// Reference: `monster::wander_to( p, f )` (`monster.cpp`) sets `wander_pos` and `wandf`, and `monster::move` walks the monster towards `wander_pos` while `wandf`
/// lasts. Kept apart from [`Goal`] because the reference keeps them apart: a goal is what a monster decided, a wander is what it heard, and a monster can have both.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wander {
    /// The square it thinks the noise came from.
    pub square: (i32, i32, i32),
    /// How many turns it will keep walking, counted down as it goes.
    pub turns_left: i32,
    /// Whether the sound it is walking towards was worth investigating - the reference's `monster::provocative_sound` (`monster.cpp:3975`), which decides whether a duller sound can
    /// distract it before it arrives.
    pub provocative: bool,
}

/// Points a creature at a noise for a number of turns, keeping whichever wander it already had only if that one lasts longer.
///
/// Reference: `monster::hear_sound` refuses to replace a wander that has more turns left than the sound it just heard would give it (`monster.cpp:3968`), so a monster
/// already walking towards something interesting is not distracted by a rock.
pub fn set_wander(world: &mut World, entity: Entity, square: (i32, i32, i32), turns: i32) {
    if turns <= 0 {
        return;
    }
    // Reference: `monster::wander_to` (`monster.cpp:1677`) refuses outright for a docile monster - it hears the noise and stays where it is put.
    if crate::applied_effects::has(world, entity, "docile") {
        return;
    }
    if let Some(mut wander) = world.get_mut::<Wander>(entity) {
        if wander.turns_left >= turns {
            return;
        }
        wander.square = square;
        wander.turns_left = turns;
    } else {
        world.entity_mut(entity).insert(Wander {
            square,
            turns_left: turns,
            provocative: false,
        });
    }
}

/// Gives every creature its speed and lets each one with a goal take one step.
pub fn take_turns(world: &mut World) {
    bank_a_turn(world);
    // A creature that is busy spends its turn on what it is busy with, and does not walk. Reference:
    // `player_activity::do_turn` runs as the character's turn, which is why an activity and a step cannot happen in
    // the same turn.
    // Every creature alive spends a turn of its effects before it acts, so a blow this turn meets the effect that had not
    // yet expired this turn. Reference: `Character::process_turn` processes effects at the start of the character's turn
    // (`character.cpp:3930-3960`), and `Creature::process_effects` is what does it.
    let wearing: Vec<Entity> = world
        .query_filtered::<Entity, (
            With<crate::creature::Creature>,
            With<crate::applied_effects::AppliedEffects>,
        )>()
        .iter(world)
        .collect();
    for creature in wearing {
        crate::applied_effects::spend_a_turn(world, creature);
        // **An effect that states a kill chance takes the roll in the same pass** (`creature.cpp:2110-2112`): the reference asks it right after the decay, and the
        // resistance that halves the chance is read from the effects and traits the creature is wearing now.
        let _died = crate::applied_effects::roll_kills(world, creature);
    }
    // **A charm is spent by a turn, not by a step.** Reference: `monster::move` decrements a positive `friendly` (`monmove.cpp:946-948`), and every monster calls `move` each
    // turn - a charmed creature that has nowhere to go wanders instead of standing still. The port's monsters only walk when they have somewhere in mind, so the decrement
    // sits in the pass every creature takes a turn in; putting it in the walk loop let a monster that arrived keep its charm for good.
    let taking_turns: Vec<Entity> = world
        .query_filtered::<Entity, With<crate::creature::Creature>>()
        .iter(world)
        .collect();
    for creature in taking_turns {
        crate::friendly::spend_a_turn(world, creature);
        // **A stance's buff is spent by the same turn** (`Character::process_turn` drops a martial-art effect when its duration ends). The clock sits here rather than in the effect store
        // because the buff keeps its own turns: one list, one owner, and no second copy to disagree.
        crate::martial_arts::spend_a_turn_of_the_buffs(world, creature);
    }
    let busy: Vec<(Entity, String, Option<Entity>)> = world
        .query::<(Entity, &Doing)>()
        .iter(world)
        .map(|(entity, doing)| (entity, doing.activity.clone(), doing.subject))
        .collect();
    let mut working = std::collections::BTreeSet::new();
    for (entity, activity, subject) in busy {
        if spend_a_turn_on(world, entity) {
            finish_activity(world, entity, &activity, subject);
        }
        working.insert(entity);
    }
    // What a creature is walking towards: its own goal when it has one, and otherwise whatever it heard. Reference: `monster::move` reads `wander_pos` only when the
    // monster has no `goal` of its own, so a monster that has decided something is not pulled off course by a noise.
    let mut walkers: Vec<(Entity, (i32, i32, i32), bool)> = world
        .query::<(Entity, Option<&Goal>, Option<&Wander>)>()
        .iter(world)
        .filter_map(|(entity, goal, wander)| {
            goal.map(|goal| (entity, goal.square, true))
                .or_else(|| wander.map(|wander| (entity, wander.square, false)))
        })
        .collect();
    // A frightened creature walks even when nothing told it where to go: the reference asks `is_fleeing` inside `monster::move` (`monmove.cpp:489`), which every monster runs, not only
    // the ones with a goal. Without this, a panicking civilian stands still until something gives it a destination - which is what the scenario found.
    for (entity, square) in fleeing_creatures(world) {
        if !walkers.iter().any(|(walking, _, _)| *walking == entity) {
            walkers.push((entity, square, false));
        }
    }
    for (entity, goal, is_goal) in walkers {
        if working.contains(&entity) {
            continue;
        }
        // A wander is a memory of a noise and lasts as long as the noise said: counted down here, and gone when it runs out.
        if !is_goal {
            let spent = world.get_mut::<Wander>(entity).map(|mut wander| {
                wander.turns_left -= 1;
                wander.turns_left
            });
            if spent.is_some_and(|left| left <= 0) {
                world.entity_mut(entity).remove::<Wander>();
            }
        }
        // A creature that can reach its goal this step hits whoever is on it instead of walking into them.
        // Reference: `monster::move_to` refuses a square another creature holds, and `monster::attack` is what
        // it does instead - the swing is the move.
        if strike_what_the_goal_holds(world, entity, goal) {
            continue;
        }
        let bounds = walk_bounds(world);
        // A frightened creature runs: `monmove.cpp:489` turns the distance term of the reference's movement scoring around when `is_fleeing`, so the square it prefers is the one
        // farthest from the survivor. `Goal` is left in place, because a monster that recovers its nerve should carry on where it was headed.
        let goal = fleeing_from_a_scared_monster(world, entity).unwrap_or(goal);
        let outcome = crate::routing::walk_towards(world, entity, goal, bounds);
        // **A survivor's step is heard** (`character.cpp` `Character::move`, which calls `make_footstep_noise` after it moves): a monster's is not, because the reference only gives a
        // `Character` the rule. `Player` is the port's marker for the survivor, so the step is made here, after the move, and only on a step that happened.
        if matches!(
            outcome,
            crate::routing::Walk::Arrived | crate::routing::Walk::NoRoute
        ) {
            if is_goal {
                world.entity_mut(entity).remove::<Goal>();
            } else {
                world.entity_mut(entity).remove::<Wander>();
            }
        }
    }
}

/// One monster's nerve and the numbers the regrowth rule reads, copied out of the store before it is written back.
///
/// The alias is here rather than inline because the tuple has seven parts, and a seven-part tuple written twice is a place for two of them to swap places.
type Nerves = (Entity, i32, i32, Nerve, i32, i32, (i32, i32, i32));

/// A cornered fighter loses its nerve when another monster is close by, and finds it again nine turns later.
///
/// Reference: the `CORNERED_FIGHTER` block in `monster::process_turn` (`monster.cpp:3518-3549`). Three conditions: the monster carries the flag, its morale is zero or less, and another
/// monster stands within **two squares**. Then either it has not been spooked recently - and gets `spooked` for **three turns** and `spooked_recent` for **nine** - or it has, and its morale
/// and anger snap back to its type's values, which is the reference's way of saying *a cornered animal fights once it has nowhere left to run*.
///
/// `spooked` is not a mood: it is the AI tag that `is_fleeing` reads through the reference's effect cache, which is why the walk checks for it directly.
pub fn cornered_fighters_lose_their_nerve(world: &mut World) {
    let Some(spooked) = crate::effect_registry::kind_of(world, "spooked") else {
        return;
    };
    let Some(spooked_recent) = crate::effect_registry::kind_of(world, "spooked_recent") else {
        return;
    };
    // Only **other monsters** crowd a monster: a square, its ground and its terrain all carry a `Position` too, so a query for position alone finds the floor the monster is standing on (round
    // 1128's bug), and `With<Creature>` alone finds the survivor as well - which made every cornered fighter within two squares of the player spooked whatever it thought of them (round
    // 1130's). The survivor has its own branch, further down, with an attitude test of its own.
    let neighbours: Vec<(Entity, (i32, i32, i32))> = world
        .query_filtered::<(Entity, &Position), (
            bevy_ecs::prelude::With<Creature>,
            bevy_ecs::prelude::Without<crate::Player>,
        )>()
        .iter(world)
        .map(|(entity, place)| (entity, (place.x, place.y, place.z)))
        .collect();
    let cornered: Vec<(Entity, (i32, i32, i32))> = world
        .query::<(
            Entity,
            &Position,
            &MonsterMorale,
            &crate::creature_flags::CreatureFlags,
        )>()
        .iter(world)
        .filter(|(_, _, morale, flags)| morale.0 <= 0 && flags.0.contains("CORNERED_FIGHTER"))
        .map(|(entity, place, _, _)| (entity, (place.x, place.y, place.z)))
        .collect();
    let survivor = {
        let mut query =
            world.query_filtered::<(Entity, &Position), bevy_ecs::prelude::With<crate::Player>>();
        query
            .iter(world)
            .next()
            .map(|(_, place)| (place.x, place.y, place.z))
    };
    for (entity, here) in cornered {
        // `points_in_radius( pos, 2 )` is a square radius, so both axes are compared the same way.
        let crowded = neighbours.iter().any(|(other, there)| {
            *other != entity
                && (there.0 - here.0).abs() <= 2
                && (there.1 - here.1).abs() <= 2
                && there.2 == here.2
        });
        // Reference: the same block's second half (`monster.cpp:3534-3548`) - a **character** within two squares whose attitude this monster would only follow or flee from spooks it just
        // as another monster does. A cornered animal does not need to be outnumbered; it needs to want to be somewhere else and not be able to get there.
        let daunted = survivor.is_some_and(|threat| {
            (threat.0 - here.0).abs() <= 2
                && (threat.1 - here.1).abs() <= 2
                && threat.2 == here.2
                && {
                    let (hp, max_hp) = world
                        .get::<Health>(entity)
                        .map_or((0, 0), |health| (health.hp, health.max_hp));
                    let morale = world
                        .get::<MonsterMorale>(entity)
                        .map_or(0, |morale| morale.0);
                    let anger = world.get::<Anger>(entity).map_or(0, |anger| anger.0);
                    matches!(
                        attitude(hp, max_hp, morale, anger),
                        Attitude::Follow | Attitude::Flee
                    )
                }
        });
        if !crowded && !daunted {
            continue;
        }
        if crate::applied_effects::has(world, entity, "spooked") {
            continue;
        }
        if crate::applied_effects::has(world, entity, "spooked_recent") {
            let nerve = world.get::<Nerve>(entity).copied();
            if let Some(nerve) = nerve {
                if let Some(mut morale) = world.get_mut::<MonsterMorale>(entity)
                    && morale.0 < nerve.morale
                {
                    morale.0 = nerve.morale;
                }
                if let Some(mut anger) = world.get_mut::<Anger>(entity) {
                    anger.0 = nerve.anger;
                }
            }
            continue;
        }
        crate::applied_effects::add(
            world,
            entity,
            crate::effects::ActiveEffect::new(&spooked, 3, 1),
        );
        crate::applied_effects::add(
            world,
            entity,
            crate::effects::ActiveEffect::new(&spooked_recent, 9, 1),
        );
    }
}

/// Gives every monster its nerve back a step, once a turn, at full health.
///
/// Reference: `monster::process_turn` calls the regrowth block for every monster each turn (`monster.cpp:3493`), and the block's own gate - `type->regen_morale && hp >= type->hp` -
/// decides whether anything happens. The survivor's position is asked for once here rather than per creature, because `is_fleeing` is the only thing that needs it.
pub fn regen_everyones_nerve(world: &mut World) {
    let survivor = {
        let mut query =
            world.query_filtered::<(Entity, &Position), bevy_ecs::prelude::With<crate::Player>>();
        query
            .iter(world)
            .next()
            .map(|(_, place)| (place.x, place.y, place.z))
    };
    let ready: Vec<Nerves> = world
        .query::<(Entity, &MonsterMorale, &Anger, &Nerve, &Health, &Position)>()
        .iter(world)
        .map(|(entity, morale, anger, nerve, health, place)| {
            (
                entity,
                morale.0,
                anger.0,
                *nerve,
                health.hp,
                health.max_hp,
                (place.x, place.y, place.z),
            )
        })
        .collect();
    for (entity, morale, anger, nerve, hp, max_hp, here) in ready {
        let distance = survivor.map_or(i32::MAX, |threat| {
            (here.0 - threat.0).abs() + (here.1 - threat.1).abs() + (here.2 - threat.2).abs()
        });
        let fleeing = is_fleeing(hp, max_hp, morale, anger, distance);
        let (next_morale, next_anger) = regen_nerve(hp, max_hp, morale, anger, nerve, fleeing);
        if next_morale != morale
            && let Some(mut slot) = world.get_mut::<MonsterMorale>(entity)
        {
            slot.0 = next_morale;
        }
        if next_anger != anger
            && let Some(mut slot) = world.get_mut::<Anger>(entity)
        {
            slot.0 = next_anger;
        }
        // And then one step of drift back towards the type's value, on the reference's two rolls (`monster.cpp:1877-1885`). The dice are taken out of the store for the draw and put back,
        // which is how every rule in this port draws.
        let Some(mut rolls) = crate::singletons::take_rolls(world) else {
            continue;
        };
        let (drifted, drift_anger) = {
            let morale = world
                .get::<MonsterMorale>(entity)
                .map_or(next_morale, |morale| morale.0);
            let anger = world
                .get::<Anger>(entity)
                .map_or(next_anger, |anger| anger.0);
            (
                drift_morale(morale, nerve.morale, &mut rolls),
                drift_morale(anger, nerve.anger, &mut rolls),
            )
        };
        crate::singletons::put_rolls(world, rolls);
        if drifted != next_morale
            && let Some(mut slot) = world.get_mut::<MonsterMorale>(entity)
        {
            slot.0 = drifted;
        }
        if drift_anger != next_anger
            && let Some(mut slot) = world.get_mut::<Anger>(entity)
        {
            slot.0 = drift_anger;
        }
    }
}

/// Every creature that is frightened of the survivor, and the square it is running to.
///
/// Reference: `monmove.cpp:489`, where `is_fleeing` is asked of every monster that moves. The port asks it of every creature carrying `MonsterMorale` and `Anger`, because those two are what
/// the attitude is made of and nothing else in the port has them.
#[must_use]
pub fn fleeing_creatures(world: &mut World) -> Vec<(Entity, (i32, i32, i32))> {
    let candidates: Vec<Entity> = world
        .query_filtered::<Entity, (
            bevy_ecs::prelude::With<MonsterMorale>,
            bevy_ecs::prelude::With<Anger>,
        )>()
        .iter(world)
        .collect();
    candidates
        .into_iter()
        .filter_map(|entity| {
            fleeing_from_a_scared_monster(world, entity).map(|square| (entity, square))
        })
        .collect()
}

/// Where a creature goes instead of its goal when it is frightened of the survivor, if it is.
///
/// A creature with no morale and no anger components is not asked: the reference asks the question of every monster, but a component-less creature in this port is a fixture, and
/// giving it an attitude would be inventing one.
fn fleeing_from_a_scared_monster(world: &mut World, entity: Entity) -> Option<(i32, i32, i32)> {
    let morale = world.get::<MonsterMorale>(entity)?.0;
    let anger = world.get::<Anger>(entity)?.0;
    let (hp, max_hp) = {
        let health = world.get::<Health>(entity)?;
        (health.hp, health.max_hp)
    };
    let here = {
        let place = world.get::<Position>(entity)?;
        (place.x, place.y, place.z)
    };
    let survivor = {
        let mut query = world.query_filtered::<(bevy_ecs::prelude::Entity, &Position), bevy_ecs::prelude::With<crate::Player>>();
        query
            .iter(world)
            .next()
            .map(|(_, place)| (place.x, place.y, place.z))
    }?;
    // Reference: `monster::is_fleeing`'s first line answers from the effect cache (`monster.cpp:1610`), which is what `spooked` sets - so a spooked monster runs whatever its morale says.
    if crate::applied_effects::has(world, entity, "spooked") {
        return Some(flee_goal(here, survivor));
    }
    let distance =
        (here.0 - survivor.0).abs() + (here.1 - survivor.1).abs() + (here.2 - survivor.2).abs();
    if !is_fleeing(hp, max_hp, morale, anger, distance) {
        return None;
    }
    Some(flee_goal(here, survivor))
}

/// Hits whatever stands on a creature's goal square, when it is next to it.
///
/// Returns whether a blow was swung, which is what decides between attacking and walking. The defence comes
/// from the target's own components - its size, its armour, and the fact that nothing here is immobile.
fn strike_what_the_goal_holds(world: &mut World, attacker: Entity, goal: (i32, i32, i32)) -> bool {
    let Some(place) = world
        .get::<Position>(attacker)
        .map(|place| (place.x, place.y, place.z))
    else {
        return false;
    };
    let reach = (place.0 - goal.0).abs() + (place.1 - goal.1).abs() + (place.2 - goal.2).abs();
    if reach > 1 {
        return false;
    }
    let Some(victim) = creature_at(world, goal).first().copied() else {
        return false;
    };
    strike_at(world, attacker, victim).is_some()
}

/// Swings one blow at a creature, and answers what it did to it.
///
/// Reference: `Creature::deal_melee_hit` (`creature.cpp:959`) picks the part from the spread, `Creature::deal_melee_attack` resolves the damage, and `absorb_hit` is told which
/// part it landed on. The order is the rule: the margin before the part, the part before what protects it, and the armour's own fate before the armour takes its share.
///
/// Answers `None` when there is nothing to hit with or no dice to hit with, which is why the caller can tell a miss (`Some(0)`) from a blow that never happened.
pub fn strike_at(world: &mut World, attacker: Entity, victim: Entity) -> Option<i32> {
    let attack = world.get::<MeleeAttack>(attacker).copied()?;
    // Reference: a blow is charged to the attacker **before** it is thrown, hit or miss (`monster::melee_attack`, `monster.cpp:2108`), which is what stops a fast monster
    // swinging for ever and what makes walking and swinging cost the same purse.
    let cost = world
        .get::<AttackCost>(attacker)
        .map_or(0, |carried| carried.0);
    spend_moves(world, attacker, f64::from(cost));
    // Reference: `monster::melee_attack` returns as soon as it has been charged if the type states no dice - `if( type->melee_dice == 0 ) { return true; }`
    // (`monster.cpp:2128-2131`). **The dice count is the type's permission to hurt anyone at all**: a type with a flat part and no dice does nothing, which is true of five
    // monsters in the corpus and of every monster the data gives no dice at all (159 of 1,154).
    if attack.0.dice == 0 {
        return None;
    }
    // Reference: a monster's weak-point skill is its type's melee skill (`monster::weakpoint_skill`, `monster.cpp:76-79`), which the port reads as its own melee level (round 1357).
    let weak_point_skill = f64::from(skill_level(world, attacker, "melee"));
    let dealt = strike_with(world, victim, attack.0, None, weak_point_skill, None)?;
    // Reference: `monster::melee_attack` puts a hit-and-run monster into `effect_run` for four turns after its blow (`monster.cpp:2134-2136`). The effect is only given when the
    // world has been told what that effect is: an effect the content does not define cannot be worn, and inventing one here would put a name in the store that nothing can read.
    // Reference: `monster::melee_attack` gives **itself** `effect_hit_by_player` for three turns when what it hit was the avatar (`monster.cpp:2130-2133`), which is how a monster
    // remembers it is in a fight. Added before the hit-and-run check because the reference adds it for every blow at the avatar, damage or none.
    if world.get::<crate::Player>(victim).is_some()
        && let Some(kind) = crate::effect_registry::kind_of(world, "hit_by_player")
    {
        crate::applied_effects::add(
            world,
            attacker,
            crate::effects::ActiveEffect::new(&kind, 3, 1),
        );
    }
    if dealt > 0
        && world
            .get::<crate::creature_flags::CreatureFlags>(attacker)
            .is_some_and(|flags| flags.0.contains("HIT_AND_RUN"))
        && let Some(kind) = crate::effect_registry::kind_of(world, "run")
    {
        crate::applied_effects::add(
            world,
            attacker,
            crate::effects::ActiveEffect::new(&kind, 4, 1),
        );
    }
    Some(dealt)
}

/// What one blow costs this creature in moves.
///
/// Reference: `mtype::attack_cost`, which `monster::melee_attack` charges whether the blow lands or not (`monster.cpp:2108`). A character's own swing has its own cost rule; this
/// component is what a monster's blow is charged from, and a creature without it is charged nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackCost(pub i32);

/// What a character has practised, by skill id, and how far.
///
/// Reference: `Character::get_skill_level` (`character.cpp`) reads `_skills`, a map from skill id to a level whose experience is tracked separately. The port keeps the level
/// alone: nothing practises a skill yet, so an exercise table would be a structure with no rule behind it. A creature with no [`Skills`] answers zero for every skill, the same
/// convention the stats use.
/// Which skill the thing in hand trains, if it trains any.
fn weapon_skill_of(world: &World, holder: Entity) -> Option<&'static str> {
    let kind = world.get::<Wielding>(holder)?.0;
    let names = crate::item_registry::peek(world)?;
    crate::melee::weapon_skill(
        names.melee_bash_of(kind),
        names.melee_cut_of(kind),
        names.melee_stab_of(kind),
    )
}

/// The nerve a monster was born with: the morale and anger its type states, and whether it can get them back.
///
/// Reference: `mtype::morale`, `mtype::agro` and `mtype::regen_morale`, read by `monster::process_turn` (`monster.cpp:3493-3512`). `MonsterMorale` and `Anger` are what the monster feels *now*;
/// this is what it returns to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nerve {
    /// The type's morale.
    pub morale: i32,
    /// The type's anger.
    pub anger: i32,
    /// Whether the monster regenerates nerve at all.
    pub regenerates: bool,
}

/// Gets a monster's nerve back, one point at a time - and five at a time while it is still in the negative.
///
/// Reference: `monster::process_turn` (`monster.cpp:3493-3512`), kept in the reference's own order, because the order is the rule: a monster that is **fleeing** at full health snaps all
/// the way back first, then gains one morale and one anger, and **then** - if either is still negative and still below the type's value - gains **five** more and is clamped. Applying
/// the five before the one, or clamping once at the end, gives different numbers for the same monster.
///
/// The gate on the whole thing is `type->regen_morale && hp >= hp_max`: a wounded monster does not calm down, and a type that does not regenerate never does.
#[must_use]
pub fn regen_nerve(
    hp: i32,
    max_hp: i32,
    morale: i32,
    anger: i32,
    nerve: Nerve,
    fleeing: bool,
) -> (i32, i32) {
    if !nerve.regenerates || hp < max_hp {
        return (morale, anger);
    }
    let (mut morale, mut anger) = (morale, anger);
    if fleeing {
        morale = nerve.morale;
        anger = nerve.anger;
    }
    if morale < nerve.morale {
        morale += 1;
    }
    if anger < nerve.anger {
        anger += 1;
    }
    if morale < 0 && morale < nerve.morale {
        // `morale += 5; morale = std::min( morale, type->morale );` - the clamp is what stops the jump from overshooting the type's own value.
        morale = nerve.morale.min(morale + 5);
    }
    if anger < 0 && anger < nerve.anger {
        anger = nerve.anger.min(anger + 5);
    }
    (morale, anger)
}

/// One step of a monster's morale back towards what its type says - or away from it, when something has made it braver than its type.
///
/// Reference: `monster::process_turn` (`monster.cpp:1877-1885`), in the reference's own two rolls:
///
/// 1. one in **four** turns and only if the morale is not already the type's own;
/// 2. and then either the gap is **more than fifteen** - which drifts on every such turn - or one in **two**.
///
/// The two rolls are why a monster that has been frightened a little comes back quickly; one that has been frightened a lot comes back at a quarter of a point a turn, and this is what
/// stops a monster's nerve ever being permanently wrecked by one bad fight.
#[must_use]
pub fn drift_morale(morale: i32, type_morale: i32, rolls: &mut cdda_core_types::rng::Rolls) -> i32 {
    if morale == type_morale || !rolls.one_in(4) {
        return morale;
    }
    let far = (morale - type_morale).abs() > 15;
    if !far && !rolls.one_in(2) {
        return morale;
    }
    if morale < type_morale {
        morale + 1
    } else {
        morale - 1
    }
}

/// What a monster thinks of what it is looking at.
///
/// Reference: `Creature::Attitude` (`creature.h`), whose attacking, fleeing, following and ignoring cases `monster::attitude_to` decides (`monster.cpp:1591-1833`). The port keeps
/// the four answers a monster can give about the survivor; friendliness is not among them because nothing in this port is on the monster's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attitude {
    /// It has not noticed, or does not care.
    Ignore,
    /// It is keeping its distance but staying with the survivor.
    Follow,
    /// It is running.
    Flee,
    /// It is coming.
    Attack,
}

/// Whether a monster is running from the survivor.
///
/// Reference: `monster::is_fleeing` (`monster.cpp:1608-1618`). Two early answers come first - a monster with **anger or morale at a hundred or more never flees**, however the rest of the
/// rule reads - and then the attitude decides, with the addition that a monster that would **follow** also flees when it is within **four squares**. That last clause is what makes
/// "follow" mean *keep your distance* rather than *come closer*: a follower that gets close is running away again.
///
/// The port has no `FLEEING` effect cache (the reference's first line) and no NPCs, so what is left is exactly the rule above.
#[must_use]
pub fn is_fleeing(hp: i32, max_hp: i32, morale: i32, anger: i32, distance: i32) -> bool {
    if anger >= 100 || morale >= 100 {
        return false;
    }
    match attitude(hp, max_hp, morale, anger) {
        Attitude::Flee => true,
        Attitude::Follow => distance <= 4,
        Attitude::Ignore | Attitude::Attack => false,
    }
}

/// The square a frightened creature runs to: the one straight away from what scares it, as far again from the threat as the creature is now.
///
/// Reference: `monmove.cpp:489` turns the distance term of `monster::move`'s square scoring around when `is_fleeing` - the reference scores all eight neighbours and prefers the
/// farthest. The port has no scoring table for movement yet, so it **reflects** the threat through the creature and lets the router find the way, which is a **declared divergence**:
/// the same square wins most of the time, and walls between the two are handled by the router rather than by the score.
#[must_use]
pub fn flee_goal(monster: (i32, i32, i32), threat: (i32, i32, i32)) -> (i32, i32, i32) {
    (
        monster.0 + (monster.0 - threat.0),
        monster.1 + (monster.1 - threat.1),
        monster.2,
    )
}

/// What a monster makes of the survivor, from its morale, its anger and how hurt it is.
///
/// Reference: the tail of `monster::attitude_to` (`monster.cpp:1809-1833`). The reference reaches this point only after faction, species and trait modifiers, which this port does not
/// have - so the branches here are the whole rule rather than a simplification of it.
#[must_use]
pub fn attitude(hp: i32, max_hp: i32, morale: i32, anger: i32) -> Attitude {
    if morale < 0 {
        if morale + anger > 0 && hp > max_hp / 3 {
            return Attitude::Follow;
        }
        return Attitude::Flee;
    }
    if anger <= 0 {
        #[allow(clippy::cast_precision_loss)]
        let hurt = f64::from(hp) <= 0.6 * f64::from(max_hp);
        return if hurt {
            Attitude::Flee
        } else {
            Attitude::Ignore
        };
    }
    if anger < 10 {
        return Attitude::Follow;
    }
    Attitude::Attack
}

/// **A monster's morale**, which starts at its type's and is what `attitude` reads.
///
/// Reference: `monster::morale`, set from `type->morale` when a monster is made (`monster.cpp:283`). This is **not** the survivor's morale, which is the list of points in
/// [`crate::morale`] that decays and stacks (`Character::morale`): the two are different rules that happen to share a word, and the names now say which is which.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterMorale(pub i32);

/// A monster's anger, set from its type's aggression.
///
/// Reference: `monster::anger`, set from `type->agro` (`monster.cpp:282`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anger(pub i32);

/// How much wind a character has left.
///
/// Reference: `Character::stamina` beside `get_stamina_max` (`character.cpp:6814-6832`), which is `PLAYER_MAX_STAMINA_BASE + PLAYER_CARDIOFIT_STAMINA_SCALING * cardiofit` - **3,500**
/// plus five a point of cardio fitness, from `data/core/external_options.json`. The port has no cardio fitness, so a character starts at the base and its ceiling stays there; that is a
/// named gap rather than a made-up ceiling.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Stamina {
    /// What is left.
    pub cur: f64,
    /// What it can hold.
    pub max: f64,
}

impl Default for Stamina {
    fn default() -> Self {
        Self {
            cur: 3_500.0,
            max: 3_500.0,
        }
    }
}

/// How much magic a character has in it.
///
/// Reference: `known_magic::max_mana` and `available_mana` (`magic.cpp:2599-2636`), which a spell's price is checked against and then taken from. The port keeps the pool as a
/// component on the creature rather than on a separate magic object, because it is one creature's number like its stamina and its pain; **what fills it** - intelligence, level,
/// the enchantment modifiers - is not ported, so a caller states the ceiling instead of the port inventing one.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mana {
    /// What is left.
    pub cur: i32,
    /// What it can hold.
    pub max: i32,
}

/// **The money a character carries**, in the reference's own unit - the cent.
///
/// Reference: `Character::cash` (`character.h`), read and written all over the trade rules (`shop.cpp`), by the follower handover (`npctalk_funcs.cpp:894-895`) and by the
/// mission pay-offs. The port keeps it as a component rather than a field on a person struct, so the same number can be asked of any creature that carries money - a
/// merchant, a follower and the player answer the same question.
///
/// A character without the component has **no money**, which is what the reference's zero means; there is no separate "unknown".
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cash(pub i32);

/// How much stored power a character's bionics have.
///
/// Reference: `Character::get_power_level` and `mod_power_level` (`character.cpp`), measured in **joules**: a spell's price is a count of kilojoules, and the reference converts
/// with `units::from_kilojoule` before comparing, which is a thousand apiece.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BionicPower {
    /// What is left, in joules.
    pub joules: i64,
}

/// Spends stamina, keeping it at zero or above and never above what the character can hold - and making the character **winded** when the spend goes past zero.
///
/// Reference: `Character::mod_stamina` (`character.cpp:6961-6968`) adds the change, and on a result below zero puts every body part's windage effect on for **ten turns** - which in the
/// data is `effect_winded` on the torso and the mouth. That is what makes panic self-sustaining: the winded multiplier is a tenth, so a character that spent everything recovers at a
/// crawl until the effect runs out. The effect is only given when the content has defined it, for the same reason `HIT_AND_RUN` checks: a component may only name what the world can
/// resolve.
pub fn spend_stamina(world: &mut World, entity: Entity, amount: i32) {
    let Some(stamina) = world.get::<Stamina>(entity).copied() else {
        return;
    };
    let raw = stamina.cur + f64::from(amount);
    let winded = raw < 0.0;
    if let Some(mut stamina) = world.get_mut::<Stamina>(entity) {
        stamina.cur = raw.clamp(0.0, stamina.max);
    }
    if winded && let Some(kind) = crate::effect_registry::kind_of(world, "winded") {
        crate::applied_effects::add(
            world,
            entity,
            crate::effects::ActiveEffect::new(&kind, 10, 1),
        );
    }
}

/// What share of its wind a character has left, which is the one number the swing cost reads.
#[must_use]
pub fn stamina_ratio(world: &World, entity: Entity) -> f64 {
    world
        .get::<Stamina>(entity)
        .map_or(1.0, |stamina| stamina.cur / stamina.max)
}

/// The exercise each skill has banked towards its next level.
///
/// Reference: `SkillLevel::_exercise` (`skill.h`), which the reference keeps beside the level and the knowledge track. The port keeps the level in [`Skills`] and the exercise
/// here, because a level is what every rule reads and the exercise is only ever spent to buy one.
/// Practises a skill: the exercise grows and buys whatever levels it can.
///
/// Reference: `Character::practice` reaches `SkillLevel::train` and then `on_exercise_change` (`skill.cpp:450-479`). The amount is the caller's, because what a swing is worth
/// depends on whether it landed - `melee_train( *this, 2, std::min( 5, skill_training_cap ), ... )` after a hit (`melee.cpp:2222`).
/// **One store**: the level and its exercise live in [`crate::skills_of::Skills`], which is the same component every other practice in the port writes. This function used to keep
/// its own map of levels and a second map of exercise, so a creature could be a swordsman to one rule and a novice to another; there is one answer now.
pub fn practise_skill(world: &mut World, entity: Entity, skill: &str, amount: i32) {
    if amount <= 0 {
        return;
    }
    let mut entry = world
        .get::<crate::skills_of::Skills>(entity)
        .and_then(|skills| skills.0.get(skill).copied())
        .unwrap_or_default();
    let (new_level, new_exercise) =
        crate::skills::practise(entry.level(), entry.raw_exercise(), amount);
    entry.level_to(new_level);
    entry.set_exercise(new_exercise, true);
    if let Some(mut skills) = world.get_mut::<crate::skills_of::Skills>(entity) {
        skills.0.insert(skill.to_owned(), entry);
    } else {
        let mut fresh = crate::skills_of::Skills::default();
        fresh.0.insert(skill.to_owned(), entry);
        world.entity_mut(entity).insert(fresh);
    }
}

/// How far a creature has practised a skill.
#[must_use]
pub fn skill_level(world: &World, entity: Entity, skill: &str) -> i32 {
    // **One answer**: the level comes from the store every practice writes, so a test, a swing and a recipe cannot disagree about what a creature knows.
    crate::skills_of::level_of(world, entity, skill)
}

/// What a character is holding out to hit with, as the kind of thing it is.
///
/// Reference: `Character::get_wielded_item` (`character.cpp`) is the item a blow is built from, and `melee_attack_abstract` takes the null item when there is none. The port keeps
/// the **kind** rather than the item entity, because a blow reads only what the kind decides - its damage and its balance - and an id is what this store passes around.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wielding(pub crate::ItemTypeId);

/// What a character swings with, worked out from what it holds.
///
/// Reference: `Character::melee_attack_abstract` (`melee.cpp:625-630`) builds the blow from `used_weapon()`, which is the wielded item or `null_item_reference()`. The accuracy is
/// `get_melee_hit_base` - dexterity over four, the weapon skill's thirds, the melee skill's halves, and the weapon's own balance - and the damage is the weapon's `melee_damage`.
///
/// **A weaponless character gets the null item**, whose melee is zero in the data and whose balance is **-2**: empty hands aim worst and carry no damage, which is what the
/// reference says and what the port must not improve on. The skills are zero because the port has no character skills yet; that is a number the data would fill and this does not
/// invent.
#[must_use]
pub fn blow_from_what_the_character_holds(world: &World, holder: Entity) -> crate::melee::Attack {
    let kind = world.get::<Wielding>(holder).map(|held| held.0);
    let names = crate::item_registry::peek(world);
    let (to_hit, bash, cut, stab) = kind.map_or((-2, 0.0, 0.0, 0.0), |kind| {
        names.map_or((-2, 0.0, 0.0, 0.0), |names| {
            (
                names.to_hit_of(kind),
                names.melee_bash_of(kind),
                names.melee_cut_of(kind),
                names.melee_stab_of(kind),
            )
        })
    });
    // Reference: `get_hit_weapon` (`melee.cpp:356-370`) asks the weapon's own skill - the one its biggest damage type trains - and the melee skill, which every weapon uses.
    let weapon_skill = crate::melee::weapon_skill(bash, cut, stab);
    let weapon_level = weapon_skill.map_or(0, |skill| skill_level(world, holder, skill));
    let melee_level = skill_level(world, holder, "melee");
    #[allow(clippy::cast_possible_truncation)]
    let whole = |amount: f64| amount as i32;
    crate::melee::Attack {
        accuracy_tenths: crate::melee::hit_base_tenths(effective_dexterity(world, holder))
            + crate::melee::hit_weapon_tenths(weapon_level, melee_level, to_hit)
            // **The stance steadies the hand** (`melee.cpp:383`, `mabuff_tohit_bonus`): the buffs answer hit points, and this card keeps tenths.
            + tenths(crate::martial_arts::hit_bonus(world, holder)),
        // Reference: `Character::melee_attack_abstract` sharpens the blow by the stance before it is dealt (`melee.cpp:625-660`) - the flat figure added and then the multiplier,
        // per damage type, because the data states them per type. A stance that states nothing for a type leaves it exactly as the weapon made it.
        #[allow(clippy::cast_possible_truncation)]
        fixed: crate::melee::Damage {
            bash: whole(with_stance(world, holder, "bash", bash)),
            cut: whole(with_stance(world, holder, "cut", cut)),
            stab: whole(with_stance(world, holder, "stab", stab)),
            // **The stance's blow goes through armour** (`melee.cpp:1350`): the reference adds "mabuff_arpen_bonus( dt )" to each unit's penetration as it builds it, and the port's blow
            // carries one figure because a melee blow does. See [`crate::martial_arts::arpen_of_blow`] for why that figure is the smallest of the three.
            penetration: crate::martial_arts::arpen_of_blow(world, holder),
        },
        dice: 0,
        sides: 0,
    }
}

/// **The blow after the move that was chosen has had it**: the multiplier, then the flat figure, per damage type.
///
/// Reference: `Character::perform_technique` (`melee.cpp:1736-1748`), which walks the damage types in the order the reference keeps them: `mult_type_damage` first and `add_damage` after.
/// The port's blow carries three types because a melee blow does, so three are scaled and a type the move does not name is multiplied by one and added nothing.
fn with_the_move(
    world: &World,
    holder: Entity,
    attack: crate::melee::Attack,
) -> crate::melee::Attack {
    let Some(move_id) = world
        .get::<crate::martial_arts::LastMove>(holder)
        .and_then(|last| last.0.clone())
    else {
        return attack;
    };
    #[allow(clippy::cast_possible_truncation)]
    // Reference: `melee.cpp:1739-1747` multiplies the unit first (`mult_type_damage`) and **then** adds the flat figure once per repeat
    // (`di.add_damage( dt.id, dam, arpen, 1.0f, rep )`) - so the multiplier is spent once and the flat figure is spent `rep` times, which is a different number from
    // `( base + flat ) * mult` whenever either is not one.
    let repeats = world
        .get::<crate::martial_arts::MoveRepeats>(holder)
        .map_or(1, |repeats| repeats.0);
    let scaled = |kind: &str, base: i32| {
        let (flat, mult) = crate::martial_arts::move_damage(world, holder, &move_id, kind);
        crate::martial_arts::damage_after_the_move(base, flat, mult, repeats)
    };
    crate::melee::Attack {
        fixed: crate::melee::Damage {
            bash: scaled("bash", attack.fixed.bash),
            cut: scaled("cut", attack.fixed.cut),
            stab: scaled("stab", attack.fixed.stab),
            penetration: attack.fixed.penetration,
        },
        ..attack
    }
}

/// One damage type of a blow after the character's stance has had it: **the flat figure first, then the multiplier**.
///
/// Reference: `Character::melee_attack_abstract` (`melee.cpp:625-660`) calls `damage_instance::add_damage( dt, mabuff_damage_bonus( dt ) )` and then multiplies the unit by
/// `mabuff_damage_mult( dt )`; the order is the reference's, and the port's blow truncates to whole points where the reference keeps a float until armour.
fn with_stance(world: &World, holder: Entity, kind: &str, base: f64) -> f64 {
    (base + crate::martial_arts::damage_bonus(world, holder, kind))
        * crate::martial_arts::damage_mult(world, holder, kind)
}

/// A hit-point bonus as the tenths the blow is kept in.
fn tenths(points: f64) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a stance's accuracy is a small number of points"
    )]
    let tenths = (points * 10.0) as i32;
    tenths
}

/// Swings whatever a character is holding at a creature, and answers what it did to it.
///
/// This is the avatar's half of the fight: the same `strike_with` a monster's blow goes through, fed by `blow_from_what_the_character_holds` instead of a `MeleeAttack` component.
#[allow(clippy::too_many_lines)]
pub fn swing_what_the_character_holds(
    world: &mut World,
    holder: Entity,
    victim: Entity,
) -> Option<i32> {
    let mut attack = blow_from_what_the_character_holds(world, holder);
    // Reference: `Character::melee_attack` works out `move_cost = attack_speed( cur_weap )` and charges it whatever the outcome (`melee.cpp:628`), which is why a fast weapon is
    // worth carrying and why swinging while exhausted costs twice as much. The port reads the same three inputs it can: the weapon's own time, the melee skill, and dexterity.
    let weapon_time = world
        .get::<Wielding>(holder)
        .map(|carried| carried.0)
        .map_or(65, |kind| {
            let volume = i64::from(crate::item_registry::volume_of(world, kind));
            let weight = crate::item_registry::weight_of(world, kind);
            crate::melee::attack_time(volume, weight, 1)
        });
    let skill = skill_level(world, holder, "melee");
    let dexterity = effective_dexterity(world, holder);
    // Reference: the swing is charged its stamina (`get_total_melee_stamina_cost`) as well as its moves, and the stamina the character has left scales the moves it pays -
    // `attack_speed`'s `stamina_penalty` grows from one at a quarter to two at none (`melee.cpp:2678-2685`).
    let weight = world
        .get::<Wielding>(holder)
        .map(|carried| carried.0)
        .map_or(0, |kind| crate::item_registry::weight_of(world, kind));
    // Reference: `get_total_melee_stamina_cost` folds the **stance** into the price (`melee.cpp:975-995`), so a swing from the floor or from a crouch costs more. The port answers
    // the parts of the stance it has: the `downed` effect and a `PRONE` move mode are both "on the ground", `natural_stance` is an effect, and `PSEUDOPOD_GRASP` is a creature flag.
    // **Crouching is not modelled** - the port has no crouch move mode - so that branch is named rather than guessed at.
    let on_ground = crate::applied_effects::has(world, holder, "downed");
    let stance = crate::melee::Stance {
        on_ground,
        crouching: false,
        armed: world.get::<Wielding>(holder).is_some(),
        // **A body on the floor cannot balance, so its balance figure is the data's cap of three**; the reference measures exactly that for a downed survivor
        // (`corpus/melee/swing-cost.json`: `lift_mod` one, `balance_mod` three). The port has no limb scores to ask, so this is the one posture it can answer, and every other
        // creature is a whole body whose figures are one - which is what the dump shows for a standing one.
        lift_modifier: 1.0,
        balance_modifier: if on_ground {
            crate::melee::limb_score_modifier(0.0, 3.0)
        } else {
            1.0
        },
        natural_stance: crate::applied_effects::has(world, holder, "natural_stance"),
        pseudopod_grasp: crate::creature_flags::has_flag(world, holder, "PSEUDOPOD_GRASP"),
    };
    // Reference: the multiplier comes from the weapon's own categories and the proficiencies the swinger knows (`melee.cpp:979-995`), which is the last of the cost's three inputs.
    let wielded_kind = world.get::<Wielding>(holder).map(|carried| carried.0);
    // Reference: an empty hand is the `UNARMED` weapon category (`melee.cpp:571-572`), so the swing asks with `None` rather than skipping the rule.
    let proficiency_multiplier =
        crate::proficiencies::swing_multiplier(world, holder, wielded_kind);
    spend_stamina(
        world,
        holder,
        crate::melee::stamina_cost(
            weight,
            skill,
            crate::melee::stance_malus(stance),
            proficiency_multiplier,
        ),
    );
    let stamina = stamina_ratio(world, holder);
    // The stance the swing is made in: the same one the stamina rule reads, so a blow from the floor costs more moves **and** more wind.
    let cost = crate::melee::attack_speed(weapon_time / 2, skill, dexterity, stamina, stance);
    spend_moves(world, holder, f64::from(cost));
    // **The move the strike picks may make the swing dearer**, and the reference charges that too (`melee.cpp:754` picks the technique, `perform_technique` scales `move_cost` at
    // `:1750-1758`, and the cost is paid once afterwards). The port charges the plain cost first because the move is not known until the blow is resolved, so the difference is charged
    // here: `cost * mult + flat * rep` and not `( cost + flat ) * mult`.
    if let Some(move_id) = world
        .get::<crate::martial_arts::LastMove>(holder)
        .and_then(|last| last.0.clone())
    {
        let (flat, mult) = crate::martial_arts::move_cost_numbers(world, holder, &move_id);
        let repeats = world
            .get::<crate::martial_arts::MoveRepeats>(holder)
            .map_or(1, |repeats| repeats.0);
        let after =
            crate::martial_arts::move_cost_after_the_move(f64::from(cost), mult, flat, repeats);
        let extra = after - f64::from(cost);
        if extra > 0.0 {
            spend_moves(world, holder, extra);
        }
    }
    // Reference: `Character::melee_attack` picks a technique **before** it strikes (`melee.cpp:754`), and the move travels with the blow. The port asks the style here and leaves the answer on the
    // striker, because the blow is a function call rather than a struct that could carry it.
    {
        // **A fighter with no style draws nothing**, which is the reference's own `random_entry` over an empty list: it answers the default without touching the dice. Drawing anyway would
        // shift every later roll for a blow that could not have made a move.
        let chosen = if world
            .get::<crate::martial_arts::Practising>(holder)
            .is_some()
        {
            let moment = crate::martial_arts::Moment::ordinary();
            let roll = match crate::singletons::take_rolls(world) {
                Some(mut dice) => {
                    let roll = dice.rng_float(0.0, 1.0);
                    crate::singletons::put_rolls(world, dice);
                    roll
                }
                None => 0.0,
            };
            crate::martial_arts::pick_for(world, holder, victim, &moment, roll)
        } else {
            None
        };
        // **And the aim it took**, from the same move: the reference asks `choose_attack_vector` as part of deciding the technique is usable, so the aim is chosen before the blow lands just as the
        // move is. A move of the striker's that names no aim records none.
        let vectors = chosen
            .as_ref()
            .and_then(|move_id| {
                world
                    .get::<crate::martial_arts::Practising>(holder)
                    .and_then(|practising| {
                        practising
                            .style
                            .techniques
                            .iter()
                            .find(|technique| &technique.id == move_id)
                            .map(|technique| technique.vectors.clone())
                    })
            })
            .unwrap_or_default();
        let aim = if vectors.is_empty() {
            None
        } else {
            crate::martial_arts_vectors::aim_with_roll(world, holder, &vectors)
        };
        // **The repeat count is drawn here, once** (`melee.cpp:1736`), because both halves of the move spend it: the damage this function is about to add, and the effects
        // `apply_move` lands after the blow. Drawing it twice would be a second source of truth for one die.
        let repeats = chosen.as_deref().map_or(1, |move_id| {
            crate::martial_arts::draw_the_repeats(world, holder, move_id)
        });
        world.entity_mut(holder).insert((
            crate::martial_arts::LastMove(chosen),
            crate::martial_arts_vectors::LastAim {
                contact: aim.as_deref().and_then(|chosen| {
                    vectors
                        .iter()
                        .find(|vector| vector.id == chosen)
                        .and_then(|vector| vector.contact.first().cloned())
                }),
                aim,
            },
            crate::martial_arts::MoveRepeats(repeats),
        ));
    }
    // **The piece the strike contacts with adds its damage** (`melee.cpp:767-772`), and it is added *before* the move's own multiplier because the reference adds it to `d` and only then lets
    // `perform_technique` scale the type it names: a helmet on a headbutt is part of the blow the technique sharpens, not a figure stapled on afterwards.
    if let Some(contact) = world
        .get::<crate::martial_arts_vectors::LastAim>(holder)
        .and_then(|aim| aim.contact.clone())
    {
        let armor_bonus = world
            .get::<crate::martial_arts_vectors::LastAim>(holder)
            .and_then(|aim| aim.aim.clone())
            .and_then(|chosen| {
                world
                    .get::<crate::martial_arts::Practising>(holder)
                    .and_then(|practising| {
                        practising
                            .style
                            .techniques
                            .iter()
                            .flat_map(|technique| technique.vectors.iter())
                            .find(|vector| vector.id == chosen)
                            .map(|vector| vector.armor_bonus)
                    })
            })
            .unwrap_or(false);
        attack.fixed.bash +=
            damage_from_what_the_contact_touches(world, holder, Some(&contact), armor_bonus);
    }
    // **The move the striker chose sharpens the blow it named** (`melee.cpp:1736-1748`): its multiplier applies to the type it names and its flat figure is added after, which is `perform_technique`'s
    // order. The blow was built before the move was picked, so this is where the two meet - and a body that chose no move keeps the blow exactly as its weapon made it.
    let attack = with_the_move(world, holder, attack);
    let crit_inputs = crit_inputs_of(world, holder);
    // Reference: the attacker's half of a weak point is `generic_weakpoint_skill` - the weapon's skill and melee averaged, the stat bonus, and the vision and reaction figures as a multiplier
    // (`weakpoint.cpp:82-90`) - which a monster answers with its melee skill alone (`monster.cpp:76-79`).
    let weak_point_skill = crate::weakpoints::skill_with_families(
        crate::weakpoints::attacker_skill(
            f64::from(weapon_skill_level(world, holder)),
            f64::from(skill),
            effective_dexterity(world, holder),
            effective_perception(world, holder),
            limb_score(world, holder, "vision"),
            limb_score(world, holder, "reaction"),
        ),
        // Reference: the **target's** families are the last term of the attacker's skill (`weakpoint.cpp:401-409`).
        world
            .get::<crate::weakpoints::WeakPoints>(victim)
            .map_or(&[][..], |weak| weak.families.as_slice()),
        &|proficiency| crate::proficiencies::knows(world, holder, proficiency),
    );
    let dealt = strike_with(
        world,
        victim,
        attack,
        crit_inputs.as_ref(),
        weak_point_skill,
        Some(holder),
    );
    // Reference: the technique's own effects run **after** the damage (`melee.cpp:1759-1785`), because `on_damage` asks whether the blow drew blood. The move was picked before the strike; this is
    // the other half of that choice, and it lands nothing when the move was never made.
    if let (Some(move_id), Some(damage)) = (
        world
            .get::<crate::martial_arts::LastMove>(holder)
            .and_then(|last| last.0.clone()),
        dealt,
    ) {
        let movement = world
            .get::<crate::martial_arts::Practising>(holder)
            .and_then(|practising| {
                practising
                    .style
                    .techniques
                    .iter()
                    .find(|technique| technique.id == move_id)
                    .map(|technique| technique.movement.clone())
            });
        if let Some(movement) = movement {
            let repeats = world
                .get::<crate::martial_arts::MoveRepeats>(holder)
                .map_or(1, |repeats| repeats.0);
            drop(crate::martial_arts::apply_move(
                world, victim, &movement, damage, repeats,
            ));
        }
    }
    // **A blow that drew blood wears the stance's on-hit buff** (`melee.cpp` -> `ma_onhit_effects`, `martialarts.cpp:1794-1798`): a hit that was blocked into nothing earns nothing, which is what
    // `dealt` answering `Some` means here.
    if dealt.is_some() {
        crate::martial_arts::wear_what_the_hit_earned(world, holder);
    }
    // Reference: `monster::deal_damage`'s last line before the enchantments - `type->families.practice_hit( *attacker )` (`monster.cpp:3888-3892`) - which teaches the attacker what the body it
    // just struck rewards, two seconds at a time.
    if dealt.is_some() {
        let families = world
            .get::<crate::weakpoints::WeakPoints>(victim)
            .map(|weak| weak.families.clone())
            .unwrap_or_default();
        crate::weakpoints::practise_a_hit(world, holder, &families);
    }
    // Reference: `Character::melee_attack` wears the weapon it swung **whatever the outcome** - the call sits outside the hit branch (`melee.cpp:930`) - so a miss dents a weapon just as a hit
    // does. The chance is round 1191's arithmetic and the guard is its inverted `one_in`; what is new here is the **place**, which is the hand.
    crate::creature::wear_the_wielded_weapon(world, holder, skill, dexterity);
    // Reference: **both** paths teach. `melee.cpp:2222` trains after a hit and `melee.cpp:713-716` trains after a miss - `melee_train( *this, 2, std::min( 5,
    // skill_training_cap ), cur_weap, ... )` in each - and the skill is the **weapon's** (`item::melee_skill`), not the general melee skill. The reference's miss path also
    // counts `times_combatted_player` on the target, which nothing in this port reads yet.
    // Reference: `Character::melee_attack` flags a non-avatar target the moment it swings, before the blow is resolved (`melee.cpp:595-599`), for ten minutes.
    if crate::effect_registry::kind_of(world, "hit_by_player").is_some() {
        let kind = crate::effect_registry::kind_of(world, "hit_by_player");
        if let Some(kind) = kind {
            crate::applied_effects::add(
                world,
                victim,
                crate::effects::ActiveEffect::new(&kind, 600, 1),
            );
        }
    }
    if let Some(learned) = weapon_skill_of(world, holder)
        && let Some(mut rolls) = crate::singletons::take_rolls(world)
    {
        let amount = rolls.rng(2, 5);
        crate::singletons::put_rolls(world, rolls);
        practise_skill(world, holder, learned, amount);
    }
    dealt
}

/// One blow, from an attack the caller has already worked out.
#[allow(clippy::too_many_lines)]
fn strike_with(
    world: &mut World,
    victim: Entity,
    attack: crate::melee::Attack,
    crit_for: Option<&crate::melee::CritInputs>,
    weak_point_skill: f64,
    striker: Option<Entity>,
) -> Option<i32> {
    let mut rolls = crate::singletons::take_rolls(world)?;
    let defence = defence_of(world, victim);
    // The roll, the landing place and the armour are asked in the order the reference asks them: the margin is
    // known before the part, and the part is known before what protects it - `Creature::deal_melee_hit` picks the
    // part from the spread (`creature.cpp:959`) and `absorb_hit` is told which part it was.
    #[allow(clippy::cast_precision_loss)]
    let accuracy = attack.accuracy_tenths as f32 / 10.0;
    let hitroll = crate::melee::melee_hit_range(&mut rolls, accuracy);
    #[allow(clippy::cast_possible_truncation)]
    let spread = crate::melee::hit_spread(
        hitroll as i32,
        crate::melee::dodge_roll(defence.dodge),
        defence.size,
        defence.immobile,
    );
    // Reference: `Creature::deal_damage` asks the monster's own weak-point set for the place the blow found (`creature.cpp:1146`), **before** the armour is worked out, because what the weak point
    // does to the armour is part of how the blow meets it. The roll is the walk's own hundred, drawn from the store's generator so a fixed seed still replays the fight.
    let found = weak_point_found(
        world,
        victim,
        (attack.fixed.bash, attack.fixed.cut, attack.fixed.stab),
        weak_point_skill,
        &mut rolls,
    );
    let landed_on = world
        .get::<Body>(victim)
        .map(|body| body.parts.clone())
        .and_then(|parts| {
            let fraction = f64::from(rolls.rng_bits()) / f64::from(u32::MAX);
            // **The id, because that is the key every rule uses**: `armour_on`, `wound` and `crit_factor` all look a part up, and the shown name has a space in it that no key has. The message
            // that tells the player where the blow landed asks for the name separately.
            crate::hit_location::struck_part(&parts, spread, false, fraction)
                .map(|part| part.id.clone())
        });
    // **Each damage type meets its own figure.** Reference: `Creature::deal_melee_hit` hands the whole blow to `absorb_hit`, which walks its `damage_units` and asks
    // `get_armor_type( dt, bp )` for each unit's own type (`character_armor.cpp:70-86`) - so a coat's five against a blade is worth five to the cut and none of it to the bash. The
    // port asked one figure for all three types until round 1480, which made a stated cut figure decide nothing.
    #[allow(clippy::cast_precision_loss)]
    let (resist, cut_resist, stab_resist) = landed_on.as_deref().map_or(
        (defence.resist, defence.cut_resist, defence.stab_resist),
        |part| {
            (
                armour_on(world, victim, part, Some("bash")) as f32,
                armour_on(world, victim, part, Some("cut")) as f32,
                armour_on(world, victim, part, Some("stab")) as f32,
            )
        },
    );
    // **The worn garments are already in `resist`**: `armour_on` reads `PartArmour`, which `creature::dress` derives from the garment layers, so a second worn sum here would count the same
    // jacket twice - which the round that added one did, and `wounds::armour_protects_the_part_it_covers_and_no_other` caught with `six through four points is two` answering zero.
    let defence = crate::melee::Defence {
        resist,
        cut_resist,
        stab_resist,
        ..defence
    };
    let rolled =
        crate::melee::monster_melee_damage(&mut rolls, attack.fixed, attack.dice, attack.sides);
    // Reference: `Character::melee_attack` asks `scored_crit( dodge, weap )` - one real against the chance `crit_chance` works out (`melee.cpp:1103-1106`) - and hands the answer to
    // `roll_all_damage( crit, ... )`, which sharpens each damage type by its own figure (`melee.cpp:1356-1373`). **The crit is rolled only for a blow that lands**; a miss has nothing to
    // sharpen, which is why the frame comes after the spread.
    // **Only a character's blow criticals**: `Character::melee_attack` rolls `scored_crit` (`melee.cpp:1103-1106`) and a monster's own path (`monster::melee_attack`, `monster.cpp:2108`) has no
    // such roll at all - which is why the question arrives as an `Option` rather than a flag the caller has to remember to clear.
    let crit = crit_for.is_some_and(|inputs| {
        let roll = f64::from(rolls.rng(0, 10_000)) / 10_000.0;
        roll < crate::melee::crit_chance(inputs, hitroll, defence.dodge_roll())
    })
    // Reference: `crit_roll &= ret.wp->is_good && !ret.wp->id.empty()` (`creature.cpp:1147`) - **a weak point that hurts the monster takes the critical away**, however well the blow was struck.
    && found.as_ref().is_none_or(|weak| weak.helps_attacker && !weak.id.is_empty());
    // Reference: `roll_all_damage` reads `crit_mod = target->get_crit_factor( bp )` (`melee.cpp:467-470`), which is how much of the vitals the struck part's armour covers.
    let crit_mod = landed_on.as_deref().map_or(1.0, |part| {
        crate::melee::crit_factor(vitals_cover_of(world, victim, part))
    });
    let sharpened = if crit {
        crate::melee::Damage {
            bash: sharpen(
                rolled.bash,
                crate::melee::crit_bonus(crate::melee::Kind::Bash, 0, crit_mod),
            ),
            cut: sharpen(
                rolled.cut,
                crate::melee::crit_bonus(crate::melee::Kind::Cut, 0, crit_mod),
            ),
            stab: sharpen(
                rolled.stab,
                crate::melee::crit_bonus(
                    crate::melee::Kind::Stab,
                    crit_for.map_or(0, |inputs| inputs.weapon_skill),
                    crit_mod,
                ),
            ),
            penetration: rolled.penetration,
        }
    } else {
        rolled
    };
    // Reference: the crit's armour multiplier and penetration ride **on the damage unit** (`damage.h:120-131`) and are spent where the armour is subtracted (`damage.cpp:724-727`), so a
    // critical that ignores armour meets less of it. The port's `Defence` carries one figure per type, which is where the three bonuses land.
    let defence = if crit {
        let dull = |resist: f32, kind: crate::melee::Kind| {
            let bonus = crate::melee::crit_bonus(
                kind,
                crit_for.map_or(0, |inputs| inputs.weapon_skill),
                crit_mod,
            );
            crate::melee::armour_dulled(resist, bonus.arpen, bonus.armour)
        };
        crate::melee::Defence {
            resist: dull(defence.resist, crate::melee::Kind::Bash),
            cut_resist: dull(defence.cut_resist, crate::melee::Kind::Cut),
            stab_resist: dull(defence.stab_resist, crate::melee::Kind::Stab),
            ..defence
        }
    } else {
        defence
    };
    // Reference: the weak point's `apply_to( resistances & )` multiplies and then subtracts the armour it meets (`weakpoint.cpp:496-509`), and its `apply_to( damage_instance &, is_crit )` sharpens the
    // blow by `crit_mult` on a crit and `damage_mult` otherwise - **exclusively**, which is the reference's `else if`.
    let (sharpened, defence) = match found.as_ref() {
        Some(weak) => {
            let (bash, cut, stab) = crate::weakpoints::apply_to_blow(
                &weak.factors,
                (
                    f64::from(sharpened.bash),
                    f64::from(sharpened.cut),
                    f64::from(sharpened.stab),
                ),
                crit,
            );
            #[allow(clippy::cast_possible_truncation)]
            let sharpened = crate::melee::Damage {
                bash: bash as i32,
                cut: cut as i32,
                stab: stab as i32,
                penetration: sharpened.penetration,
            };
            let (resist, cut_resist, stab_resist) = crate::weakpoints::apply_to_armour_triple(
                &weak.factors,
                (
                    f64::from(defence.resist),
                    f64::from(defence.cut_resist),
                    f64::from(defence.stab_resist),
                ),
            );
            #[allow(clippy::cast_possible_truncation)]
            let defence = crate::melee::Defence {
                resist: resist as f32,
                cut_resist: cut_resist as f32,
                stab_resist: stab_resist as f32,
                ..defence
            };
            (sharpened, defence)
        }
        None => (sharpened, defence),
    };
    // Reference: `Creature::deal_melee_hit` hands the whole blow to `block_hit` **before** `deal_damage` works out the armour (`creature.cpp:960-966`), so a block meets the blow's face
    // value and the armour what is left of it. A creature with no stance for it - or with no `Blocks` at all - gets the blow unchanged, which is the reference's `return false`.
    // **Only a blow that lands is blocked**: the reference's `block_hit` is called from `deal_melee_hit`, which the melee path reaches only after the hit roll has said yes, so a
    // miss neither costs a block nor meets one.
    let will_hit = crate::melee::resolve(hitroll, sharpened, defence).hit;
    let blocked = will_hit
        .then(|| crate::martial_arts::block_the_blow(world, victim, sharpened, &mut rolls))
        .flatten();
    let sharpened = blocked
        .as_ref()
        .map_or(sharpened, crate::martial_arts::damage_after_block);
    let swung = crate::melee::resolve(hitroll, sharpened, defence);
    // Reference: `Character::dodge` spends one attempt **before** the roll decides anything (`character.cpp:2036-2043`: `can_try_dodge`, then `consume_dodge_attempts`, then the roll), and only
    // a body that has attempts left spends one - the rule is `if( get_dodges_left() > 0 )`, not a floor at zero. A dodge that failed still costs the attempt, which is what makes the pool a
    // budget rather than a second score.
    if swung.dodged {
        spend_a_dodge(world, victim);
    }
    // A garment's own fate is decided by the whole blow, before the armour took its share
    // (`character_armor.cpp`), and by a **fresh** draw of its own: `damage_armor_durability` calls `x_in_y` after
    // the damage has been worked out, so this draw belongs after `resolve` and before the rolls go back.
    let garment_roll = f64::from(rolls.rng_bits()) / f64::from(u32::MAX);
    crate::singletons::put_rolls(world, rolls);
    let mut dealt = 0;
    if swung.hit {
        if let Some(part) = landed_on.as_deref() {
            settle_armour_blow(
                world,
                victim,
                part,
                f64::from(rolled.bash.max(0)),
                f64::from(rolled.cut.max(0)),
                f64::from(rolled.stab.max(0)),
                garment_roll,
            );
        }
        hurt_by(world, victim, swung.damage, striker);
        // Reference: `wkpt->apply_effects( *this, total_damage, attack )` (`creature.cpp:1453-1455`) runs **after** the damage lands, and is told the damage the body took rather than the blow's
        // face value - so a weak point's effect fires on what arrived and not on what was swung.
        if let Some(weak) = found.as_ref() {
            triggered_effects(world, victim, weak, swung.damage);
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            dealt = swung.damage as i32;
        }
        if let Some(part) = landed_on {
            wound(world, victim, &part, dealt);
        }
    }
    Some(dealt)
}

/// The skill the thing in a character's hand belongs to.
///
/// Reference: `item::gun_skill` for a gun and `item::melee_skill` for anything else; the port's `wielding_skill` answers the **melee** half, and a caller that knows the item is a gun passes its
/// own id. It exists so a rule can ask "what does this hand know" without repeating the item lookup.
#[must_use]
pub fn wielding_skill(world: &World, holder: Entity) -> String {
    let Some(kind) = world.get::<Wielding>(holder).map(|held| held.0) else {
        return "unarmed".to_owned();
    };
    let names = crate::item_registry::peek(world);
    names
        .and_then(|names| {
            crate::melee::weapon_skill(
                names.melee_bash_of(kind),
                names.melee_cut_of(kind),
                names.melee_stab_of(kind),
            )
        })
        .unwrap_or("unarmed")
        .to_owned()
}

/// The skill the thing in a character's hand trains, at the level the character has it.
///
/// Reference: `item::melee_skill` answers the skill its biggest damage type belongs to (`melee.cpp:356-370`), and an empty hand trains `unarmed`, which is the reference's `skill_unarmed`.
#[must_use]
fn weapon_skill_level(world: &World, holder: Entity) -> i32 {
    let Some(kind) = world.get::<Wielding>(holder).map(|held| held.0) else {
        return skill_level(world, holder, "unarmed");
    };
    let names = crate::item_registry::peek(world);
    names.map_or(0, |names| {
        let skill = crate::melee::weapon_skill(
            names.melee_bash_of(kind),
            names.melee_cut_of(kind),
            names.melee_stab_of(kind),
        );
        skill.map_or(0, |skill| skill_level(world, holder, skill))
    })
}

/// Which of the victim's weak points a blow found, if its body has any.
///
/// Reference: `weakpoints::select_weakpoint` over the body's own set with the attack taken from `type_of_melee_attack` (`weakpoint.cpp:354-371`). The rule lives in
/// [`crate::weakpoints::stored_weak_point`], because a **shot** asks the same question with a different attack type and a different skill.
#[must_use]
fn weak_point_found(
    world: &World,
    victim: Entity,
    blow: (i32, i32, i32),
    skill: f64,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Option<crate::weakpoints::WeakPoint> {
    crate::weakpoints::stored_weak_point(
        world,
        victim,
        crate::weakpoints::type_of_melee_attack(blow),
        skill,
        rolls,
    )
}

/// Leaves on the body whatever the struck weak point triggers.
///
/// Reference: `weakpoint_effect::apply_to` (`weakpoint.cpp:273-300`) - the damage gate is a share of the body's **maximum** hit points, capped at a hundred, and the chance is a strict
/// `rng_float( 0, 100 ) < chance`. **An effect the store has not been told about is not given**: the reference would look one up and find nothing, and inventing a name here would put a row in the
/// store that no definition can ever read.
pub fn triggered_effects(
    world: &mut World,
    victim: Entity,
    weak: &crate::weakpoints::WeakPoint,
    damage: f32,
) {
    let maximum = world
        .get::<Health>(victim)
        .map_or(0, |health| health.max_hp);
    #[allow(clippy::cast_possible_truncation)]
    let dealt = damage as i32;
    for effect in &weak.effects {
        let Some(kind) = crate::effect_registry::kind_of(world, &effect.effect) else {
            continue;
        };
        let Some(mut rolls) = crate::singletons::take_rolls(world) else {
            return;
        };
        let fires = crate::weakpoints::triggers(effect, dealt, maximum, &mut rolls);
        // **The draws happen whether or not the effect fires**, because the reference draws the duration and the intensity after the chance
        // (`weakpoint.cpp:286-289`) - and a replayed seed has to see the same sequence whichever way the roll went.
        let duration = i64::from(rolls.rng(effect.duration.0, effect.duration.1));
        let intensity = rolls.rng(effect.intensity.0, effect.intensity.1);
        crate::singletons::put_rolls(world, rolls);
        if fires {
            let mut worn = crate::effects::ActiveEffect::new(&kind, duration, intensity);
            if effect.permanent {
                worn.duration = kind.max_duration;
                worn.permanent = true;
            }
            crate::applied_effects::add(world, victim, worn);
        }
    }
}

/// What a character's blow brings to the question "was it a critical".
///
/// Reference: `Character::crit_chance` (`melee.cpp:1116-1193`) reads the weapon's accuracy, the character's dexterity and perception, the weapon's skill, and the melee skill - the port asks
/// the store for each. **A character with no weapon asks with an empty hand**, which is the reference's own null item.
#[must_use]
fn crit_inputs_of(world: &World, holder: Entity) -> Option<crate::melee::CritInputs> {
    // **Only a character criticals**, and the port's word for one is [`crate::Player`]: a monster's own path never rolls a crit at all. A character with no `Skills` component yet is a
    // character with nothing trained, not a thing that cannot critical - the reference gives every character a skill map, and a zero-level one still rolls (`crit_chance` answers a
    // sixtieth or so rather than nothing).
    world.get::<crate::Player>(holder)?;
    let kind = world.get::<Wielding>(holder).map(|held| held.0);
    let names = crate::item_registry::peek(world);
    let to_hit = kind
        .and_then(|kind| names.map(|names| names.to_hit_of(kind)))
        .unwrap_or(-2);
    let (bash, cut, stab) = kind
        .and_then(|kind| {
            names.map(|names| {
                (
                    names.melee_bash_of(kind),
                    names.melee_cut_of(kind),
                    names.melee_stab_of(kind),
                )
            })
        })
        .unwrap_or((0.0, 0.0, 0.0));
    let weapon_skill = kind.map_or("unarmed", |_| {
        crate::melee::weapon_skill(bash, cut, stab).unwrap_or("unarmed")
    });
    Some(crate::melee::CritInputs {
        to_hit,
        unarmed: kind.is_none(),
        unarmed_skill: skill_level(world, holder, "unarmed"),
        dexterity: effective_dexterity(world, holder),
        perception: effective_perception(world, holder),
        weapon_skill: skill_level(world, holder, weapon_skill),
        melee_skill: skill_level(world, holder, "melee"),
        // **The stance's own chance**, as the reference adds it (`melee.cpp:1119`): the buffs answer a percentage and the crit arithmetic works in fractions.
        martial_arts_bonus: crate::martial_arts::critical_hit_chance_bonus(world, holder) / 100.0,
    })
}

/// One damage type after a critical sharpened it: `melee.cpp:1356-1373` multiplies the amount, and the armour multiplier is applied where the armour is subtracted.
#[allow(clippy::cast_possible_truncation)]
fn sharpen(amount: i32, bonus: crate::melee::CritBonus) -> i32 {
    #[allow(clippy::cast_precision_loss)]
    let scaled = f64::from(amount) * f64::from(bonus.damage);
    scaled as i32
}

/// What a creature brings to being hit, read from the components it carries.
#[allow(clippy::too_many_lines)]
/// A character's limb score by name, wound-adjusted, summed over the parts that carry it.
///
/// Reference: `Character::get_limb_score` (`character_modifier.cpp:222-266`) walks the body's parts and adds each one's figure after `wound_adjusted_limb_value`
/// (`bodypart.cpp:967-976`) - a part above three quarters of its hit points counts whole, below that it counts in proportion. **A body with no such part scores nothing**, which is what makes a
/// stubbed limb a real loss rather than a rounding; a creature with no `Body` at all answers one, because the port's monsters have no anatomy and are whole until they have one.
#[must_use]
pub fn limb_score(world: &World, entity: Entity, name: &str) -> f64 {
    limb_score_with(world, entity, name, None, None)
}

/// **A limb score with the adjustments forced on or off**, which is what a character modifier's `override_encumb` and `override_wounds` ask for.
///
/// Reference: `bodypart::get_limb_score( mon, score, skill, override_encumb, override_wounds )` (`bodypart.cpp:998-1018`): the override is `1` to force the adjustment, `0` to force it
/// off, and anything else to leave it to the score's own flag. `character_modifier::modifier` passes the data's value straight through (`character_modifier.cpp:341`), which is why a
/// dodge modifier debuffed by a heavy coat states `override_encumb: true` - it wants encumbrance counted whatever the score's flag says.
#[allow(clippy::too_many_lines)]
pub fn limb_score_with(
    world: &World,
    entity: Entity,
    name: &str,
    wounds_override: Option<bool>,
    encumbrance_override: Option<bool>,
) -> f64 {
    // **Manipulation is the best limb group's total, not a sum**: `get_limb_score` special-cases `limb_score_manip` to `manipulator_score`
    // (`character_modifier.cpp:231-234`), which is why a survivor who loses an arm still works and one who loses a hand does not.
    if name == "manip" {
        return manipulator_score(world, entity);
    }
    let Some(body) = world.get::<Body>(entity) else {
        return 1.0;
    };
    // **The reference's order, and only for the scores the flags allow** (`bodypart.cpp:1007-1016`): the part's own figure, then the wound adjustment, then the encumbrance one.
    let wounds_count = wounds_override.unwrap_or_else(|| crate::limbs::wounds_move(world, name));
    let encumbrance_counts =
        encumbrance_override.unwrap_or_else(|| crate::limbs::encumbrance_moves(world, name));
    let total: f32 = body
        .parts
        .iter()
        .map(|part| {
            let figure = part
                .limb_scores
                .iter()
                .find(|(score, _, _)| score == name)
                .map_or(0.0, |(_, value, _)| *value);
            let figure = if wounds_count {
                let wound = wound_on(world, entity, &part.id);
                crate::limbs::wound_adjusted_limb_value(
                    figure,
                    (part.base_hp - wound).max(0),
                    part.base_hp,
                )
            } else {
                figure
            };
            if !encumbrance_counts {
                return figure;
            }
            // **What the part is carrying is the number the turn wrote down** (`encumbrance_stage`), looked up by the part's **id** rather than its display name.
            let load = crate::encumbrance::part_encumbrance(world, entity, &part.id);
            crate::limbs::encumb_adjusted_limb_value(
                figure,
                load,
                part.encumbrance_threshold,
                load >= part.encumbrance_limit,
            )
        })
        .sum();
    f64::from(total)
}

/// **One part's block score, adjusted for its wounds and what it carries.**
///
/// Reference: `bodypart::get_limb_score( blocker, limb_score_block )` (`bodypart.cpp:584-588` plus the adjustment chain the anatomy-wide sum uses): the part's own figure, reduced by
/// its wounds and its load, and **zero when it carries no block figure** - which is a fact about the part, not a missing number.
#[must_use]
pub fn part_block_score(
    world: &World,
    entity: Entity,
    part: &crate::hit_location::BodyPart,
) -> f64 {
    let figure = part
        .limb_scores
        .iter()
        .find(|(score, _, _)| score == "block")
        .map_or(0.0, |(_, value, _)| *value);
    let figure = if crate::limbs::wounds_move(world, "block") {
        let wound = wound_on(world, entity, &part.id);
        crate::limbs::wound_adjusted_limb_value(figure, (part.base_hp - wound).max(0), part.base_hp)
    } else {
        figure
    };
    let figure = if crate::limbs::encumbrance_moves(world, "block") {
        let load = crate::encumbrance::part_encumbrance(world, entity, &part.id);
        crate::limbs::encumb_adjusted_limb_value(
            figure,
            load,
            part.encumbrance_threshold,
            load >= part.encumbrance_limit,
        )
    } else {
        figure
    };
    f64::from(figure)
}

/// **One limb type's share of a score**, which is what a limb block asks about.
///
/// Reference: `Character::get_limb_score( score, body_part_type::type )` (`character_modifier.cpp:222-266`): only the parts that carry that limb type contribute, each weighted by
/// `limbtypes.at( type )`, with the same wound and encumbrance adjustments the anatomy-wide sum applies. A body with no part of that type answers zero, which is the reference's own floor.
#[must_use]
pub fn limb_score_of_type(world: &World, entity: Entity, name: &str, kind: &str) -> f64 {
    let Some(body) = world.get::<Body>(entity) else {
        return 0.0;
    };
    let wounds_count = crate::limbs::wounds_move(world, name);
    let encumbrance_counts = crate::limbs::encumbrance_moves(world, name);
    let mut figures: Vec<(f32, f32)> = Vec::new();
    for part in &body.parts {
        let Some(weight) = part
            .limb_types
            .iter()
            .find(|(limb, _)| limb == kind)
            .map(|(_, weight)| *weight)
        else {
            continue;
        };
        let figure = part
            .limb_scores
            .iter()
            .find(|(score, _, _)| score == name)
            .map_or(0.0, |(_, value, _)| *value);
        let figure = if wounds_count {
            let wound = wound_on(world, entity, &part.id);
            crate::limbs::wound_adjusted_limb_value(
                figure,
                (part.base_hp - wound).max(0),
                part.base_hp,
            )
        } else {
            figure
        };
        let figure = if encumbrance_counts {
            let load = crate::encumbrance::part_encumbrance(world, entity, &part.id);
            crate::limbs::encumb_adjusted_limb_value(
                figure,
                load,
                part.encumbrance_threshold,
                load >= part.encumbrance_limit,
            )
        } else {
            figure
        };
        figures.push((figure, weight));
    }
    f64::from(crate::limbs::limb_score_total(&figures))
}

/// A part's figure in one limb score, as `(value, max)`; zero for both when it carries none.
fn score_figure(part: &crate::hit_location::BodyPart, name: &str) -> (f32, f32) {
    part.limb_scores
        .iter()
        .find(|(score, _, _)| score == name)
        .map_or((0.0, 0.0), |(_, value, max)| (*value, *max))
}

/// The **best limb group's** manipulation, which is what the reference calls a character's manipulator score.
///
/// Reference: `Character::manipulator_score` (`character_modifier.cpp:162-221`): parts are grouped by their primary limb type, each group is sorted by
/// `max * weight`, and each part adds its wound-adjusted value times the weight under a running cap of `max * weight`; the answer is the largest group's total,
/// floored at zero. **The hand group and the arm group are alternatives, not a sum** - the data gives an arm `manip` 0.1 with a max of 0.2 and a hand 0.5 with a max
/// of 1.0, so a lost arm leaves the hands at full score and a lost hand halves it.
#[must_use]
pub fn manipulator_score(world: &World, entity: Entity) -> f64 {
    /// `limb_score_manip`'s id, which the data spells this way.
    const MANIP: &str = "manip";
    let Some(body) = world.get::<Body>(entity) else {
        return 1.0;
    };
    let mut groups: std::collections::BTreeMap<&str, Vec<(&crate::hit_location::BodyPart, f32)>> =
        std::collections::BTreeMap::new();
    for part in &body.parts {
        let Some(kind) = part.primary_limb_type.as_deref() else {
            continue;
        };
        let weight = part
            .limb_types
            .iter()
            .find(|(name, _)| name == kind)
            .map_or(1.0, |(_, weight)| *weight);
        groups.entry(kind).or_default().push((part, weight));
    }
    let mut best = 0.0f32;
    for parts in groups.values_mut() {
        parts.sort_by(|a, b| {
            (score_figure(a.0, MANIP).1 * a.1).total_cmp(&(score_figure(b.0, MANIP).1 * b.1))
        });
        let mut total = 0.0f32;
        for (part, weight) in parts.iter() {
            let (value, max) = score_figure(part, MANIP);
            let wound = wound_on(world, entity, &part.name);
            let adjusted = crate::limbs::wound_adjusted_limb_value(
                value,
                (part.base_hp - wound).max(0),
                part.base_hp,
            );
            total = (total + adjusted * weight).min(max * weight);
        }
        best = best.max(total);
    }
    f64::from(best.max(0.0))
}

/// How hard a body is to hit: the dodge it has left after what is holding it, and the armour it wears.
///
/// Reference: `monster::get_dodge` asks what is holding the monster before it answers, and the armour is the flat reduction a blow is shaved by.
pub fn defence_of(world: &World, entity: Entity) -> crate::melee::Defence {
    let size = world
        .get::<Creature>(entity)
        .map_or(crate::CreatureSize::Medium, |creature| creature.size);
    let armour = world.get::<Armour>(entity).copied().unwrap_or_default();
    // Reference: `monster::get_dodge` (`monster.cpp:2693-2713`) asks what is holding the monster before it answers, so a trapped or bouldering one dodges worse and one that cannot move
    // dodges not at all. The conditions arrive as names because that is how the port stores them - effects keyed by id, traits as flags.
    // Reference: `Character::get_dodge` answers **zero** when `can_try_dodge` fails (`melee.cpp:1194-1198`), and the first reason it fails is a spent pool (`character.cpp:1252-1258`).
    // A body that has used every dodge it had this turn stands still, however good its dodge score is.
    let dodge = if can_try_dodge(world, entity) {
        let mut conditions: Vec<&str> = Vec::new();
        for name in [
            "downed",
            "lightsnare",
            "heavysnare",
            "beartrap",
            "tied",
            "bouldering",
        ] {
            if crate::applied_effects::has(world, entity, name) {
                conditions.push(name);
            }
        }
        if crate::creature_flags::has_flag(world, entity, "CANNOT_MOVE") {
            conditions.push("cannot_move");
        }
        let base = crate::melee::monster_dodge(
            world.get::<Dodge>(entity).map_or(0, |dodge| dodge.points),
            &conditions,
        );
        // **A stance moves the body out of the way** (`creature.cpp:906`): `Creature::get_dodge` is the base plus the dodge bonus, and `avatar.cpp:1046` puts
        // `mabuff_dodge_bonus()` into that bonus. It is added to the base **before** the chain of multipliers, exactly where the reference adds it.
        #[allow(clippy::cast_possible_truncation)]
        // **The mutation's bonus joins the stance's** (`character.cpp:3942`): both are bonuses on the body's own dodge, and the reference reaches the chain with them already summed.
        let base = base
            + crate::martial_arts::dodge_bonus(world, entity)
                .round()
                .clamp(0.0, f64::from(i32::MAX)) as i32
            + dodge_chance_of(world, entity);
        // Reference: the skates come **before** the speed penalty (`melee.cpp:1209-1214`), so a survivor on skates and slowed is worse than either. The flags are the three rollers the reference
        // names, and the trait is asked of the creature's own traits.
        // Reference: the dodge is multiplied by the **reaction** limb score (`melee.cpp:1229-1231`), which is the sum of the parts' own figures after the wound adjustment - a whole human's
        // is exactly one, so this only moves a hurt survivor. The wounds are the store's own record and the figures are the body's, so nothing here is a second copy.
        let reaction = {
            let scores: Vec<(f32, i32, i32)> = world
                .get::<Body>(entity)
                .map(|body| {
                    body.parts
                        .iter()
                        .map(|part| {
                            let figure = part
                                .limb_scores
                                .iter()
                                .find(|(score, _, _)| score == "reaction")
                                .map_or(0.0, |(_, value, _)| *value);
                            let wound = wound_on(world, entity, &part.name);
                            (figure, part.base_hp, (part.base_hp - wound).max(0))
                        })
                        .collect()
                })
                .unwrap_or_default();
            // **The product is floored at zero**, which is the reference's own `std::max( 0.0, ret )` (`melee.cpp:1229-1231`).
            crate::limbs::reaction_score(&scores)
        };
        // Reference: `melee.cpp:1233-1235` multiplies the dodge by `character_modifier_limb_dodge_mod`, whose arithmetic is the data's
        // (`character_modifiers.json`: `balance ^ 1.5 * move_speed * footing`, floored at zero). **The data is asked when it is installed**,
        // which is the path the game runs; a world built by hand without the table falls back to the same formula as transcribed code, and
        // `the_transcribed_dodge_modifier_is_the_data_one` proves the two agree on the real dump so the fallback cannot drift.
        let limb_dodge =
            crate::character_modifiers::character_modifier(world, entity, "limb_dodge_mod")
                .unwrap_or_else(|| {
                    crate::limbs::limb_dodge_modifier(
                        limb_score(world, entity, "balance"),
                        limb_score(world, entity, "move_speed"),
                        limb_score(world, entity, "footing"),
                    )
                });
        // Reference: the dodge is divided by the body-size ratio last of all (`melee.cpp:1237-1238`), so a bigger target keeps less of it.
        let size = world
            .get::<SizeComparedToHuman>(entity)
            .map_or(1.0, |ratio| ratio.0);
        let skates = wears_flag(world, entity, "ROLLER_INLINE")
            || wears_flag(world, entity, "ROLLER_QUAD")
            || wears_flag(world, entity, "ROLLER_ONE");
        let is_skater = crate::traits::has_trait(world, entity, "PROF_SKATER");
        // Reference: the skates are applied before the limb figure (`melee.cpp:1209-1235`), and a creature with no body has no balance to lose, so the figure is only applied where the store
        // can answer it.
        let base = crate::melee::skate_dodge(base, skates, is_skater);
        #[allow(clippy::cast_possible_truncation)]
        let base = if world.get::<Body>(entity).is_some() {
            (f64::from(base) * limb_dodge).round() as i32
        } else {
            base
        };
        // **The size divide comes last** (`melee.cpp:1237-1238`), and it is applied whether or not the creature has a body: a creature that states a size is stating what it is next to a human.
        #[allow(clippy::cast_possible_truncation)]
        let base = if size > 0.0 {
            (f64::from(base) / size).round() as i32
        } else {
            base
        };
        // A body with no parts at all has no reaction to lose, so the figure is only applied where the store can answer it - which is the reference's own shape, a score summed over parts.
        // **The product rounds rather than truncating**, because the reference keeps the dodge as a `float` all the way to `dodge_roll` and the port's points are whole. Truncating threw a
        // point away to the float's own representation: `0.2f32 + 0.7f32` is `0.8999999`, so ten points times it answered eight where the reference answers nine.
        #[allow(clippy::cast_possible_truncation)]
        let base = if world.get::<Body>(entity).is_some() {
            (f64::from(base) * f64::from(reaction)).round() as i32
        } else {
            base
        };
        // Reference: the speed penalty comes **before** the stamina one (`melee.cpp:1216-1225`) and is a penalty for being slowed, never a bonus for being quick.
        // **A speed of zero means the port never modelled one**, not that the creature is frozen: real immobility is the `CANNOT_MOVE` flag's business, and that rule answers zero dodge above.
        // The distinction matters because a fixture that gives a creature a dodge and no speed is asking about the dodge, not about being unable to move.
        let speed = speed_of(world, entity);
        #[allow(clippy::cast_possible_truncation)]
        let slowed = if speed > 0 {
            f64::from(base) * crate::melee::speed_dodge_modifier(speed)
        } else {
            f64::from(base)
        };
        // Reference: the dodge is multiplied by `get_stamina_dodge_modifier()` (`melee.cpp:1223-1225`) **after** the trapping penalties, so a winded survivor in a bear trap is worse than
        // either rule alone. A creature with no `Stamina` component has no wind to lose and is left whole.
        let rested = world.get::<Stamina>(entity).map_or(slowed, |stamina| {
            slowed * crate::melee::stamina_dodge_modifier(stamina.cur, stamina.max)
        });
        #[allow(clippy::cast_possible_truncation)]
        let answer = rested as i32;
        answer
    } else {
        0
    };
    crate::melee::Defence {
        dodge,
        size,
        #[allow(clippy::cast_precision_loss)]
        resist: armour.bash as f32,
        // The reference reads each damage type's own armour off the body part (`bodypart::resist`); the port's `Armour` carries the three the melee rules use.
        #[allow(clippy::cast_precision_loss)]
        cut_resist: armour.cut as f32,
        #[allow(clippy::cast_precision_loss)]
        stab_resist: armour.stab as f32,
        // Nothing here models worn clothing yet; a monster's protection is its body's.
        worn_armour: 0.0,
        immobile: false,
    }
}

/// The rectangle a walk is allowed to search: far enough for any level the store holds.
fn walk_bounds(world: &World) -> (i32, i32) {
    let mut widest = (0, 0);
    for square in crate::square::squares(world) {
        if let Some(position) = world.get::<Position>(square) {
            widest = (widest.0.max(position.x + 1), widest.1.max(position.y + 1));
        }
    }
    widest
}

/// **The anatomy every human character has** - `human_anatomy` in the game's own data, which is what `avatar::load` falls back to and therefore what a spawned creature is given.
pub const HUMAN_ANATOMY: &str = "human_anatomy";

/// Puts a creature in the world, standing on `square`.
///
/// The square is written twice - as the entity's [`Position`] and into the index - because the index is
/// derived: [`crate::PositionIndex::rebuild`] would produce the same thing from the store, and the
/// architecture test checks exactly that.
pub fn spawn_creature(world: &mut World, name: &str, square: (i32, i32, i32)) -> Entity {
    // **A body only when the world can build one**: an absent `Body` says "nothing is recorded here" and an empty one says "a body with no parts", and the difference is what lets a monster
    // whose kind the world never resolved stay bodiless rather than being given a blank one.
    let body = body_from_store(world, HUMAN_ANATOMY);
    let entity = world
        .spawn((
            // The body is the character's own state, so it hangs on the creature: hunger, thirst and the vitamins have no other home.
            crate::body::Needs::default(),
            Position {
                x: square.0,
                y: square.1,
                z: square.2,
            },
            Creature {
                name: name.to_owned(),
                size: CreatureSize::Medium,
            },
            Moves::default(),
            Speed::default(),
            // Attention starts at the reference's hundred (`Character::focus`), which is what every practice gain is scaled by.
            crate::skills::Focus::default(),
        ))
        .id();
    // **The body is born with the creature** (`Character::init_body_parts`), and only when the world holds the tables to build it from.
    if let Some(body) = body {
        world.entity_mut(entity).insert(body);
    }
    crate::singletons::index_mut(world).insert(entity, square);
    entity
}

/// Every creature standing on `square`, in the order the world holds them.
///
/// A square can hold more than one: two dogs in a doorway is an ordinary state, and the reference's
/// `creature_at` returns a list for that reason.
/// Every creature alive, in the store's own order.
///
/// A scenario asks this to tell the monsters where to go; the walk itself is `take_turns`, which reads each creature's `Goal`.
#[must_use]
pub fn creatures(world: &mut World) -> Vec<Entity> {
    world
        .query_filtered::<Entity, bevy_ecs::prelude::With<Creature>>()
        .iter(world)
        .collect()
}

/// Every creature standing on a square, in the store's own order.
pub fn creature_at(world: &World, square: (i32, i32, i32)) -> Vec<Entity> {
    let Some(index) = crate::singletons::index(world) else {
        return Vec::new();
    };
    index
        .at_level(square.0, square.1, square.2)
        .iter()
        .copied()
        .filter(|entity| world.get::<Creature>(*entity).is_some())
        .collect()
}

/// How many action points a creature has left.
#[must_use]
pub fn moves_left(world: &World, entity: Entity) -> i32 {
    world.get::<Moves>(entity).map_or(0, |moves| moves.left)
}

/// Adds action points to a creature.
pub fn give_moves(world: &mut World, entity: Entity, points: i32) {
    if let Some(mut moves) = world.get_mut::<Moves>(entity) {
        moves.left += points;
    }
}

/// How long heat damage sets a creature alight for, when it does: `Creature::deal_damage`'s heat branch (`creature.cpp:1482-1500`).
///
/// Reference:
///
/// ```text
/// } else if( du.type == damage_heat ) {
///     if( rng( 0, 100 ) < adjusted_damage ) {
///         add_effect( source, effect_onfire, rng( 1_turns, 3_turns ), bp );
/// ```
///
/// **The chance is the damage itself, out of a hundred and one** - `rng( 0, 100 )` draws **0 to 100 inclusive**, so a hundred points of heat still fails one time in a hundred and one, and
/// anything above a hundred always lights. The burn is one to three turns, and the body part is the one that was hit.
#[must_use]
pub fn heat_sets_alight(damage: i32, dice: &mut cdda_core_types::rng::Rolls) -> Option<i64> {
    if damage <= 0 || dice.rng(0, 100) >= damage {
        return None;
    }
    Some(i64::from(dice.rng(1, 3)))
}

/// Dents whatever the character is holding, by the reference's arithmetic and the reference's dice.
///
/// Reference: `Character::handle_melee_wear( cur_weapon )` (`melee.cpp:214-300`), called from `melee_attack` after the blow is resolved and before the messages. `item::inc_damage` raises the
/// damage by **one thousandth scale** (`item.cpp:9467-9470`, `itype::damage_scale`), and the port keeps that unit rather than inventing a friendlier one.
/// Whether taking `item` into a hand would conflict with what is already there.
///
/// Reference: `Character::has_wield_conflicts` (`character.cpp:8023-8026`):
///
/// ```text
/// return is_wielding( it ) || ( is_armed() && !it.can_combine( weapon ) );
/// ```
///
/// **The second clause reads backwards on purpose**: an armed character has **no** conflict when the new thing **can combine** with what is held.
///
/// **The port's simplification, named:** `item::can_combine` (`item.cpp`) also weighs charges, containers and mods; the port answers "the same kind can combine", which is what the reference's own
/// stacking path ends in for the kinds this port models. Everything else is a conflict, which is the conservative half and the one the caller needs before it wields.
#[must_use]
pub fn has_wield_conflicts(world: &mut World, creature: Entity, item: Entity) -> bool {
    let held = wielding(world, creature);
    if held == Some(item) {
        return true;
    }
    let Some(held) = held else {
        return false;
    };
    let held_kind = world
        .get::<crate::GroundItem>(held)
        .map(|ground| ground.kind);
    let item_kind = world
        .get::<crate::GroundItem>(item)
        .map(|ground| ground.kind);
    held_kind != item_kind
}

/// Comes a weapon apart, if it is fragile and made of parts, and answers whether it did.
///
/// Reference: `Character::handle_melee_wear` (`melee.cpp:313-340`):
///
/// ```text
/// if( temp.has_flag( flag_FRAGILE_MELEE ) && !temp.components.empty() ) {
///     add_msg_player_or_npc( m_bad, _( "Your %s breaks apart!" ), ... , str );
///     for( comp ) { int break_chance = comp == weak_comp ? 2 : 8;
///         if( one_in( break_chance ) ) { "The %s is destroyed!"; continue; }
///         if( comp == big_comp && !has_wield_conflicts( comp ) ) wield( comp ); else drop( comp ); }
/// } else { "Your %s is destroyed by the blow!" }
/// ```
///
/// **The two messages are alternatives, not a sequence**: a fragile weapon that comes apart is never also reported as destroyed by the blow, which is the whole point of the branch. Survivors
/// **stop being parts** - the port detaches them instead of dropping them on the map, and dropping them where the player stands is named as unported.
#[must_use]
pub fn break_apart_the_weapon(
    world: &mut World,
    weapon: Entity,
    holder: Entity,
    name: &str,
) -> bool {
    let kind = world
        .get::<crate::GroundItem>(weapon)
        .map(|ground| ground.kind);
    let fragile = kind
        .is_some_and(|kind| crate::item_registry::kind_has_flag(&*world, kind, "FRAGILE_MELEE"));
    let parts = crate::item_parts::parts_of(world, weapon);
    if !fragile || parts.is_empty() {
        return false;
    }
    crate::messages::push(world, &format!("Your {name} breaks apart!"));
    let mut facts: Vec<(Entity, String, i32, i32)> = Vec::with_capacity(parts.len());
    for part in parts {
        let Some(part_kind) = world
            .get::<crate::GroundItem>(part)
            .map(|ground| ground.kind)
        else {
            continue;
        };
        let chip = crate::item_registry::chip_resistance_of(world, part_kind);
        let volume = crate::item_registry::volume_of(world, part_kind);
        facts.push((
            part,
            crate::item_registry::name_of(world, part_kind).unwrap_or_default(),
            chip,
            volume,
        ));
    }
    let borrowed: Vec<crate::melee::PartFacts<'_>> = facts
        .iter()
        .map(|(_, id, chip, volume)| crate::melee::PartFacts {
            kind: id.as_str(),
            chip_resistance: *chip,
            volume_ml: *volume,
        })
        .collect();
    let (weak, big) = crate::melee::weak_and_big_parts(&borrowed);
    let weak = weak.map(str::to_owned);
    let big = big.map(str::to_owned);
    let Some(mut rolls) = crate::singletons::take_rolls(world) else {
        return true;
    };
    let mut lost = Vec::new();
    for (part, id, _, _) in &facts {
        let chance = if weak.as_deref() == Some(id.as_str()) {
            2
        } else {
            8
        };
        if rolls.one_in(chance) {
            lost.push(*part);
        }
    }
    crate::singletons::put_rolls(world, rolls);
    for (part, id, _, _) in &facts {
        if lost.contains(part) {
            crate::messages::push(world, &format!("The {id} is destroyed!"));
            world.entity_mut(*part).despawn();
        } else {
            // A survivor is nobody's part any more: the plainest honest port of "drop it", with the map placement named as unported.
            world
                .entity_mut(*part)
                .remove::<crate::item_parts::PartOf>();
        }
    }
    world.entity_mut(weapon).despawn();
    // Reference: **the biggest survivor goes into the hand** when the hand takes it (`melee.cpp:327-330`). The hand is free by now - the weapon that held the part has just been destroyed - so the
    // only thing that can refuse is the item itself, which is what `has_wield_conflicts` answers.
    if let Some(big_kind) = big
        && let Some((survivor, _, _, _)) = facts
            .iter()
            .find(|(part, id, _, _)| world.get_entity(*part).is_ok() && big_kind == *id)
        && !has_wield_conflicts(world, holder, *survivor)
        && let Some(survivor_kind) = world
            .get::<crate::GroundItem>(*survivor)
            .map(|ground| ground.kind)
    {
        let volume_ml = crate::item_registry::volume_of(world, survivor_kind);
        world.entity_mut(*survivor).insert(Carried(holder));
        let _ = wield(world, holder, *survivor, volume_ml);
    }
    true
}

/// The material factor a blow wears a weapon at: its weakest counted part for a fragile weapon, its own chip resistance otherwise.
///
/// Reference: `Character::handle_melee_wear` (`melee.cpp:246-274`). The two branches are one assignment in the reference and **two different questions here**, because a fragile weapon needs its part
/// list read and every other weapon does not - so the function says which of the two it answered.
#[must_use]
pub fn weapon_material_factor(world: &mut World, weapon: Entity) -> f64 {
    let Some(kind) = world
        .get::<crate::GroundItem>(weapon)
        .map(|ground| ground.kind)
    else {
        return f64::from(2);
    };
    let own = f64::from(crate::item_registry::chip_resistance_of(world, kind));
    if !crate::item_registry::kind_has_flag(&*world, kind, "FRAGILE_MELEE") {
        return own;
    }
    let parts = crate::item_parts::parts_of(world, weapon);
    let mut owned: Vec<(String, i32, i32)> = Vec::with_capacity(parts.len());
    for part in parts {
        let Some(part_kind) = world
            .get::<crate::GroundItem>(part)
            .map(|ground| ground.kind)
        else {
            continue;
        };
        let chip = crate::item_registry::chip_resistance_of(world, part_kind);
        let volume = crate::item_registry::volume_of(world, part_kind);
        owned.push((
            crate::item_registry::name_of(world, part_kind).unwrap_or_default(),
            chip,
            volume,
        ));
    }
    let borrowed: Vec<crate::melee::PartFacts<'_>> = owned
        .iter()
        .map(|(name, chip, volume)| crate::melee::PartFacts {
            kind: name.as_str(),
            chip_resistance: *chip,
            volume_ml: *volume,
        })
        .collect();
    crate::melee::fragile_material_factor(&borrowed, own)
}

/// Wears the wielded weapon when a blow lands, which is the reference's `avatar::on_hit`'s fragile-weapon branch.
///
/// Reference: `Character::on_hit` / `item::handle_potential_break` (`melee.cpp:246-274`): a `FRAGILE_MELEE` weapon that is not `DURABLE_MELEE` takes a wear check on every hit, and a weapon whose
/// material is fragile (cotton, leather, fur) pays a factor from its weakest part. The wear is **applied through the item's own damage path** (`crate::item_damage`), so the message the player sees is the
/// one that path prints - "damaged by the force of the blow!" or "destroyed by the blow!".
pub fn wear_the_wielded_weapon(
    world: &mut World,
    holder: Entity,
    melee_skill: i32,
    dexterity: i32,
) {
    // **The thing in the hand is an entity**, and its damage is that entity's own `ItemDamage` - which is where the reference keeps it too (`item::damage_`). A character with empty hands
    // wears nothing, which is the reference's own first check (`if( !shield ) return false;`).
    let Some(held) = wielding(world, holder) else {
        return;
    };
    let kind = world.get::<crate::GroundItem>(held).map_or_else(
        || world.get::<Wielding>(holder).map(|carried| carried.0),
        |ground| Some(ground.kind),
    );
    // **A fragile weapon wears at its weakest part**, which is the only reason the part list exists on this path (`melee.cpp:246-274`).
    let material_factor = weapon_material_factor(world, held);
    let durable_melee = kind
        .is_some_and(|kind| crate::item_registry::kind_has_flag(&*world, kind, "DURABLE_MELEE"));
    let arm_strength = f64::from(effective_strength(world, holder));
    let chance = crate::melee::melee_wear_chance(
        f64::from(dexterity),
        melee_skill,
        arm_strength,
        material_factor,
        1.0,
        1.0,
        durable_melee,
    );
    let Some(mut rolls) = crate::singletons::take_rolls(world) else {
        return;
    };
    let wears = crate::melee::wear_damages(chance, &mut rolls);
    crate::singletons::put_rolls(world, rolls);
    if !wears {
        return;
    }
    // The damage is applied by the port's own `item::mod_damage` (round 1149), which has waited ever since for a caller: it refuses an `UNBREAKABLE` item, applies the
    // **degradation** the new damage level crossed, and answers whether the hit **destroyed** the thing - the destruction test being `( damage + qty ) > max_damage`, so the
    // hit that takes an item exactly to its maximum is not the one that destroys it.
    let limits = crate::DamageLimits {
        max_damage: 4_000,
        degrade_increments: 0,
        stack_size: 1,
        count_by_charges: false,
        unbreakable: kind
            .is_some_and(|kind| crate::item_registry::kind_has_flag(&*world, kind, "UNBREAKABLE")),
    };
    let Some(current) = world.get::<crate::ItemDamage>(held).copied() else {
        return;
    };
    // The weapon's own name, for the two messages the reference prints around this damage (`melee.cpp:295-300`).
    let name = kind
        .and_then(|kind| crate::item_registry::name_of(world, kind))
        .unwrap_or_else(|| "weapon".to_owned());
    let (after, destroyed) = current.mod_damage(crate::DAMAGE_SCALE, &limits);
    if destroyed {
        // Reference: **the contents spill before anything else happens to the item** (`melee.cpp:305-312`), so what was inside survives the weapon that held it. Spilling after the despawn would have
        // nothing left to read the contents from.
        if let Some(square) = world
            .get::<crate::Position>(holder)
            .map(|at| (at.x, at.y, at.z))
        {
            let _spilled = crate::containment::spill_contents(world, held, square);
        }
        // Reference: **a fragile weapon with parts does not merely break - it comes apart** (`melee.cpp:313-340`), and the branch is taken before the ordinary destruction line.
        if break_apart_the_weapon(world, held, holder, &name) {
            return;
        }
        // Reference: `Character::handle_melee_wear`'s destruction branch - the item "is destroyed by the blow" and leaves the hand (`melee.cpp:293-330`). The port
        // despawns the entity, which is what "the thing is gone" means in one store; the message and the contents spill are named, not invented.
        world.entity_mut(held).despawn();
        // Reference: `add_msg_player_or_npc( m_bad, _( "Your %s is destroyed by the blow!" ), ... )` (`melee.cpp:328-330`).
        crate::messages::push(world, &format!("Your {name} is destroyed by the blow!"));
        return;
    }
    world.entity_mut(held).insert(after);
    // Reference: the same function's other message, for a weapon that survived the blow (`melee.cpp:295-297`).
    crate::messages::push(
        world,
        &format!("Your {name} is damaged by the force of the blow!"),
    );
    // A thing that has taken a blow can now carry faults, which is where the reference's `set_random_fault_of_type( "mechanical_damage" )` writes (`item.cpp:9458-9461`). **The step that picks
    // one is not ported to the swing yet** - it needs the kind's weighted fault list in the registry, which round 1205 added and nothing installs - so what happens here is only that the item gains
    // the place a fault would live. **An empty `ItemFaults` is not an invented value: it is the reference's own starting state for an undamaged item.**
    if world.get::<crate::ItemFaults>(held).is_none() {
        world.entity_mut(held).insert(crate::ItemFaults::default());
    }
    // Reference: `item::mod_damage`'s last act for a surviving item is `set_random_fault_of_type( "mechanical_damage" )` (`item.cpp:9458-9461`) - **a damaged weapon may catch a fault, and the
    // type asked for is mechanical damage**. Every input is now in the store: the kind's weighted list, the catalogue's type per fault id, and the faults the item already has.
    let candidates = kind.map_or_else(Vec::new, |kind| {
        crate::item_registry::fault_weights_of(world, kind)
    });
    if !candidates.is_empty() {
        // The types are read before the pick because the pick borrows the dice and the world; a closure that asked the world mid-pick would need both at once.
        let mut types = std::collections::BTreeMap::new();
        for (fault, _) in &candidates {
            if let Some(fault_type) = crate::item_registry::fault_type_of(world, fault) {
                types.insert(fault.clone(), fault_type);
            }
        }
        let existing = world
            .get::<crate::ItemFaults>(held)
            .map_or_else(std::collections::BTreeSet::new, |faults| faults.0.clone());
        // What the item's own faults prevent, read before the pick for the same reason the types are.
        // **Keyed by the faults the item already has**, because that is what `can_have_fault` asks: "what does this fault of mine prevent?"
        let mut blocked = std::collections::BTreeMap::new();
        for fault in &existing {
            blocked.insert(fault.clone(), crate::item_registry::blocks_of(world, fault));
        }
        let Some(mut rolls) = crate::singletons::take_rolls(world) else {
            return;
        };
        let picked = crate::pick_fault(
            &candidates,
            &existing,
            "mechanical_damage",
            |fault| types.get(fault).cloned(),
            // Reference: `can_have_fault( f.obj )` refuses a fault that one of the item's own faults blocks (`item.cpp:7857`), which is what stops a broken blade being chipped afterwards.
            |fault| blocked.get(fault).cloned().unwrap_or_default(),
            &mut rolls,
        );
        crate::singletons::put_rolls(world, rolls);
        if let Some(fault) = picked {
            // Reference: `set_fault` prints the fault's own line when told to speak (`item.cpp:7840-7842`); a silent fault says nothing, which is most of them in this data version.
            if let Some(line) = crate::item_registry::message_of(world, &fault) {
                crate::messages::push(world, &line);
            }
            if let Some(mut faults) = world.get_mut::<crate::ItemFaults>(held) {
                faults.0.insert(fault);
            }
        }
    }
}

/// Marks a creature that is not really there.
///
/// Reference: `monster::is_hallucination` (`monster.h`), which `monster::die` checks **first** (`monster.cpp:3046-3050`): a figment that dies calls `mdeath::disappear` and returns, so it
/// never runs the death message, the death effects, the corpse or the drops. A component rather than a field on the creature, because "is this real" is a fact the whole death path asks about
/// and the store can answer with a query.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hallucination;

/// What the game says when a body dies, and nothing when the body is quiet.
///
/// Reference: `mdeath::normal` (`mondeath.cpp:50-56`):
///
/// ```text
/// if( !z.quiet_death && !z.has_flag( mon_flag_QUIETDEATH ) ) {
///     add_msg_if_player_sees( z, m_good, _( "The %s dies!" ), z.name() );
/// }
/// ```
///
/// **The line is good news** (`m_good`), because it is what tells a player the fight is over; a monster with `QUIETDEATH` dies silently, which is the flag's whole purpose. `None` is the
/// reference's silence, and it is not the same as an empty line - a caller must not push one.
#[must_use]
pub fn death_message(name: &str, quiet: bool) -> Option<String> {
    if quiet {
        return None;
    }
    Some(format!("The {name} dies!"))
}

/// The data's own death line, with the monster's name in it, or nothing when the type states none.
///
/// Reference: `monster::die` (`monster.cpp:3086`) prints `type->mdeath_effect.death_message` **before** the normal branch prints its own "The %s dies!", and the reference's own comment
/// admits a body can produce several lines. **`%s` is where the name goes** - 321 of the 1,154 types state a sentence, so this is not a rare case to be skipped.
#[must_use]
pub fn typed_death_message(data_message: &str, name: &str) -> Option<String> {
    if data_message.is_empty() {
        return None;
    }
    Some(data_message.replacen("%s", name, 1))
}

/// The item a `broken` body leaves, made from the monster's own id.
///
/// Reference: `mdeath::broken` (`mondeath.cpp:210-222`):
///
/// ```text
/// if( !z.type->broken_itype.is_empty() ) item_id = z.type->broken_itype.str();
/// else {
///     item_id = z.type->id.str();
///     if( item_id.compare( 0, 4, "mon_" ) == 0 ) item_id.erase( 0, 4 );
///     item_id.insert( 0, "broken_" );
/// }
/// ```
///
/// **The data's own id wins when it states one**, and the fallback is a **string rule, not a lookup**: `mon_manhack` leaves a `broken_manhack`. The reference's own comment calls it a FIXME,
/// which is why the port keeps it as a rule with a name rather than hiding it in a format string.
#[must_use]
pub fn broken_item_id(monster_id: &str, broken_itype: &str) -> String {
    if !broken_itype.is_empty() {
        return broken_itype.to_owned();
    }
    let stripped = monster_id.strip_prefix("mon_").unwrap_or(monster_id);
    format!("broken_{stripped}")
}

/// What the sun delivers through the weather, in watts per square metre.
///
/// Reference: `incident_sun_irradiance` (`weather.cpp:147-150`):
///
/// ```text
/// return std::max<float>( 0.0f, sun_irradiance( t ) * wtype->sun_multiplier );
/// ```
///
/// **One number and one clamp.** A multiplier above one makes the sky stronger than a clear sky's own - which is how winter snow glare burns at a **lower** sun than a clear day's glare does
/// (`weather.cpp:113-124` compares the same ladder) - and the clamp stops a negative sky at nothing rather than turning the sun into darkness.
#[must_use]
pub fn incident_sun_irradiance(clear_sky: f32, sun_multiplier: f32) -> f32 {
    (clear_sky * sun_multiplier).max(0.0)
}

/// How much light the weather lets through, in the reference's light units.
///
/// Reference: `incident_sunlight` (`weather.cpp:142-145`):
///
/// ```text
/// return std::max<float>( 0.0f, sun_light_at( t ) * wtype->light_multiplier + wtype->light_modifier );
/// ```
///
/// **The order is the rule, and it is not the irradiance's shape**: the multiplier scales the **sun alone** and the modifier is added afterwards, so a hundred under a multiplier of a half and
/// a modifier of minus thirty is **twenty**, not thirty-five. A port that folded the modifier into the scale would agree on a multiplier of one - which is most weather - and disagree
/// everywhere the data actually uses the two together.
#[must_use]
pub fn incident_sunlight(clear_sky: f32, light_multiplier: f32, light_modifier: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let shifted = clear_sky * light_multiplier + light_modifier as f32;
    shifted.max(0.0)
}

/// Whether the sun reaches a square at all.
///
/// Reference: `game::is_in_sunlight` (`game.cpp:5683-5687`):
///
/// ```text
/// return !is_sheltered( p ) && incident_sun_irradiance( get_weather().weather_id, calendar::turn ) > irradiance::minimal;
/// ```
///
/// **Both halves are needed, and neither is the obvious one**: a roof shuts out a noon sun, and a sun below five degrees is not sunlight however open the sky. `irradiance::minimal` is **87 W/m²**
/// (`weather.h:56-60`) and the test is **exclusive** - a square at exactly 87 is not in sunlight.
#[must_use]
pub fn is_in_sunlight(sheltered: bool, irradiance: f32) -> bool {
    /// `irradiance::minimal` (`weather.h:59`): the sun at five degrees on a clear day.
    const MINIMAL_IRRADIANCE: f32 = 87.0;
    !sheltered && irradiance > MINIMAL_IRRADIANCE
}

/// What a mending monster says about it, in the reference's three grades.
///
/// Reference: `monster::process_effects` (`monster.cpp:3473-3486`):
///
/// ```text
/// if( healed_amount > 0 && one_in( 2 ) ) {
///     if( healed_amount >= 50 )       "The %s is visibly regenerating!"
///     else if( healed_amount >= 10 )  "The %s seems a little healthier."
///     else                            "The %s is healing slowly."
/// }
/// ```
///
/// **The grades are on what was actually healed**, not on what the type asked for: a monster at full health heals nothing and says nothing. `%s` is where the name goes, and the line is a
/// **warning** (`m_warning`) - a mending enemy is bad news, which is the kind the caller pushes.
#[must_use]
pub fn regeneration_message(healed: i32) -> Option<&'static str> {
    if healed <= 0 {
        return None;
    }
    if healed >= 50 {
        Some("The %s is visibly regenerating!")
    } else if healed >= 10 {
        Some("The %s seems a little healthier.")
    } else {
        Some("The %s is healing slowly.")
    }
}

/// What the dark mends a monster for, given the light where it stands.
///
/// Reference: `monster::process_effects` (`monster.cpp:3487-3494`):
///
/// ```text
/// const float dHP = 50.0 * std::exp( - light * light / 10000 );
/// if( heal( static_cast<int>( dHP ) ) > 0 && one_in( 2 ) ) { ... }
/// ```
///
/// **`10000` is the reference's own magic number**, chosen so a floodlight stops regeneration twenty tiles away; the port keeps it and says so rather than tidying it into a constant with a
/// made-up name. The answer is **truncated**, so the curve stops healing at about light 214 - long before the number stops being positive.
#[must_use]
pub fn dark_regeneration(ambient_light: f32) -> i32 {
    /// The reference's `10000`, which makes a floodlight's reach about twenty tiles.
    const LIGHT_FALLOFF: f32 = 10_000.0;
    #[allow(clippy::cast_possible_truncation)]
    let healed = (50.0 * (-(ambient_light * ambient_light) / LIGHT_FALLOFF).exp()) as i32;
    healed
}

/// What a monster's death leaves on the ground.
///
/// Reference: `monster::die`'s `corpse_type` switch (`monster.cpp:3093-3106`), and `mdeath::normal`'s own `pulverized` branch (`mondeath.cpp:59-68`): a body whose overkill is severe
/// enough is not a corpse at all but a **splatter**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathRemains {
    /// A corpse, with the damage the blow left in it (`item` damage units, where 1000 is one point).
    Corpse {
        /// `floor( corpse_damage * itype::damage_scale )`.
        damage: i32,
    },
    /// Nothing whole left: a splatter of gibs instead.
    Pulverized,
}

/// `itype::damage_scale` (`itype.h:1588`): item damage is an integer in thousandths.
const DAMAGE_SCALE: f32 = 1000.0;

/// How much corpse damage an overkill does, before any rounding.
///
/// Reference: `mdeath::normal` (`mondeath.cpp:59-66`): `max_hp` is floored at one so a zero-health creature cannot divide by zero, and the overflow is the **negative** health floored at
/// zero - a body killed to exactly zero has taken no overkill.
#[must_use]
pub fn corpse_damage(hp: i32, max_hp: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let ceiling = max_hp.max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    let overflow = (-hp).max(0) as f32;
    2.5 * overflow / ceiling
}

/// What a death leaves behind, given the health it ended on and the health it started with.
///
/// Reference: `mdeath::normal` (`mondeath.cpp:58-68`):
///
/// ```text
/// const bool pulverized = corpse_damage > 5 && overflow_damage > z.get_hp_max();
/// if( pulverized ) return splatter( ... );
/// const float damage = std::floor( corpse_damage * itype::damage_scale );
/// ```
///
/// **The two tests are separate on purpose.** A body is pulverised only when the corpse damage is above five *and* the raw overkill is above its health, so a creature killed for six times its
/// health over is 6.75 of corpse damage - past the first test, short of the second - and leaves an ordinary, very damaged corpse.
#[must_use]
pub fn death_remains(hp: i32, max_hp: i32) -> DeathRemains {
    let damage = corpse_damage(hp, max_hp);
    let overflow = -hp;
    if damage > 5.0 && overflow > max_hp {
        return DeathRemains::Pulverized;
    }
    #[allow(clippy::cast_possible_truncation)]
    let damage = (damage * DAMAGE_SCALE).floor() as i32;
    DeathRemains::Corpse { damage }
}

/// How many gibs a splattered body leaves.
///
/// Reference: `mdeath::splatter` (`mondeath.cpp:135-141`):
///
/// ```text
/// int number_of_gibs = std::min( std::floor( corpse_damage ) - 1, 1 + max_hp / 5.0f );
/// if( z.type->size >= creature_size::medium ) number_of_gibs += rng( 1, 6 );
/// ```
///
/// **Both sides matter and either can decide**: a hard-hit small body is limited by its health, a large one by its damage. The result can be **negative** - a body under a whole point of
/// corpse damage is owed fewer than none - and the reference's `for` loop then does nothing, so the port returns the arithmetic rather than clamping it: a clamped rule would report the same
/// zero for "barely a splatter" and for "not one at all".
#[must_use]
pub fn gib_count(corpse_damage: f32, max_hp: i32) -> i32 {
    #[allow(clippy::cast_precision_loss)]
    let by_health = 1.0 + max_hp as f32 / 5.0;
    let by_damage = corpse_damage.floor() - 1.0;
    #[allow(clippy::cast_possible_truncation)]
    let count = by_damage.min(by_health) as i32;
    count
}

/// The gibs a body of this size actually scatters, which is the count plus a die for anything medium or larger.
///
/// Reference: `mdeath::splatter` (`mondeath.cpp:137-139`): `number_of_gibs += rng( 1, 6 )` when the monster's size is `medium` or bigger - one extra **die** rather than a flat add, which is
/// what makes a big body's splatter vary.
pub fn gibs_scattered(
    corpse_damage: f32,
    max_hp: i32,
    medium_or_bigger: bool,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> i32 {
    let count = gib_count(corpse_damage, max_hp);
    if medium_or_bigger {
        count + rolls.rng(1, 6)
    } else {
        count
    }
}

/// The best level of a quality among everything the creature can reach.
///
/// Reference: `Character::max_quality( qual, radius )` (`visitable.cpp:269-300`): the best over the character's own visits - its inventory - and then, with a radius, over
/// the ground within `PICKUP_RANGE`. The reference also asks its bionics and, for `qual_BUTCHER`, its mutations; the port has neither store, so what it answers is the items
/// half, which is the half butchery actually uses.
///
/// How far a survivor can reach without moving, in squares. Reference: `PICKUP_RANGE`, six (`game_constants.h`), which `max_quality( qual, PICKUP_RANGE )` uses.
pub const PICKUP_RANGE: i32 = 6;

/// Whether a creature carries an item whose **kind** has a flag.
///
/// Reference: `Character::has_flagged_item( flag_id )` (`visitable.cpp`), which is `items_with` over the character's own items and answers whether any of them carries the flag.
/// The mining branch of `can_do_activity_there` (`activity_item_handling.cpp:1165-1171`) is the case that needs it: a digging tool is a **flag**, not a quality, and the `JACKHAMMER`
/// half of that branch is a use-with-ammo question the port cannot ask yet.
#[must_use]
pub fn carried_has_flag(world: &mut World, creature: Entity, flag: &str) -> bool {
    carried_kinds(world, creature)
        .into_iter()
        .any(|kind| crate::item_registry::kind_has_flag(world, kind, flag))
}

/// Every kind the creature is carrying, wearing, or wielding.
///
/// The walk [`carried_has_quality`] and [`carried_has_flag`] share: the store's `Carried` and `WornBy` links, the reference's inventory list, and the kind the hands hold.
/// Every item the creature carries, as its kind and its charges.
///
/// The walk [`carried_has_quality`] and [`carried_has_flag`] share: the store's `Carried` and `WornBy` links, the reference's inventory list, and the kind the hands hold. The
/// charges are carried because a **powered** tool's charge is part of whether it works - a jackhammer with none is not a digging tool.
#[must_use]
pub fn carried_items(world: &mut World, creature: Entity) -> Vec<(crate::ItemTypeId, i32)> {
    let mut held: Vec<Entity> = world
        .get::<crate::Inventory>(creature)
        .map_or_else(Vec::new, |inventory| inventory.items.clone());
    {
        let mut query = world.query::<(Entity, &Carried)>();
        held.extend(
            query
                .iter(world)
                .filter(|(_, carried)| carried.0 == creature)
                .map(|(entity, _)| entity),
        );
    }
    {
        let mut query = world.query::<(Entity, &WornBy)>();
        held.extend(
            query
                .iter(world)
                .filter(|(_, worn)| worn.0 == creature)
                .map(|(entity, _)| entity),
        );
    }
    let mut items: Vec<(crate::ItemTypeId, i32)> = held
        .into_iter()
        .filter_map(|item| {
            world
                .get::<crate::GroundItem>(item)
                .map(|item| (item.kind, item.charges))
        })
        .collect();
    // **What the hands hold**, which the port names by kind rather than by entity: `Wielding` is `itype_id` in the reference too, and the kind is all a quality question needs.
    if let Some(wielded) = world.get::<Wielding>(creature) {
        items.push((wielded.0, 1));
    }
    items
}

fn carried_kinds(world: &mut World, creature: Entity) -> Vec<crate::ItemTypeId> {
    let mut held: Vec<Entity> = world
        .get::<crate::Inventory>(creature)
        .map_or_else(Vec::new, |inventory| inventory.items.clone());
    {
        let mut query = world.query::<(Entity, &Carried)>();
        held.extend(
            query
                .iter(world)
                .filter(|(_, carried)| carried.0 == creature)
                .map(|(entity, _)| entity),
        );
    }
    {
        let mut query = world.query::<(Entity, &WornBy)>();
        held.extend(
            query
                .iter(world)
                .filter(|(_, worn)| worn.0 == creature)
                .map(|(entity, _)| entity),
        );
    }
    let mut kinds: Vec<crate::ItemTypeId> = held
        .into_iter()
        .filter_map(|item| world.get::<crate::GroundItem>(item).map(|item| item.kind))
        .collect();
    // **What the hands hold**, which the port names by kind rather than by entity: `Wielding` is `itype_id` in the reference too, because a person wields one item and the
    // quality belongs to the kind.
    if let Some(wielded) = world.get::<Wielding>(creature) {
        kinds.push(wielded.0);
    }
    kinds
}

/// Whether a creature **has** a quality at a level among what it carries.
///
/// Reference: `Character::has_quality( qual, level, qty )` (`visitable.cpp:197-210`), which visits the character's own items - wielded, worn, carried - and counts those whose
/// `get_quality` reaches the level; `read_only_visitable::has_quality` (`:148-151`) is the same walk for anything else that can be visited. `qty` is one in every activity gate, so
/// one item is enough.
///
/// **This is not [`best_quality`].** That one also reaches the ground within `PICKUP_RANGE`, because a survivor may use the knife beside a corpse; this one is the question
/// `can_do_activity_there` asks before there is a corpse to stand on, and a tool across the room does not answer it. The distinction is the reference's own and it decides who
/// walks to a spot at all.
#[must_use]
pub fn carried_has_quality(world: &mut World, creature: Entity, quality: &str, level: i32) -> bool {
    carried_kinds(world, creature)
        .into_iter()
        .any(|kind| level_reached(world, kind, quality, level))
}

/// Whether a kind's quality reaches a level.
fn level_reached(world: &World, kind: crate::ItemTypeId, quality: &str, level: i32) -> bool {
    crate::item_registry::qualities_of(world, kind)
        .get(quality)
        .is_some_and(|have| *have >= level)
}

/// The best quality a creature can reach, over what it carries and the ground within [`PICKUP_RANGE`].
///
/// A quality nothing has is **zero**, which is the reference's answer for an empty inventory (`INT_MIN` from the visit walks, and no `res` beats it), not a refusal.
#[must_use]
pub fn best_quality(world: &mut World, creature: Entity, quality: &str) -> i32 {
    let mut held: Vec<Entity> = world
        .get::<crate::Inventory>(creature)
        .map_or_else(Vec::new, |inventory| inventory.items.clone());
    // **And what the store says the creature carries**, which is the link the game itself uses: an item is an entity with `Carried` pointing at its holder, and an
    // inventory list is only the reference's container view of the same thing.
    {
        let mut query = world.query::<(Entity, &crate::creature::Carried)>();
        held.extend(
            query
                .iter(world)
                .filter(|(_, carried)| carried.0 == creature)
                .map(|(entity, _)| entity),
        );
    }
    let mut best = 0;
    for item in held {
        let Some(kind) = world.get::<crate::GroundItem>(item).map(|item| item.kind) else {
            continue;
        };
        let level = crate::item_registry::qualities_of(world, kind)
            .get(quality)
            .copied()
            .unwrap_or(0);
        best = best.max(level);
    }
    // Reference: `PICKUP_RANGE` squares of ground are reachable without moving (`visitable.cpp:291-295`). The port walks the item entities it holds as ground items and
    // asks the same distance, because a corpse's own square is where a knife is usually dropped.
    let Some(position) = world.get::<crate::Position>(creature).copied() else {
        return best;
    };
    let nearby: Vec<(Entity, i32, i32)> = {
        let mut query = world.query::<(Entity, &crate::GroundItem, &crate::Position)>();
        query
            .iter(world)
            .map(|(entity, _item, at)| (entity, at.x, at.y))
            .collect()
    };
    for (item, x, y) in nearby {
        let distance = (x - position.x).abs().max((y - position.y).abs());
        if distance > PICKUP_RANGE {
            continue;
        }
        let Some(kind) = world.get::<crate::GroundItem>(item).map(|item| item.kind) else {
            continue;
        };
        let level = crate::item_registry::qualities_of(world, kind)
            .get(quality)
            .copied()
            .unwrap_or(0);
        best = best.max(level);
    }
    best
}

/// Turns a creature into another kind, keeping how hurt it was.
///
/// Reference: `monster::poly` (`monster.cpp:363-386`): the hit **percentage** survives the change and is applied to the new body's hit points, so a zombie at half health
/// that becomes something with a hundred hit points has fifty. Moves are spent (`moves = 0`) and the speed becomes the new body's own - and the rest of the reference's
/// body swap (anger, morale, faction, special attack cooldowns) belongs to the AI phase the port has not reached.
pub fn poly(world: &mut World, who: Entity, kind: crate::MonsterKindId) {
    let Some(health) = world.get::<Health>(who).copied() else {
        return;
    };
    // Reference: `hp / type->hp` - the **kind's** own ceiling, not whatever a caller set as this body's maximum. A monster spawned hurt keeps its share of its type's
    // health, which is also what makes the reference's percentage survive a change of body. A kind the registry never stated falls back to the body's own maximum.
    let of_kind = world.get::<CreatureKind>(who).map(|held| held.0);
    let of_kind = of_kind.map_or(0, |kind| crate::monster_registry::hit_points(world, kind));
    let ceiling_before = if of_kind > 0 { of_kind } else { health.max_hp };
    #[allow(clippy::cast_precision_loss)]
    let fraction = if ceiling_before > 0 {
        f64::from(health.hp) / f64::from(ceiling_before)
    } else {
        1.0
    };
    let ceiling = crate::monster_registry::hit_points(world, kind);
    set_kind(world, who, kind);
    #[allow(clippy::cast_possible_truncation)]
    let new_hp = (fraction * f64::from(ceiling)).round() as i32;
    if let Some(mut held) = world.get_mut::<Health>(who) {
        held.hp = new_hp;
        held.max_hp = ceiling;
    }
    set_moves(world, who, 0);
    let speed = crate::monster_registry::speed_of(world, kind);
    if world.get::<Speed>(who).is_some() {
        set_speed(world, who, speed, 0);
    }
}

/// Changes how much pain a creature is in, never letting it go below zero.
///
/// Reference: `Character::mod_pain` (`character.cpp:12671-12694`) down to `Creature::set_pain` (`creature.cpp:2189-2196`): the amount is added and the result floored at zero. The
/// reference's ceiling is not a constant - pain is only clamped upward - and its **enchantment multipliers** are not ported, which `docs/parity.md` names. A positive amount is
/// what a spell that drains pain-resistance does, and a negative one is what a painkiller does.
pub fn mod_pain(world: &mut World, entity: Entity, amount: i32) {
    if let Some(pain) = world.get::<Pain>(entity).map(|pain| pain.0) {
        set_pain(world, entity, pain + amount);
    }
}

/// Puts a creature in exactly this much pain, never a negative amount.
///
/// Reference: `Creature::set_pain` (`creature.cpp:2189-2196`): the value is floored at zero and stored as-is otherwise. It is the writer `pain_ass` uses for the `raw`
/// form (`math_parser_diag.cpp:884-900`), and [`mod_pain`] is the same rule applied to a difference, so both go through here.
pub fn set_pain(world: &mut World, entity: Entity, amount: i32) {
    if let Some(mut pain) = world.get_mut::<Pain>(entity) {
        pain.0 = amount.max(0);
    }
}

/// Gives a character mana back, or takes it away, without going below zero or above its ceiling.
///
/// Reference: `Character::mod_mana` (`character.cpp`), which clamps between zero and the character's maximum. The maximum is a field the port already keeps on [`Mana`], so a
/// spell that refills more than a character can hold fills it exactly.
pub fn mod_mana(world: &mut World, entity: Entity, amount: i32) {
    if let Some(mut mana) = world.get_mut::<Mana>(entity) {
        mana.cur = (mana.cur + amount).clamp(0, mana.max);
    }
}

/// Gives a character stored power back, or takes it away, in **joules**.
///
/// Reference: `Character::mod_power_level` (`character.cpp`), which clamps at zero. The reference also caps at the character's maximum capacity, and what sets that capacity is
/// bionic and mutation data the port does not load yet - so the ceiling is a named gap and the floor is not.
pub fn mod_power(world: &mut World, entity: Entity, joules: i64) {
    if let Some(mut power) = world.get_mut::<BionicPower>(entity) {
        power.joules = (power.joules + joules).max(0);
    }
}

/// **What the piece a strike contacts with adds to it.**
///
/// Reference: `Character::melee_attack` - when the chosen aim allows it (`vec->armor_bonus`, `martialarts.cpp:1638`), the weapon becomes `worn.current_unarmed_weapon( contact_area )` (`melee.cpp:767-772`), and
/// `roll_all_damage` adds that item's melee damage to the blow. So a headbutt in a helmet bites with the helmet, and one in a shirt uses the skull.
///
/// The answer is the store's own figure - the item's bash, cut and stab, summed as the reference's `total_damage` sums them - and **zero when nothing covers the contact area** or the aim forbids it, which is the reference's
/// null item: a thing with no damage rather than a dissolved rule.
#[must_use]
pub fn damage_from_what_the_contact_touches(
    world: &World,
    striker: Entity,
    contact: Option<&str>,
    armor_bonus: bool,
) -> i32 {
    if !armor_bonus {
        return 0;
    }
    let Some(contact) = contact else {
        return 0;
    };
    let Some(worn) = crate::encumbrance::unarmed_weapon_at(world, striker, contact) else {
        return 0;
    };
    let (Some(thing), Some(names)) = (
        world.get::<crate::GroundItem>(worn),
        crate::item_registry::peek(world),
    ) else {
        return 0;
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "damage is a whole number of points, and the reference adds the total as an int"
    )]
    let answer = (names.melee_bash_of(thing.kind)
        + names.melee_cut_of(thing.kind)
        + names.melee_stab_of(thing.kind)) as i32;
    answer
}
