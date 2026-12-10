//! How fast a monster mends, and when the mending arrives.
//!
//! Reference: `monster::regenerate` (`src/monster.cpp:4094-4103`). A monster's hourly rate is the data's own `regenerates` when a type states one, and otherwise one of two
//! fallbacks: four times the flesh rate for a body that `REVIVES` and is not `DORMANT`, and the flesh rate itself for anything made of flesh or vegetable matter. The
//! reference then heals `roll_remainder( regen * dt )` - a **fractional** hourly rate turned into whole hit points by a draw, so a slow mending lands as a point every so
//! often instead of never.

use bevy_ecs::prelude::*;

/// How many hit points a creature mends in an hour, as a component on the creature.
///
/// Reference: `monster::regenerate` reads `type->regenerates`, the type's hit points, its flags and its materials **every turn**. The port works the answer out once, when
/// the creature is placed, and keeps it: the type cannot change under a monster, and a rule that has already been decided does not need deciding again.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Mending {
    /// The hit points it mends in an hour.
    pub per_hour: f64,
    /// The speed its type gives it, which is what mending restores it towards.
    pub type_speed: i32,
    /// The hit points its type gives it, which is the ceiling both mending and speed read.
    pub type_hp: i32,
    /// Whether its type mends **by** the dark (`mtype::regenerates_in_dark`, `mtype.h:541`).
    pub in_dark: bool,
}

/// How many turns an hour is.
///
/// Reference: `to_turns<int>( 1_hours )` - the game's turn is one second, so an hour is three thousand six hundred of them.
pub const TURNS_PER_HOUR: i32 = 3_600;

/// The hit points a monster mends in an hour.
///
/// Reference: `monster::regenerate` (`monster.cpp:4094-4103`), in the reference's own order: a stated rate first, then the reviving rate, then the flesh rate. `materials`
/// are the type's own, and `dormant` is the `DORMANT` flag that keeps a reviving body still.
#[must_use]
pub fn mending_per_hour(
    hit_points: i32,
    revives: bool,
    dormant: bool,
    materials: &[&str],
    stated: f64,
) -> f64 {
    if stated > 0.0 {
        return stated;
    }
    #[allow(clippy::cast_precision_loss)]
    let hp = f64::from(hit_points);
    if revives && !dormant {
        return 0.02 * hp;
    }
    if materials
        .iter()
        .any(|material| matches!(*material, "flesh" | "iflesh" | "veggy"))
    {
        return 0.005 * hp;
    }
    0.0
}

/// **How fast a survivor mends**, in hit points a turn, given how deeply asleep it is.
///
/// **How fast a creature heals**, with its `REGEN_HP` and `REGEN_HP_AWAKE` mutations on it.
///
/// Reference: `Character::healing_rate` (`character.cpp:6275-6297`) asks both enchantments of the creature; [`healing_rate`] is the arithmetic and this is the half that reads the store.
/// The base is the caller's because it is the `PLAYER_HEALING_RATE` or `NPC_HEALING_RATE` option and the port has no options table.
#[must_use]
pub fn healing_rate_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    base: f32,
    at_rest_quality: f32,
    lifestyle: f32,
) -> f32 {
    let healing =
        crate::mutations::enchantment_values_in(world, creature, "REGEN_HP").unwrap_or((0.0, 0.0));
    let awake = crate::mutations::enchantment_values_in(world, creature, "REGEN_HP_AWAKE")
        .unwrap_or((0.0, 0.0));
    healing_rate(base, at_rest_quality, healing, awake, lifestyle)
}

