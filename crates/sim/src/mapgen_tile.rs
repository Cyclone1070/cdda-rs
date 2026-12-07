//! **Turning an overmap tile into a map.**
//!
//! Reference: `mapgen_factory`'s `generate` (`mapgen.cpp:1070-1090`). A tile's terrain names the mapgens that may build it, each with a weight; the game draws one at
//! random **by weight** - `weights_.pick()` - and that mapgen writes the chunk. A terrain with no mapgen draws nothing, which is the answer a caller needs in order to
//! fall back to whatever the overmap says instead of leaving a blank.
//!
//! Two rules live here and nowhere else: which mapgen is picked, and that the pick uses the store's own generator. A rule that reached for a generator of its own would
//! make a replay disagree with itself, which is the whole reason the port passes `Rolls` around.

use bevy_ecs::prelude::*;

use crate::mapgen_update::{Mapgens, TheMapgens};

/// Draws the map for one overmap tile, and answers how many squares it wrote - or nothing when no mapgen is filed under that terrain.
///
/// Reference: `mapgen_factory::generate` (`mapgen.cpp:1078-1088`): `weights_.pick()` draws one mapgen in proportion to its weight, and `generate` then writes the chunk. The
/// draw is `rng( 1, total )` walking the weights in order, which is what `weighted_list::pick` does (`weighted_list.h`), so the port does the same rather than scaling a
/// float - the two agree on every seed, which is what makes an oracle replay of this rule possible at all.
pub fn generate(world: &mut World, terrain: &str, origin: (i32, i32, i32)) -> Option<usize> {
    generate_with_neighbours(world, terrain, origin, [None; 4])
}

/// [`generate`], told **what surrounds the tile**: the four neighbouring overmap terrains in the reference's order, north, east,
/// south, west.
///
/// The reference carries them in `mapgendata` and every builtin generator may read them (`dat.t_nesw()`); the forest's feathering is
/// the one that does, because a neighbouring forest pulls its own density into this chunk.
pub fn generate_with_neighbours(
    world: &mut World,
    terrain: &str,
    origin: (i32, i32, i32),
    neighbours: [Option<&str>; 4],
) -> Option<usize> {
    // **A builtin mapgen comes first**, which is the reference's dispatch (`mapgen::load_and_generate` asks
    // `oter_type_t::get_builtin_mapgen()` before it looks for a JSON mapgen): a forest tile is drawn by `mapgen_forest`, not by data.
    // The border depths are the reference's own fallback set - eight corners at the chunk's average and a spread of six - because a
    // tile generated on its own has no neighbours to read them from yet; when the overmap-to-map step passes real neighbours, that is
    // where the depths come from.
    if crate::forest_mapgen::forest_region(world)
        .is_some_and(|region| region.biomes.contains_key(terrain))
    {
        let codes = crate::mapgen_update::codes(world);
        let code_of = |name: &str| codes.get(name).copied();
        if let Some(written) = crate::forest_mapgen::draw_forest_tile(
            world, terrain, origin, 6, neighbours, 1.0, &code_of,
        ) {
            return Some(written);
        }
    }
    generate_below(world, terrain, origin, 0)
}

/// **The id a mapgen is filed under**, for a terrain that may be turned: `2storyModern02_1_east` becomes `2storyModern02_1`.
///
/// Reference: `oter_t::get_mapgen_id` (`overmap.cpp:1073-1078`) returns the overmap **type's** id. A rotated tile's type is the un-rotated one, so its mapgen key has no direction
/// suffix. The strip is only tried when the exact id has no mapgen, because some mapgens in the data *are* written with a direction in their name.
#[must_use]
pub fn mapgen_key(terrain: &str) -> &str {
    for suffix in ["_north", "_east", "_south", "_west"] {
        if let Some(stem) = terrain.strip_suffix(suffix) {
            return stem;
        }
    }
    terrain
}

/// How deep a chain of predecessors may go before the port stops following it.
///
/// The reference has no such bound, because a predecessor is a terrain whose own mapgen names a predecessor in turn only where the data says so, and the data is finite. A cycle in
/// the data would make the reference recurse until the stack runs out; the port answers the same cycle with a **limit** rather than a crash, because a crash takes the whole
/// session with it and this is the one place a data mistake could reach the recursion.
const DEEPEST_PREDECESSOR: usize = 8;

