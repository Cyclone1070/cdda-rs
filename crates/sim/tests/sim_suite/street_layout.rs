//! **Laying out a street.**
//!
//! Reference: `overmap::lay_out_street` (`overmap.cpp:6628-6695`). A street is not drawn in one go: it is **walked**, one tile at a time, and the walk stops at the first thing it may
//! not cross - the map's edge, a river, ground the connection has no subtype for, or a place where three roads already crowd it. The path it answers is what `build_connection` then
//! writes terrain along (`:6697`), which is why the walk and the write are two rules rather than one.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use bevy_ecs::prelude::*;
use std::collections::BTreeMap;

/// A road that may be laid on a field (as a road) and on a river (as a bridge), in the reference's order: the bridge comes first, so water is crossed by one.
fn a_road() -> cdda_content::overmap_connection::Connection {
    cdda_content::overmap_connection::Connection {
        id: "local_road".to_owned(),
        subtypes: vec![
            cdda_content::overmap_connection::Subtype {
                terrain: "bridge".to_owned(),
                locations: vec!["water".to_owned()],
                basic_cost: 120,
                flags: vec![],
            },
            cdda_content::overmap_connection::Subtype {
                terrain: "road".to_owned(),
                locations: vec!["field".to_owned()],
                basic_cost: 5,
                flags: vec![],
            },
        ],
    }
}

/// The places the road may cross, by id.
fn the_locations() -> BTreeMap<String, cdda_content::overmap_connection::Location> {
    [
        (
            "water".to_owned(),
            cdda_content::overmap_connection::Location {
                id: "water".to_owned(),
                terrains: vec!["river".to_owned()],
            },
        ),
        (
            "field".to_owned(),
            cdda_content::overmap_connection::Location {
                id: "field".to_owned(),
                terrains: vec!["field".to_owned()],
            },
        ),
    ]
    .into_iter()
    .collect()
}

/// A world whose overmap is empty except for the terrains a test names.
fn a_world(terrain: &[((i32, i32), &str)]) -> World {
    let mut world = World::new();
    for (at, id) in terrain {
        cdda_sim::overmap::set_terrain(&mut world, *at, id);
    }
    world
}

/// **A street is as long as it was asked for, when nothing is in the way.** Reference: `overmap.cpp:6640-6689` - the walk goes one tile at a time from the source, and
/// `straight_path( source, dir, actual_len )` answers the tiles it reached.
#[test]
fn a_street_walks_the_length_it_was_asked_for() {
    let world = a_world(&[]);
    let path = cdda_sim::street_layout::lay_out_street(
        &world,
        &a_road(),
        &the_locations(),
        (10, 10),
        cdda_sim::street_layout::Direction::East,
        5,
    );
    assert_eq!(
        path,
        vec![(10, 10), (11, 10), (12, 10), (13, 10), (14, 10)],
        "**five tiles east, starting where it was told**"
    );
}

/// **A street stops at the map's edge.** Reference: `overmap.cpp:6643-6645` - `if( !inbounds( pos, 1 ) ) break;`, one tile of margin.
#[test]
fn a_street_stops_at_the_edge_of_the_map() {
    let world = a_world(&[]);
    let path = cdda_sim::street_layout::lay_out_street(
        &world,
        &a_road(),
        &the_locations(),
        (177, 90),
        cdda_sim::street_layout::Direction::East,
        5,
    );
    assert_eq!(
        path,
        vec![(177, 90), (178, 90)],
        "**the walk stops one short of the edge**: {path:?}"
    );
}

/// **A street stops before ground it may not cross.** Reference: `overmap.cpp:6647-6652` - a tile with no subtype for the connection stops the walk, and the tile itself is
/// not part of the path.
#[test]
fn a_street_stops_before_ground_it_may_not_cross() {
    let world = a_world(&[((13, 10), "forest")]);
    let path = cdda_sim::street_layout::lay_out_street(
        &world,
        &a_road(),
        &the_locations(),
        (10, 10),
        cdda_sim::street_layout::Direction::East,
        8,
    );
    assert_eq!(
        path,
        vec![(10, 10), (11, 10), (12, 10)],
        "**the forest is not crossed, and the street ends before it**: {path:?}"
    );
}

