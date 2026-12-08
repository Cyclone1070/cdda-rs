//! Putting buildings into a town.
//!
//! Reference: the pair of calls at the end of `overmap::build_city_street` - `place_building` on each side of every
//! street tile, once the dice say so - and the retry loop inside `overmap::place_building`, which asks the city for a
//! building up to **ten times** until one fits.
//!
//! Everything this needs already existed: the shape (`overmap_special`), the ground it may stand on
//! (`overmap_special::OvermapLocation`), the test for whether it fits (`overmap::can_place_shape`), the bins to draw
//! from (`overmap_special::CitySettings`) and the weighted pick (`overmap::WeightedList`). What was missing was the
//! loop that puts them in the reference's order.

use cdda_core_types::overmap::{feather_pool, nesw_weights};
use cdda_core_types::rng::Rolls;
use cdda_core_types::weighted::WeightedList;

use crate::overmap_special::resolve_region_terrain;

fn pick_terrain(palette: &[(String, i32)], rolls: &mut Rolls) -> String {
    let list = WeightedList::from_entries(palette.iter().cloned());
    list.pick(rolls).cloned().unwrap_or_default()
}

/// **One square of a forest chunk**: its terrain, and the furniture that stands on it.
///
/// Reference: `ter_furn_id` (`src/mapdata.h`), the pair `get_feathered_feature` answers and the square loop writes: `ter_set`, then
/// `furn_set`, then `set_terrain_dependent_furniture` (`src/mapgen_functions.cpp:1175-1181`). Keeping the pair together is what stops a
/// caller from writing the terrain and forgetting the furniture that the dice already paid for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForestSquare {
    /// The terrain the square holds.
    pub terrain: String,
    /// The furniture standing on it, when the biome puts any there.
    pub furniture: Option<String>,
}

/// The ground-cover margin: half the average depth of a border, in squares.
const MARGIN: f32 = -2.0;

/// The same pass, stopping where the reference stops: **placeholders, not terrain.**
///
/// The reference's forest generation writes names like `t_region_groundcover_forest` into the map and never resolves them;
/// a separate sweep does that afterwards (see [`resolve_chunk_placeholders`]). The pass below used to resolve eagerly,
/// which produced the right terrain but at the wrong stage - and made every comparison against the reference's own chunk
/// a comparison of two different moments.
#[allow(
    clippy::too_many_arguments,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::indexing_slicing
)]
pub fn forest_ground_pass_placeholders(
    side: i32,
    perimeter: &[i32],
    self_palette: &[(String, i32)],
    default_palette: &[(String, i32)],
    layers: &[crate::overmap_special::ForestComponent],
    palettes: &std::collections::BTreeMap<String, Vec<(String, i32)>>,
    max_factor: f32,
    factor: f32,
    neighbour_biomes: [Option<&crate::overmap_special::ForestMapgen>; 4],
    terrain_furniture: &std::collections::BTreeMap<
        String,
        crate::overmap_special::TerrainDependentFurniture,
    >,
    rolls: &mut Rolls,
) -> Vec<ForestSquare> {
    forest_pass_inner(
        side,
        perimeter,
        self_palette,
        default_palette,
        layers,
        palettes,
        max_factor,
        factor,
        neighbour_biomes,
        terrain_furniture,
        rolls,
        false,
    )
}

/// Reference: `get_feathered_groundcover` called for every square of the chunk, with the sweep attached.
#[allow(clippy::too_many_arguments)]
pub fn forest_ground_pass(
    side: i32,
    perimeter: &[i32],
    self_palette: &[(String, i32)],
    default_palette: &[(String, i32)],
    layers: &[crate::overmap_special::ForestComponent],
    palettes: &std::collections::BTreeMap<String, Vec<(String, i32)>>,
    max_factor: f32,
    factor: f32,
    neighbour_biomes: [Option<&crate::overmap_special::ForestMapgen>; 4],
    terrain_furniture: &std::collections::BTreeMap<
        String,
        crate::overmap_special::TerrainDependentFurniture,
    >,
    rolls: &mut Rolls,
) -> Vec<ForestSquare> {
    forest_pass_inner(
        side,
        perimeter,
        self_palette,
        default_palette,
        layers,
        palettes,
        max_factor,
        factor,
        neighbour_biomes,
        terrain_furniture,
        rolls,
        true,
    )
}

