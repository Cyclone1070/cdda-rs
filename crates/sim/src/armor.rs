//! **What an item encumbers**, which is the number nine call sites were reading from nowhere.
//!
//! Reference: `item::get_encumber` (`src/item.cpp:8340-8428`). The port keeps the four terms an item alone can answer - the portion's base, the term its **filled** pockets
//! add, the `FIT`+`VARSIZE` halving, and the rounded ceiling - and names the two it cannot: the sizing multipliers need a character's size, and the fault multipliers need
//! the faults' own modifiers, neither of which is in the store yet.
//!
//! The rule is asked **per body part**, because the data answers per body part: a hoodie covers the torso at six and each arm at six, and its torso portion goes to twelve
//! when the pockets fill while its arms do not (the dump says so: `max_encumber` 12 on the torso, 6 on each arm).

use bevy_ecs::prelude::{Component, World};

/// One portion of an item's armor, as the store keeps it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Portion {
    /// The body parts it covers, by id: `torso`, `arm_l`.
    pub covers: Vec<String>,
    /// What it encumbers when it is not full: `armor_portion_data::encumber`.
    pub encumber: i32,
    /// What it encumbers when its pockets are full: `max_encumber`, after the reference's finalize.
    pub max_encumber: i32,
    /// How much of the covered part it protects, in percent: `coverage`.
    pub coverage: i32,
    /// How carried volume becomes encumbrance: `volume_encumber_modifier`.
    pub volume_encumber_modifier: f32,
}

/// Every kind's armor portions, by kind.
#[derive(Debug, Clone, Default, PartialEq, Component)]
pub struct ArmorTable(pub std::collections::BTreeMap<ItemTypeId, Vec<Portion>>);

use crate::ItemTypeId;

/// Marks the entity holding [`ArmorTable`].
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheArmorTable;

/// Installs the armor table, which is the data `encumbrance_on` reads.
pub fn set_armor(world: &mut World, kinds: &[(ItemTypeId, Vec<Portion>)]) {
    let holder = crate::singletons::singleton::<ArmorTable, TheArmorTable>(world);
    let by_kind = kinds.iter().cloned().collect();
    world.entity_mut(holder).insert(ArmorTable(by_kind));
}

/// A kind's portions, or nothing when the data has none for it - which is the honest answer for a rock.
#[must_use]
pub fn armor_of(world: &World, kind: ItemTypeId) -> Option<Vec<Portion>> {
    let holder = crate::singletons::holder::<TheArmorTable>(world)?;
    world.get::<ArmorTable>(holder)?.0.get(&kind).cloned()
}

/// How much an item encumbers one body part, by the reference's own arithmetic.
///
/// `fullness` is how much of the pockets' capacity is used, as the fraction `item::get_encumber` calls `relative_encumbrance`: zero for empty, one for full.
///
/// Reference: `item::get_encumber` (`src/item.cpp:8340-8428`):
///
/// ```text
/// encumber = portion.encumber
/// encumber += ceil( fullness * ( max_encumber + additional - encumber ) )
/// if FIT and VARSIZE: encumber = max( encumber / 2, encumber - 10 )
/// ```
///
/// **The halving is the line a reader skips.** It is not "half if it fits": it is the larger of half and ten less, so a sixteen-encumbrance coat becomes eight under the first
/// term and six under the second - and the reference takes **eight**. Reading it as plain halving would make a fitted coat four.
#[must_use]
#[allow(clippy::cast_possible_truncation)] // the reference stores this term as an int too
pub fn encumbrance_on(
    world: &World,
    kind: ItemTypeId,
    part: &str,
    fullness: f32,
    fits_and_varsize: bool,
) -> i32 {
    let Some(portions) = armor_of(world, kind) else {
        return 0;
    };
    let Some(portion) = portions
        .iter()
        .find(|portion| portion.covers.iter().any(|covered| covered == part))
    else {
        return 0;
    };
    let base = portion.encumber;
    let grown = f64::from(portion.max_encumber - base) * f64::from(fullness.clamp(0.0, 1.0));
    let mut encumber = base + grown.ceil() as i32;
    if fits_and_varsize {
        encumber = (encumber / 2).max(encumber - 10);
    }
    encumber
}
