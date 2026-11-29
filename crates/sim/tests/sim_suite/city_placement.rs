//! **Where cities stand.**
//!
//! Reference: `overmap::place_cities` (`overmap.cpp:6037-6162`), the root of the overmap's own generation: how many cities an overmap holds, how big each is, and where
//! its centre stands. The port had city *tiles* (`cities::set_tiles`) and no city *placement*, so every world's cities were whatever a test laid down.
//!
//! The options the rule reads are the ones the data's own defaults set: `CITY_SIZE` eight and `CITY_SPACING` four from the `world_cities` slider's first level
//! (`data/core/world_option_sliders.json:13`), and `OVERMAP_MAXIMUM_URBANITY` eight (`data/core/external_options.json`). Urbanity and forestosity are the overmap's
//! position on the world's urban/rural gradient; at the origin overmap both are zero, which is where these tests stand.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use bevy_ecs::prelude::*;

/// The options the reference's data defaults to.
fn the_default_options() -> cdda_sim::city_placement::CitySettings {
    cdda_sim::city_placement::CitySettings {
        city_size: 8,
        city_spacing: 4,
        maximum_urbanity: 8,
    }
}

/// **The number of cities follows the coverage formula, and each one is placed inside the map.** Reference: `overmap.cpp:6094-6107` - the count is
/// `roll_remainder( omts_per_overmap * coverage / omts_per_city )`. With the default options at the origin that is `32400 / 2^4 / 216.75 = 9.34`: an overmap holds
/// **nine or ten** cities, and the reference's own table says the same - spacing four covers about six percent of the map, seven cities of size eight.
#[test]
fn an_overmap_holds_the_cities_the_coverage_formula_asks_for() {
    let mut counts: std::collections::BTreeMap<usize, u32> = std::collections::BTreeMap::new();
    for seed in 1..=200u32 {
        let mut world = World::new();
        cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
        let placed = cdda_sim::city_placement::place_cities(
            &mut world,
            (0, 0),
            the_default_options(),
            0,
            0.0,
        );
        *counts.entry(placed.len()).or_insert(0) += 1;
        for city in &placed {
            assert!(
                (2..=55).contains(&city.size),
                "**a city is at least two and at most fifty-five**: {}",
                city.size
            );
            assert!(
                (0..180).contains(&city.centre.0) && (0..180).contains(&city.centre.1),
                "**and its centre is on the overmap**: {:?}",
                city.centre
            );
        }
    }
    assert!(
        counts.keys().all(|count| (9..=10).contains(count)),
        "**the formula asks for nine or ten**: {counts:?}"
    );
    assert!(
        counts.values().sum::<u32>() == 200,
        "every seed answered: {counts:?}"
    );
    assert!(
        counts.len() > 1,
        "**and the seed decides**, so both answers appear: {counts:?}"
    );
}

/// **A city centre is an intersection, and the same seed puts it in the same place.** Reference: `overmap.cpp:6135-6139`: the tile the city centre lands on is set to
/// `oter_road_nesw` - "every city starts with an intersection" - and only a tile that is still the default terrain may host one.
#[test]
fn a_city_centre_is_an_intersection_and_replays() {
    let place = |seed: u32| {
        let mut world = World::new();
        cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
        let placed = cdda_sim::city_placement::place_cities(
            &mut world,
            (0, 0),
            the_default_options(),
            0,
            0.0,
        );
        let roads: Vec<_> = placed
            .iter()
            .map(|city| {
                (
                    city.centre,
                    cdda_sim::overmap::terrain_at(&world, city.centre).map(ToOwned::to_owned),
                )
            })
            .collect();
        (placed, roads)
    };
    // Seed 1 places a full overmap of cities, and the test says so rather than hoping: a seed that placed none would make the assertions below vacuous.
    let (placed, roads) = place(1);
    assert!(!placed.is_empty(), "**this seed places cities**");
    assert!(
        roads
            .iter()
            .all(|(_, terrain)| terrain.as_deref() == Some("road_nesw")),
        "**and every centre is an intersection**: {roads:?}"
    );
    let (again, again_roads) = place(1);
    assert_eq!(
        placed
            .iter()
            .map(|city| (city.centre, city.size))
            .collect::<Vec<_>>(),
        again
            .iter()
            .map(|city| (city.centre, city.size))
            .collect::<Vec<_>>(),
        "**the same seed places the same city**"
    );
    assert_eq!(roads, again_roads, "and sets the same tile");
}

/// **A tile that is already taken cannot host a city centre.** Reference: `overmap.cpp:6133-6134` - the placement is only accepted `if( ter( p ) == default_oter )`, so a
/// second city on a road is refused rather than stacking.
#[test]
fn a_city_centre_is_not_placed_on_a_road() {
    // Find a seed that places one, then tidy the world and ask it to place again with that centre already a road: the tile must be refused.
    let mut placed_centre = None;
    for seed in 1..=200u32 {
        let mut world = World::new();
        cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
        let placed = cdda_sim::city_placement::place_cities(
            &mut world,
            (0, 0),
            the_default_options(),
            0,
            0.0,
        );
        if let Some(city) = placed.first() {
            placed_centre = Some((seed, city.centre));
            break;
        }
    }
    let (seed, centre) = placed_centre.expect("some seed places a city");
    let mut world = World::new();
    cdda_sim::overmap::set_terrain(&mut world, centre, "road_nesw");
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
    let placed =
        cdda_sim::city_placement::place_cities(&mut world, (0, 0), the_default_options(), 0, 0.0);
    assert!(
        placed.iter().all(|city| city.centre != centre),
        "**the road is not built on twice**"
    );
}

