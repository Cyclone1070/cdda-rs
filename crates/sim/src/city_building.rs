//! **Which building a town puts on a square.**
//!
//! Reference: `overmap::pick_random_building_to_place` (`overmap.cpp:6164-6205`). A town's buildings are not drawn evenly: **shops** cluster near the middle, **parks** spread out
//! through the town, and **houses** fill what is left, and the distance that decides which of the three a square gets is not the square's distance but a **rolled** one - the
//! region's `shop_radius` and `park_radius` each pulled by a normal roll, so two towns of the same size do not have the same shape.
//!
//! Three rules, in the reference's order:
//!
//! 1. **How far shops and parks reach this time** (`:6170-6178`): `max( radius, normal_roll( radius, sigma ) )` when the sigma is positive. Taking the maximum is what stops a
//!    low roll from putting shops in the countryside: the radius is a floor, not a centre.
//! 2. **Which bin to draw from** (`:6180-6191`): shops while the rolled shop distance reaches the square, then parks while the rolled park distance does, then houses.
//! 3. **Which special in that bin** (`:6194-6203`): drawn by weight, and **rejected** while it is a unique already placed or its `city_size` does not contain this town's size.
//!    A rejected draw is redrawn, not replaced - the bin's own weights are the answer, and a `CITY_UNIQUE` building that has been used does not become something else.
//!
//! [`pick_building`] is that rule, and it answers `None` only when the bin is empty or every draw keeps being rejected, which is a data problem the reference would spin on.

use cdda_content::overmap_special::{CitySettings, OvermapSpecial};
use cdda_core_types::rng::Rolls;

/// How far from the middle **shops** reach this town: `max( radius, normal_roll( radius, sigma ) )`.
///
/// Reference: `overmap.cpp:6170-6173`. With a sigma of zero or less the radius stands as written - the reference only rolls when the spread is positive, which is the data's way
/// of saying "no spread" rather than "no shops".
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn rolled_radius(radius: i32, sigma: i32, rolls: &mut Rolls) -> i32 {
    if sigma <= 0 {
        return radius;
    }
    let rolled = rolls.normal_roll(f64::from(radius), f64::from(sigma));
    // `static_cast<int>` truncates towards zero; the cast is the reference's own and is why the truncation is allowed here rather than tidied into a round.
    let rolled = rolled as i32;
    radius.max(rolled)
}

/// Draws one special from a weighted bin, in the data's order, or `None` when the bin is empty.
///
/// Reference: `building_bin::pick` (`regional_settings.h:49-52`) with `weighted_int_list::pick`, which rolls a number in the bin's total weight and walks the entries. Entries are
/// **not** sorted first: the data's order is the tie-breaking order, and reordering them would change which special a given roll picks.
#[must_use]
pub fn pick_from_bin<'a>(
    bin: &'a [(String, i32)],
    specials: &'a [OvermapSpecial],
    rolls: &mut Rolls,
) -> Option<&'a OvermapSpecial> {
    let total: i32 = bin.iter().map(|(_, weight)| (*weight).max(0)).sum();
    if total <= 0 {
        return None;
    }
    let mut rolled = rolls.rng(1, total);
    for (id, weight) in bin {
        if *weight <= 0 {
            continue;
        }
        rolled -= weight;
        if rolled <= 0 {
            return specials.iter().find(|special| &special.id == id);
        }
    }
    None
}