/// **The feathered-ground raffle's inputs**, in one place because the same seven numbers decide every square's ticket.
///
/// The raffle is `get_feathered_groundcover` (`src/mapgen_functions.cpp`): the four edges' depths, this square's own weight, the factor the
/// region's sparseness sets, and whether each neighbour is woodland at all. A test can build one without a world, which is how the ticket's
/// bias is measured against the reference's own trace.
pub struct Feather<'a> {
    /// Squares a side.
    pub side: i32,
    /// The four edges' depths, eight numbers.
    pub perimeter: &'a [i32],
    /// The region's sparseness factor.
    pub factor: f32,
    /// The densest forest's factor, which the pool is clamped to.
    pub max_factor: f32,
    /// This square's own weight, which the biome's sparseness sets.
    pub self_weight: f32,
    /// Whether each of the four neighbours has a biome at all.
    pub owns_biome: [bool; 4],
    /// The neighbours' own sparseness factors, zero where they have no biome.
    pub neighbour_factors: [f32; 4],
}

impl Feather<'_> {
    /// **One raffle, one die**: the ticket for a square, which decides whose ground cover it takes.
    pub fn ticket(&self, square: (i32, i32), depth_offset: f32, rolls: &mut Rolls) -> usize {
        let weights = nesw_weights(
            square,
            self.side,
            self.perimeter,
            depth_offset,
            self.owns_biome,
        )
        .map(|weight| weight * self.factor);
        let net: f32 = weights.iter().sum();
        let pool = feather_pool(
            weights,
            self.self_weight,
            net,
            self.max_factor,
            self.factor,
            self.neighbour_factors,
        );
        // The reference draws this raffle with a raw 32-bit value and walks the tickets; a real-valued draw consumes a
        // different amount of the engine's state and puts every later square on different dice.
        cdda_core_types::overmap::pick_real_ticket(rolls.rng_bits(), &pool)
    }
}