/// Reference: `Character::healing_rate( at_rest_quality )` (`character.cpp:6275-6297`), in the reference's own order:
///
/// - `rest` is the rest quality clamped to `[0, 1]`;
/// - `heal_rate` is the base rate through `modify_value( REGEN_HP, base )`;
/// - the **awake** term is `( 1 - rest ) * heal_rate * ( modify_value( REGEN_HP_AWAKE, 1 ) - 1 )` - so a body with no `REGEN_HP_AWAKE` enchantment multiplies its waking rate by
///   **zero** and mends nothing while it is up. That is the reference's arithmetic and not a transcription slip: `modify_value( ... , 1 ) - 1` is zero for an empty cache;
/// - the **asleep** term is `rest * heal_rate * ( 1 + lifestyle / 200 )`;
/// - a final rate below seven millionths of a point a turn is answered as **zero**, the reference's own floor for "negligible".
///
/// The base rate is passed in because it is an option - `PLAYER_HEALING_RATE` for the player and `NPC_HEALING_RATE` for everyone else - and the option table is the caller's.
#[must_use]
pub fn healing_rate(
    base: f32,
    at_rest_quality: f32,
    healing: (f64, f64),
    awake: (f64, f64),
    lifestyle: f32,
) -> f32 {
    let rest = at_rest_quality.clamp(0.0, 1.0);
    let (heal_add, heal_multiply) = healing;
    let (awake_add, awake_multiply) = awake;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps these rates in floats, and its own modify_value answers a double"
    )]
    let heal_rate =
        crate::mutations::apply_enchantments(f64::from(base), heal_add, heal_multiply) as f32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps these rates in floats, and its own modify_value answers a double"
    )]
    let awake_multiplier =
        crate::mutations::apply_enchantments(1.0, awake_add, awake_multiply) as f32;
    let awake_rate = (1.0 - rest) * heal_rate * (awake_multiplier - 1.0);
    let asleep_rate = rest * heal_rate * (1.0 + lifestyle / 200.0);
    let final_rate = awake_rate + asleep_rate;
    // **Seven millionths is the reference's "negligible"** - one hit point a day - and a rate below it is not a slow mending, it is none.
    if final_rate.abs() < 0.000_007 {
        return 0.0;
    }
    final_rate
}

/// What one stretch of time mends, as whole hit points.
///
/// Reference: `roll_remainder( regen * to_turns<int>( dt ) / to_turns<int>( 1_hours ) )` - the rate is per hour, so the fraction of an hour is what the draw is scaled by,
/// and `roll_remainder` turns that fraction into a whole point with the fraction as its chance. A world with no dice mends **nothing**, which is the port's own convention:
/// a rule that needs a draw does not guess one.
pub fn mend_over(world: &mut World, per_hour: f64, turns: i32) -> i32 {
    if per_hour <= 0.0 || turns <= 0 {
        return 0;
    }
    let expected = per_hour * f64::from(turns) / f64::from(TURNS_PER_HOUR);
    let Some(mut rolls) = crate::singletons::take_rolls(world) else {
        return 0;
    };
    let whole = rolls.roll_remainder(expected);
    crate::singletons::put_rolls(world, rolls);
    whole
}

/// Mends every creature that has a rate, by however much this turn earns it.
///
/// Reference: `monster::process_turn` calls `regenerate( 1_turns )` (`monster.cpp:4094`), so the mending is a per-turn act on every monster rather than a bookkeeping
/// number somewhere else. A creature with no [`Mending`] does not mend, which is what a type that states no rate and is not flesh means.
///
/// Returns how many hit points were given back in total, which is what a test can count.
pub fn mend_everyone(world: &mut World) -> i32 {
    let rates: Vec<(Entity, Mending)> = world
        .query::<(Entity, &Mending)>()
        .iter(world)
        .map(|(entity, rate)| (entity, *rate))
        .collect();
    let mut healed = 0;
    for (entity, rate) in rates {
        // Reference: `monster::process_effects` heals the stated rate, then, for a type that mends **by** the dark, adds `50 * e^(-light^2/10000)` when the square is out of the sun
        // (`monster.cpp:3460-3494`). The two are separate heals in the reference and are summed here into one, which is the same number and one fewer place to mend the body twice.
        let mut amount = mend_over(world, rate.per_hour, 1);
        if rate.in_dark
            && let Some((x, y, _z)) = world
                .get::<crate::Position>(entity)
                .map(|at| (at.x, at.y, at.z))
        {
            // **Read, never created**: a system that reads light must not give a bare world a light map, or the next system that looks at the map sees an empty one
            // and calls it darkness. A world with no light answers zero, which is what this rule already did with an empty map.
            let light = crate::singletons::holder::<crate::TheLight>(world)
                .and_then(|holder| world.get::<crate::Light>(holder))
                .and_then(|light| light.at(x, y))
                .map_or(0.0, |quarters| quarters.max());
            amount += crate::creature::dark_regeneration(light);
        }
        if amount == 0 {
            continue;
        }
        crate::creature::heal(world, entity, amount);
        healed += amount;
        // Reference: `monster::process_effects` (`monster.cpp:3473-3486`) says one of three lines on `one_in( 2 )`, and the grade is the amount **actually healed**. The message is a
        // warning (`m_warning`): a mending enemy is bad news.
        if let Some(mut rolls) = crate::singletons::take_rolls(world) {
            let speaks = rolls.one_in(2);
            crate::singletons::put_rolls(world, rolls);
            if speaks && let Some(line) = crate::creature::regeneration_message(amount) {
                let mut name = world
                    .get::<crate::creature::Creature>(entity)
                    .map(|creature| creature.name.clone())
                    .filter(|name| !name.is_empty());
                if name.is_none()
                    && let Some(kind) = world.get::<crate::creature::CreatureKind>(entity)
                {
                    name = crate::monster_registry::name_of(world, kind.0);
                }
                let name = name.unwrap_or_else(|| "monster".to_owned());
                crate::messages::push_kind(
                    world,
                    &line.replacen("%s", &name, 1),
                    crate::messages::MessageKind::Warning,
                );
            }
        }
        // Reference: the same function puts speed back as the body mends (`monster.cpp:4104-4115`), so a monster that was slowed by its wounds walks faster as it heals.
        let now = crate::creature::health_of(world, entity).unwrap_or(0);
        let base = world
            .get::<crate::creature::Speed>(entity)
            .map(|speed| speed.base);
        if let Some(base) = base
            && let Some(faster) = speed_back(base, rate.type_speed, amount, rate.type_hp, now)
            && let Some(mut speed) = world.get_mut::<crate::creature::Speed>(entity)
        {
            speed.base = faster;
        }
    }
    healed
}

