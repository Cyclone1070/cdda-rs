//! **Which overmap tiles are already drawn, so a tile is drawn once.**
//!
//! Reference: the reference's map holds a bounded set of submaps and draws a chunk when it needs one (`map::load`, `map::shift`, `map.cpp:...`). The port does not have a view
//! distance yet, so it draws on **demand** and keeps what it drew: a chunk is drawn the first time something asks for its tile, and never again. That is the smallest rule that
//! lets a player walk from one tile into the next without drawing the same house twice - and drawing it twice matters, because a mapgen **rolls**: a second draw is a
//! different house on the same ground, which is a second source of truth by the back door.
//!
//! What this deliberately does **not** do is unload. The architecture has one store, and the store is the world; a "loaded" region is a question a viewer asks, not a fact a
//! store keeps. So a drawn chunk stays drawn, and the reference's cache is a decision deferred until there is a viewer that needs it.

use bevy_ecs::prelude::*;
use std::collections::BTreeSet;

use crate::singletons;

/// The overmap tiles whose chunks are already drawn.
#[derive(Debug, Clone, Default, Component)]
pub struct DrawnChunks(pub BTreeSet<(i32, i32)>);

/// The marker that says a single entity holds the drawn tiles.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheDrawnChunks;

/// How big a chunk is: the overmap tile's 24 squares, which is also the mapgen's default size.
pub const CHUNK_SIDE: i32 = 24;

/// Where a tile's chunk begins in world squares.
///
/// A tile at `(tx, ty)` owns the squares `(tx * 24 .. tx * 24 + 24)`, so a player standing at world square `(x, y)` is in tile `(x.div_euclid(24), y.div_euclid(24))` - which is
/// the inverse this function has to agree with, and a test pins both.
#[must_use]
pub fn chunk_origin(tile: (i32, i32)) -> (i32, i32, i32) {
    (tile.0 * CHUNK_SIDE, tile.1 * CHUNK_SIDE, 0)
}

/// The tile a world square stands in.
#[must_use]
pub fn tile_of(square: (i32, i32)) -> (i32, i32) {
    (
        square.0.div_euclid(CHUNK_SIDE),
        square.1.div_euclid(CHUNK_SIDE),
    )
}

/// Whether a tile's chunk has been drawn.
#[must_use]
pub fn is_drawn(world: &mut World, tile: (i32, i32)) -> bool {
    let holder = singletons::singleton::<DrawnChunks, TheDrawnChunks>(world);
    world
        .get::<DrawnChunks>(holder)
        .is_some_and(|drawn| drawn.0.contains(&tile))
}

/// **Draws a tile's chunk if it has not been drawn**, answering whether this call drew it.
///
/// A tile with no terrain on the overmap, or whose terrain has no mapgen, records nothing: it has no chunk to remember, and recording it would make a later pass believe a chunk
/// exists where none does.
pub fn ensure_drawn(world: &mut World, tile: (i32, i32)) -> bool {
    if is_drawn(world, tile) {
        return false;
    }
    let Some(terrain) = crate::overmap::terrain_at(world, tile).map(str::to_owned) else {
        return false;
    };
    let origin = chunk_origin(tile);
    // **What surrounds the tile**, in the reference's own order: north, east, south, west (`dat.dir()`). A neighbour whose terrain the
    // overmap has not set is open ground, which is what the forest's feathering reads as no biome.
    let neighbours = [
        crate::overmap::terrain_at(world, (tile.0, tile.1 - 1)).map(str::to_owned),
        crate::overmap::terrain_at(world, (tile.0 + 1, tile.1)).map(str::to_owned),
        crate::overmap::terrain_at(world, (tile.0, tile.1 + 1)).map(str::to_owned),
        crate::overmap::terrain_at(world, (tile.0 - 1, tile.1)).map(str::to_owned),
    ];
    let neighbours: [Option<&str>; 4] = neighbours.each_ref().map(|terrain| terrain.as_deref());
    if crate::mapgen_tile::generate_with_neighbours(world, &terrain, origin, neighbours)
        .unwrap_or(0)
        == 0
    {
        return false;
    }
    let holder = singletons::singleton::<DrawnChunks, TheDrawnChunks>(world);
    if let Some(mut drawn) = world.get_mut::<DrawnChunks>(holder) {
        drawn.0.insert(tile);
    }
    true
}

/// **Draws every tile within `radius` of a square that needs it**, answering how many chunks this call drew.
///
/// Reference: `map::shift` draws the chunks that come into the view (`map.cpp`); the port draws the neighbourhood the player stands in, one ring at a time, and keeps the rest.
pub fn ensure_around(world: &mut World, square: (i32, i32), radius: i32) -> usize {
    let centre = tile_of(square);
    let mut drawn = 0;
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if ensure_drawn(world, (centre.0 + dx, centre.1 + dy)) {
                drawn += 1;
            }
        }
    }
    drawn
}
