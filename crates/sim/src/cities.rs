//! Which overmap tiles belong to a city.
//!
//! Reference: `overmap::city_tiles` (`overmap.cpp:4228-4236`), the set the overmap generator fills as it lays a city out, and which `is_in_city` answers from by simple
//! membership. The port keeps it as one component on one entity - the same shape as every other store - so a question about a city is a set lookup and not a walk over
//! the map. **No city exists in a world the generator has not run**: the set is empty, and membership answers `false` the way the reference's legacy path does.

use bevy_ecs::prelude::{Component, Entity, With, World};

/// The overmap tiles a city covers, as (x, y) in overmap tiles.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct CityTiles(pub std::collections::BTreeSet<(i32, i32)>);

/// Marks the one entity that holds the world's city tiles.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheCityTiles;

/// Replaces the city's tiles, as the generator hands them over.
pub fn set_tiles(world: &mut World, tiles: impl IntoIterator<Item = (i32, i32)>) {
    let holder = crate::singletons::singleton::<CityTiles, TheCityTiles>(world);
    if let Some(mut held) = world.get_mut::<CityTiles>(holder) {
        held.0 = tiles.into_iter().collect();
    }
}

/// Adds tiles to the city, as the generator does when it lays a street or hangs a building off one.
///
/// Reference: `city_tiles.insert( ... )` (`overmap.cpp:6135,6144,6222,6682`): the set is built **as the town is drawn** - the centre, each street tile, each built-on tile - and
/// never recomputed. The port's set is the same set, so a rule that asks "is this in town" sees the town the generator drew.
pub fn mark_tiles(world: &mut World, tiles: impl IntoIterator<Item = (i32, i32)>) {
    let holder = crate::singletons::singleton::<CityTiles, TheCityTiles>(world);
    if let Some(mut held) = world.get_mut::<CityTiles>(holder) {
        held.0.extend(tiles);
    }
}

/// Whether an overmap tile belongs to a city.
///
/// Reference: `overmap::is_in_city` (`overmap.cpp:4228-4236`): membership of the tile set, and `false` when no city has been laid out.
#[must_use]
pub fn is_in_city(world: &World, tile: (i32, i32)) -> bool {
    let Some(holder) = holder(world) else {
        return false;
    };
    world
        .get::<CityTiles>(holder)
        .is_some_and(|held| held.0.contains(&tile))
}

/// The entity holding the city tiles, when one exists.
fn holder(world: &World) -> Option<Entity> {
    let mut query = world.try_query_filtered::<Entity, With<TheCityTiles>>()?;
    query.iter(world).next()
}

/// **Fills the holes inside a city**, which is the last thing the overmap's city pass does.
///
/// Reference: `overmap::flood_fill_city_tiles` (`overmap.cpp:4276-4316`): every area of non-city tiles that **cannot reach the overmap's edge** is enclosed by the city, so it
/// becomes city too. The reference walks the whole overmap four-connectedly and marks each enclosed area; the port asks the same question of the same squares, in the same order
/// (y, then x), so the same overmap gains the same tiles.
///
/// A tile outside the overmap's bounds ends the flood and leaves the area open - that is the reference's "we hit the edge of the overmap, we're free".
///
/// Answers how many tiles were added.
pub fn fill_enclosed_tiles(world: &mut World, side: i32) -> usize {
    let Some(holder) = holder(world) else {
        return 0;
    };
    let Some(held) = world.get::<CityTiles>(holder).cloned() else {
        return 0;
    };
    let mut city = held.0;
    let mut visited: std::collections::BTreeSet<(i32, i32)> = std::collections::BTreeSet::new();
    let mut added = 0;
    for y in 0..side {
        for x in 0..side {
            let start = (x, y);
            if city.contains(&start) || visited.contains(&start) {
                continue;
            }
            // **The flood is depth-first and four-connected**, and it stops at city tiles and at the overmap's edge. An area that touches the edge is open, so none of it is
            // city; an area that never does is enclosed, so all of it is.
            let mut area = Vec::new();
            let mut stack = vec![start];
            let mut enclosed = true;
            visited.insert(start);
            while let Some(tile) = stack.pop() {
                area.push(tile);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = (tile.0 + dx, tile.1 + dy);
                    if city.contains(&next) || !visited.insert(next) {
                        continue;
                    }
                    if next.0 < 0 || next.1 < 0 || next.0 >= side || next.1 >= side {
                        // The edge is not a tile of the overmap; reaching past it means the area is not enclosed.
                        enclosed = false;
                        continue;
                    }
                    stack.push(next);
                }
            }
            if enclosed {
                for tile in area {
                    if city.insert(tile) {
                        added += 1;
                    }
                }
            }
        }
    }
    if let Some(mut held) = world.get_mut::<CityTiles>(holder) {
        held.0 = city;
    }
    added
}