/// What a monster's base speed becomes after mending, or nothing when it is already as fast as its type.
///
/// Reference: `monster::regenerate` (`monster.cpp:4104-4115`). The reference only touches the speed while it is below the type's own, then either puts it all back when the hit
/// points are (`hp >= type->hp`) or gives `max( healed * type_speed / type_hp, 1 )`. The **floor of one** is the reference's, and it is what stops a monster that mends a
/// sliver from standing still for ever.
#[must_use]
pub fn speed_back(base: i32, type_speed: i32, healed: i32, type_hp: i32, hp: i32) -> Option<i32> {
    if base >= type_speed {
        return None;
    }
    if hp >= type_hp {
        return Some(type_speed);
    }
    if type_hp <= 0 {
        return None;
    }
    let delta = (healed * type_speed / type_hp).max(1);
    Some((base + delta).min(type_speed))
}

/// Whether a corpse is ready to get up again.
///
/// Reference: `item::ready_to_revive` (`item.cpp:8877-8912`). The age comes in whole hours and is worked out from the corpse's own clock; damage makes it **younger**
/// (`age_in_hours /= damage_level + 1`), and `rez_factor` is `48 - age_in_hours`. A corpse older than six hours is ready when the factor has run out, or on a one-in-`rez_factor`
/// chance. Everything the reference does with vehicles and the player's distance is left out on purpose: this store has no vehicle and no distance rule for a corpse.
#[must_use]
pub fn ready_to_revive(
    age_hours: i32,
    damage_level: i32,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> bool {
    let mut age = age_hours;
    if damage_level > 0 {
        age /= damage_level + 1;
    }
    if age <= 6 {
        return false;
    }
    let rez_factor = 48 - age;
    rez_factor <= 0 || rolls.one_in(rez_factor)
}

/// The burn ratio the data ships: "base stamina burn per 100 moves of the walking player" (`data/core/external_options.json:39-43`).
pub const BASE_STAMINA_BURN_RATE: i32 = 15;

/// How full the creature's tank is, from zero to one - and one when it has no [`Stamina`] of its own, because a creature that never tires pays as a rested one does.
#[must_use]
pub fn stamina_ratio(world: &World, creature: Entity) -> f32 {
    let Some(stamina) = world.get::<crate::creature::Stamina>(creature) else {
        return 1.0;
    };
    if stamina.max <= 0.0 {
        return 1.0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a ratio of two stamina figures is single precision in the reference too"
    )]
    let shrunk = (stamina.cur / stamina.max).clamp(0.0, 1.0) as f32;
    shrunk
}

