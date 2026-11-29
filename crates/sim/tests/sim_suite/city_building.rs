//! **Which building a town puts on a square.**
//!
//! Reference: `overmap::pick_random_building_to_place` (`overmap.cpp:6164-6205`). The rule has three parts - the rolled distances, the bin they choose, and the redraw that skips a
//! unique or wrong-sized special - and each is tested here against a small registry whose bins have one entry, so a roll cannot hide which rule answered.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use cdda_content::overmap_special::{CitySettings, OvermapSpecial, SpecialTerrain};
use std::collections::BTreeSet;

/// A special with an id, a city-size interval and flags.
fn a_special(id: &str, city_sizes: (i32, i32), flags: &[&str]) -> OvermapSpecial {
    OvermapSpecial {
        id: id.to_owned(),
        overmaps: vec![SpecialTerrain {
            locations: Vec::new(),
            offset: (0, 0, 0),
            terrain: format!("{id}_north"),
        }],
        occurrences: (0, 100),
        flags: flags.iter().map(|flag| (*flag).to_owned()).collect(),
        locations: vec!["field".to_owned()],
        city_distance: (-1, 1000),
        city_sizes,
        rotate: true,
        priority: 0,
        connections: Vec::new(),
        subtype: None,
    }
}

/// Settings whose three bins each hold one special, so the pick is the bin's only entry.
fn settings() -> CitySettings {
    CitySettings {
        shop_radius: 30,
        shop_sigma: 0,
        park_radius: 30,
        park_sigma: 0,
        houses: vec![("house_a".to_owned(), 100)],
        shops: vec![("shop_a".to_owned(), 100)],
        parks: vec![("park_a".to_owned(), 100)],
    }
}

fn registry() -> Vec<OvermapSpecial> {
    vec![
        a_special("house_a", (0, 1000), &[]),
        a_special("shop_a", (0, 1000), &[]),
        a_special("park_a", (0, 1000), &[]),
    ]
}

/// **Near the middle a town gets shops, further out parks, and beyond that houses.**
///
/// Reference: `overmap.cpp:6180-6191`: `if( shop_normal > town_dist )` shops; `else if( park_normal > town_dist )` parks; else houses. With no spread the two distances are the
/// radii, so the bins answer in order at 20, then 40 (past both radii... parks still reach), and the rule is the same one the reference writes in three lines.
#[test]
fn the_bin_follows_the_square_s_distance_from_the_middle() {
    let specials = registry();
    let city = settings();
    let none = BTreeSet::new();
    let near = cdda_sim::city_building::pick_building(
        &specials,
        &city,
        20,
        8,
        &none,
        &mut cdda_core_types::rng::Rolls::new(1),
    )
    .expect("a building");
    assert_eq!(
        near.id, "shop_a",
        "**inside the shop radius the town shops**"
    );
    // A park radius wider than the shop radius: at 35 the shops have run out and the parks have not, so the middle bin answers on its own.
    let wider_parks = CitySettings {
        park_radius: 40,
        ..settings()
    };
    let middle = cdda_sim::city_building::pick_building(
        &specials,
        &wider_parks,
        35,
        8,
        &none,
        &mut cdda_core_types::rng::Rolls::new(1),
    )
    .expect("a building");
    assert_eq!(middle.id, "park_a", "between the two radii it is parks");
    let far = cdda_sim::city_building::pick_building(
        &specials,
        &city,
        40,
        8,
        &none,
        &mut cdda_core_types::rng::Rolls::new(1),
    )
    .expect("a building");
    assert_eq!(far.id, "house_a", "past both radii it is houses");
}

/// **A `CITY_UNIQUE` special the town already holds is not drawn again.**
///
/// Reference: `:6196-6197` - `existing_unique` is true for a `CITY_UNIQUE` special in `placed_unique_buildings`, and the loop redraws. A town has one mall, however often the
/// square asks.
#[test]
fn a_city_unique_building_already_placed_is_passed_over() {
    let specials = vec![
        a_special("house_a", (0, 1000), &["CITY_UNIQUE"]),
        a_special("house_b", (0, 1000), &[]),
    ];
    let city = CitySettings {
        houses: vec![("house_a".to_owned(), 100), ("house_b".to_owned(), 100)],
        ..settings()
    };
    let mut taken = BTreeSet::new();
    taken.insert("house_a".to_owned());
    for seed in 1..=20u32 {
        let picked = cdda_sim::city_building::pick_building(
            &specials,
            &city,
            900,
            8,
            &taken,
            &mut cdda_core_types::rng::Rolls::new(seed),
        )
        .expect("a building");
        assert_eq!(
            picked.id, "house_b",
            "**the unique is skipped whatever the roll**; seed {seed}"
        );
    }
}

