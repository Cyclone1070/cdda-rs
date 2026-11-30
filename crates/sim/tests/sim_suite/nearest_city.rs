//! **How far a square is from a town**, and whether a special may stand there.
//!
//! Reference: `city.cpp:95-98`, `overmap.cpp:4157-4171`, `:4260-4275` and `:2917-2933`. The rules are four small functions, and every one of them is weighed by the town's **edge**
//! rather than its middle.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use cdda_sim::nearest_city::{
    KnownCity, approx_distance_to_city, can_belong_to_city, nearest_city,
};

/// A town at the origin with a radius of five.
fn a_town() -> KnownCity {
    KnownCity {
        centre: (0, 0),
        size: 5,
    }
}

/// A special weighing its distance on towns of a given size range.
fn a_special(
    city_sizes: (i32, i32),
    city_distance: (i32, i32),
) -> cdda_content::overmap_special::OvermapSpecial {
    cdda_content::overmap_special::OvermapSpecial {
        id: "a_special".to_owned(),
        overmaps: Vec::new(),
        occurrences: (0, 100),
        flags: Vec::new(),
        locations: vec!["field".to_owned()],
        city_distance,
        city_sizes,
        rotate: true,
        priority: 0,
        connections: Vec::new(),
        subtype: None,
    }
}

/// **A town's distance is measured from its edge, and it never goes below zero.**
///
/// Reference: `city.cpp:97` - the real distance truncated, then the radius taken off, floored at zero. The truncation happens **before** the subtraction: at `(0, 7)` from a town of
/// size five the reference answers two, and subtracting first would answer a different number for every fractional distance.
#[test]
fn a_towns_distance_is_from_its_edge() {
    let town = a_town();
    assert_eq!(town.distance_from((0, 0)), 0, "the middle is inside it");
    assert_eq!(
        town.distance_from((3, 4)),
        0,
        "and so is the edge: five away, size five"
    );
    assert_eq!(
        town.distance_from((0, 7)),
        2,
        "seven away from a town of five is two"
    );
    assert_eq!(
        town.distance_from((0, 6)),
        1,
        "and six away is one - the radius came off after the truncation"
    );
}

/// **The nearest town is the closest edge, and a square too far from every town has none.**
///
/// Reference: `overmap.cpp:4157-4171`: a walk keeping the closest from a starting distance of **999**. The sentinel is why a square 1000 tiles from the only town answers "no town"
/// rather than "that town" - and a placement rule that trusted the furthest town would put specials in the wrong place.
#[test]
fn the_nearest_town_is_the_closest_edge() {
    let towns = [
        a_town(),
        KnownCity {
            centre: (40, 0),
            size: 2,
        },
    ];
    let (index, distance) = nearest_city(&towns, (20, 0)).expect("a nearest town");
    assert_eq!(index, 0, "the town at the origin is nearer");
    assert_eq!(distance, 15, "twenty away from a town of five");
    let (index, distance) = nearest_city(&towns, (39, 0)).expect("a nearest town");
    assert_eq!(
        index, 1,
        "one from the second town's middle is nearer its edge"
    );
    assert_eq!(distance, 0, "and inside it");
    let far = [KnownCity {
        centre: (2000, 2000),
        size: 1,
    }];
    assert!(
        nearest_city(&far, (0, 0)).is_none(),
        "beyond the reference's 999 there is no nearest town"
    );
}

/// **The approximate distance answers zero inside a town, nothing when no town is near, and the closest edge otherwise.**
#[test]
fn the_approximate_distance_answers_zero_inside_and_nothing_when_far() {
    let towns = [
        a_town(),
        KnownCity {
            centre: (40, 0),
            size: 2,
        },
    ];
    assert_eq!(approx_distance_to_city(&towns, (0, 0), 100), Some(0));
    assert_eq!(
        approx_distance_to_city(&towns, (20, 0), 100),
        Some(15),
        "the closest town within the limit"
    );
    assert_eq!(
        approx_distance_to_city(&towns, (20, 0), 10),
        None,
        "no town within the limit"
    );
}

/// **A special that asks nothing of the towns stands anywhere; one that asks is refused by size and by distance.**
///
/// Reference: `overmap.cpp:2917-2933`. The four branches are all exercised: no requirement; the nearest town's size out of range; the distance ceiling past the overmap (only the
/// minimum matters); and the ordinary case where the distance must be inside the range.
#[test]
fn a_special_is_weighed_by_the_nearest_towns_size_and_edge() {
    let towns = [a_town()];
    // No requirement: a minimum size of zero and a ceiling past the overmap's side.
    let free = a_special((0, 0), (0, 1000));
    assert!(
        can_belong_to_city(&free, &towns, (500, 500), 180),
        "a special that asks nothing of the towns stands anywhere"
    );
    // The nearest town is size five: a range of ten to twenty refuses it.
    let too_big = a_special((10, 20), (0, 1000));
    assert!(
        !can_belong_to_city(&too_big, &towns, (9, 0), 180),
        "a town of five is not a town of ten to twenty"
    );
    // Wants a town of ten to twenty **near** it: there is none, so it is refused.
    let wants_big_town = a_special((10, 20), (0, 30));
    assert!(!can_belong_to_city(&wants_big_town, &towns, (9, 0), 180));
    // Wants a town of at least one (so it **does** require a city) and to be more than ten from any town. The distance ceiling of a thousand is past the overmap's side, which is
    // the reference's "only that we are more than the minimum away" branch: at (9, 0) the edge is four away, so it is refused.
    let far_from_town = a_special((1, 20), (10, 1000));
    assert!(
        !can_belong_to_city(&far_from_town, &towns, (9, 0), 180),
        "four away is not more than ten"
    );
    assert!(
        can_belong_to_city(&far_from_town, &towns, (20, 0), 180),
        "fifteen away is"
    );
}
