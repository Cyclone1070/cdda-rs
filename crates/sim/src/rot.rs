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
