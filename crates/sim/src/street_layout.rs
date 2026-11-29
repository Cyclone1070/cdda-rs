//! **Laying out a street.**
//!
//! Reference: `overmap::lay_out_street` (`overmap.cpp:6628-6695`). A street is not drawn in one go: it is **walked**, one tile at a time, and the walk stops at the first thing it
//! may not cross - the map's edge, a river or ravine, ground the connection has no subtype for, a place where three roads already crowd it, or another road of its own kind.
//! The path it answers is what `build_connection` then writes terrain along (`:6697`), which is why the walk and the write are two rules rather than one.
//!
//! **What is ported** is the walk. **What is not** is what a walk is *for*: `build_city_street` (`:6232`), which sprouts side streets and hangs buildings off them, and
//! `build_connection`, which turns a path into directional terrain ids (`road_ns`, `road_ew`, and the corners). Those are named here rather than half-done.

use bevy_ecs::prelude::*;
use cdda_content::overmap_connection::{Connection, Location, pick_subtype};
use std::collections::BTreeMap;

/// The four ways a street can go in an overmap, which is what `om_direction`'s cardinals are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Towards smaller `y`.
    North,
    /// Towards larger `x`.
    East,
    /// Towards larger `y`.
    South,
    /// Towards smaller `x`.
    West,
}

impl Direction {
    /// One step this way, `steps` times: `om_direction::displace( dir, steps )`.
    #[must_use]
    pub fn displace(self, steps: i32) -> (i32, i32) {
        match self {
            Self::North => (0, -steps),
            Self::East => (steps, 0),
            Self::South => (0, steps),
            Self::West => (-steps, 0),
        }
    }

    /// The way back: `om_direction::opposite`.
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
}

/// The side of an overmap, in overmap tiles (`map_scale_constants.h:37`).
const OVERMAP_SIDE: i32 = 180;

/// How far from the edge a street may come: `inbounds( pos, 1 )` leaves one tile of margin (`overmap.cpp:6643`).
const EDGE_MARGIN: i32 = 1;

/// **One square in four gets a building on each side** (`overmap.cpp:149`: `static constexpr int BUILDINGCHANCE = 4`).
const BUILDING_CHANCE: i32 = 4;

/// How many roads beside a street tile are too many: `if( collisions >= 3 )` (`overmap.cpp:6678`).
const TOO_CROWDED: i32 = 3;

/// The ground a tile has when nothing has set it: the regional settings' default overmap terrain for the surface (`region_settings.json`'s `default_oter`).
const DEFAULT_GROUND: &str = "field";

/// The terrains a street never crosses, whatever the connection says (`overmap.cpp:6649-6650`): a river, a ravine, and the edge of a ravine.
const IMPASSABLE: [&str; 6] = [
    "river",
    "river_center",
    "ravine",
    "ravine_edge",
    "ravine_center",
    "ravine_end",
];

/// Whether a tile is inside the overmap with the street's margin (`inbounds( pos, EDGE_MARGIN )`).
fn in_bounds(at: (i32, i32)) -> bool {
    (EDGE_MARGIN..OVERMAP_SIDE - EDGE_MARGIN).contains(&at.0)
        && (EDGE_MARGIN..OVERMAP_SIDE - EDGE_MARGIN).contains(&at.1)
}

