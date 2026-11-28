//! The furniture ids the game defines, by name.
//!
//! The twin of [`crate::terrain_types`], and needed for the same reason: a square's furniture is a `u32` code and the data names it - `f_scrap_antenna`,
//! `f_bookcase`. Anything that searches for furniture by name, or reports a code back as a name, reads this one table, so a search and a report cannot disagree.

use bevy_ecs::component::Component;
use bevy_ecs::prelude::{Entity, World};
use std::collections::BTreeMap;

/// Every furniture the game defines, in both directions.
#[derive(Component, Debug, Clone, Default)]
pub struct FurnitureTypes {
    /// The code each name belongs to.
    pub codes: BTreeMap<String, u32>,
    /// The name each code belongs to.
    pub names: BTreeMap<u32, String>,
    /// The flags each code carries.
    pub flags: BTreeMap<u32, std::collections::BTreeSet<String>>,
    /// The move cost each code carries, which is what makes furniture an obstacle: the reference treats a **negative** cost as impassable (`map::supports_above`,
    /// `map.cpp:2670-2676`, and `map::move_cost`, which refuses to walk onto it) and a zero cost as furniture nothing will walk through either.
    pub move_costs: BTreeMap<u32, i32>,
    /// **What taking each piece apart leaves** (`furn_t::deconstruct`, `mapdata.h:712`), by code.
    pub deconstructs: BTreeMap<u32, cdda_content::terrain::Deconstruct>,
}

/// Marks the entity holding [`FurnitureTypes`].
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheFurnitureTypes;

/// Gives furniture the flags the data defines for it, by name.
pub fn set_flags(world: &mut World, furniture: impl IntoIterator<Item = (String, Vec<String>)>) {
    let Some(holder) = holder(world) else {
        return;
    };
    if let Some(mut table) = world.get_mut::<FurnitureTypes>(holder) {
        for (name, flags) in furniture {
            let Some(code) = table.codes.get(&name).copied() else {
                continue;
            };
            table.flags.insert(code, flags.into_iter().collect());
        }
    }
}

/// Gives furniture the move costs the data defines for it, by name.
pub fn set_move_costs(world: &mut World, costs: impl IntoIterator<Item = (String, i32)>) {
    let Some(holder) = holder(world) else {
        return;
    };
    if let Some(mut table) = world.get_mut::<FurnitureTypes>(holder) {
        for (name, cost) in costs {
            let Some(code) = table.codes.get(&name).copied() else {
                continue;
            };
            table.move_costs.insert(code, cost);
        }
    }
}

/// The move cost a furniture code carries, or nothing when the table does not know it.
#[must_use]
pub fn move_cost_of(world: &World, code: u32) -> i32 {
    holder(world)
        .and_then(|holder| world.get::<FurnitureTypes>(holder))
        .and_then(|table| table.move_costs.get(&code).copied())
        .unwrap_or(0)
}

/// Whether a furniture code carries a flag.
#[must_use]
pub fn has_flag(world: &World, code: u32, flag: &str) -> bool {
    holder(world)
        .and_then(|holder| world.get::<FurnitureTypes>(holder))
        .and_then(|table| table.flags.get(&code))
        .is_some_and(|flags| flags.contains(flag))
}

/// Installs the furniture table from name-code pairs, replacing whatever was there.
pub fn set_types(world: &mut World, furniture: impl IntoIterator<Item = (String, u32)>) {
    let mut table = FurnitureTypes::default();
    for (name, code) in furniture {
        table.codes.insert(name.clone(), code);
        table.names.insert(code, name);
    }
    let element = crate::singletons::singleton::<FurnitureTypes, TheFurnitureTypes>(world);
    world.entity_mut(element).insert(table);
}

/// The entity holding the furniture table, when the world has one.
#[must_use]
pub fn holder(world: &World) -> Option<Entity> {
    crate::singletons::holder::<TheFurnitureTypes>(world)
}

/// The code a furniture name belongs to, or nothing when the game defines no such furniture.
#[must_use]
pub fn code_of(world: &World, name: &str) -> Option<u32> {
    let element = holder(world)?;
    world
        .get::<FurnitureTypes>(element)
        .and_then(|types| types.codes.get(name).copied())
}

/// The name a furniture code belongs to, or nothing when the code is not in the table.
#[must_use]
pub fn name_of(world: &World, code: u32) -> Option<String> {
    let element = holder(world)?;
    world
        .get::<FurnitureTypes>(element)
        .and_then(|types| types.names.get(&code).cloned())
}

/// Gives furniture the deconstruction the data defines for it, by name.
///
/// Reference: `furn_t::deconstruct` (`mapdata.h:712`), the twin of the terrain record and read by the same rule (`construction.cpp:1798-1816`).
pub fn set_deconstructs(
    world: &mut World,
    furniture: impl IntoIterator<Item = (String, cdda_content::terrain::Deconstruct)>,
) {
    let Some(holder) = holder(world) else {
        return;
    };
    if let Some(mut table) = world.get_mut::<FurnitureTypes>(holder) {
        for (name, deconstruct) in furniture {
            let Some(code) = table.codes.get(&name).copied() else {
                continue;
            };
            table.deconstructs.insert(code, deconstruct);
        }
    }
}

/// **What a piece of furniture comes apart into**, and `None` when it cannot be taken apart.
#[must_use]
pub fn deconstruct_of(world: &World, code: u32) -> Option<cdda_content::terrain::Deconstruct> {
    holder(world)
        .and_then(|holder| world.get::<FurnitureTypes>(holder))
        .and_then(|table| table.deconstructs.get(&code).cloned())
}