/// **A special whose `city_size` does not contain this town is not drawn.**
///
/// Reference: `:6203` - `!ret->get_constraints().city_size.contains( town_size )` redraws. A hamlet does not get a mall, and a city does not get a two-house hamlet special.
#[test]
fn a_building_outside_this_town_s_size_is_passed_over() {
    let specials = vec![
        a_special("mall", (10, 100), &[]),
        a_special("house_a", (0, 1000), &[]),
    ];
    let city = CitySettings {
        houses: vec![("mall".to_owned(), 100), ("house_a".to_owned(), 100)],
        ..settings()
    };
    let none = BTreeSet::new();
    for seed in 1..=20u32 {
        let picked = cdda_sim::city_building::pick_building(
            &specials,
            &city,
            900,
            4,
            &none,
            &mut cdda_core_types::rng::Rolls::new(seed),
        )
        .expect("a building");
        assert_eq!(
            picked.id, "house_a",
            "**a size-4 town gets no mall**; seed {seed}"
        );
    }
}

/// **A special may only stand on ground it allows, inside the map, and turned the way it is placed.**
///
/// Reference: `overmap::can_place_special` (`overmap.cpp:7203-7229`): each tile's own `locations` are tested against the terrain standing there, with one tile of margin from the
/// map's edge. The two-tile footprint is what makes the **rotation** visible: a north-facing special occupies its origin and the tile east of it, and the same special facing east
/// occupies the origin and the tile **south** of it, which is `om_direction::rotate`'s `(x, y) -> (-y, x)`.
#[test]
fn a_special_may_only_stand_on_ground_it_allows() {
    use cdda_content::overmap_special::{OvermapLocation, SpecialTerrain};
    use cdda_sim::street_layout::Direction;

    let mut special = a_special("house_two", (0, 1000), &[]);
    special.overmaps = vec![
        SpecialTerrain {
            offset: (0, 0, 0),
            terrain: "house_north".to_owned(),
            locations: vec!["field".to_owned()],
        },
        SpecialTerrain {
            offset: (1, 0, 0),
            terrain: "house_east".to_owned(),
            locations: vec!["field".to_owned()],
        },
    ];
    let locations = vec![OvermapLocation {
        id: "field".to_owned(),
        terrains: vec!["field".to_owned()],
        flags: Vec::new(),
    }];
    let none = BTreeSet::new();

    // All field: placeable.
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::overmap::set_terrain(&mut world, (90, 90), "field");
    cdda_sim::overmap::set_terrain(&mut world, (91, 90), "field");
    assert!(
        cdda_sim::city_building::can_place(
            &world,
            &special,
            &locations,
            (90, 90, 0),
            Direction::North,
            &none
        ),
        "**the ground allows it**"
    );

    // The second tile stands in a forest: refused, because one tile of the footprint is unmet.
    cdda_sim::overmap::set_terrain(&mut world, (91, 90), "forest");
    assert!(
        !cdda_sim::city_building::can_place(
            &world,
            &special,
            &locations,
            (90, 90, 0),
            Direction::North,
            &none
        ),
        "one tile of forest refuses the whole special"
    );

    // **Facing east the second tile is south**, so the field to the east is no longer the tile that matters.
    cdda_sim::overmap::set_terrain(&mut world, (91, 90), "field");
    cdda_sim::overmap::set_terrain(&mut world, (91, 91), "field");
    assert_eq!(
        cdda_sim::city_building::turn_offset((1, 0, 0), Direction::East),
        (0, 1, 0),
        "east turns the footprint's second tile south"
    );
    assert!(
        cdda_sim::city_building::can_place(
            &world,
            &special,
            &locations,
            (90, 90, 0),
            Direction::East,
            &none
        ),
        "the turned footprint stands on its own two tiles"
    );

    // Off the map's edge: refused, because a special that hangs over the edge would be clipped.
    assert!(
        !cdda_sim::city_building::can_place(
            &world,
            &special,
            &locations,
            (0, 90, 0),
            Direction::North,
            &none
        ),
        "the map's edge keeps one tile clear"
    );
}