/// **Which building a square at this distance from the town's middle gets.**
///
/// Reference: `overmap::pick_random_building_to_place` (`overmap.cpp:6164-6205`). `town_dist` is the square's distance from the town's centre as the caller measures it (the
/// reference passes `trig_dist * 100 / max( size, 1 )`, so it is a percentage of the town's radius), and `town_size` is the town's own size, which a special's `city_size` interval
/// must contain.
///
/// `placed_unique` is the set of `CITY_UNIQUE` specials this town already holds. The reference also asks the **overmap buffer** about `GLOBALLY_UNIQUE` and `OVERMAP_UNIQUE`
/// specials, which is a question about other overmaps; the port has one overmap, so the same set answers both and a caller with more overmaps would pass it.
#[must_use]
pub fn pick_building<'a>(
    specials: &'a [OvermapSpecial],
    city: &'a CitySettings,
    town_dist: i32,
    town_size: i32,
    placed_unique: &std::collections::BTreeSet<String>,
    rolls: &mut Rolls,
) -> Option<&'a OvermapSpecial> {
    let shop_distance = rolled_radius(city.shop_radius, city.shop_sigma, rolls);
    let park_distance = rolled_radius(city.park_radius, city.park_sigma, rolls);
    let bin = if shop_distance > town_dist {
        &city.shops
    } else if park_distance > town_dist {
        &city.parks
    } else {
        &city.houses
    };
    // **A rejected draw is drawn again** (`:6194-6203`): the reference's do/while asks the same bin until it gets a special that is neither taken nor the wrong size for this
    // town. The bound is the port's own: a bin whose every entry is rejected would spin forever in the reference, and an answer of "none" is better than hanging.
    for _ in 0..(bin.len().max(1) * 4) {
        let special = pick_from_bin(bin, specials, rolls)?;
        let taken = placed_unique.contains(&special.id);
        let wrong_size = town_size < special.city_sizes.0 || town_size > special.city_sizes.1;
        if !taken && !wrong_size {
            return Some(special);
        }
    }
    None
}

/// **Whether a special may be put down at a tile, facing a direction.**
///
/// Reference: `overmap::can_place_special` (`overmap.cpp:7162-7231`), the half that is a question about **this overmap**: the special must be known, its tiles must be inside the
/// map with a tile to spare, and each tile's own **ground requirement** must be met by what stands there already - the special's `locations` entries tested against the terrain,
/// which is `overmap_special_locations::can_be_placed_on` (`:7227`).
///
/// The uniqueness flags are the **caller's** set rather than a global buffer: `GLOBALLY_UNIQUE` is a question about every overmap and `OVERMAP_UNIQUE` about this one, and a port
/// with one overmap answers both from the same set. The reference's EOC condition and its `SAFE_AT_WORLDGEN` sweep are not ported here and are named in the module's docs.
#[must_use]
pub fn can_place(
    world: &bevy_ecs::prelude::World,
    special: &OvermapSpecial,
    locations: &[cdda_content::overmap_special::OvermapLocation],
    at: (i32, i32, i32),
    direction: crate::street_layout::Direction,
    already_placed: &std::collections::BTreeSet<String>,
) -> bool {
    if special.id.is_empty() {
        return false;
    }
    // A globally or overmap unique special that is already placed is not placed again (`:7170-7174`).
    let unique = special
        .flags
        .iter()
        .any(|flag| flag == "GLOBALLY_UNIQUE" || flag == "OVERMAP_UNIQUE" || flag == "CITY_UNIQUE");
    if unique && already_placed.contains(&special.id) {
        return false;
    }
    special.overmaps.iter().all(|tile| {
        let offset = turn_offset(tile.offset, direction);
        let square = (at.0 + offset.0, at.1 + offset.1, at.2 + offset.2);
        // **One tile of margin**: the reference's `inbounds( rp, 1 )` refuses the overmap's edge, because a special that hangs over it would be clipped (`:7209`).
        if !(1..OVERMAP_SIDE - 1).contains(&square.0) || !(1..OVERMAP_SIDE - 1).contains(&square.1)
        {
            return false;
        }
        // A ground requirement that named no location asks for nothing.
        if tile.locations.is_empty() {
            return true;
        }
        let ground =
            crate::overmap::terrain_at(world, (square.0, square.1)).unwrap_or(DEFAULT_GROUND);
        tile.locations.iter().any(|wanted| {
            locations
                .iter()
                .find(|location| &location.id == wanted)
                .is_some_and(|location| location.test(ground, &[]))
        })
    })
}

/// The side of an overmap, in overmap tiles (`map_scale_constants.h:37`).
const OVERMAP_SIDE: i32 = 180;

