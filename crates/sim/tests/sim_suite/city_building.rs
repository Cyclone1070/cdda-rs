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
