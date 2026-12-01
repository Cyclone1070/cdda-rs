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

/// Whether a thing has rotted away: `item::has_rotten_away` (`item.cpp:13359-13366`), which is a food **past twice** its shelf life.
///
/// The reference's comparison is strictly `get_relative_rot() > 2.0` - twice exactly is rotten but still there - and a thing with no shelf life never rots away. Corpses have their own
/// ten-day rule, and the port has no corpses yet.
#[must_use]
pub fn has_rotten_away(age_turns: i64, spoils_in_turns: i64) -> bool {
    spoils_in_turns > 0 && relative_rot(age_turns, spoils_in_turns) > 2.0
}