#[allow(clippy::too_many_arguments, clippy::cast_sign_loss)]
fn forest_pass_inner(
    side: i32,
    perimeter: &[i32],
    self_palette: &[(String, i32)],
    default_palette: &[(String, i32)],
    layers: &[crate::overmap_special::ForestComponent],
    palettes: &std::collections::BTreeMap<String, Vec<(String, i32)>>,
    max_factor: f32,
    factor: f32,
    neighbour_biomes: [Option<&crate::overmap_special::ForestMapgen>; 4],
    terrain_furniture: &std::collections::BTreeMap<
        String,
        crate::overmap_special::TerrainDependentFurniture,
    >,
    rolls: &mut Rolls,
    resolve: bool,
) -> Vec<ForestSquare> {
    let resolve = |name: String, rolls: &mut Rolls| -> String {
        if resolve {
            resolve_region_terrain(palettes, &name, rolls)
        } else {
            name
        }
    };
    let mut ground = Vec::with_capacity((side * side) as usize);
    let self_weight = 3.0;

    // One raffle. The reference runs **two** of these per square - one to pick a feature, and, when that yields no
    // terrain, a second one stepped back by the ground-cover margin to pick the ground - so the two are the same
    // arithmetic with a different offset, and the dice are spent twice.
    let owns_biome = neighbour_biomes.map(|biome| biome.is_some());
    let neighbour_factors = neighbour_biomes.map(|biome| {
        biome.map_or(0.0, |biome| {
            f32::from(i16::try_from(biome.sparseness_adjacency_factor).unwrap_or(0))
        })
    });
    let feather = Feather {
        side,
        perimeter,
        factor,
        max_factor,
        self_weight,
        owns_biome,
        neighbour_factors,
    };
    let raffle = |rolls: &mut Rolls, square: (i32, i32), depth_offset: f32| -> usize {
        feather.ticket(square, depth_offset, rolls)
    };

    // **Columns, not rows** - `for( int x = 0; x < SEEX * 2; x++ ) { for( int y = 0; y < SEEY * 2; y++ )` (`mapgen_functions.cpp:1120-1121`). It matters because the dice are a
    // single stream: the first raffle belongs to `(0,0)`, the second to `(0,1)`, and a row-major walk hands the second to `(1,0)` instead. A traced world writes its tickets in
    // this same order, which is how the divergence was found.
    for point in forest_visit_order(side) {
        // Ticket 4 is this square's own biome; the four neighbour tickets and the empty one fall through to the
        // ground raffle. A neighbour without a biome is **not** divided by its own depth, because it does not
        // feather at all.
        let first = raffle(rolls, point, 0.0);
        if first == 4
                && let Some(feature) = pick_forest_feature(layers, rolls)
                // A feature can be **furniture** - a boulder, or the region's own forest furniture palette - and
                // furniture does not replace the ground under it; the reference keeps the ground and sets the
                // furniture on top.
                && !feature.starts_with('f')
        {
            let terrain = resolve(feature, rolls);
            let standing = terrain_furniture.get(&terrain).and_then(|on| {
                if on.chance > 0 && !on.furniture.is_empty() {
                    forest_terrain_furniture_for(on.chance, &on.furniture, rolls)
                } else {
                    None
                }
            });
            ground.push(ForestSquare {
                terrain,
                furniture: standing,
            });
            continue;
        }
        // No terrain yet, so the ground gets its own raffle, stepped back by the ground-cover margin - half the
        // average depth - so that ground reaches further out than the features standing on it.
        let second = raffle(rolls, point, MARGIN);
        let picked = if second == 4 {
            pick_terrain(self_palette, rolls)
        } else if let Some(biome) = neighbour_biomes.get(second).copied().flatten() {
            // A neighbour that owns a biome contributes **its own** ground. Its groundcover is a list of palette
            // names, so it is drawn from and then resolved to a real terrain.
            let list = WeightedList::from_entries(biome.groundcover.iter().cloned());
            list.pick(rolls).cloned().unwrap_or_default()
        } else {
            pick_terrain(default_palette, rolls)
        };
        let terrain = resolve(picked, rolls);
        // **The furniture that follows the ground, rolled for this square now** - `set_terrain_dependent_furniture( feature.ter, p )`
        // runs inside the same loop iteration as the terrain it stands on (`src/mapgen_functions.cpp:1175-1181`), so its die
        // belongs before the next square's raffle, not after the whole chunk.
        let furniture = terrain_furniture.get(&terrain).and_then(|standing| {
            if standing.chance > 0 && !standing.furniture.is_empty() {
                forest_terrain_furniture_for(standing.chance, &standing.furniture, rolls)
            } else {
                None
            }
        });
        ground.push(ForestSquare { terrain, furniture });
    }
    ground
}

/// **The order a chunk's squares are generated in** - columns, `x` outside and `y` inside, which is `mapgen_forest`'s own loop (`mapgen_functions.cpp:1120-1121`) and the order
/// the reference's ticket trace is written in.
///
/// The order is not cosmetic: the chunk consumes one stream of dice, so which square receives which draw is decided here. A row-major walk gives `(1,0)` the draw that belongs
/// to `(0,1)` and puts every later square on a die that was rolled for a different one.
#[must_use]
pub fn forest_visit_order(side: i32) -> Vec<(i32, i32)> {
    let count = side.max(0).saturating_mul(side.max(0));
    let mut order = Vec::with_capacity(usize::try_from(count).unwrap_or(0));
    for x in 0..side {
        for y in 0..side {
            order.push((x, y));
        }
    }
    order
}