/// **What a step of `moves` takes out of a creature**, and how much it was.
///
/// Reference: `burn_ratio` starts at [`BASE_STAMINA_BURN_RATE`], gains a percentage for being overburdened and for swimming (neither is ported), and is multiplied by the movement mode's
/// stamina multiplier (one for walking). The burn is `moves * ratio / 100` times `stamina_move_cost_mod` - which is `( ratio + 1 ) / 2`, **the reciprocal of what the price divides
/// by** (`character.cpp:7006-7008`). Truncated, and floored at zero: a creature cannot owe stamina.
pub fn burn(world: &mut World, creature: Entity, moves: i32) -> i32 {
    if world.get::<crate::creature::Stamina>(creature).is_none() {
        return 0;
    }
    // **What the load costs before the mode does** (`character.cpp:6972-6992`): the ratio gains the percentage the character is over their capacity by, and only then is
    // it multiplied by the move mode's own factors.
    let overburden = overburden_percentage(world, creature) + swimming_burn(world, creature);
    // **The mode is part of what a step costs in wind** (`character.cpp:7006-7010`): a run burns seven times a walk's stamina for the same movement points, and the
    // mode's speed multiplier is applied too - so the two pull against each other exactly as they do in the reference.
    let (stamina_mult, speed_mult) = crate::move_modes::burn_factors(world, creature);
    let burn = burn_for_mode_with(
        moves,
        stamina_ratio(world, creature),
        stamina_mult,
        speed_mult,
        overburden,
    );
    // **The strain the load puts on the body** (`character.cpp:7010-7021`) is asked after the wind is spent: a character at zero stamina is the one the rule is about.
    let _ = strain_pain(world, creature);
    if let Some(mut tank) = world.get_mut::<crate::creature::Stamina>(creature) {
        tank.cur = (tank.cur - f64::from(burn)).max(0.0);
    }
    burn
}

/// **The burn itself, without a store**: what a step of `moves` takes out of a creature whose tank stands at `ratio`.
///
/// The modifier is the **reciprocal** of the one the price divides by: `stamina_move_cost_mod` is `( ratio + 1 ) / 2` and the burn multiplies by it, so a tired creature pays more
/// per step and each step costs it less. Truncated.
#[must_use]
pub fn burn_for(moves: i32, ratio: f32) -> i32 {
    burn_for_mode(moves, ratio, 1.0, 1.0)
}

/// **The burn with the movement mode's two factors**, which is the reference's own expression (`character.cpp:7006-7010`).
///
/// `stamina_mult` is `move_mode->stamina_mult()` - seven for a run, one for a walk - and `speed_mult` is the mode's `move_speed_multiplier`, which the reference applies as
/// `get_modifier( character_modifier_move_mode_move_cost_mod )`. A run therefore burns seven times as much for the same movement points while a square costs it half as many,
/// which is why running is faster than it is cheap.
#[must_use]
pub fn burn_for_mode(moves: i32, ratio: f32, stamina_mult: f32, speed_mult: f32) -> i32 {
    burn_for_mode_with(moves, ratio, stamina_mult, speed_mult, 0)
}

/// **The percentage a character is over their capacity by**, which is what the burn ratio gains.
///
/// Reference: `Character::burn_move_stamina` (`character.cpp:6972-6992`). The carried weight is everything held, **plus half the difference between the healthy weight's
/// calories and the stored ones** - a character who has been starving is carrying their deficit with them (the reference's `fat_penalty`), and it is what the capacity is
/// measured against. A percentage is `( current - capacity ) * 100 / capacity`, truncated and never negative, and the capacity is floored at a gram so a creature that can
/// carry nothing is overburdened by everything rather than dividing by zero.
#[must_use]
pub fn overburden_percentage(world: &mut World, creature: Entity) -> i32 {
    let carried = crate::inventory::weight_carried_now(world, creature);
    let capacity = crate::creature::carrying_capacity(world, creature).max(1);
    let fat_penalty = {
        // `get_healthy_kcal()` and `get_stored_kcal()`, both in kilocalories, and `KCAL_PER_KG` - the reference's own conversion (`character.h:123`).
        const KCAL_PER_KG: f64 = 3_500.0 * 2.204_62;
        let body = world
            .get::<crate::body::BodyClock>(creature)
            .map(|clock| clock.healthy_kcal);
        let needs = world
            .get::<crate::body::Needs>(creature)
            .map(|needs| needs.stored_calories);
        match (body, needs) {
            (Some(healthy), Some(stored)) => {
                let deficit = (healthy - stored / 1_000).max(0);
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a calorie deficit is a small count of kilocalories"
                )]
                let deficit = deficit as f64;
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the reference carries the penalty in grams"
                )]
                let grams = (0.5 * deficit / KCAL_PER_KG * 1_000.0) as i64;
                grams
            }
            _ => 0,
        }
    };
    overburden_of(carried + fat_penalty, capacity)
}