/// **A street stops at a river even when the connection could bridge it.** Reference: `overmap.cpp:6649-6650` - `ter_id->is_river()` breaks the walk **before** the connection is
/// asked, because a city street is not a road that crosses water: the bridge subtype exists for the inter-city roads that do (`build_connection` over a pathfound route).
#[test]
fn a_street_stops_at_a_river() {
    let world = a_world(&[((12, 10), "river")]);
    let path = cdda_sim::street_layout::lay_out_street(
        &world,
        &a_road(),
        &the_locations(),
        (10, 10),
        cdda_sim::street_layout::Direction::East,
        5,
    );
    assert_eq!(
        path,
        vec![(10, 10), (11, 10)],
        "**the river is not crossed by a street**: {path:?}"
    );
}

/// **A street stops when it reaches another road.** Reference: `overmap.cpp:6687-6689` - "Stop here" once the walk is past its first tile and lands on the connection's own
/// terrain, so two streets meet rather than run alongside each other.
#[test]
fn a_street_stops_when_it_reaches_a_road() {
    let world = a_world(&[((13, 10), "road_nesw")]);
    let path = cdda_sim::street_layout::lay_out_street(
        &world,
        &a_road(),
        &the_locations(),
        (10, 10),
        cdda_sim::street_layout::Direction::East,
        8,
    );
    assert_eq!(
        path,
        vec![(10, 10), (11, 10), (12, 10), (13, 10)],
        "**the existing road is the last tile walked**: {path:?}"
    );
}

/// **A street does not run right next to another.** Reference: `overmap.cpp:6654-6683` - three road neighbours off the street's own line stop the walk, "stop roads from
/// running right next to each other". The check runs **before** a tile is taken, so a crowd around the source stops the street at nothing - and `build_city_street` bails on a
/// path of one node or fewer (`:6246-6248`).
#[test]
fn a_street_turns_away_from_a_crowd_of_roads() {
    let crowd = [
        ((10, 9), "road_nesw"),
        ((11, 9), "road_nesw"),
        ((11, 11), "road_nesw"),
    ];
    let world = a_world(&crowd);
    let path = cdda_sim::street_layout::lay_out_street(
        &world,
        &a_road(),
        &the_locations(),
        (10, 10),
        cdda_sim::street_layout::Direction::East,
        8,
    );
    assert!(
        path.is_empty(),
        "**three roads beside the source stop the street before it starts**: {path:?}"
    );
}

/// **A path becomes a line: each tile carries the segments it actually has.** Reference: `overmap::build_connection` (`overmap.cpp:6697-6740`) - for every node the connection's
/// subtype is laid as its **linear** shape, and the shape's mask is the line's segments: the way onward, the way back, and anything the tile already had.
#[test]
fn a_path_becomes_the_line_it_traces() {
    let mut world = a_world(&[]);
    let path = vec![(10, 10), (11, 10), (12, 10)];
    cdda_sim::street_layout::write_connection(&mut world, &a_road(), &the_locations(), &path);
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (10, 10)),
        Some("road_end_west"),
        "**the first tile is a dead end facing the way the line goes**"
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (11, 10)),
        Some("road_ew"),
        "the middle is a straight run"
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (12, 10)),
        Some("road_end_east"),
        "and the last is the other dead end"
    );
}