/// **A special put down writes its tiles, turned, and remembers which squares are its own.**
///
/// Reference: `overmap_special::place` through `overmap::place_special` (`overmap.cpp:7233-7290`): each tile is written at its rotated offset with its terrain turned to face the
/// placement, and every square it took is recorded against the special's id, which is what `overmap_special_at` answers later. The two-tile footprint makes the **turn** visible:
/// facing east, `house_north`'s second tile becomes `house_east` on the square south of the origin.
#[test]
fn a_special_put_down_writes_its_tiles_turned_and_remembers_them() {
    use cdda_content::overmap_special::SpecialTerrain;
    use cdda_sim::street_layout::Direction;

    let mut special = a_special("house_two", (0, 1000), &[]);
    special.overmaps = vec![
        SpecialTerrain {
            offset: (0, 0, 0),
            terrain: "house_north".to_owned(),
            locations: vec!["field".to_owned()],
        },
        SpecialTerrain {
            offset: (1, 0, 0),
            terrain: "house_north".to_owned(),
            locations: vec!["field".to_owned()],
        },
    ];
    let mut world = bevy_ecs::prelude::World::new();
    let used =
        cdda_sim::city_building::place_special(&mut world, &special, (90, 90, 0), Direction::East);
    assert_eq!(
        used,
        vec![(90, 90, 0), (90, 91, 0)],
        "**the footprint turned east runs south**"
    );
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (90, 91)),
        Some("house_east"),
        "and the terrain faces the same way the footprint does"
    );
    assert_eq!(
        cdda_sim::overmap_specials_at::special_at(&world, (90, 91, 0)),
        Some("house_two".to_owned()),
        "the square remembers which special it belongs to"
    );
    assert_eq!(
        cdda_sim::overmap_specials_at::special_at(&world, (91, 90, 0)),
        None,
        "and a square the special does not own claims nothing"
    );
}

/// **A building stands beside the street, facing it, and its squares become town ground.**
///
/// Reference: `overmap::place_building` (`overmap.cpp:6207-6230`): the special is put down at `p + displace( dir )` facing `opposite( dir )`, its squares are added to the city's
/// tiles, and a `CITY_UNIQUE` is remembered so the next square does not draw it again. The distance fed to the picker is `trig_dist * 100 / max( size, 1 )` - a percentage of the
/// town's radius - so a building on the town's edge asks for houses.
#[test]
fn a_building_stands_beside_the_street_facing_it_and_becomes_town_ground() {
    use cdda_content::overmap_special::{OvermapLocation, SpecialTerrain};
    use cdda_sim::street_layout::Direction;

    let special = OvermapSpecial {
        id: "house_a".to_owned(),
        overmaps: vec![SpecialTerrain {
            offset: (0, 0, 0),
            terrain: "house_north".to_owned(),
            locations: vec!["field".to_owned()],
        }],
        occurrences: (0, 100),
        flags: vec!["CITY_UNIQUE".to_owned()],
        locations: vec!["field".to_owned()],
        city_distance: (-1, 1000),
        city_sizes: (0, 1000),
        rotate: true,
        priority: 0,
        connections: Vec::new(),
        subtype: None,
    };
    let locations = vec![OvermapLocation {
        id: "field".to_owned(),
        terrains: vec!["field".to_owned()],
        flags: Vec::new(),
    }];
    // **No shops and no parks**: the square sits one tile from the middle, so at any real radius it would ask for a shop, and this test is about the placement, not the bins.
    let city = CitySettings {
        shop_radius: 0,
        park_radius: 0,
        houses: vec![("house_a".to_owned(), 100)],
        ..settings()
    };
    let mut world = bevy_ecs::prelude::World::new();
    // A field for the building to stand on.
    for x in 88..95 {
        for y in 85..95 {
            cdda_sim::overmap::set_terrain(&mut world, (x, y), "field");
        }
    }
    let mut taken = BTreeSet::new();
    let placed = cdda_sim::city_building::place_building(
        &mut world,
        &cdda_sim::city_building::Placement {
            specials: std::slice::from_ref(&special),
            locations: &locations,
            city: &city,
        },
        cdda_sim::city_building::Town {
            centre: (90, 90),
            size: 4,
        },
        // A street tile; the building goes one step north of it and faces back south.
        (90, 90, 0),
        Direction::North,
        &mut taken,
        &mut cdda_core_types::rng::Rolls::new(3),
    )
    .expect("a building");
    assert_eq!(placed.0, "house_a");
    assert_eq!(
        cdda_sim::overmap::terrain_at(&world, (90, 89)),
        Some("house_south"),
        "**beside the street, facing back at it**"
    );
    assert!(
        cdda_sim::cities::is_in_city(&world, (90, 89)),
        "and the square is town ground now"
    );
    assert!(
        taken.contains("house_a"),
        "a CITY_UNIQUE building is remembered for the rest of the town"
    );
}
