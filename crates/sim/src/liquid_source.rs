//! **The liquid a tile holds**, which is an item on the square rather than a property of the look.
//!
//! Reference: `ter_t::liquid_source_item_id` and `liquid_source_count` (`src/mapdata.h:556-557`, read at `mapdata.cpp:1255-1264`). Setting a
//! square's terrain to such a tile builds an item and rolls its charges (`src/map.cpp:2277-2282`):
//!
//! ```cpp
//! if( !new_t.liquid_source_item_id.is_null() && new_t.liquid_source_count != std::pair( 0, 0 ) ) {
//!     item water( new_t.liquid_source_item_id, calendar::start_of_cataclysm );
//!     water.charges = rng( new_t.liquid_source_count.first, new_t.liquid_source_count.second );
//!     add_item( p, water );
//! }
//! ```
//!
//! This is why a puddle square costs **three more dice** than a dry one in the reference's stream - an item construction and a charge roll - and why a
//! chunk replay that ignores it drifts on exactly the squares that become water.

use bevy_ecs::prelude::{Component, World};
use std::collections::BTreeMap;

use crate::ItemTypeId;

/// What each terrain code gives a square it is set on: the liquid, and how few and how many charges.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct LiquidSources(pub BTreeMap<u32, (ItemTypeId, (i32, i32))>);

/// Marks the entity that holds the liquid sources.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheLiquidSources;

/// Files the liquid each terrain code holds.
pub fn set_liquid_sources(world: &mut World, sources: BTreeMap<u32, (ItemTypeId, (i32, i32))>) {
    let holder = crate::singletons::singleton::<LiquidSources, TheLiquidSources>(world);
    world.entity_mut(holder).insert(LiquidSources(sources));
}

/// What a terrain code gives a square, if it gives anything.
///
/// A source whose range is `( 0, 0 )` is the reference's "provides nothing" (`src/map.cpp:2278` compares the count against a pair of zeroes), so it
/// answers `None` here and a caller draws no die for it.
#[must_use]
pub fn source_at(world: &World, code: u32) -> Option<(ItemTypeId, (i32, i32))> {
    let holder = crate::singletons::holder::<TheLiquidSources>(world)?;
    let held = world.get::<LiquidSources>(holder)?;
    held.0
        .get(&code)
        .copied()
        .filter(|(_, count)| *count != (0, 0))
}