/// Walks a street from a tile in a direction, answering the tiles it reached - the source included, as `straight_path` does.
///
/// Reference: `overmap::lay_out_street` (`overmap.cpp:6628-6695`). The stops, in the reference's order:
///
/// - the map's edge, with a tile of margin;
/// - a river or a ravine, or ground the connection has no subtype for;
/// - **three roads beside the tile**, which is what keeps streets from running alongside each other;
/// - and another road of the connection's own kind, once the walk is past its first tile - the two streets meet there.
///
/// `length` is the reference's `len`, which the caller derives from the city's size (`cs + 1`) and extends by one when the tile beyond the end is already a road
/// (`:6632-6636`).
#[must_use]
pub fn lay_out_street(
    world: &World,
    connection: &Connection,
    locations: &BTreeMap<String, Location>,
    from: (i32, i32),
    direction: Direction,
    length: i32,
) -> Vec<(i32, i32)> {
    // **A street that would end on a road reaches one tile further**, so it joins rather than stopping short (`:6632-6636`).
    let mut length = length;
    let beyond = (
        from.0 + direction.displace(length + 1).0,
        from.1 + direction.displace(length + 1).1,
    );
    if in_bounds(beyond)
        && let Some(terrain) = crate::overmap::terrain_at(world, beyond)
        && is_road(connection, locations, terrain)
    {
        length += 1;
    }
    let mut walked = 0;
    while walked < length {
        let step = direction.displace(walked);
        let at = (from.0 + step.0, from.1 + step.1);
        if !in_bounds(at) {
            break;
        }
        let terrain = crate::overmap::terrain_at(world, at);
        if let Some(terrain) = terrain {
            if IMPASSABLE.contains(&terrain) {
                break;
            }
            if pick_subtype(connection, locations, terrain).is_none() {
                break;
            }
        }
        if crowded(world, connection, locations, at, direction) {
            break;
        }
        walked += 1;
        // **Reaching a road of the same connection ends the walk on it** (`:6687-6689`), but not at the very first tile: the source may itself be a road.
        if walked > 1 && terrain.is_some_and(|terrain| is_road(connection, locations, terrain)) {
            break;
        }
    }
    let mut path = Vec::with_capacity(usize::try_from(walked).unwrap_or(0));
    for step in 0..walked {
        let offset = direction.displace(step);
        path.push((from.0 + offset.0, from.1 + offset.1));
    }
    path
}

/// Whether a terrain is one the connection could lay, which is what `connection.has( ter )` asks.
fn is_road(connection: &Connection, locations: &BTreeMap<String, Location>, terrain: &str) -> bool {
    connection
        .subtypes
        .iter()
        .any(|subtype| cdda_content::overmap_connection::terrain_is(terrain, &subtype.terrain))
        && pick_subtype(connection, locations, terrain).is_some()
}

/// Whether three roads stand beside a tile, off the street's own line (`overmap.cpp:6654-6683`).
fn crowded(
    world: &World,
    connection: &Connection,
    locations: &BTreeMap<String, Location>,
    at: (i32, i32),
    direction: Direction,
) -> bool {
    let ahead = direction.displace(1);
    let behind = direction.opposite().displace(1);
    let mut collisions = 0;
    for i in -1..=1 {
        for j in -1..=1 {
            let check = (at.0 + i, at.1 + j);
            let is_ahead = check == (at.0 + ahead.0, at.1 + ahead.1);
            let is_behind = check == (at.0 + behind.0, at.1 + behind.1);
            if check == at || is_ahead || is_behind {
                continue;
            }
            if crate::overmap::terrain_at(world, check)
                .is_some_and(|terrain| is_road(connection, locations, terrain))
            {
                collisions += 1;
            }
        }
        // The reference checks the count after every column of the 3x3, not after the whole square (`:6677-6681`).
        if collisions >= TOO_CROWDED {
            return true;
        }
    }
    false
}

/// The segment a direction contributes to a line, as `om_lines`' own bit: north one, east two, south four, west eight (`omdata.h`).
fn segment(direction: Direction) -> usize {
    match direction {
        Direction::North => 1,
        Direction::East => 2,
        Direction::South => 4,
        Direction::West => 8,
    }
}

/// The shape a line mask names: the sixteenth part of `om_lines::all` (`overmap.cpp:266-287`).
fn shape(line: usize) -> &'static str {
    cdda_content::overmap::LINE_SUFFIXES
        .get(line)
        .copied()
        .unwrap_or("_nesw")
}

/// The line an existing terrain already carries, or nothing when it is not one of the connection's linear shapes.
///
/// Reference: `connection.has( ter_id ) ? ter_id->get_line() : 0` (`overmap.cpp:6713`). The port reads the shape back out of the id's suffix, which is what the id is made of
/// ([`cdda_content::overmap::LINE_SUFFIXES`]).
fn line_of(existing: &str) -> Option<usize> {
    let position = cdda_content::overmap::LINE_SUFFIXES
        .iter()
        .position(|suffix| existing.ends_with(suffix))?;
    Some(position)
}