/// What one of a forest's layers puts on a square, if anything.
///
/// Reference: `forest_biome::pick` in `regional_settings.cpp`. The layers run **in sequence order**, and each one gets a
/// single `one_in(chance)` roll: the first layer that succeeds contributes **one** feature and the rest do not run at
/// all. If no layer succeeds the square keeps its groundcover - which is how a forest ends up being mostly floor with
/// trees standing in it rather than a solid stand of trunks.
///
/// The roll consumes **one** die per layer tried, in sequence order, so a wrong order here does not merely change what
/// grows: it changes the dice the next square receives.
#[must_use]
pub fn pick_forest_feature(
    layers: &[crate::overmap_special::ForestComponent],
    rolls: &mut Rolls,
) -> Option<String> {
    for layer in layers {
        if rolls.one_in(layer.chance) {
            let entries = WeightedList::from_entries(layer.types.iter().cloned());
            // The layer's list is `(terrain id, weight)` pairs, and the pick borrows from it, so the pair is cloned
            // out rather than the id alone.
            let picked = entries.pick(rolls).cloned();
            // A layer can yield **furniture** - `f_region_forest_dense` sits in the shrubs layer beside the placeholders -
            // and the reference treats that as "no terrain": furniture is placed separately, and the square still falls
            // through to the ground raffle. Returning the furniture name as the square's terrain put a furniture id where
            // terrain belongs, which the recorded chunk caught on its thirty-first square.
            //
            // The furniture itself is not placed yet: that is a declared gap, not an oversight, and it is written down in
            // the parity ledger.
            if picked.as_deref().is_some_and(|name| name.starts_with("f_")) {
                return None;
            }
            return picked;
        }
    }
    None
}

/// Turns the placeholder names in a generated chunk into the terrain the region's palettes stand for.
///
/// Reference: `resolve_regional_terrain_and_furniture` in `mapgen_functions.cpp`. Map generation writes names like
/// `t_region_groundcover_forest` into the map and never resolves them; a **separate pass over every square of the chunk**
/// does that afterwards, drawing one weighted pick per placeholder. So the terrain a finished chunk holds is not the
/// terrain its generator chose - it is the generator's choice **plus** a second draw, and a port that stops after the
/// generator produces a chunk of placeholders.
///
/// The pass is deliberately separate here too: it is a step a caller can run on any chunk, in the order the reference
/// runs it, rather than something hidden inside generation.
pub fn resolve_chunk_placeholders(
    cells: &mut [String],
    palettes: &std::collections::BTreeMap<String, Vec<(String, i32)>>,
    rolls: &mut Rolls,
) -> usize {
    let mut resolved = 0;
    for cell in cells.iter_mut() {
        if palettes.contains_key(cell) {
            *cell = crate::overmap_special::resolve_region_terrain(palettes, cell, rolls);
            resolved += 1;
        }
    }
    resolved
}

/// Where a forest chunk's items end up: a handful of squares picked at random, not every square.
///
/// Reference: the tail of `mapgen_forest` calls `m->place_items( item_group, item_group_chance, whole chunk )` once per
/// `item_spawn_iterations`, and `map::place_items` turns that chance into a **count** of batches
/// (`roll_remainder( chance * spawn_rate / 100 )`), then picks a square for each: three draws for the coordinates, retried
/// while the square will not take items, up to twenty tries, and nothing placed if it never finds one.
///
/// Returns the squares that received a batch, in the order they were filled.
pub fn place_forest_items(
    side: i32,
    chance: i32,
    iterations: i32,
    spawn_rate: f32,
    rolls: &mut Rolls,
    mut refuses_items: impl FnMut(i32, i32) -> bool,
) -> Vec<(i32, i32)> {
    let mut placed = Vec::new();
    for _ in 0..iterations.max(0) {
        let expected = f64::from(chance) * f64::from(spawn_rate) / 100.0;
        let batches = rolls.roll_remainder(expected);
        for _ in 0..batches.max(0) {
            let mut tries = 0;
            let mut square = None;
            while tries < 20 {
                let x = rolls.rng(0, side - 1);
                let y = rolls.rng(0, side - 1);
                let _z = rolls.rng(0, 0);
                tries += 1;
                if !refuses_items(x, y) {
                    square = Some((x, y));
                    break;
                }
            }
            if let Some(square) = square {
                placed.push(square);
            }
        }
    }
    placed
}