/// **The percentage itself**: the excess over capacity, in whole percent, or nothing when the load is within it.
///
/// Reference: `( current_weight - max_weight ) * 100 / max_weight` in `units::mass` - which is integer division on the mass's own units, so the port does it on grams
/// and truncates. The upstream case (`char_stamina_test.cpp:341-365`) pins the edges: 101 % of capacity is one percent over, 199 % is ninety-nine, and 200 % is a hundred.
#[must_use]
pub fn overburden_of(carried_g: i64, capacity_g: i64) -> i32 {
    let capacity = capacity_g.max(1);
    if carried_g <= capacity {
        return 0;
    }
    let excess = carried_g - capacity;
    // The quotient is a percentage: a load of a few million grams against a few thousand cannot overflow an i64, and the cast is the reference's truncation.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a percentage of weight is small"
    )]
    let percent = (excess * 100 / capacity) as i32;
    percent
}

/// [`burn_for_mode`], with the overburden percentage the ratio gains.
#[must_use]
pub fn burn_for_mode_with(
    moves: i32,
    ratio: f32,
    stamina_mult: f32,
    speed_mult: f32,
    overburden: i32,
) -> i32 {
    let modifier = crate::run_cost::stamina_cost_modifier(ratio);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a step's movement points are a small count"
    )]
    let spent = moves as f32;
    #[expect(
        clippy::cast_precision_loss,
        reason = "the burn ratio is a small percentage"
    )]
    let share = (BASE_STAMINA_BURN_RATE + overburden) as f32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference burns a whole number of stamina points"
    )]
    let burn = (spent * share / 100.0 * modifier.recip() * stamina_mult * speed_mult) as i32;
    burn.max(0)
}

/// How much wind a character gets back in a turn at rest: `PLAYER_BASE_STAMINA_REGEN_RATE` (`data/core/external_options.json`).
pub const BASE_WIND_BACK_PER_TURN: f64 = 20.0;

/// How much wind comes back in a turn.
///
/// Reference: `Character::update_stamina` (`character.cpp:7022-7082`). The multiplier is one normally and **a tenth when winded**, floored at a tenth
/// (`std::max<float>( 0.1f, base_multiplier )`), and the rate itself is floored at one - `std::max( 1.0f, effective_regen_rate ... )` - so there is always some recovery.
#[must_use]
pub fn wind_back_per_turn(base_rate_per_turn: f64, winded: bool) -> f64 {
    let multiplier: f64 = if winded { 0.1 } else { 1.0 };
    let multiplier = multiplier.max(0.1);
    multiplier * base_rate_per_turn.max(1.0)
}

/// Gives a character its wind back over some turns, clamped to what it can hold.
///
/// Reference: `Character::update_stamina`'s tail (`character.cpp:7079-7082`): `ceil( stamina_recovery * turns )`, added, then `std::min( std::max( get_stamina(), 0 ), max_stam )`.
pub fn recover_wind(
    world: &mut World,
    entity: Entity,
    base_rate_per_turn: f64,
    winded: bool,
    turns: i64,
) -> i32 {
    let per_turn = wind_back_for(world, entity, base_rate_per_turn, winded, 1);
    #[allow(clippy::cast_precision_loss)]
    let total = (per_turn * turns as f64).ceil();
    #[allow(clippy::cast_possible_truncation)]
    let added = total as i32;
    if let Some(mut stamina) = world.get_mut::<crate::creature::Stamina>(entity) {
        stamina.cur = (stamina.cur + f64::from(added)).clamp(0.0, stamina.max);
        return added;
    }
    0
}

