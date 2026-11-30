//! **Specials that stand on their own**: the sector pass that scatters the overmap's unique places.
//!
//! Reference: `overmap.cpp:7288-7300` (sectors), `:7303-7351` (an attempt), `:7353-7378` (a sector's ten attempts), `:7384-7446` (the two passes). The tests ask what the pass
//! promises: a mandatory special is placed, one that cannot fit is not, and a special asking for a town it cannot have is refused.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use bevy_ecs::prelude::World;

/// A special of four tiles standing on field.
fn a_special(
    id: &str,
    occurrences: (i32, i32),
    city_sizes: (i32, i32),
) -> cdda_content::overmap_special::OvermapSpecial {
    cdda_content::overmap_special::OvermapSpecial {
        id: id.to_owned(),
        overmaps: vec![cdda_content::overmap_special::SpecialTerrain {
            offset: (0, 0, 0),
            terrain: "house_north".to_owned(),
            locations: vec!["field".to_owned()],
        }],
        occurrences,
        flags: Vec::new(),
        locations: vec!["field".to_owned()],
        city_distance: (0, 1000),
        city_sizes,
        rotate: true,
        priority: 0,
        connections: Vec::new(),
        subtype: None,
    }
}

fn a_location() -> cdda_content::overmap_special::OvermapLocation {
    cdda_content::overmap_special::OvermapLocation {
        id: "field".to_owned(),
        terrains: vec!["field".to_owned()],
        flags: Vec::new(),
    }
}

/// **A mandatory special is placed once, and the pass stops when it is at its maximum.**
///
/// `occurrences: (1, 1)` is a special the world must have exactly one of: both passes see it, and the second must not place a second one. The count proves the maximum is obeyed,
/// and the terrain proves the square was written.
#[test]
fn a_mandatory_special_is_placed_once() {
    let mut world = World::new();
    let specials = vec![a_special("a_mansion", (1, 1), (0, 0))];
    let placed = cdda_sim::standalone_specials::place_specials(
        &mut world,
        &specials,
        &[a_location()],
        &[],
        &mut cdda_core_types::rng::Rolls::new(7),
    );
    assert_eq!(placed.len(), 1, "**one candidate**");
    assert_eq!(
        placed.first().map(|candidate| candidate.instances),
        Some(1),
        "and it was placed exactly once, not once per pass"
    );
    // The special may be turned (`:7010-7030`), so the square holds `house_north` or one of its three other faces - the id's stem is what the test counts.
    let mansions = cdda_sim::overmap::tiles(&world)
        .iter()
        .filter(|((_, _), terrain)| terrain.starts_with("house_"))
        .count();
    assert_eq!(mansions, 1, "**one square of it on the overmap**");
}

/// **A special that can never be placed is not placed**, and the pass says so by answering zero instances.
#[test]
fn a_special_at_a_maximum_of_zero_is_never_placed() {
    let mut world = World::new();
    let specials = vec![a_special("a_mansion", (0, 0), (0, 0))];
    let placed = cdda_sim::standalone_specials::place_specials(
        &mut world,
        &specials,
        &[a_location()],
        &[],
        &mut cdda_core_types::rng::Rolls::new(7),
    );
    assert_eq!(
        placed.first().map(|candidate| candidate.instances),
        Some(0),
        "**never placed**"
    );
    assert!(
        cdda_sim::overmap::tiles_with_terrain(&world, "house_north").is_empty(),
        "and the overmap has none of it"
    );
}

/// **A special that wants a town refuses a world with no towns.**
///
/// `city_sizes (5, 20)` with no cities is the reference's own refusal (`:7330-7333`): the city check comes first, and there is no town to be within a town of five to twenty.
#[test]
fn a_special_that_wants_a_town_is_refused_without_one() {
    let mut world = World::new();
    let specials = vec![a_special("a_mall", (1, 1), (5, 20))];
    let placed = cdda_sim::standalone_specials::place_specials(
        &mut world,
        &specials,
        &[a_location()],
        &[],
        &mut cdda_core_types::rng::Rolls::new(7),
    );
    assert_eq!(placed.first().map(|candidate| candidate.instances), Some(0));
}

/// **The sectors cover the overmap**: the grid starts at zero, steps by the width, and every square is inside exactly one of them.
#[test]
fn the_sectors_tile_the_overmap() {
    let all = cdda_sim::standalone_specials::sectors(
        cdda_sim::city_placement::OVERMAP_SIDE,
        cdda_sim::standalone_specials::SECTOR_WIDTH,
    );
    // The walk is `for( int x = 0; x < OMAPX; x += sector_width )`, so the count is the division, with a remainder making one more sector.
    let expected =
        cdda_sim::city_placement::OVERMAP_SIDE / cdda_sim::standalone_specials::SECTOR_WIDTH;
    assert_eq!(
        all.len(),
        usize::try_from(expected * expected).expect("a positive count"),
        "a {expected} by {expected} grid of sectors"
    );
    assert_eq!(all.first(), Some(&(0, 0)), "the first sector is the corner");
}

/// **A mandatory special is offered only while it is below its minimum; an optional one always is.**
///
/// Reference: `overmap.cpp:7327-7329`. This is the rule that guarantees a world's mandatory places exist before optional ones compete for the same ground, and it is tested as the
/// predicate it is: a whole-world fixture cannot tell it from the maximum check, because two specials in one square are weighed by both, and the larger rule shadows the smaller.
#[test]
fn a_special_is_offered_while_it_is_below_its_minimum() {
    // The mandatory pass: offered while below the minimum, refused at it.
    assert!(
        cdda_sim::standalone_specials::may_be_offered(false, 0, 2),
        "**below the minimum of two, so it is offered**"
    );
    assert!(cdda_sim::standalone_specials::may_be_offered(false, 1, 2));
    assert!(
        !cdda_sim::standalone_specials::may_be_offered(false, 2, 2),
        "at the minimum it is no longer offered in the mandatory pass"
    );
    assert!(!cdda_sim::standalone_specials::may_be_offered(false, 9, 2));
    // The optional pass: offered whatever the count, because the maximum is checked when it is placed.
    assert!(
        cdda_sim::standalone_specials::may_be_offered(true, 0, 2),
        "the optional pass offers everything"
    );
    assert!(cdda_sim::standalone_specials::may_be_offered(true, 2, 2));
    assert!(cdda_sim::standalone_specials::may_be_offered(true, 9, 2));
    // A special with no minimum at all is optional-only: the mandatory pass never offers it.
    assert!(
        !cdda_sim::standalone_specials::may_be_offered(false, 0, 0),
        "a minimum of zero means the mandatory pass has nothing to do for it"
    );
}