/// **A new line joins what is already there.** Reference: `overmap.cpp:6712-6731` - `new_line` keeps the existing tile's own line (`connection.has( ter_id )` → `get_line()`), so a
/// street meeting a road makes a tee rather than erasing half of it.
#[test]
fn a_new_line_joins_the_road_already_there() {
    let mut world = a_world(&[((11, 10), "road_ew")]);
    let path = vec![(11, 11), (11, 10)];
    cdda_sim::street_layout::write_connection(&mut world, &a_road(), &the_locations(), &path);
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (11, 11)),
        Some("road_end_south"),
        "**the street below the road is a dead end facing north**: {:?}",
        cdda_sim::overmap::terrain_at(&world, (11, 11))
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (11, 10)),
        Some("road_esw"),
        "**and the road keeps its east and west and gains south**: {:?}",
        cdda_sim::overmap::terrain_at(&world, (11, 10))
    );
}

/// **A crossing stays a crossing.** A tile that already carries all four segments keeps them, so a line drawn through a crossroads does not tear it open.
#[test]
fn a_crossing_stays_a_crossing() {
    let mut world = a_world(&[((11, 10), "road_nesw")]);
    let path = vec![(10, 10), (11, 10), (12, 10)];
    cdda_sim::street_layout::write_connection(&mut world, &a_road(), &the_locations(), &path);
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (11, 10)),
        Some("road_nesw"),
        "**all four segments survive**: {:?}",
        cdda_sim::overmap::terrain_at(&world, (11, 10))
    );
}

/// **A path stops where the connection may not be laid.** The subtype pick is asked per tile, as the reference asks it (`:6707`), and a tile with no subtype **ends** the write -
/// `return`, not `continue` - so nothing beyond it is laid either.
#[test]
fn a_path_stops_where_it_may_not_be_laid() {
    let mut world = a_world(&[((11, 10), "forest")]);
    let path = vec![(10, 10), (11, 10), (12, 10)];
    let written =
        cdda_sim::street_layout::write_connection(&mut world, &a_road(), &the_locations(), &path);
    assert_eq!(written, 1, "**one tile was laid before the forest**");
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (11, 10)),
        Some("forest")
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (12, 10)),
        None,
        "**and nothing beyond the forest was laid**: a write that skipped over it would answer two"
    );
}

/// **A road beside the new one is turned to meet it.**
///
/// Reference: `overmap::build_connection`'s neighbour pass (`overmap.cpp:6717-6745`): for each of the four neighbours that is a straight line of the same connection, the
/// neighbour gains the segment back towards this tile and this tile gains the segment towards the neighbour. Two roads that merely touch at a right angle are not a junction;
/// a survivor walking the new street would find the old one still pointing away from him.
#[test]
fn a_road_beside_the_new_street_is_turned_to_meet_it() {
    // A straight east-west road at (10, 9), just north of where the new street will run.
    let mut world = a_world(&[((10, 9), "road_ew"), ((11, 9), "road_ew")]);
    let path = [(10, 10), (11, 10)];
    let laid =
        cdda_sim::street_layout::write_connection(&mut world, &a_road(), &the_locations(), &path);
    assert_eq!(laid, 2, "the street is two tiles long");
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (10, 9)),
        Some("road_esw"),
        "**the neighbour turned**: it had east and west, and gains the segment south towards the new street"
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (10, 10)),
        Some("road_ne"),
        "and the new tile answers north as well as east - it is the path's first tile, so it has no west segment"
    );
}

