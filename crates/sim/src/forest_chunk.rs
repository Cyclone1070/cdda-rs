//! **A forest chunk, generated and finished**: every square's terrain, and then the biome's items.
//!
//! Reference: `mapgen_forest` (`src/mapgen_functions.cpp:1120-1183` for the squares, `1202-1205` for the items). The order is the
//! rule: the item placement chooses squares that must already carry their final terrain, and it spends dice that belong after every
//! square's own.
//!
//! The square rules are the content crate's (`forest_ground_pass`); this module is the join, because the `cdda-content` crate cannot depend on
//! the store: it draws with the world's dice, writes the terrain through the same `set_terrain` every other generator uses - which is
//! what places a liquid tile's item - and then places the biome's items.

use bevy_ecs::prelude::World;

use crate::map_items::Placed;
use cdda_content::overmap_special::ForestComponent;
use cdda_content::overmap_special::ForestMapgen;
use cdda_content::overmap_special::TerrainDependentFurniture;

/// What a finished chunk holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finished {
    /// How many squares the chunk wrote terrain on.
    pub squares: usize,
    /// How many pieces of furniture it set.
    pub furniture: usize,
    /// How many squares the regional sweep had to resolve to a real terrain.
    pub resolved: usize,
    /// What the biome's placement put on the chunk, in the order it was placed.
    pub items: Vec<Placed>,
}

/// Everything a forest chunk needs, read from the region's data.
///
/// One value, so a caller cannot pass the ground cover of one biome with the item group of another: the reference reads them from the
/// same `forest_biome` object, and a chunk generated from a mixture is a chunk no data defines.
pub struct Chunk<'a> {
    /// The chunk's side in squares, `SEEX * 2` in the reference.
    pub side: i32,
    /// The feathering weights along the border, which the raffle reads for every square.
    pub perimeter: &'a [i32],
    /// The biome's ground cover, as weighted palette names.
    pub groundcover: &'a [(String, i32)],
    /// The region's default ground cover, for squares the biome's own palette does not answer for.
    pub default_groundcover: &'a [(String, i32)],
    /// The layers after the ground cover, in `sequence` order.
    pub components: &'a [ForestComponent],
    /// The palettes those layers name.
    pub palettes: &'a std::collections::BTreeMap<String, Vec<(String, i32)>>,
    /// The largest feathering factor a neighbour can contribute.
    pub max_factor: f32,
    /// The factor the checklist multiplies each weight by.
    pub factor: f32,
    /// The four neighbours' biomes, in the reference's order.
    pub neighbours: [Option<&'a ForestMapgen>; 4],
    /// The furniture that follows each terrain, rolled per square (`terrain_furniture` in the data).
    pub terrain_furniture: &'a std::collections::BTreeMap<String, TerrainDependentFurniture>,
    /// The item group the biome scatters.
    pub item_group: &'a str,
    /// A percentage chance per iteration.
    pub item_chance: i32,
    /// How many times to place from the group.
    pub item_iterations: i32,
}

/// The biome's placement, as the reference's loop reads it (`src/mapgen_functions.cpp:1202-1205`).
#[derive(Debug, Clone, Copy)]
pub struct ItemPlacement<'a> {
    /// The item group scattered through the chunk.
    pub group: &'a str,
    /// A percentage chance per iteration.
    pub chance: i32,
    /// How many times to place from the group.
    pub iterations: i32,
    /// The `ITEM_SPAWNRATE` multiplier, which the reference floors at one.
    pub spawn_rate: f64,
}

/// Writes a drawn chunk and then places its items, in that order.
///
/// `drawn` is the chunk as the generator drew it - rows of terrain ids, `None` where it says nothing - and `origin` is its corner. The
/// placement covers the chunk's own rectangle and runs once per iteration, which is what `mapgen_forest` does after its square loop.
#[must_use]
pub fn finish(
    world: &mut World,
    drawn: &[Vec<Option<String>>],
    origin: (i32, i32, i32),
    code_of: &dyn Fn(&str) -> Option<u32>,
    placement: ItemPlacement<'_>,
) -> Finished {
    let squares = crate::mapgen_place::place_drawn(world, drawn, origin, code_of);
    let (width, height) = crate::mapgen_place::drawn_extent(drawn);
    let (Ok(width), Ok(height)) = (i32::try_from(width), i32::try_from(height)) else {
        return Finished {
            squares,
            furniture: 0,
            items: Vec::new(),
            resolved: 0,
        };
    };
    let mut items = Vec::new();
    if width > 0 && height > 0 {
        // The rectangle is inclusive of both corners, which is the reference's `point_bub_ms( SEEX * 2 - 1, SEEY * 2 - 1 )`.
        let corner = (origin.0 + width - 1, origin.1 + height - 1);
        for _ in 0..placement.iterations.max(0) {
            items.extend(crate::map_items::place_items(
                world,
                placement.group,
                placement.chance,
                (origin.0, origin.1),
                corner,
                // **On grass**: `mapgen_forest` passes `true`, which is what makes the reference's square-validity test irrelevant.
                true,
                placement.spawn_rate,
            ));
        }
    }
    Finished {
        squares,
        furniture: 0,
        items,
        resolved: 0,
    }
}

