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

/// Every sub-part the game defines, as a component. The reference cannot enumerate these (`sub_body_part_factory` is file-local), so they come from the corpus the game's own
/// data file generates - see `cdda_content::sub_body_parts`.
#[derive(Debug, Clone, Default, Component)]
pub struct SubBodyPartTable(pub Vec<cdda_content::sub_body_parts::SubBodyPart>);

/// The sub-part table, marked so the world can find it.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheSubBodyParts;

/// Every anatomy the game defines, as a component: which parts each kind of body has.
#[derive(Debug, Clone, Default, Component)]
pub struct AnatomyTable(pub Vec<cdda_content::anatomies::Anatomy>);

/// The anatomy table, marked so the world can find it.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheAnatomies;

/// Installs both tables: the main parts, and the sub-parts that hang off them.
pub fn install(
    world: &mut World,
    parts: Vec<BodyPartType>,
    sub_parts: Vec<cdda_content::sub_body_parts::SubBodyPart>,
) {
    let entity = crate::singletons::singleton::<BodyPartTable, TheBodyParts>(world);
    world.entity_mut(entity).insert(BodyPartTable(parts));
    let entity = crate::singletons::singleton::<SubBodyPartTable, TheSubBodyParts>(world);
    world.entity_mut(entity).insert(SubBodyPartTable(sub_parts));
}

/// Installs the anatomies, which is what lets a creature be born with a body.
pub fn install_anatomies(world: &mut World, anatomies: Vec<cdda_content::anatomies::Anatomy>) {
    let entity = crate::singletons::singleton::<AnatomyTable, TheAnatomies>(world);
    world.entity_mut(entity).insert(AnatomyTable(anatomies));
}

/// One anatomy, when the world has it.
#[must_use]
pub fn anatomy(world: &World, id: &str) -> Option<cdda_content::anatomies::Anatomy> {
    let table = crate::singletons::holder::<TheAnatomies>(world)
        .and_then(|holder| world.get::<AnatomyTable>(holder))?;
    table.0.iter().find(|anatomy| anatomy.id == id).cloned()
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

/// Every main part the world holds, which is what a body is built from.
#[must_use]
pub fn all_parts(world: &World) -> Vec<BodyPartType> {
    crate::singletons::holder::<TheBodyParts>(world)
        .and_then(|holder| world.get::<BodyPartTable>(holder))
        .map_or_else(Vec::new, |table| table.0.clone())
}

/// **Where a blow on this part actually lands**: the main part whose hit points it shares.
///
/// Reference: `Character::deal_damage` (`character.cpp:8299`) takes `hurt->main_part`, and a `body_part` is its own while a `sub_body_part` answers its `parent` (`subbodypart.h:49`). `None` is an
/// id neither table holds - a blow that landed nowhere, which the caller must refuse rather than apply to a part that does not exist.
#[must_use]
pub fn main_part_of(world: &World, id: &str) -> Option<String> {
    if part(world, id).is_some() {
        return Some(id.to_owned());
    }
    let table = crate::singletons::holder::<TheSubBodyParts>(world)
        .and_then(|holder| world.get::<SubBodyPartTable>(holder))?;
    table
        .0
        .iter()
        .find(|sub| sub.id == id)
        .map(|sub| sub.parent.clone())
}