/// **Furniture that follows the ground, rolled square by square** - `set_terrain_dependent_furniture` (`mapgen_functions.cpp:1094-1116`), applied over a whole chunk in the
/// reference's own order: for every square, look the **terrain it was given** up in the chunk's own biome; where the biome has an entry with weight, roll
/// `one_in( chance )` and place one of the entry's furniture on a success; where it has none, roll nothing.
///
/// `ground` is what the ground pass chose for each square **before** the region's palettes resolve it, because that is when the reference asks the question - it calls this
/// immediately after `ter_set`, with the id the biome gave, and the palette pass runs later over the whole chunk. A square whose terrain the biome has no entry for
/// therefore consumes **no die**, which is what keeps the dice of a `forest` chunk identical whether this pass runs or not.
#[must_use]
pub fn forest_terrain_furniture_pass(
    biome: &crate::overmap_special::ForestMapgen,
    ground: &[String],
    rolls: &mut Rolls,
) -> Vec<Option<String>> {
    let mut furniture = Vec::with_capacity(ground.len());
    for terrain in ground {
        let entry = biome.terrain_furniture.get(terrain);
        let Some((chance, list)) =
            entry.and_then(crate::overmap_special::terrain_dependent_furniture_roll)
        else {
            furniture.push(None);
            continue;
        };
        furniture.push(forest_terrain_furniture_for(chance, list, rolls));
    }
    furniture
}

/// **One square's terrain-dependent furniture**, which is the roll the reference makes immediately after it sets the square's terrain.
///
/// Reference: `set_terrain_dependent_furniture` (`mapgen_functions.cpp:1094-1116`), called inside the square loop right after `ter_set` and `furn_set`:
/// `if( one_in( tdf.chance ) ) { fid = tdf.furniture.pick(); furn_set( p, *fid ); }`. The order matters - the ground raffle for the **next** square comes
/// after this one - so a caller that runs the furniture for a whole chunk afterwards is one die per square behind wherever a biome has an entry.
///
/// `chance` and `list` are what [`terrain_dependent_furniture_roll`] answers: a weighted list whose total is above zero, and the chance out of that many.
#[must_use]
pub fn forest_terrain_furniture_for(
    chance: i32,
    list: &[(String, i32)],
    rolls: &mut Rolls,
) -> Option<String> {
    if !rolls.one_in(chance) {
        return None;
    }
    let entries = WeightedList::from_entries(list.to_vec());
    entries.pick(rolls).cloned()
}

/// **How far a building stands from its town's middle, as the percentage the bin is chosen by.**
///
/// Reference: `overmap.cpp:6213` - `const int town_dist = ( trig_dist( building_pos.xy(), town.pos ) * 100 ) / std::max( town.size, 1 );`. `trig_dist` answers a **float**
/// (`line.h:170-177`), so the multiply by a hundred happens on the real distance and the division by the town's size comes next; the truncation to `int` happens **once, at the
/// end**.
///
/// The port's first version truncated the square root first and multiplied after, which is a different number at every diagonal: at `(1, 1)` from a town of size one the reference
/// answers **141**, and the early truncation answers **100**. That is the difference between a square being in the shop radius and outside it, so it is not a rounding detail.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn town_distance(square: (i32, i32), centre: (i32, i32), size: i32) -> i32 {
    let dx = f64::from(square.0 - centre.0);
    let dy = f64::from(square.1 - centre.1);
    let distance = (dx * dx + dy * dy).sqrt();
    (distance * 100.0 / f64::from(size.max(1))) as i32
}