/// The ground a tile has when nothing has set it: the regional settings' `default_oter` for the surface.
const DEFAULT_GROUND: &str = "field";

/// Turns a footprint offset to face a direction, which is `om_direction::rotate` (`overmap.cpp:7010-7030`).
///
/// The reference's turns are **counter-clockwise on the grid as written**: east sends `(x, y)` to `(-y, x)`, south to `(-x, -y)`, west to `(y, -x)`. Getting this backwards
/// would build every rotated special mirrored, which is the kind of error a single-tile test can never see - hence a test with a two-tile footprint.
#[must_use]
pub fn turn_offset(
    offset: (i32, i32, i32),
    direction: crate::street_layout::Direction,
) -> (i32, i32, i32) {
    use crate::street_layout::Direction;
    match direction {
        Direction::North => offset,
        Direction::East => (-offset.1, offset.0, offset.2),
        Direction::South => (-offset.0, -offset.1, offset.2),
        Direction::West => (offset.1, -offset.0, offset.2),
    }
}

/// **Puts a special down**: its tiles become terrain, turned to face the direction it was placed.
///
/// Reference: `overmap_special::place` (`overmap.cpp`, reached from `overmap::place_special` at `:7233-7290`): each tile of the footprint is rotated about the special's origin and
/// its overmap terrain is written there, already turned so the building faces the street. The squares it took are **recorded against the special's id**, which is what
/// `overmap_special_at` answers from later - a mapgen update, a mission target or a horde's destination asks "what special is here", and the answer is this map.
///
/// What is **not** ported, and named rather than guessed: the reference's `special_placement_result` also carries the **joins** it made to roads and subways (`joins_used`), the
/// special's monster spawns and its `SAFE_AT_WORLDGEN` bookkeeping. Each needs a subsystem the port does not have yet - the connection graph, the horde, and the safe-zone set.
///
/// Answers the squares the special took, in the order the data lists its tiles.
pub fn place_special(
    world: &mut bevy_ecs::prelude::World,
    special: &OvermapSpecial,
    at: (i32, i32, i32),
    direction: crate::street_layout::Direction,
) -> Vec<(i32, i32, i32)> {
    let mut used = Vec::with_capacity(special.overmaps.len());
    for tile in &special.overmaps {
        let offset = turn_offset(tile.offset, direction);
        let square = (at.0 + offset.0, at.1 + offset.1, at.2 + offset.2);
        let turned = turn_oter_id(&tile.terrain, direction);
        // **Only the layer the overmap holds is written.** The reference files a special's tiles per z-layer (`ter( {x, y, z} )`), and a multitile city building has four of
        // them: basement, first floor, second floor, roof. The port's overmap is one layer, so writing every tile would let a **roof** land on the ground floor and leave the town
        // standing on `2storyModern02_roof_east` - which is exactly what a chunk test caught. The higher layers are recorded as placed and not written; a z-layered overmap is the
        // gap this names.
        if square.2 == 0 {
            crate::overmap::set_terrain(world, (square.0, square.1), &turned);
        }
        used.push(square);
    }
    crate::overmap_specials_at::record(world, &special.id, &used);
    used
}

/// A terrain id turned to face a direction: `oter_north` becomes `oter_east` for a quarter turn clockwise.
///
/// Reference: `oter_t::get_rotated`/`om_direction` on the id's suffix. An id with no direction suffix is left alone - a field does not face anywhere, and the reference does not
/// invent a suffix for one.
#[must_use]
pub fn turn_oter_id(id: &str, direction: crate::street_layout::Direction) -> String {
    use crate::street_layout::Direction;
    const SUFFIXES: [(&str, Direction); 4] = [
        ("_north", Direction::North),
        ("_east", Direction::East),
        ("_south", Direction::South),
        ("_west", Direction::West),
    ];
    for (suffix, facing) in SUFFIXES {
        if let Some(base) = id.strip_suffix(suffix) {
            // A turn of `n` quarter turns clockwise from where the id faces, in the reference's own order: north, east, south, west.
            let quarter = |facing: Direction| match facing {
                Direction::North => 0,
                Direction::East => 1,
                Direction::South => 2,
                Direction::West => 3,
            };
            let turned = match (quarter(facing) + quarter(direction)) % 4 {
                0 => Direction::North,
                1 => Direction::East,
                2 => Direction::South,
                _ => Direction::West,
            };
            let suffix = match turned {
                Direction::North => "_north",
                Direction::East => "_east",
                Direction::South => "_south",
                Direction::West => "_west",
            };
            return format!("{base}{suffix}");
        }
    }
    id.to_owned()
}