/// Lays a path as a connection: every tile gets the line's **linear shape** for the segments it has, and the count of tiles laid is answered.
///
/// Reference: `overmap::build_connection` (`overmap.cpp:6697-6740`). For each node in the path the connection's subtype for that ground is chosen; the line is the tile's own if
/// it already carries one, plus the segment towards the next node, plus the segment back towards the previous one. The shape is then the subtype's terrain with the suffix that
/// mask names ([`cdda_content::overmap::LINE_SUFFIXES`], `om_lines::all`, `overmap.cpp:266-287`).
///
/// **The neighbour pass is ported**: the roads around a tile are turned to meet it (`:6717-6745`), so a new street joins the network instead of touching it at a right angle
/// while the old road keeps pointing away. What is not ported is the reference's outward connection at the path's ends (`:6746-6760`, the `connections_out` bookkeeping), which
/// records where a road leaves the overmap for the overmap above to read. That is bookkeeping about a neighbouring overmap the port does not have, not a rule about this one.
pub fn write_connection(
    world: &mut World,
    connection: &Connection,
    locations: &BTreeMap<String, Location>,
    path: &[(i32, i32)],
) -> usize {
    let mut laid = 0;
    for (index, at) in path.iter().enumerate() {
        // A tile the port has not set is the overmap's **default ground** - `region_settings.default_oter[0]`, which the data sets to "field" - and a road crosses a field.
        let terrain = crate::overmap::terrain_at(world, *at).unwrap_or(DEFAULT_GROUND);
        let Some(subtype) = pick_subtype(connection, locations, terrain) else {
            // **Ground the connection may not cross ends the write** (`:6707-6711`), rather than being skipped over.
            return laid;
        };
        let existing = line_of(terrain).unwrap_or(0);
        let mut line = self_line(path, index, existing);
        // **The roads beside this one are turned to meet it** (`overmap.cpp:6717-6745`): a neighbour that is a straight line of this connection, or one that already has a
        // segment this way, gains the segment back towards this tile - and this tile gains the segment towards it. Without this the two roads touch but do not join, which is
        // the difference between a crossroads and two streets that happen to cross.
        let onward = onward_direction(path, index);
        for dir in [
            Direction::North,
            Direction::East,
            Direction::South,
            Direction::West,
        ] {
            let step = dir.displace(1);
            let beside = (at.0 + step.0, at.1 + step.1);
            let Some(near) = crate::overmap::terrain_at(world, beside) else {
                continue;
            };
            let Some(near_line) = line_of(near) else {
                continue;
            };
            if !near.starts_with(subtype.terrain.as_str()) {
                continue;
            }
            // Straight-line roads join anything that reaches them; a corner joins only a road that already goes this way.
            let joins = is_straight(near_line)
                || onward.is_some_and(|travel| has_segment(near_line, travel));
            if !joins {
                continue;
            }
            let turned = near_line | segment(dir.opposite());
            crate::overmap::set_terrain(
                world,
                beside,
                &format!("{}{}", subtype.terrain, shape(turned)),
            );
            line |= segment(dir);
        }
        crate::overmap::set_terrain(world, *at, &format!("{}{}", subtype.terrain, shape(line)));
        // **The street is city ground** (`overmap.cpp:6682`): the walk marks every tile it reaches, which is how a town's extent grows with its streets.
        crate::cities::mark_tiles(world, [*at]);
        laid += 1;
    }
    laid
}

/// The line a path's tile carries: its own existing segments, the way onward, and the way back (`overmap.cpp:6713-6718`).
fn self_line(path: &[(i32, i32)], index: usize, existing: usize) -> usize {
    let mut line = existing;
    let Some(here) = path.get(index).copied() else {
        return existing;
    };
    if let Some(ahead) = path.get(index + 1).copied() {
        line |= segment(step_direction(here, ahead));
    }
    if index > 0
        && let Some(behind) = path.get(index - 1).copied()
    {
        line |= segment(step_direction(here, behind));
    }
    line
}

/// The direction from one tile of a path to the next, which the walk guarantees to be one of the four cardinals.
fn step_direction(from: (i32, i32), to: (i32, i32)) -> Direction {
    match (to.0 - from.0, to.1 - from.1) {
        (0, y) if y < 0 => Direction::North,
        (x, 0) if x > 0 => Direction::East,
        (0, y) if y > 0 => Direction::South,
        _ => Direction::West,
    }
}

