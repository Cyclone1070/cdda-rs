//! **The damage types a rule asks flags about**, kept where the rules can read them.
//!
//! Reference: `damage_type::get_all()` (`damage.h:58`) and the flags the block rule reads (`melee.cpp:2113-2140`). The table is a **singleton component** like every other table in
//! the port - one entity, one value, no global - and a world that never installed it answers `None`, which makes a missing table visible rather than silent.

use bevy_ecs::prelude::*;

use cdda_content::damage_types::DamageType;

/// The table itself.
#[derive(Debug, Clone, Default, Component)]
pub struct DamageKinds(pub Vec<DamageType>);

/// The marker that makes the table one value in the store.
#[derive(Debug, Default, Component)]
pub struct TheDamageKinds;

/// Installs the table, replacing whatever was there.
pub fn set_damage_types(world: &mut World, types: &[DamageType]) {
    let holder = crate::singletons::singleton::<DamageKinds, TheDamageKinds>(world);
    world.entity_mut(holder).insert(DamageKinds(types.to_vec()));
}

/// Every type, or `None` when the world has no table.
#[must_use]
pub fn peek(world: &World) -> Option<DamageKinds> {
    crate::singletons::holder::<TheDamageKinds>(world)
        .and_then(|holder| world.get::<DamageKinds>(holder).cloned())
}

/// One type by id.
#[must_use]
pub fn type_of(world: &World, id: &str) -> Option<DamageType> {
    peek(world)?.0.iter().find(|kind| kind.id == id).cloned()
}