/// **The pain a body under load can add**, or nothing when it does not.
///
/// Reference: `Character::burn_move_stamina` (`character.cpp:7010-7021`), transcribed from the upstream case
/// `burning_stamina_when_overburdened_may_cause_pain` (`char_stamina_test.cpp:378-420`):
///
/// - only a character **over** their capacity is asked at all;
/// - and only one that is out of breath **or** has a bad back;
/// - the chance is `one_in( 35 - 5 * carried / ( capacity / 2 ) )`, which is `one_in` and therefore **certain at one or below** - the reference's own
///   short circuit, which is why the upstream case can state three and a half times the capacity as a guaranteed result;
/// - and the pain is one, only while the excess in eight-hundred-gram steps is **more than the pain already felt**, and never past a hundred.
///
/// Answers what it added, so a caller can report it and a test can say so.
#[must_use]
pub fn strain_pain(world: &mut World, creature: Entity) -> Option<i32> {
    let carried = crate::inventory::weight_carried_now(world, creature);
    let capacity = crate::creature::carrying_capacity(world, creature).max(1);
    if carried <= capacity {
        return None;
    }
    let out_of_breath = world
        .get::<crate::creature::Stamina>(creature)
        .is_none_or(|tank| tank.cur <= 0.0);
    if !out_of_breath && !crate::traits::has_trait(world, creature, "BADBACK") {
        return None;
    }
    let chance = 35 - 5 * carried / (capacity / 2).max(1);
    let struck = if chance <= 1 {
        // **`one_in` is certain at one or less**, and the reference short-circuits before it rolls - which is what makes the heaviest loads deterministic.
        true
    } else {
        let mut rolls = crate::singletons::take_rolls(world)?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a chance of one in a few tens"
        )]
        let struck = rolls.one_in(chance as i32);
        crate::singletons::put_rolls(world, rolls);
        struck
    };
    if !struck {
        return None;
    }
    let pain = world
        .get::<crate::creature::Pain>(creature)
        .map_or(0, |pain| pain.0);
    // The reference: `( current_weight - max_weight ) / 800_gram > get_pain() && get_pain() < 100`.
    if (carried - capacity) / 800 > i64::from(pain) && pain < 100 {
        crate::creature::mod_pain(world, creature, 1);
        return Some(1);
    }
    None
}

/// **What deep water adds to the burn ratio**: the swimming term (`character.cpp:6994-7003`).
///
/// A character standing in deep water who is not waterwalking, and is not walking a floor under it, adds `100 / pow( 1.1, swimming skill )` to the ratio -
/// a hundred at no skill, sixty-two at five, thirty-eight at ten. The reference's last negation is a vehicle that floats, which the port has no in-step vehicle
/// for; the term is declared in `docs/parity.md` rather than guessed at.
#[must_use]
pub fn swimming_burn(world: &World, creature: Entity) -> i32 {
    let Some(position) = world.get::<crate::Position>(creature) else {
        return 0;
    };
    let square = (position.x, position.y, position.z);
    let Some(code) = crate::square::terrain_at(world, square) else {
        return 0;
    };
    if !crate::terrain_types::has_flag(world, code, "DEEP_WATER") {
        return 0;
    }
    if crate::creature_flags::has_flag(world, creature, "WATERWALKING") {
        return 0;
    }
    // `( !has_flag( WALK_UNDERWATER ) || here.has_flag( GOES_DOWN, pos ) )`: a character who can walk the bottom is not swimming when there is a bottom to walk.
    if crate::creature_flags::has_flag(world, creature, "WALK_UNDERWATER")
        && crate::terrain_types::has_flag(world, code, "GOES_DOWN")
    {
        return 0;
    }
    // `!has_flag_furn( BRIDGE )`: a bridge over deep water is a floor.
    if crate::square::furniture_at(world, square)
        .is_some_and(|code| crate::furniture_types::has_flag(world, code, "BRIDGE"))
    {
        return 0;
    }
    let skill = f64::from(crate::skills_of::level_of(world, creature, "swimming"));
    let addition = 100.0 / 1.1_f64.powf(skill);
    // The reference adds a double to an int, which truncates toward zero - `burn_ratio += 100 / pow(...)`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference truncates the ratio's addition"
    )]
    let addition = addition as i32;
    addition
}

/// **How much wind comes back in a turn, with the breath that carries it.**
///
/// Reference: `Character::update_stamina` (`character.cpp:7040-7044`): `stamina_multiplier * std::max( 1.0f, effective_regen_rate * breathing )` - the winded multiplier
/// first, then the base rate scaled by the breathing modifier and floored at one, so a mouth covered by a scarf still gets a breath back.
#[must_use]
pub fn wind_back_per_turn_with(base_rate_per_turn: f64, winded: bool, breathing: f64) -> f64 {
    let multiplier: f64 = if winded { 0.1 } else { 1.0 };
    let multiplier = multiplier.max(0.1);
    multiplier * (base_rate_per_turn * breathing).max(1.0)
}

