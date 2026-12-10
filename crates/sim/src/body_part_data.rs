//! **The body-part table, held once for the whole world** so a rule asks the store instead of being handed a fact by a caller who had to remember it.
//!
//! Rounds 254 to 257 each took a part's `mend_rate`, `MEND_LIMB` and `vital` as a caller's assertion. The table carries them now (round 259 loaded them from the anatomy dump), so they belong
//! beside the mutations: an entity with a marker component, asked through the world.

use bevy_ecs::prelude::*;
use cdda_content::body_parts::BodyPartType;

/// Every body part the game defines, as a component so the world can hold it.
#[derive(Debug, Clone, Default, Component)]
pub struct BodyPartTable(pub Vec<BodyPartType>);

/// The body-part table, marked so the world can find it.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheBodyParts;

/// Installs the table.
pub fn install(world: &mut World, parts: Vec<BodyPartType>) {
    let entity = crate::singletons::singleton::<BodyPartTable, TheBodyParts>(world);
    world.entity_mut(entity).insert(BodyPartTable(parts));
}

/// One part, when the world has it.
#[must_use]
pub fn part(world: &World, id: &str) -> Option<BodyPartType> {
    let table = crate::singletons::holder::<TheBodyParts>(world)
        .and_then(|holder| world.get::<BodyPartTable>(holder))?;
    table.0.iter().find(|part| part.id == id).cloned()
}

/// **How fast a part mends**, and whether it waives the splint.
///
/// A part the table does not hold answers the reference's defaults - one, and no waiver - because that is what a `body_part_type` with nothing loaded says (`bodypart.h:294`). The port could
/// refuse instead, but a rule that refuses on an unknown part name would turn a data gap into a crash on the turn a limb broke; the caller can ask [`part`] when it needs to know whether the
/// table has it at all.
#[must_use]
pub fn mend_facts_of(world: &World, id: &str) -> (f32, bool) {
    part(world, id).map_or((1.0, false), |part| (part.mend_rate, part.mend_limb))
}

/// **Whether losing a part loses the body** (`is_vital`, `bodypart.h:329`), which the pin states for `torso`, `big_head` and `head` and for nothing else.
#[must_use]
pub fn vital_of(world: &World, id: &str) -> bool {
    part(world, id).is_some_and(|part| part.vital)
}
