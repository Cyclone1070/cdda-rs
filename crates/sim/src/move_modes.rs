//! **The movement modes in the store**, and what a step in one of them costs.
//!
//! Reference: `move_mode::move_speed_mult` (`move_mode.h:96`) as `run_cost_effects` reads it - `1.0 / move_speed_mult` multiplies the price of a square
//! (`character.cpp:10530-10534`), so running halves it, crouching doubles it and prone makes it five times. The mode a creature is in is a component, because it
//! is a fact about that creature and not about the world.

use bevy_ecs::prelude::{Component, Entity, World};

/// Every movement mode the data declares, by id.
#[derive(Debug, Clone, Default, PartialEq, Component)]
pub struct MoveModes(pub std::collections::BTreeMap<String, cdda_content::move_modes::MoveMode>);

/// Marks the one entity holding [`MoveModes`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Component)]
pub struct TheMoveModes;

/// **How a creature is moving**, as the data's own mode id.
///
/// Reference: `Character::move_mode` (`character.h:1247`), which is a `move_mode_id` - an id, never a pointer. A creature with no [`Moving`] component is walking,
/// which is the reference's own starting mode (`move_mode.h:58`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Component)]
pub struct Moving(pub String);

/// Installs the movement modes.
pub fn set_move_modes(world: &mut World, modes: &[cdda_content::move_modes::MoveMode]) {
    let holder = crate::singletons::singleton::<MoveModes, TheMoveModes>(world);
    let by_id = modes
        .iter()
        .map(|mode| (mode.id.clone(), mode.clone()))
        .collect();
    world.entity_mut(holder).insert(MoveModes(by_id));
}

/// The rule for one mode, when the data is installed.
#[must_use]
pub fn mode_of(world: &World, id: &str) -> Option<cdda_content::move_modes::MoveMode> {
    let holder = crate::singletons::holder::<TheMoveModes>(world)?;
    world.get::<MoveModes>(holder)?.0.get(id).cloned()
}

/// **What a step costs in the mode a creature is moving in**, which is the reciprocal of the data's speed multiplier.
///
/// Reference: `run_cost_effects` multiplies by `1.0 / get_modifier( character_modifier_move_mode_move_cost_mod )` (`character.cpp:10530-10534`), and that
/// builtin answers `move_mode->move_speed_mult()` (`character_modifier.cpp:288-293`). Answers one for a creature with no mode, which is walking at a multiplier of one.
#[must_use]
pub fn cost_multiplier_of(world: &World, creature: Entity) -> f64 {
    let Some(moving) = world.get::<Moving>(creature) else {
        return 1.0;
    };
    if moving.0.is_empty() {
        return 1.0;
    }
    match mode_of(world, &moving.0) {
        Some(mode) if mode.move_speed_multiplier > 0.0 => 1.0 / mode.move_speed_multiplier,
        _ => 1.0,
    }
}
