//! **Making a world**: the overmap's own generation, as far as the port can honestly do it today.
//!
//! Reference: `overmap::generate` (`overmap.cpp:6013-6162` and the passes it calls). The reference's generation is a sequence of passes over one overmap: place the cities, grow
//! each one into streets and buildings, put the forests down, place the specials that stand on their own, then fill the lakes and roads in. The port has the **town half** of that
//! sequence - city placement (`city_placement::place_cities`), growth (`city_placement::grow_city`) and the enclosed-hole fill (`cities::fill_enclosed_tiles`) - and this module is
//! the driver that runs them in that order.
//!
//! **What is not here, and is named rather than approximated**: the river and lake passes, and the roads **between** towns (`place_roads`). Each is a pass with its own rules and its own oracle; this driver exists so that a world has towns in it and so
//! that each of those can be added as a step rather than as a rewrite.
//!
//! The driver answers what it made, because a generator that answers nothing cannot be checked: [`Generated`] carries the cities and the count of tiles written.

use bevy_ecs::prelude::World;

/// What a generation run made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Generated {
    /// The cities that were placed, in the order they were placed.
    pub cities: Vec<crate::city_placement::PlacedCity>,
    /// How many tiles the town passes wrote - streets, their buildings, and the holes they enclosed.
    pub tiles: usize,
    /// The standalone specials the world holds, with how many times each was placed.
    pub specials: Vec<crate::standalone_specials::SpecialCandidate>,
}

/// The data a town pass draws from, as one value: the specials, where they may stand, the road connection and the region's city settings.
///
/// A generator with these four apart would let a caller hand over a road whose locations are another region's, or specials with no city settings to weigh them by; the reference
/// reads them from one `regional_settings`, and so does this.
pub struct WorldData<'a> {
    /// The overmap's specials, as the loader read them.
    pub specials: &'a [cdda_content::overmap_special::OvermapSpecial],
    /// The locations a special's tiles may stand on.
    pub special_locations: &'a [cdda_content::overmap_special::OvermapLocation],
    /// The connection towns' streets are made of.
    pub connection: &'a cdda_content::overmap_connection::Connection,
    /// The places that connection may cross.
    pub road_locations:
        &'a std::collections::BTreeMap<String, cdda_content::overmap_connection::Location>,
    /// The region's city settings: radii, spreads and the three building bins.
    pub city: &'a cdda_content::overmap_special::CitySettings,
    /// The region's forest thresholds, and the world's forest size adjustment (`overmap.cpp:5941-5966`).
    pub forest: &'a cdda_core_types::overmap::ForestSettings,
    /// The world's seed, which is the forest noise's third axis.
    pub seed: u32,
    /// The terrain an unclaimed square reads as - the region's default ground.
    pub default_ground: &'a str,
}

/// **Generates a world's towns**: place them, grow each one, fill the holes they enclose.
///
/// Reference: the town half of `overmap::generate`. The order is the reference's and is not arbitrary: a city is placed and its centre written (`:6137-6144`), then that city is
/// grown into streets (`:6146-6155`), and the enclosed holes are filled only when every city is down (`:6158`, `flood_fill_city_tiles`), because a hole between two towns is enclosed
/// only once both are there.
pub fn generate_towns(
    world: &mut World,
    data: &WorldData<'_>,
    settings: crate::city_placement::CitySettings,
    urbanity: i32,
    forestosity: f64,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Generated {
    // **The forests come first.** Reference: `overmap::generate` calls `place_forests` (`:3714`) before `place_cities` (`:3723`), so a square a town will claim is still default
    // ground when the forest pass asks, and the town clears what it needs; the other order would grow forest over the town's own streets.
    let _ = crate::overmap_forest::place_forests(
        world,
        data.forest,
        0.0,
        data.seed,
        data.default_ground,
    );
    let cities =
        crate::city_placement::place_cities(world, (0, 0), settings, urbanity, forestosity);
    let mut tiles = 0;
    for city in &cities {
        let mut plan = crate::street_layout::TownPlan {
            streets: crate::street_layout::Streets {
                connection: data.connection,
                locations: data.road_locations,
            },
            placement: crate::city_building::Placement {
                specials: data.specials,
                locations: data.special_locations,
                city: data.city,
            },
            town: crate::city_building::Town {
                centre: city.centre,
                size: city.size,
            },
            placed_unique: std::collections::BTreeSet::new(),
        };
        tiles += crate::city_placement::grow_city(world, &mut plan, *city, rolls);
    }
    tiles += crate::cities::fill_enclosed_tiles(world, crate::city_placement::OVERMAP_SIDE);
    // **The roads between the towns**, which is the pass the comment above names and the port was not running: the cities grew their own streets, and nothing joined one town to the
    // next, so a world's towns stood in a forest with no way between them.
    //
    // Reference: `overmap::place_roads` (`overmap.cpp:5521`) connects each city to the nearest it has not connected yet (`build_connection`, `:6697`). The port joins each pair of
    // neighbouring towns with the **L-shaped line** the reference's own `line_to` produces, which is the same path a first connection takes before anything is in its way.
    for pair in cities.windows(2) {
        let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        let path = between(from.centre, to.centre);
        tiles += crate::street_layout::write_connection(
            world,
            data.connection,
            data.road_locations,
            &path,
        );
    }
    // **The standalone specials come last.** Reference: `overmap::generate` places the cities (`:3723`), the roads between them, and only then the specials (`:3744`) - because a
    // special weighs its distance from the towns and needs them to already be there.
    let known: Vec<crate::nearest_city::KnownCity> = cities
        .iter()
        .map(|city| crate::nearest_city::KnownCity {
            centre: city.centre,
            size: city.size,
        })
        .collect();
    let specials = crate::standalone_specials::place_specials(
        world,
        data.specials,
        data.special_locations,
        &known,
        rolls,
    );
    Generated {
        cities,
        tiles,
        specials,
    }
}

/// **The line a road takes between two towns**: east or west along the first town's row, then north or south along the second's column.
///
/// Reference: `overmap::line_to` (`overmap.cpp`) walks the difference one axis at a time, and a connection between two points that nothing blocks is exactly that - the L the port's
/// own street layout then turns into directional road tiles. The corners are included once each, so the path never has two tiles for one square.
#[must_use]
pub fn between(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let mut path = Vec::new();
    let mut at = from;
    path.push(at);
    while at.0 != to.0 {
        at.0 += (to.0 - at.0).signum();
        path.push(at);
    }
    while at.1 != to.1 {
        at.1 += (to.1 - at.1).signum();
        path.push(at);
    }
    path
}