/// [`generate`], with how deep in a predecessor chain this draw already is.
fn generate_below(
    world: &mut World,
    terrain: &str,
    origin: (i32, i32, i32),
    depth: usize,
) -> Option<usize> {
    // **A turned tile is drawn by the mapgen filed under its un-turned id.** Reference: `oter_t::get_mapgen_id` (`overmap.cpp:1073-1078`) answers `type->id.str()` - the
    // overmap **type's** id, which carries no orientation; the orientation lives in the `oter_id` instance and reaches the mapgen as a rotation of the drawn chunk. So a
    // placed `2storyModern02_1_east` is built by the mapgen filed under `2storyModern02_1`, and the exact id is tried first because some mapgens *are* written with a
    // direction in their name.
    let choices: Vec<cdda_content::mapgen::MapgenObject> =
        crate::singletons::holder::<TheMapgens>(world)
            .and_then(|holder| world.get::<Mapgens>(holder))
            .and_then(|mapgens| {
                mapgens
                    .0
                    .get(terrain)
                    .or_else(|| mapgens.0.get(mapgen_key(terrain)))
                    .cloned()
            })?;
    // **A mapgen with no weight is not a candidate**: the reference files one at a weight of at least one (`if( weight >= 1 ) weights_.add_or_replace(...)`,
    // `mapgen.cpp:1070-1074`), and a weight of zero would make the list's total zero and the pick impossible.
    let weights: Vec<i32> = choices.iter().map(|mapgen| mapgen.weight.max(0)).collect();
    let total: i32 = weights.iter().sum();
    if total <= 0 {
        return None;
    }
    let mut rolls = crate::singletons::take_rolls(world)?;
    let roll = rolls.rng(1, total);
    crate::singletons::put_rolls(world, rolls);
    let mut running = 0;
    let mut picked = choices.last();
    for (mapgen, weight) in choices.iter().zip(&weights) {
        running += weight;
        if roll <= running {
            picked = Some(mapgen);
            break;
        }
    }
    let picked = picked?;
    // **The predecessor is drawn first** (`mapgen.cpp:6047-6062`): the mapgen under this one writes its whole chunk, and this one's rows then draw on top of it. A roof keeps
    // the walls of the house below exactly because of this order, and reversing it would leave a roof on bare ground.
    // **A mapgen that expects a predecessor gets its fallback when the place has none** (`mapgen.cpp:6047-6062`): `predecessor_mapgen` names the one to draw, and
    // `fallback_predecessor_mapgen` is what `expects_predecessor` answers with when the mapgendata carries no predecessor of its own. A chunk generated on its own has none,
    // so the fallback is the rule that matters here - 57 of the data's mapgens declare one and would otherwise draw on bare ground.
    let below = picked
        .predecessor_mapgen
        .as_deref()
        .or(picked.fallback_predecessor_mapgen.as_deref());
    if let Some(predecessor) = below
        && depth < DEEPEST_PREDECESSOR
    {
        generate_below(world, predecessor, origin, depth + 1);
    }
    // The chosen mapgen is written by the **one** writer a drawn mapgen has, so a terrain's chunk and an update's chunk cannot disagree about what a symbol means.
    // **The terrain's direction is the chunk's rotation**, which is what makes a turned building face the way its overmap id says (`oter_t::get_rotated`).
    Some(crate::mapgen_update::write(
        world,
        picked,
        origin,
        turns_of(terrain),
    ))
}

/// **How many quarter turns a terrain id's direction is**: north is none, east one, south two, west three.
///
/// The suffix is the overmap id's own way of saying which way a thing faces (`oter_north`, `oter_east`), and the mapgen is drawn as if it faced north. A terrain with no
/// direction - a field, a road's line id - is drawn as it is.
#[must_use]
pub fn turns_of(terrain: &str) -> i32 {
    if terrain.ends_with("_east") {
        1
    } else if terrain.ends_with("_south") {
        2
    } else if terrain.ends_with("_west") {
        3
    } else {
        0
    }
}
