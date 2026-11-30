//! **Making a world**: the town half of the overmap's generation, driven in the reference's order.
//!
//! Reference: `overmap::generate` (`overmap.cpp:6013-6162`). The port has each pass of the town half and, until now, nothing that ran them together - so a world had cities or streets
//! but never both. The tests here ask what a generated world is: cities exist, each one has four streets, and the ground between its streets is the town's.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use bevy_ecs::prelude::World;

/// The road towns are made of, and where it may cross.
fn a_road() -> cdda_content::overmap_connection::Connection {
    cdda_content::overmap_connection::Connection {
        id: "local_road".to_owned(),
        subtypes: vec![cdda_content::overmap_connection::Subtype {
            terrain: "road".to_owned(),
            locations: vec!["field".to_owned()],
            basic_cost: 5,
            flags: vec![],
        }],
    }
}

fn the_places() -> std::collections::BTreeMap<String, cdda_content::overmap_connection::Location> {
    [(
        "field".to_owned(),
        cdda_content::overmap_connection::Location {
            id: "field".to_owned(),
            terrains: vec!["field".to_owned()],
        },
    )]
    .into_iter()
    .collect()
}

/// **A generated world has towns, and each town has its streets.**
///
/// The number of cities is the coverage formula's (`place_cities`), so the test does not pin it: what it pins is that the run **made** towns, that every one of them answered a
/// centre, and that the streets of one of them reach all four directions from its middle - which is `grow_city`'s rule, reached through the driver.
#[test]
fn a_generated_world_has_towns_with_streets_in_them() {
    let mut world = World::new();
    // **The overmap starts empty**, which is the reference's state before generation: an unset tile reads as the region's default ground (`field`), and a generated tile is one
    // something has written. Filling it with `field` first is not the same world - a city centre may only stand on ground nothing has claimed (`overmap.cpp:6134`), so every
    // candidate would be refused.
    // **The world's own dice place the cities** (`place_cities` takes them from the store, so a seed places the same towns), and the caller's dice grow them.
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(9));
    let specials: [cdda_content::overmap_special::OvermapSpecial; 0] = [];
    let city_settings = cdda_content::overmap_special::CitySettings {
        shop_radius: 0,
        shop_sigma: 0,
        park_radius: 0,
        park_sigma: 0,
        houses: Vec::new(),
        shops: Vec::new(),
        parks: Vec::new(),
    };
    let connection = a_road();
    let places = the_places();
    let generated = cdda_sim::overmap_generation::generate_towns(
        &mut world,
        &cdda_sim::overmap_generation::WorldData {
            specials: &specials,
            special_locations: &[],
            connection: &connection,
            road_locations: &places,
            city: &city_settings,
            forest: &cdda_core_types::overmap::ForestSettings {
                threshold: 0.2,
                threshold_thick: 0.25,
            },
            seed: 9,
            default_ground: "field",
        },
        cdda_sim::city_placement::CitySettings {
            city_size: 8,
            city_spacing: 4,
            maximum_urbanity: 8,
        },
        0,
        0.0,
        &mut cdda_core_types::rng::Rolls::new(9),
    );
    assert!(
        !generated.cities.is_empty(),
        "**the run placed towns**: {} of them",
        generated.cities.len()
    );
    assert!(generated.tiles > 0, "and wrote terrain for them");
    let city = generated.cities.first().copied().expect("a city");
    let mut streets = 0;
    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        let at = (city.centre.0 + dx, city.centre.1 + dy);
        if cdda_sim::overmap::terrain_at(&world, at).is_some_and(|id| id.starts_with("road")) {
            streets += 1;
        }
    }
    assert_eq!(
        streets, 4,
        "**the town at {:?} has all four streets of its cross**",
        city.centre
    );
    assert!(
        cdda_sim::cities::is_in_city(&world, city.centre),
        "and its middle is town ground"
    );
}

/// **The same seed builds the same town, square for square.**
///
/// A generated world is the port's dice and its rules and nothing else, so two runs with the same seed must produce the **same terrain on every square** - not merely the same number
/// of cities. This is the test the deleted `content` builder carried and `sim` did not, and it is stronger here because it compares the whole generated overmap rather than a
/// report: a rule that drew in a different order would move a single square and fail.
#[test]
fn the_same_seed_builds_the_same_town() {
    let first = generate_once(9);
    let second = generate_once(9);
    assert!(
        first.1 > 0,
        "**the run made a town to compare**: {} squares",
        first.1
    );
    // **A compact comparison**: asserting the whole map equal prints two towns into the failure output, which is unreadable exactly when the test matters.
    let difference = first
        .0
        .iter()
        .zip(second.0.iter())
        .position(|(left, right)| left != right);
    assert!(
        difference.is_none() && first.0.len() == second.0.len(),
        "the same seed builds the same squares in the same order; they first differ at {:?} with {} against {} squares",
        difference,
        first.0.len(),
        second.0.len()
    );
    // And a different seed is allowed to differ - if every seed built the same world, the comparison above would prove nothing about the dice.
    let other = generate_once(10);
    assert!(
        first.0 != other.0,
        "a different seed builds a different world, or the seed is not being used"
    );
}

/// Generates one world from a seed, answering its terrain in a settled order and how many squares the town passes wrote.
/// A generated world: its terrain in a settled order, and how many squares the town passes wrote.
type GeneratedWorld = (Vec<((i32, i32), String)>, usize);

fn generate_once(seed: u32) -> GeneratedWorld {
    let mut world = World::new();
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(seed));
    let specials: [cdda_content::overmap_special::OvermapSpecial; 0] = [];
    let city_settings = cdda_content::overmap_special::CitySettings {
        shop_radius: 0,
        shop_sigma: 0,
        park_radius: 0,
        park_sigma: 0,
        houses: Vec::new(),
        shops: Vec::new(),
        parks: Vec::new(),
    };
    let connection = a_road();
    let places = the_places();
    let generated = cdda_sim::overmap_generation::generate_towns(
        &mut world,
        &cdda_sim::overmap_generation::WorldData {
            specials: &specials,
            special_locations: &[],
            connection: &connection,
            road_locations: &places,
            city: &city_settings,
            forest: &cdda_core_types::overmap::ForestSettings {
                threshold: 0.2,
                threshold_thick: 0.25,
            },
            seed,
            default_ground: "field",
        },
        cdda_sim::city_placement::CitySettings {
            city_size: 8,
            city_spacing: 4,
            maximum_urbanity: 8,
        },
        0,
        0.0,
        &mut cdda_core_types::rng::Rolls::new(seed),
    );
    (cdda_sim::overmap::tiles(&world), generated.tiles)
}
