//! **Which special stands on which square.**
//!
//! Reference: `overmap::overmap_special_placements`, written by `place_special` (`overmap.cpp:7271-7275`) and read by `overmap::overmap_special_at`. A square belongs to at most
//! one special, and the answer outlives the placement: a mapgen update, a mission target and a horde's destination all ask "what special is here".
//!
//! **It is not a second store.** The reference keeps placements in a container of their own beside the terrain, because its terrain lives in a layer array and its placements map
//! is filled later; in the port's store a square is already a fact, so the special is a field of that fact ([`crate::overmap::OvermapTile`]). A map keyed by square beside the
//! overmap's own would be a second place to look for the same square, which is exactly what the architecture gate refuses.

use bevy_ecs::prelude::World;

/// Records that these squares belong to a special.
pub fn record(world: &mut World, special: &str, squares: &[(i32, i32, i32)]) {
    for square in squares {
        crate::overmap::set_special(world, (square.0, square.1), special);
    }
}

/// Which special stands on a square, when one does.
#[must_use]
pub fn special_at(world: &World, square: (i32, i32, i32)) -> Option<String> {
    crate::overmap::special_of(world, (square.0, square.1))
}
