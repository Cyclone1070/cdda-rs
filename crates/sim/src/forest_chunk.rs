//! **The end of a forest chunk**: its terrain goes down, and then the biome's items go on top.
//!
//! Reference: `mapgen_forest` sets every square's terrain, and **after the whole loop** places the biome's items once per
//! `item_spawn_iterations` (`src/mapgen_functions.cpp:1175-1183` then `1202-1205`). The order is the rule: the item placement
//! chooses squares that must already carry their final terrain, and it spends dice that belong after every square's own.
//!
//! This module exists so that order has one name in the port instead of being two calls at a call site: a forest chunk is not
//! finished until its items are on it.

use bevy_ecs::prelude::World;

use crate::map_items::Placed;

/// What a finished chunk holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finished {
    /// How many squares the chunk wrote terrain on.
    pub squares: usize,
    /// What the biome's placement put on the chunk, in the order it was placed.
    pub items: Vec<Placed>,
}

/// Writes a drawn forest chunk and then places its items, in that order.
///
/// `drawn` is the chunk as the generator drew it - rows of terrain ids, `None` where it says nothing - and `origin` is the
/// chunk's corner. The item placement covers the chunk's own rectangle and happens **once**, which is what
/// `mapgen_forest` does after its square loop.
#[must_use]
pub fn finish(
    world: &mut World,
    drawn: &[Vec<Option<String>>],
    origin: (i32, i32, i32),
    code_of: &dyn Fn(&str) -> Option<u32>,
    item_group: &str,
    item_chance: i32,
    spawn_rate: f64,
) -> Finished {
    let squares = crate::mapgen_place::place_drawn(world, drawn, origin, code_of);
    let (width, height) = crate::mapgen_place::drawn_extent(drawn);
    let (Ok(width), Ok(height)) = (i32::try_from(width), i32::try_from(height)) else {
        return Finished {
            squares,
            items: Vec::new(),
        };
    };
    // The rectangle is inclusive of both corners, which is the reference's `point_bub_ms( SEEX * 2 - 1, SEEY * 2 - 1 )`.
    let corner = (origin.0 + width - 1, origin.1 + height - 1);
    // **On grass**: `mapgen_forest` passes `true`, and that is what makes the reference's square-validity test irrelevant.
    let items = if width > 0 && height > 0 {
        crate::map_items::place_items(
            world,
            item_group,
            item_chance,
            (origin.0, origin.1),
            corner,
            true,
            spawn_rate,
        )
    } else {
        Vec::new()
    };
    Finished { squares, items }
}