/// **A city street sprouts side streets, and they are roads too.**
///
/// Reference: `overmap::build_city_street` (`overmap.cpp:6232-6309`): the straight run is laid first, then walked again to sprout a left and a right street every block width
/// while at least two tiles remain. The test asks the question the rule answers - is there road **off the main line**? - rather than a count, because the count depends on every
/// die the walk takes and the shape does not.
#[test]
fn a_city_street_sprouts_side_streets() {
    let mut world = a_world(&[]);
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(7));
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    let empty: [cdda_content::overmap_special::OvermapSpecial; 0] = [];
    let city = cdda_content::overmap_special::CitySettings {
        shop_radius: 0,
        shop_sigma: 0,
        park_radius: 0,
        park_sigma: 0,
        houses: Vec::new(),
        shops: Vec::new(),
        parks: Vec::new(),
    };
    let streets = cdda_sim::street_layout::Streets {
        connection: &a_road(),
        locations: &the_locations(),
    };
    let placement = cdda_sim::city_building::Placement {
        specials: &empty,
        locations: &[],
        city: &city,
    };
    let laid = cdda_sim::street_layout::build_city_street(
        &mut world,
        &mut a_town_plan(&streets, &placement),
        (90, 90),
        5,
        cdda_sim::street_layout::Direction::East,
        2,
        &mut rolls,
    );
    assert!(laid > 0, "the street wrote terrain");
    assert!(
        cdda_sim::overmap::terrain_at(&world, (90, 90)).is_some_and(|id| id.starts_with("road")),
        "the main street starts at the source"
    );
    // The main line runs east along y = 90; a branch is any road **off that line**, anywhere the tree reached.
    let road_at = |y: i32| {
        (85..100).any(|x| {
            cdda_sim::overmap::terrain_at(&world, (x, y)).is_some_and(|id| id.starts_with("road"))
        })
    };
    // **Both sides, not just one**: the walk sprouts a left street and a right one at every block, so a tree that grew on one side only is a bug the
    // weaker "any road off the line" assertion could not see - and the mutation that removed the left branch proved it.
    let beside = (85..90).any(road_at) && (91..100).any(road_at);
    assert!(
        beside,
        "**the tree has branches**: something off the east-west line is road"
    );
}

/// **A street is city ground.**
///
/// Reference: `overmap::lay_out_street` marks every tile the walk reaches as a city tile (`overmap.cpp:6682`, `city_tiles.insert( pos.xy() )`), which is how a town's extent grows
/// with its streets. The port laid the terrain and left the city set empty, so a generated town was nowhere: `is_in_city` answered false on its own high street, and every rule
/// that asks "is this in town" - item spawns, monster groups, the village check - was answering about an empty map.
#[test]
fn a_street_is_city_ground() {
    let mut world = a_world(&[]);
    cdda_sim::street_layout::write_connection(
        &mut world,
        &a_road(),
        &the_locations(),
        &[(20, 20), (21, 20)],
    );
    assert!(
        cdda_sim::cities::is_in_city(&world, (20, 20)),
        "**the street's own tile is in the city**"
    );
    assert!(
        cdda_sim::cities::is_in_city(&world, (21, 20)),
        "and so is every tile it reaches"
    );
    assert!(
        !cdda_sim::cities::is_in_city(&world, (20, 22)),
        "and the field beside it is not"
    );
}

/// A town plan with no specials: the streets, the places they cross, and a town whose middle is where the tests build.
///
/// The parts are threaded in rather than built inside, because a plan holds borrows and a function that answered one built from temporaries could not return it.
fn a_town_plan<'a>(
    streets: &'a cdda_sim::street_layout::Streets<'a>,
    placement: &'a cdda_sim::city_building::Placement<'a>,
) -> cdda_sim::street_layout::TownPlan<'a> {
    cdda_sim::street_layout::TownPlan {
        streets: cdda_sim::street_layout::Streets {
            connection: streets.connection,
            locations: streets.locations,
        },
        placement: cdda_sim::city_building::Placement {
            specials: placement.specials,
            locations: placement.locations,
            city: placement.city,
        },
        town: cdda_sim::city_building::Town {
            centre: (90, 90),
            size: 8,
        },
        placed_unique: std::collections::BTreeSet::new(),
    }
}