/// **[`wind_back_for`] over some turns, as the reference adds it**: `ceil( stamina_recovery * turns )`.
#[must_use]
pub fn wind_back_for(
    world: &World,
    creature: Entity,
    base_rate_per_turn: f64,
    winded: bool,
    turns: i64,
) -> f64 {
    // **The breath is a fact about the character, read from the store** (`stamina_recovery_breathing_mod`, which is the breathing limb score): a character with no body
    // installed breathes at one, which is the honest answer for a thing whose parts the port has never been told about.
    let breathing = crate::character_modifiers::character_modifier(
        world,
        creature,
        "stamina_recovery_breathing_mod",
    )
    .unwrap_or(1.0);
    let per_turn = wind_back_per_turn_with(base_rate_per_turn, winded, breathing);
    #[expect(clippy::cast_precision_loss, reason = "turns are a small count")]
    let turns = turns as f64;
    per_turn * turns
}

/// Everything `Character::mend`'s healing factor reads about a body, gathered so the arithmetic has no store in it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the reference reads four separate flags here, and naming them is what keeps two of them from being swapped"
)]
#[derive(Debug, Clone, Copy)]
pub struct LimbMending {
    /// Whether the body is smoking: `has_effect( effect_cig )`.
    pub smoking: bool,
    /// The nicotine addiction level.
    pub nicotine_addiction: i32,
    /// Whether the body is drunk: `has_effect( effect_drunk )`.
    pub drunk: bool,
    /// The alcohol addiction level.
    pub alcohol_addiction: i32,
    /// How many rads the body carries.
    pub rad: i32,
    /// The `RADIOGENIC` trait.
    pub radiogenic: bool,
    /// Whether the body is asleep: `has_effect( effect_sleep )`.
    pub sleeping: bool,
    /// Its sleepiness, against the reference's `DEAD_TIRED` of 383.
    pub sleepiness: i32,
    /// Its rest quality: `rest_quality()`.
    pub rest_quality: f32,
    /// Its lifestyle.
    pub lifestyle: f32,
    /// Kilocalories stored.
    pub stored_kcal: i32,
    /// Kilocalories a healthy body of its size stores.
    pub healthy_kcal: i32,
    /// Its thirst.
    pub thirst: f32,
}

/// **How fast a broken limb mends**, as the factor every mending step is scaled by.
///
/// Reference: `Character::mend` (`suffer.cpp:1803-1870`), in the reference's order: smoke or the nicotine withdrawal scale, drink or the alcohol one, radiation unless radiogenic, sleep
/// at four times or dead tiredness at three quarters or rest at `1 + rest_quality`, lifestyle, the square root of stored over healthy calories, the thirst slide, and **then**
/// `MENDING_MODIFIER`. A factor of zero or less mends nothing - the reference returns early rather than spreading a zero rate over the limb.
#[must_use]
pub fn limb_mending_factor(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    mending: &LimbMending,
) -> f32 {
    let mut factor = 1.0_f32;
    // **The effect and the withdrawal are alternatives**, which is the reference's own if/else: smoking is a flat half, and an addiction without the effect scales with its level.
    if mending.smoking {
        factor *= 0.5;
    } else {
        factor *= addiction_scaling(0.25, 0.75, mending.nicotine_addiction);
    }
    if mending.drunk {
        factor *= 0.5;
    } else {
        factor *= addiction_scaling(0.25, 0.75, mending.alcohol_addiction);
    }
    if mending.rad > 0 && !mending.radiogenic {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a rad count is a few thousand, well inside a float's exact range"
        )]
        let rad = mending.rad as f32;
        factor *= ((1000.0 - rad) / 1000.0).clamp(0.0, 1.0);
    }
    // **Bed rest, then tiredness, then resting awake** (`suffer.cpp:1839-1848`): one of the three, never a sum.
    if mending.sleeping {
        factor *= 4.0;
    } else if mending.sleepiness > 383 {
        factor *= 0.75;
    } else {
        factor *= 1.0 + mending.rest_quality;
    }
    factor *= 1.0 + mending.lifestyle / 200.0;
    // The square root drops off faster below one, which is the reference's own comment about the line.
    if mending.healthy_kcal > 0 {
        let stored = f32::from(
            i16::try_from(mending.stored_kcal.clamp(0, i32::from(i16::MAX))).unwrap_or(i16::MAX),
        );
        let healthy = f32::from(
            i16::try_from(mending.healthy_kcal.min(i32::from(i16::MAX))).unwrap_or(i16::MAX),
        );
        factor *= (stored / healthy).sqrt();
    }
    factor *= 1.0 - ((mending.thirst - 80.0) / 300.0).clamp(0.0, 1.0);
    // **The mutagenic factor is last** (`suffer.cpp:1863-1864`), applied to everything above rather than to the base.
    let (add, multiply) =
        crate::mutations::enchantment_values_in(world, creature, "MENDING_MODIFIER")
            .unwrap_or((0.0, 0.0));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps the factor in a float and its modify_value answers a double"
    )]
    {
        let scaled = crate::mutations::apply_enchantments(f64::from(factor), add, multiply) as f32;
        if scaled <= 0.0 { 0.0 } else { scaled }
    }
}