/// A town, as a building placement needs to know it: where its middle is and how big it is.
///
/// Reference: the `city` a `place_building` call carries (`overmap.cpp:6207`), of which only `pos` and `size` are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Town {
    /// The town's centre, in overmap tiles.
    pub centre: (i32, i32),
    /// The town's radius, which is what `city::size` means.
    pub size: i32,
}

/// What a building placement draws from: the specials, the locations they may stand on, and the region's city settings.
pub struct Placement<'a> {
    /// The overmap's specials, as the loader read them.
    pub specials: &'a [OvermapSpecial],
    /// The locations a special's tiles may be placed on, by id.
    pub locations: &'a [cdda_content::overmap_special::OvermapLocation],
    /// The region's city settings: the radii, the spreads and the three bins.
    pub city: &'a CitySettings,
}

/// What a placed building is: its special's id and the squares it took.
pub type PlacedBuilding = (String, Vec<(i32, i32, i32)>);

/// **Hangs one building on the side of a street**, or answers nothing after ten tries.
///
/// Reference: `overmap::place_building` (`overmap.cpp:6207-6230`). The square asked about is the street tile; the building stands **beside** it - one step in the direction the
/// street runs - and faces **back at the street**, which is `om_direction::opposite( dir )`.
///
/// `town_dist` is the building's distance from the town's middle as a **percentage of the town's radius** (`trig_dist * 100 / max( size, 1 )`, truncated), which is what
/// [`pick_building`] compares the rolled shop and park distances against.
///
/// The loop is ten tries (`for( retries = 10; retries > 0; --retries )`): a pick whose special cannot stand there is **tried again with a new pick**, not replaced. On success the
/// squares become **city ground** (`city_tiles.insert` at `:6222`) and a `CITY_UNIQUE` special is remembered for the rest of this town.
pub fn place_building(
    world: &mut bevy_ecs::prelude::World,
    placement: &Placement<'_>,
    town: Town,
    street: (i32, i32, i32),
    direction: crate::street_layout::Direction,
    placed_unique: &mut std::collections::BTreeSet<String>,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Option<PlacedBuilding> {
    let step = direction.displace(1);
    let building = (street.0 + step.0, street.1 + step.1, street.2);
    let facing = direction.opposite();
    // `trig_dist` is the square root - a float - and the reference multiplies it by a hundred **before** dividing, then truncates into an int (`point.h`'s `trig_dist`,
    // `line.h:170-177`). Doing the division first would round differently at every distance, so the order is kept.
    // **One arithmetic, in one place**: `content::overmap_build::town_distance` is the reference's `trig_dist * 100 / max( size, 1 )`, truncated once at the end, and both
    // town builders call it - there is only one of them now, but the function stays where its test is.
    let town_dist = cdda_content::overmap_build::town_distance(
        (building.0, building.1),
        town.centre,
        town.size,
    );
    for _ in 0..10 {
        let special = pick_building(
            placement.specials,
            placement.city,
            town_dist,
            town.size,
            placed_unique,
            rolls,
        )?;
        if !can_place(
            world,
            special,
            placement.locations,
            building,
            facing,
            placed_unique,
        ) {
            continue;
        }
        let used = place_special(world, special, building, facing);
        crate::cities::mark_tiles(world, used.iter().map(|square| (square.0, square.1)));
        if special.flags.iter().any(|flag| flag == "CITY_UNIQUE") {
            placed_unique.insert(special.id.clone());
        }
        return Some((special.id.clone(), used));
    }
    None
}
