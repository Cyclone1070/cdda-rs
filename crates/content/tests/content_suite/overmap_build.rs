//! **The arithmetic a town's buildings are placed by.**
//!
//! The builder that used to live in `overmap_build` is gone (round 460): it built on a plain `Overmap` value while `sim::city_building` built on the one store, and the two had
//! already drifted. What stays here is the one piece both places share - `town_distance` - and its test, because the arithmetic is the part that drifted.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

#[test]
fn the_town_distance_is_the_reference_s_arithmetic() {
    assert_eq!(
        cdda_content::overmap_build::town_distance((1, 1), (0, 0), 1),
        141,
        "**sqrt(2) * 100, truncated once**"
    );
    assert_eq!(
        cdda_content::overmap_build::town_distance((3, 4), (0, 0), 5),
        100,
        "a 3-4-5 triangle at a town of size five is exactly a hundred percent"
    );
    assert_eq!(
        cdda_content::overmap_build::town_distance((0, 0), (0, 0), 0),
        0,
        "and a size of zero is one, not a division by zero"
    );
    assert_eq!(
        cdda_content::overmap_build::town_distance((0, 0), (0, 0), -3),
        0,
        "even a negative size reads as one"
    );
}
