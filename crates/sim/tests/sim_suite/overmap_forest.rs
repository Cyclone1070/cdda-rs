//! **Putting the forests down**: `overmap::place_forests` on the port's store.
//!
//! Reference: `overmap.cpp:5001-5027`. The pass walks every overmap square, skips anything that is no longer the default ground, and writes thin or thick forest by where the noise
//! falls against the region's two thresholds.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use bevy_ecs::prelude::World;

/// The region's thresholds as `regional_map_settings.json` sets them, not as the header defaults them.
fn thresholds() -> cdda_core_types::overmap::ForestSettings {
    cdda_core_types::overmap::ForestSettings {
        threshold: 0.2,
        threshold_thick: 0.25,
    }
}

/// **A seed's noise grows forests on some of the empty ground, and on none of the claimed ground.**
///
/// The counts prove non-vacuity in both directions: a pass that wrote nothing, or one that wrote everywhere, would satisfy "forests exist" or "roads survive" separately but not
/// both. The claimed square is placed **before** the pass, which is the reference's own order (`place_forests` runs before the cities precisely so that a claimed square is skipped).
#[test]
fn forests_grow_on_empty_ground_and_not_on_claimed_ground() {
    let mut world = World::new();
    // A road across the whole overmap's first row: nothing in that row may become forest.
    for x in 0..cdda_sim::city_placement::OVERMAP_SIDE {
        cdda_sim::overmap::set_terrain(&mut world, (x, 0), "road_ew");
    }
    let planted =
        cdda_sim::overmap_forest::place_forests(&mut world, &thresholds(), 0.0, 9, "field");
    assert!(planted > 0, "**the pass planted forests**: {planted}");
    let tiles = cdda_sim::overmap::tiles(&world);
    let total = usize::try_from(
        cdda_sim::city_placement::OVERMAP_SIDE * cdda_sim::city_placement::OVERMAP_SIDE,
    )
    .expect("the overmap has a positive area");
    assert!(planted < total, "and not all of it: {planted} of {total}");
    let thick = tiles
        .iter()
        .filter(|((_, _), terrain)| terrain == "forest_thick")
        .count();
    let thin = tiles
        .iter()
        .filter(|((_, _), terrain)| terrain == "forest")
        .count();
    assert_eq!(
        thick + thin,
        planted,
        "every planted square is one of the two forests"
    );
    assert!(
        thick > 0 && thin > 0,
        "both kinds are grown: {thick} thick, {thin} thin"
    );
    for x in 0..cdda_sim::city_placement::OVERMAP_SIDE {
        assert_eq!(
            cdda_sim::overmap::terrain_at(&world, (x, 0)),
            Some("road_ew"),
            "the road at ({x}, 0) is still a road, not a forest"
        );
    }
}