/// **A town's street hangs buildings on its sides**, which is what makes a street a town.
///
/// Reference: `build_city_street` (`overmap.cpp:6288-6293`) asks `!one_in( BUILDINGCHANCE )` twice per square - once for each side - and calls `place_building`, which stands the
/// building beside the street facing back at it. The test's special may stand only on field and the bins hold only it, so every building drawn is that one, and the question the test
/// asks is the one that matters: **does the town have a building off its street at all**?
#[test]
fn a_city_street_hangs_buildings_on_its_sides() {
    use cdda_content::overmap_special::{OvermapLocation, OvermapSpecial, SpecialTerrain};
    let special = OvermapSpecial {
        id: "house_a".to_owned(),
        overmaps: vec![SpecialTerrain {
            offset: (0, 0, 0),
            terrain: "house_north".to_owned(),
            locations: vec!["field".to_owned()],
        }],
        occurrences: (0, 100),
        flags: Vec::new(),
        locations: vec!["field".to_owned()],
        city_distance: (-1, 1000),
        city_sizes: (0, 1000),
        rotate: true,
        priority: 0,
        connections: Vec::new(),
        subtype: None,
    };
    let specials = vec![special];
    let locations = vec![OvermapLocation {
        id: "field".to_owned(),
        terrains: vec!["field".to_owned()],
        flags: Vec::new(),
    }];
    // Every square of the town's ground is field, so the buildings have somewhere to stand.
    let mut world = a_world(&[]);
    for x in 80..100 {
        for y in 80..100 {
            cdda_sim::overmap::set_terrain(&mut world, (x, y), "field");
        }
    }
    let city = cdda_content::overmap_special::CitySettings {
        shop_radius: 0,
        shop_sigma: 0,
        park_radius: 0,
        park_sigma: 0,
        houses: vec![("house_a".to_owned(), 100)],
        shops: Vec::new(),
        parks: Vec::new(),
    };
    let streets = cdda_sim::street_layout::Streets {
        connection: &a_road(),
        locations: &the_locations(),
    };
    let placement = cdda_sim::city_building::Placement {
        specials: &specials,
        locations: &locations,
        city: &city,
    };
    let mut rolls = cdda_core_types::rng::Rolls::new(11);
    let laid = cdda_sim::street_layout::build_city_street(
        &mut world,
        &mut a_town_plan(&streets, &placement),
        (90, 90),
        5,
        cdda_sim::street_layout::Direction::East,
        2,
        &mut rolls,
    );
    assert!(laid > 0, "the street wrote terrain");
    // A building is a `house_` tile anywhere the streets did not go: the street writes `road_`, and nothing else writes at all.
    let buildings = (80..100)
        .flat_map(|x| (80..100).map(move |y| (x, y)))
        .filter(|at| {
            cdda_sim::overmap::terrain_at(&world, *at).is_some_and(|id| id.starts_with("house_"))
        })
        .count();
    assert!(
        buildings > 0,
        "**the street has buildings beside it**, and this town has {buildings}"
    );
    assert!(
        buildings < 380,
        "and they are buildings, not the whole map: {buildings} squares"
    );
}

/// **A four-way crossing may become a manhole; a bend and a plain road do not.**
///
/// Reference: `overmap.cpp:6281-6285` - the tile must be this connection's road **and** carry line 15, which is all four segments. The port asks both, and the test asks the two
/// refusals as well: a bend (`road_ne`) and a straight road (`road_ew`) are not crossings, so neither becomes a manhole however the coin lands.
#[test]
fn only_a_four_way_crossing_may_become_a_manhole() {
    let mut world = a_world(&[
        ((20, 20), "road_nesw"),
        ((20, 21), "road_ne"),
        ((20, 22), "road_ew"),
    ]);
    let connection = a_road();
    let locations = the_locations();
    assert!(
        cdda_sim::street_layout::maybe_manhole(&mut world, (20, 20), &connection, &locations),
        "**the crossing became a manhole**"
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (20, 20)),
        Some("road_nesw_manhole"),
        "and the terrain says so"
    );
    assert!(
        !cdda_sim::street_layout::maybe_manhole(&mut world, (20, 21), &connection, &locations),
        "a bend is not a crossing"
    );
    assert!(
        !cdda_sim::street_layout::maybe_manhole(&mut world, (20, 22), &connection, &locations),
        "a straight road is not a crossing either"
    );
}