/// **A city is never smaller than two**, whatever the size ladder rolls. Reference: `overmap.cpp:6116-6118` - "a city of size 1 is just a crossroad with no buildings at all",
/// so the ladder's tiny branch is clamped up. With a city size of three the tiny branch can roll below two, which is where the clamp is the only thing holding the rule up.
#[test]
fn a_city_is_never_smaller_than_two() {
    let small = cdda_sim::city_placement::CitySettings {
        city_size: 3,
        city_spacing: 4,
        maximum_urbanity: 8,
    };
    let mut seen = 0;
    for seed in 1..=300u32 {
        let mut world = World::new();
        cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
        for city in cdda_sim::city_placement::place_cities(&mut world, (0, 0), small, 0, 0.0) {
            seen += 1;
            assert!(
                city.size >= 2,
                "**the clamp holds where the ladder rolls below two**: {}",
                city.size
            );
        }
    }
    assert!(seen > 0, "the test saw {seen} cities, so it is not vacuous");
}

/// **A hole inside a city becomes city; an area that reaches the edge does not.**
///
/// Reference: `overmap::flood_fill_city_tiles` (`overmap.cpp:4276-4316`): the overmap's city pass ends by flooding every non-city area and marking the ones that cannot reach
/// the map's edge as city too - "they are enclosed, and so should be considered part of the city". A town laid out as a ring has a middle that no street touches; without this
/// rule the middle is not the town, and every building placed there is placed outside it.
#[test]
fn an_enclosed_hole_between_city_tiles_becomes_city_and_the_open_ground_does_not() {
    let mut world = World::new();
    // A five-by-five ring at the overmap's corner plus a hole at its centre, and open ground everywhere else.
    let side = 9;
    let mut ring = Vec::new();
    for step in 0..5 {
        ring.push((0, step));
        ring.push((step, 0));
        ring.push((4, step));
        ring.push((step, 4));
    }
    cdda_sim::cities::set_tiles(&mut world, ring);
    let added = cdda_sim::cities::fill_enclosed_tiles(&mut world, side);
    assert_eq!(added, 9, "**the ring's inside is three by three**");
    assert!(
        cdda_sim::cities::is_in_city(&world, (2, 2)),
        "the middle of the ring is the town's own ground"
    );
    assert!(
        !cdda_sim::cities::is_in_city(&world, (8, 8)),
        "and the corner of the overmap, which can reach the edge, is not"
    );
}

/// **A placed city grows four streets out of its centre**, one in each direction, however the dice chose to start.
///
/// Reference: `overmap.cpp:6146-6155` - a random start direction, then `build_city_street` and a right turn, repeated until the direction comes back to the start: four streets, and
/// the town is a cross. The test asks the question a town asks: **is there road in all four directions from the middle**? A city that grew one street, or three, or whose streets
/// all ran the same way, would fail it - and the loop's `!= start_dir` is the only thing that makes it four rather than one.
#[test]
fn a_placed_city_grows_four_streets_from_its_centre() {
    let mut world = World::new();
    // Field everywhere the town will reach, so the streets have ground to cross.
    for x in 70..110 {
        for y in 70..110 {
            cdda_sim::overmap::set_terrain(&mut world, (x, y), "field");
        }
    }
    let empty: [cdda_content::overmap_special::OvermapSpecial; 0] = [];
    let city_settings = cdda_content::overmap_special::CitySettings {
        shop_radius: 0,
        shop_sigma: 0,
        park_radius: 0,
        park_sigma: 0,
        houses: Vec::new(),
        shops: Vec::new(),
        parks: Vec::new(),
    };
    let connection = cdda_content::overmap_connection::Connection {
        id: "local_road".to_owned(),
        subtypes: vec![cdda_content::overmap_connection::Subtype {
            terrain: "road".to_owned(),
            locations: vec!["field".to_owned()],
            basic_cost: 5,
            flags: vec![],
        }],
    };
    let locations = [(
        "field".to_owned(),
        cdda_content::overmap_connection::Location {
            id: "field".to_owned(),
            terrains: vec!["field".to_owned()],
        },
    )]
    .into_iter()
    .collect::<std::collections::BTreeMap<_, _>>();
    let centre = (90, 90);
    let mut plan = cdda_sim::street_layout::TownPlan {
        streets: cdda_sim::street_layout::Streets {
            connection: &connection,
            locations: &locations,
        },
        placement: cdda_sim::city_building::Placement {
            specials: &empty,
            locations: &[],
            city: &city_settings,
        },
        town: cdda_sim::city_building::Town { centre, size: 5 },
        placed_unique: std::collections::BTreeSet::new(),
    };
    let laid = cdda_sim::city_placement::grow_city(
        &mut world,
        &mut plan,
        cdda_sim::city_placement::PlacedCity { centre, size: 5 },
        &mut cdda_core_types::rng::Rolls::new(5),
    );
    assert!(laid > 0, "the town wrote terrain");
    for (dx, dy, name) in [
        (0, -1, "north"),
        (1, 0, "east"),
        (0, 1, "south"),
        (-1, 0, "west"),
    ] {
        let at = (centre.0 + dx, centre.1 + dy);
        assert!(
            cdda_sim::overmap::terrain_at(&world, at).is_some_and(|id| id.starts_with("road")),
            "**there is road to the {name} of the centre**"
        );
    }
}
