//! **The builtin forest generator, and the region data it runs on.**
//!
//! Reference: `mapgen::load_and_generate` asks `oter_type_t::get_builtin_mapgen()` before it looks for a JSON mapgen, and for a
//! forest tile that answers `mapgen_forest` (`src/mapgen_functions.cpp:1104-1214`). The port keeps the region's forest settings - the
//! biomes keyed by overmap terrain, the palettes their names resolve through, the region's default ground cover and the densest
//! sparseness - as one component on one entity, so a generator asks the world rather than reading the data again.

use bevy_ecs::prelude::*;

use cdda_content::overmap_special::ForestMapgen;

/// The region's forest settings, as the generator reads them.
#[derive(Debug, Clone, Default, Component)]
pub struct ForestRegion {
    /// The biomes, keyed by overmap terrain id.
    pub biomes: std::collections::BTreeMap<String, ForestMapgen>,
    /// The palettes that region names resolve through.
    pub palettes: std::collections::BTreeMap<String, Vec<(String, i32)>>,
    /// The region's default ground cover, for squares no biome answers for.
    pub default_groundcover: Vec<(String, i32)>,
    /// The region's densest forest, which is the feathering's ceiling.
    pub max_sparseness: i32,
}

/// Marks the one entity holding them.
#[derive(Debug, Clone, Copy, Component)]
pub struct TheForestRegion;

/// Installs the region's forest settings, replacing any earlier ones.
pub fn set_forest_region(world: &mut World, region: ForestRegion) {
    let entity = match crate::singletons::holder::<TheForestRegion>(world) {
        Some(entity) => entity,
        None => world.spawn(TheForestRegion).id(),
    };
    world.entity_mut(entity).insert(region);
}

/// The region's forest settings, if a world has them.
#[must_use]
pub fn forest_region(world: &World) -> Option<ForestRegion> {
    let holder = crate::singletons::holder::<TheForestRegion>(world)?;
    world.get::<ForestRegion>(holder).cloned()
}

/// **The forest's border depths for a tile**, from the corner hash of its absolute position.
///
/// Reference: the `border_depth` loop at the top of `mapgen_forest` (`mapgen_functions.cpp:1197-1216`). The four corners of the tile are
/// hashed, and each contributes a horizontal and a vertical depth; the curve between them is what makes a forest edge bend instead of
/// stepping. The corners are the tile's own, so the same tile always gets the same depths.
#[must_use]
pub fn border_for(origin: (i32, i32), average_depth: i32) -> [i32; 8] {
    const SIDE: i32 = 24;
    let corners = [
        (i64::from(origin.0), i64::from(origin.1)),
        (i64::from(origin.0) + i64::from(SIDE), i64::from(origin.1)),
        (i64::from(origin.0), i64::from(origin.1) + i64::from(SIDE)),
        (
            i64::from(origin.0) + i64::from(SIDE),
            i64::from(origin.1) + i64::from(SIDE),
        ),
    ];
    cdda_core_types::overmap::forest_border_depth(corners, average_depth, 1.0)
}

/// **Which of a tile's four neighbours own a forest biome** - the reference's `adjacent_biomes`, in the order north, east, south,
/// west (`dat.dir()`).
///
/// A neighbour that owns a biome feathers into this chunk with **its own** density and its own ground cover; a neighbour that does
/// not is open ground, and is not divided by its own depth at all. Which of the two a neighbour is decides how much of the chunk it
/// claims, so it is answered here rather than guessed at the call site.
#[must_use]
pub fn owns_biome(region: &ForestRegion, terrains: [Option<&str>; 4]) -> [bool; 4] {
    terrains.map(|terrain| terrain.is_some_and(|name| region.biomes.contains_key(name)))
}

/// **Draws a forest tile**, answering how many squares it wrote, or nothing when the world has no forest settings or no biome for
/// this terrain.
///
/// The border depths come from **the tile's own corners**: the reference hashes each corner's absolute position
/// (`mapgen_functions.cpp:1197-1216`), so the generator reads them from where the chunk is being drawn.
#[must_use]
pub fn draw_forest_tile(
    world: &mut World,
    terrain: &str,
    origin: (i32, i32, i32),
    average_depth: i32,
    neighbours: [Option<&str>; 4],
    spawn_rate: f64,
    code_of: &dyn Fn(&str) -> Option<u32>,
) -> Option<usize> {
    let region = forest_region(world)?;
    let biome = region.biomes.get(terrain)?;
    let border = border_for((origin.0, origin.1), average_depth);
    let perimeter = {
        let mut dice = crate::singletons::take_rolls(world)?;
        let perimeter =
            cdda_core_types::overmap::forest_perimeter_depth(border, average_depth, &mut dice);
        crate::singletons::put_rolls(world, dice);
        perimeter
    };
    // **The neighbours' biomes**, in the reference's order; a neighbour with no biome stays `None` and is open ground.
    let adjacent = neighbours.map(|terrain| terrain.and_then(|name| region.biomes.get(name)));
    let chunk = crate::forest_chunk::Chunk {
        side: 24,
        perimeter: &perimeter,
        groundcover: &biome.groundcover,
        default_groundcover: &region.default_groundcover,
        components: &biome.components,
        palettes: &region.palettes,
        max_factor: f32::from(i16::try_from(region.max_sparseness).unwrap_or(4)),
        factor: f32::from(i16::try_from(biome.sparseness_adjacency_factor).unwrap_or(3)),
        neighbours: adjacent,
        terrain_furniture: &biome.terrain_furniture,
        item_group: &biome.item_group,
        item_chance: biome.item_group_chance,
        item_iterations: biome.item_spawn_iterations,
    };
    let finished = crate::forest_chunk::generate(world, &chunk, origin, code_of, spawn_rate);
    Some(finished.squares)
}