/// **Generates a forest chunk**: the ground pass draws every square, the terrain goes into the store, then the items.
///
/// A world with no dice draws nothing, which is the port's standing rule for a rule that rolls.
#[must_use]
pub fn generate(
    world: &mut World,
    chunk: &Chunk<'_>,
    origin: (i32, i32, i32),
    code_of: &dyn Fn(&str) -> Option<u32>,
    spawn_rate: f64,
) -> Finished {
    let flat = {
        let Some(mut dice) = crate::singletons::take_rolls(world) else {
            return Finished::default();
        };
        let drawn = cdda_content::overmap_build::forest_ground_pass_placeholders(
            chunk.side,
            chunk.perimeter,
            chunk.groundcover,
            chunk.default_groundcover,
            chunk.components,
            chunk.palettes,
            chunk.max_factor,
            chunk.factor,
            chunk.neighbours,
            chunk.terrain_furniture,
            &mut dice,
        );
        crate::singletons::put_rolls(world, dice);
        drawn
    };
    let Ok(side) = usize::try_from(chunk.side.max(0)) else {
        return Finished::default();
    };
    // **Columns, not rows**: the pass walks `x` outside and `y` inside (`mapgen_functions.cpp:1120-1121`), so its flat list is
    // column-major and the rows are read out of it one column at a time.
    let mut drawn = vec![vec![None; side]; side];
    let mut furniture = vec![vec![None; side]; side];
    for (index, square) in flat.into_iter().enumerate() {
        let (x, y) = (index / side.max(1), index % side.max(1));
        if let Some(row) = drawn.get_mut(y)
            && let Some(cell) = row.get_mut(x)
        {
            *cell = Some(square.terrain);
        }
        if let Some(row) = furniture.get_mut(y)
            && let Some(cell) = row.get_mut(x)
        {
            *cell = square.furniture;
        }
    }
    // **The furniture goes on after every square's terrain**, because `place_drawn` writes the terrain it is handed and the
    // furniture that follows the ground is a separate write (`set_terrain_dependent_furniture`, `src/mapgen_functions.cpp:1181`).
    let finished = finish(
        world,
        &drawn,
        origin,
        code_of,
        ItemPlacement {
            group: chunk.item_group,
            chance: chunk.item_chance,
            iterations: chunk.item_iterations,
            spawn_rate,
        },
    );
    let written = crate::mapgen_place::place_furniture(world, &furniture, origin, code_of);
    // **The regional sweep comes last**, which is where the reference puts it: `mapgen_forest` draws pseudo terrains like
    // `t_region_groundcover_forest` and `mapgen::load_and_generate` resolves them afterwards in one pass over the whole chunk
    // (`src/mapgen.cpp:6020`). Its dice therefore belong after every square's, and after the items.
    let resolved = resolve_pseudo_terrains(world, chunk.palettes, origin, side, code_of);
    Finished {
        squares: finished.squares,
        furniture: written,
        items: finished.items,
        resolved,
    }
}

/// **Resolves the chunk's pseudo terrains**, square by square, in the map's own order.
///
/// Reference: `resolve_regional_terrain_and_furniture` (`src/mapgen_functions.cpp:2243-2261`), called once over every square after the
/// chunk is drawn (`src/mapgen.cpp:6020`). A square's terrain is looked up in the region's palette table and replaced by a weighted pick,
/// repeatedly while the answer is itself a palette name: `t_region_groundcover_forest` becomes `t_grass`, and a palette that names another
/// palette follows the chain. The dice are the chunk's own and are spent **in square order**, which is what makes the sweep reproducible.
fn resolve_pseudo_terrains(
    world: &mut World,
    palettes: &std::collections::BTreeMap<String, Vec<(String, i32)>>,
    origin: (i32, i32, i32),
    side: usize,
    code_of: &dyn Fn(&str) -> Option<u32>,
) -> usize {
    let Ok(side_i32) = i32::try_from(side) else {
        return 0;
    };
    let mut names = Vec::with_capacity(side * side);
    for y in 0..side_i32 {
        for x in 0..side_i32 {
            names.push(
                crate::square::terrain_id_at(world, (origin.0 + x, origin.1 + y, origin.2))
                    .unwrap_or_default(),
            );
        }
    }
    let Some(mut dice) = crate::singletons::take_rolls(world) else {
        return 0;
    };
    let resolved =
        cdda_content::overmap_build::resolve_chunk_placeholders(&mut names, palettes, &mut dice);
    crate::singletons::put_rolls(world, dice);
    for (index, name) in names.iter().enumerate() {
        let index = i32::try_from(index).unwrap_or(0);
        let (x, y) = (index % side_i32, index / side_i32);
        // **A square that resolved to itself is left alone**, which is the reference's own guard: `if( tid_after != tid_before )`
        // (`src/mapgen_functions.cpp:2253`). Writing it anyway is not inert - `set_terrain` places the square's liquid, so a square
        // that becomes itself would hold its puddle twice.
        let before = crate::square::terrain_id_at(world, (origin.0 + x, origin.1 + y, origin.2));
        if before.as_deref() == Some(name.as_str()) {
            continue;
        }
        if let Some(code) = code_of(name) {
            crate::square::set_terrain(world, (origin.0 + x, origin.1 + y, origin.2), code);
        }
    }
    resolved
}