/// The direction of travel at one tile of a path, which is the reference's `node.dir` (`overmap.cpp:6711`).
fn onward_direction(path: &[(i32, i32)], index: usize) -> Option<Direction> {
    let here = path.get(index).copied()?;
    let ahead = path.get(index + 1).copied()?;
    Some(step_direction(here, ahead))
}

/// Whether a line mask already has the segment a direction names: `om_lines::has_segment` (`overmap.cpp:308-314`).
fn has_segment(line: usize, dir: Direction) -> bool {
    line & segment(dir) != 0
}

/// Whether a line mask is a single straight run, which is the six straight shapes: `om_lines::is_straight` (`overmap.cpp:316-324`).
fn is_straight(line: usize) -> bool {
    matches!(line, 1 | 2 | 4 | 5 | 8 | 10)
}

impl Direction {
    /// A quarter turn to the left: `om_direction::turn_left`.
    #[must_use]
    pub fn turn_left(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::East => Self::North,
            Self::South => Self::East,
            Self::West => Self::South,
        }
    }

    /// A quarter turn to the right: `om_direction::turn_right`.
    #[must_use]
    pub fn turn_right(self) -> Self {
        self.turn_left().opposite()
    }

    /// One of the two turns beside this way, by the dice: `om_direction::turn_random`.
    #[must_use]
    pub fn turn_random(self, rolls: &mut cdda_core_types::rng::Rolls) -> Self {
        if rolls.one_in(2) {
            self.turn_left()
        } else {
            self.turn_right()
        }
    }
}

/// The connection a city's streets are made of, and where it may cross.
///
/// It travels as one value because it is one thing: a street is always a subtype of **this** connection laid on **these** locations, and a call that separated them could be
/// given a road that does not belong to the town.
pub struct Streets<'a> {
    /// The connection being laid (`local_road`, `local_rail`).
    pub connection: &'a Connection,
    /// The places its subtypes may cross, by id.
    pub locations: &'a BTreeMap<String, Location>,
}

/// **Everything a town needs to grow**: its streets, the specials that hang off them, and the squares already given to a unique building.
///
/// It travels as one value because `build_city_street` recurses: every branch of the street tree draws from the same town, and a call that carried the specials separately from the
/// squares already used would let a `CITY_UNIQUE` building be placed twice in one town.
pub struct TownPlan<'a> {
    /// The connection the streets are made of, and where it may cross.
    pub streets: Streets<'a>,
    /// The specials a building may be, where they may stand, and the region's city settings.
    pub placement: crate::city_building::Placement<'a>,
    /// The town itself: where its middle is and how big it is.
    pub town: crate::city_building::Town,
    /// The `CITY_UNIQUE` specials this town already holds.
    pub placed_unique: std::collections::BTreeSet<String>,
}