/// The reference's addiction scale (`suffer.cpp:212-220`): one below the minimum level, and a lerp between the two figures above it.
fn addiction_scaling(at_min: f32, at_max: f32, level: i32) -> f32 {
    const MIN: i32 = 3;
    const MAX: i32 = 20;
    if level < MIN {
        return 1.0;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "an addiction level is a small integer and the reference mixes it into a float"
    )]
    let along = (level - MIN) as f32 / (MAX - MIN) as f32;
    at_min + (at_max - at_min) * along.clamp(0.0, 1.0)
}

/// One body part, as the mending loop sees it.
///
/// The part's **`mend_rate` and `MEND_LIMB` are not here**: the table holds them (`body_part_data`), and a caller that stated them was asserting what the data already says - which is how a
/// prosthetic leg, whose rate is zero, could have been handed a rate of one by any caller who did not know.
#[derive(Debug, Clone, PartialEq)]
pub struct MendingLimb {
    /// The part's id, which is what the table is asked by.
    pub id: String,
    /// Whether the limb is broken: `is_limb_broken`.
    pub broken: bool,
    /// Whether a splint is worn on it: `worn_with_flag( flag_SPLINT )`.
    pub splinted: bool,
    /// How many turns of mending it already carries, or nothing when it is not mending yet.
    pub mending_turns: Option<i32>,
    /// The maximum duration of its mending effect.
    pub max_turns: i32,
}

/// What one limb did this turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MendStep {
    /// The limb is whole, or it is broken and cannot be mended right now.
    Skipped,
    /// Mending began, and the effect is this many turns long.
    Began(i32),
    /// Mending grew to this many turns in total.
    Grew(i32),
    /// The limb finished mending and is back to one hit point.
    Mended,
}

/// **Which broken limbs mend this turn, and by how much.**
///
/// Reference: `Character::mend` (`suffer.cpp:1872-1906`). `needs_splint` is reset to `!MEND_ALL` on **every iteration**, so a `MEND_LIMB` part does not lend its exemption to the next one; only a broken
/// and splinted-or-exempt limb goes on; the **running** factor is multiplied by that part's `mend_rate`; and `roll_remainder( rate_multiplier * healing_factor )` turns are rolled. The answer has one
/// entry per limb in the order the parts were given, so a caller can line it up with its own parts.
///
/// **The factor accumulates across limbs** - that is the reference's arithmetic, not a slip - and it is the one part of this rule a single broken limb cannot show.
#[must_use]
pub fn mend_limbs(
    world: &bevy_ecs::prelude::World,
    healing_factor: f32,
    rate_multiplier: f32,
    mend_all: bool,
    limbs: &[MendingLimb],
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Vec<MendStep> {
    let mut factor = healing_factor;
    limbs
        .iter()
        .map(|limb| {
            // **Reset per limb**, exactly where the reference resets it.
            let mut needs_splint = !mend_all;
            if !limb.broken {
                return MendStep::Skipped;
            }
            let (mend_rate, mend_limb) = crate::body_part_data::mend_facts_of(world, &limb.id);
            if mend_limb {
                needs_splint = false;
            }
            if needs_splint && !limb.splinted {
                return MendStep::Skipped;
            }
            factor *= mend_rate;
            let rolled = crate::roll_remainder(f64::from(rate_multiplier * factor), rolls);
            match limb.mending_turns {
                None => MendStep::Began(rolled),
                Some(turns) => {
                    let grown = turns + rolled;
                    if grown >= limb.max_turns {
                        MendStep::Mended
                    } else {
                        MendStep::Grew(grown)
                    }
                }
            }
        })
        .collect()
}
