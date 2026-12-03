//! How rotten a food is.
//!
//! Reference: `item::get_relative_rot` (`item.cpp:8092-8098`) is `rot / get_shelf_life`; `item::get_shelf_life` (`item.cpp:8080-8090`) is the comestible slot's
//! `spoils`, and nothing for anything else. The port's rot is the turns a [`crate::GroundItem`] has lain there; the temperature `item::calc_rot` scales that by
//! (`item.cpp:8205-8244`) is declared, not ported.

use bevy_ecs::prelude::*;

use crate::item_registry::spoils_of;

/// How far into its shelf life a food is: `rot / shelf life`.
///
/// A shelf life of zero (a thing that does not go bad) answers zero, and so does an age of zero. The reference does not clamp the result: past 1.0 the food is
/// rotten, and the ratio keeps counting so `item::calc_rot` knows when it has rotted away (2.0 for food, always for corpses).
#[must_use]
pub fn relative_rot(age_turns: i64, spoils_in_turns: i64) -> f32 {
    if age_turns <= 0 || spoils_in_turns <= 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let age = age_turns as f32;
    #[allow(clippy::cast_precision_loss)]
    let shelf = spoils_in_turns as f32;
    age / shelf
}

/// How rotten a thing lying in the world is.
#[must_use]
pub fn rot_of(world: &World, item: Entity) -> f32 {
    let Some(ground) = world.get::<crate::GroundItem>(item) else {
        return 0.0;
    };
    relative_rot(ground.age, spoils_of(world, ground.kind))
}

/// How much rot an hour at a given temperature gives a food: `item::calc_hourly_rotpoints_at_temp` (`item.cpp:8184-8203`).
///
/// 3,600 rot points an hour at 65 F (18.3 C); the rate doubles every 16 F warmer and halves every 16 F colder; from 38 F down to 32 F it is a
/// straight line to zero; at or below freezing it is zero; and above 105 F it stops climbing (about 20,364.67 an hour). The reference speaks
/// Fahrenheit and the port's weather speaks Celsius, so the branch points are its Fahrenheit numbers and only the argument is converted.
#[must_use]
pub fn hourly_rotpoints_at_temp(celsius: f32) -> f32 {
    let fahrenheit = celsius * 9.0 / 5.0 + 32.0;
    let freezing = 32.0;
    let dropoff = 38.0;
    let max_rot_temp = 105.0;
    if fahrenheit <= freezing {
        0.0
    } else if fahrenheit < dropoff {
        600.0 * (-27.0f32 / 16.0).exp2() * (fahrenheit - freezing)
    } else if fahrenheit < max_rot_temp {
        3_600.0 * ((fahrenheit - 65.0) / 16.0).exp2()
    } else {
        3_600.0 * ((max_rot_temp - 65.0) / 16.0).exp2()
    }
}

/// What crawls out of a thing that rotted away, and how many.
///
/// Reference: `map::rotten_item_spawn` (`map.cpp:8331-8361`): a creature already standing on the square stops it, a thing whose data names no monster stops it, then
/// `rng(0, 100) < chance` decides and `rng(amount.first, amount.second)` says how many of the named kind appear. The **group** branch (`rot_spawn_group`) needs the monster-group
/// model, which the port does not have, so a group is declared rather than approximated; a spawn is logged in the world rather than announced, because the port has no message surface
/// for a thing the player sees.
#[must_use]
pub fn spawn_from_rot(
    world: &mut World,
    item: Entity,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> i32 {
    let Some(square) = world
        .get::<crate::Position>(item)
        .map(|at| (at.x, at.y, at.z))
    else {
        return 0;
    };
    let Some(kind) = world.get::<crate::GroundItem>(item).map(|held| held.kind) else {
        return 0;
    };
    let Some(spawn) = crate::item_registry::rot_spawn_of(world, kind) else {
        return 0;
    };
    if spawn.monster.is_empty() || spawn.monster == "mon_null" || someone_stands_at(world, square) {
        return 0;
    }
    // `rng( 0, 100 ) < chance`: a die of 0..=100, which is what the reference draws, not a hundred-sided one.
    let die = rolls.dice(1, 101) - 1;
    #[allow(clippy::cast_precision_loss)]
    if f64::from(die) >= spawn.chance {
        return 0;
    }
    let Some(monster_type) = crate::monster_catalog::type_of(world, &spawn.monster).cloned() else {
        return 0;
    };
    let code =
        crate::monster_registry::id_of(world, &spawn.monster).unwrap_or(crate::MonsterKindId(0));
    let count = spawn.amount.0 + rolls.dice(1, (spawn.amount.1 - spawn.amount.0 + 1).max(1)) - 1;
    let mut made = 0;
    for _ in 0..count.max(0) {
        crate::creature::spawn_monster_of_type(world, code, &monster_type, square, 100);
        made += 1;
    }
    made
}

/// Whether a creature already stands on a square, which is `map::rotten_item_spawn`'s first guard.
#[must_use]
fn someone_stands_at(world: &World, square: (i32, i32, i32)) -> bool {
    let Some(mut query) = world.try_query::<(&crate::Position, &crate::creature::Health)>() else {
        return false;
    };
    query
        .iter(world)
        .any(|(at, _)| (at.x, at.y, at.z) == square)
}
/// Whether a thing has rotted away: `item::has_rotten_away` (`item.cpp:13359-13366`), which is a food **past twice** its shelf life.
///
/// The reference's comparison is strictly `get_relative_rot() > 2.0` - twice exactly is rotten but still there - and a thing with no shelf life never rots away. Corpses have their own
/// ten-day rule, and the port has no corpses yet.
#[must_use]
pub fn has_rotten_away(age_turns: i64, spoils_in_turns: i64) -> bool {
    spoils_in_turns > 0 && relative_rot(age_turns, spoils_in_turns) > 2.0
}