/// **Grows a city street**: the straight run, the side streets that sprout from it, and the turn it takes at the edge of town.
///
/// Reference: `overmap::build_city_street` (`overmap.cpp:6232-6309`). A street is laid with [`lay_out_street`], written with [`write_connection`], and then **walked again** to
/// sprout: every `block_width` tiles one more in (while at least two remain) a street turns left and another turns right, each a little shorter than this one. When the walk
/// reaches the end of the town's radius, the street turns once more at random - and one time in five it also runs the other way - which is what makes a grid of blocks rather
/// than a single cross.
///
/// **What is not ported** is `place_building` (`:6288-6293`), which hangs a building on either side of every tile as the walk passes. That is the overmap's special placement, a
/// subsystem of its own with its own rules (the building chance, the town's population, the map of already-placed specials); this function takes the street and leaves the
/// buildings to it. The manhole (`:6283-6285`) is not written either, because it needs the line mask to be the four-way one, which only a crossing produces.
///
/// Answers how many tiles the street and its children wrote.
pub fn build_city_street(
    world: &mut World,
    town: &mut TownPlan<'_>,
    from: (i32, i32),
    size: i32,
    direction: Direction,
    block_width: i32,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> usize {
    let connection = town.streets.connection;
    let locations = town.streets.locations;
    let path = lay_out_street(
        world,
        connection,
        locations,
        from,
        direction,
        size.saturating_add(1),
    );
    if path.len() <= 1 {
        return 0;
    }
    let mut laid = write_connection(world, connection, locations, &path);
    let mut c = size;
    let mut croad = size;
    // **Blocks alternate wide and thin** (`:6256`): a street that is wide at its last level sprouts thin ones, and the other way round.
    let new_width = if block_width == 2 {
        3 + rolls.rng(0, 2)
    } else {
        2
    };
    for at in path.iter().skip(1) {
        c -= 1;
        if c >= 2 && c < croad - block_width {
            croad = c;
            let mut left = size - (1 + rolls.rng(0, 2));
            let mut right = size - (1 + rolls.rng(0, 2));
            // **A one-tile street is a nub, not a street** (`:6268-6273`): it would be a single square of road hanging off the side.
            if left == 1 {
                left += 1;
            }
            if right == 1 {
                right += 1;
            }
            laid += build_city_street(
                world,
                town,
                *at,
                left,
                direction.turn_left(),
                new_width,
                rolls,
            );
            laid += build_city_street(
                world,
                town,
                *at,
                right,
                direction.turn_right(),
                new_width,
                rolls,
            );
        }
        // **The crossing may be a manhole** (`:6283-6285`): one time in two, on a road whose line is all four directions, the tile becomes the manhole terrain. The reference
        // writes it after the side streets have grown, so the crossing is final by then.
        if rolls.one_in(2) {
            let _ = maybe_manhole(world, *at, connection, locations);
        }
        // **A building may hang on either side of this square** (`:6288-6293`): the reference asks `!one_in( BUILDINGCHANCE )` twice, once for each side, so a square can carry
        // a building on both sides, on one, or on neither. The direction handed over is the **turn**, not the street's own way: the building stands beside the street and faces
        // back at it, and `place_building` is what turns that into a square and a facing.
        if !rolls.one_in(BUILDING_CHANCE) {
            let _ = crate::city_building::place_building(
                world,
                &town.placement,
                town.town,
                (at.0, at.1, 0),
                direction.turn_left(),
                &mut town.placed_unique,
                rolls,
            );
        }
        if !rolls.one_in(BUILDING_CHANCE) {
            let _ = crate::city_building::place_building(
                world,
                &town.placement,
                town.town,
                (at.0, at.1, 0),
                direction.turn_right(),
                &mut town.placed_unique,
                rolls,
            );
        }
    }
    // **At the edge of town the street turns** (`:6296-6308`), which is what makes a neighbourhood out of a line.
    let shorter = size - (1 + rolls.rng(0, 2));
    if shorter >= 2
        && c == 0
        && let Some(last) = path.last().copied()
    {
        let chosen = direction.turn_random(rolls);
        laid += build_city_street(world, town, last, shorter, chosen, block_width, rolls);
        if rolls.one_in(5) {
            laid += build_city_street(
                world,
                town,
                last,
                shorter,
                chosen.opposite(),
                new_width,
                rolls,
            );
        }
    }
    laid
}

/// **A four-way road crossing may be a manhole**, at the reference's one-in-two within the sprout branch.
///
/// Reference: `overmap.cpp:6281-6285` - `if( one_in( 2 ) && oter->get_line() == 15 && oter->type_is( oter_type_id( "road" ) ) ) { ter_set( rp, oter_road_nesw_manhole.id() ); }`.
/// The line of 15 is all four segments: a crossing, not a bend. The port asks the same two questions - is this terrain this connection's, and is its line the four-way one - and
/// writes the manhole id when both are true. The coin is the caller's, so the rule can be tested on both of its answers without a seed that happens to land.
pub fn maybe_manhole(
    world: &mut World,
    at: (i32, i32),
    connection: &Connection,
    locations: &BTreeMap<String, Location>,
) -> bool {
    let Some(ground) = crate::overmap::terrain_at(world, at).map(str::to_owned) else {
        return false;
    };
    // `oter->type_is( oter_type_id( "road" ) )`: the tile is already this connection's terrain. The port asks the connection for the subtype that fits it.
    if pick_subtype(connection, locations, &ground).is_none() {
        return false;
    }
    // `get_line() == 15`: every direction, which is a crossroads. A bend (`_ne`, `_sw`) is not a manhole.
    if line_of(&ground) != Some(15) {
        return false;
    }
    crate::overmap::set_terrain(world, at, "road_nesw_manhole");
    true
}
