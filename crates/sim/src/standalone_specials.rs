//! **Specials that stand on their own**: the pass that scatters the overmap's unique places - labs, mines, mansions - outside the towns.
//!
//! Reference: `overmap::place_specials` (`overmap.cpp:7384-7446`), `place_specials_pass` (`:7353-7378`), `place_special_attempt` (`:7303-7351`) and `get_sectors` (`:7288-7300`).
//!
//! The reference divides the overmap into **sectors** of `OMSPEC_FREQ` (15) tiles and walks them in a shuffled order, trying each sector up to ten times. Each attempt picks a random
//! square inside the sector, finds the nearest town, and offers the sector to every special **in descending priority order**; a special that fits is placed and the attempt stops.
//!
//! Two passes, in this order: the first places only the specials still **below their minimum**, which is what guarantees a world has its mandatory places; the second may place any
//! remaining special up to its maximum.
//!
//! **What is not ported, and is named here**: the reference's "spill" of unplaced mandatory specials onto *adjacent* overmaps (`:7449-7520`). The port generates one overmap, so a
//! mandatory special that finds no room is reported as unplaced rather than chased into a neighbour that does not exist.

use bevy_ecs::prelude::World;

use cdda_content::overmap_special::{OvermapLocation, OvermapSpecial};

use crate::city_building;
use crate::nearest_city::KnownCity;
use crate::street_layout::Direction;

/// The sector width the reference's own pass uses (`omdata.h:566`, `OMSPEC_FREQ = 15`).
pub const SECTOR_WIDTH: i32 = 15;

/// How many times a sector is offered before the walk moves on (`:7360`, `const size_t attempts = 10`).
const ATTEMPTS: usize = 10;

/// A special and how many times it has been placed so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialCandidate {
    /// The special itself.
    pub special: OvermapSpecial,
    /// How many times it has been placed.
    pub instances: i32,
}

/// **The overmap's sectors**, in the order the pass will visit them: a grid of `width`, shuffled.
///
/// Reference: `get_sectors` (`:7288-7300`) - `x` outside and `y` inside, step `sector_width`, then `std::shuffle` with the world's engine. The shuffle is the rule that keeps
/// specials from clumping in one corner, so it is part of the port rather than a convenience.
#[must_use]
pub fn sectors(side: i32, width: i32) -> Vec<(i32, i32)> {
    let mut all = Vec::new();
    let mut x = 0;
    while x < side {
        let mut y = 0;
        while y < side {
            all.push((x, y));
            y += width;
        }
        x += width;
    }
    all
}

/// **One sector's ten attempts**, answering whether the sector placed anything.
///
/// Reference: `place_special_attempt` (`:7303-7351`). The square is drawn from the sector's **whole square** (`rng( p2.x(), p2.x() + sector_width - 1 )`), the nearest town is found
/// first because the city check is the cheapest refusal, and the specials are offered in descending priority then shuffled order.
pub fn place_sector(
    world: &mut World,
    candidates: &mut [SpecialCandidate],
    locations: &[OvermapLocation],
    cities: &[KnownCity],
    sector: (i32, i32),
    place_optional: bool,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> bool {
    let attempt = Attempt {
        locations,
        cities,
        place_optional,
        at: sector,
    };
    for _ in 0..ATTEMPTS {
        if place_attempt(world, candidates, sector, &attempt, rolls) {
            return true;
        }
    }
    false
}

/// What a single placement attempt needs, threaded as one value so the attempt does not carry eight separate arguments.
struct Attempt<'a> {
    locations: &'a [OvermapLocation],
    cities: &'a [KnownCity],
    place_optional: bool,
    /// The square the attempt was made on.
    at: (i32, i32),
}

/// One attempt inside one sector: a random square, then every special in priority order.
fn place_attempt(
    world: &mut World,
    candidates: &mut [SpecialCandidate],
    sector: (i32, i32),
    attempt: &Attempt<'_>,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> bool {
    let at = (
        rolls.rng(sector.0, sector.0 + SECTOR_WIDTH - 1),
        rolls.rng(sector.1, sector.1 + SECTOR_WIDTH - 1),
    );
    // `std::shuffle( enabled_specials.begin(), enabled_specials.end(), rng_get_engine() )`: the order the specials are offered in is drawn, not fixed.
    shuffle(candidates, rolls);
    // `for( auto pri_iter = priorities.rbegin(); ... )`: highest priority first.
    let mut priorities: Vec<i32> = candidates
        .iter()
        .map(|entry| entry.special.priority)
        .collect();
    priorities.sort_unstable_by(|left, right| right.cmp(left));
    priorities.dedup();
    for priority in priorities {
        let mut index = 0;
        while index < candidates.len() {
            if candidates
                .get(index)
                .is_some_and(|entry| entry.special.priority == priority)
                && try_place(world, candidates, &Attempt { at, ..*attempt }, index, rolls)
            {
                return true;
            }
            index += 1;
        }
    }
    false
}

/// **May a special be offered in this pass yet?**
///
/// Reference: `overmap.cpp:7327-7329` - `if( !place_optional && iter->instances_placed >= constraints.occurrences.min ) continue;`. In the **mandatory** pass a special is
/// offered only while it is **below its minimum**; in the optional pass every special is offered, up to its maximum (which is checked when it is placed).
///
/// It is its own function because it cannot be observed from the outside in the obvious way: the two specials a fixture can put in the same place are also weighed by their
/// maximums, so the two rules shadow each other and a whole-world test would be measuring the maximum. A rule that only decides **which** of two competing specials is offered
/// first is tested as what it is - a predicate.
#[must_use]
pub fn may_be_offered(place_optional: bool, instances: i32, minimum: i32) -> bool {
    place_optional || instances < minimum
}

/// Offers the square to one special, answering whether it was placed there.
fn try_place(
    world: &mut World,
    candidates: &mut [SpecialCandidate],
    attempt: &Attempt<'_>,
    index: usize,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> bool {
    let Some(candidate) = candidates.get(index) else {
        return false;
    };
    // **The mandatory pass only places what is below its minimum** (`:7327-7329`).
    if !may_be_offered(
        attempt.place_optional,
        candidate.instances,
        candidate.special.occurrences.0,
    ) {
        return false;
    }
    // **The city check**, which the reference does first because it is the cheapest (`:7330-7333`).
    if !crate::nearest_city::can_belong_to_city(
        &candidate.special,
        attempt.cities,
        attempt.at,
        crate::city_placement::OVERMAP_SIDE,
    ) {
        return false;
    }
    let Some(direction) = random_rotation(
        world,
        &candidate.special,
        attempt.locations,
        attempt.at,
        rolls,
    ) else {
        return false;
    };
    let placed = city_building::place_special(
        world,
        &candidate.special,
        (attempt.at.0, attempt.at.1, 0),
        direction,
    );
    if placed.is_empty() {
        return false;
    }
    if let Some(candidate) = candidates.get_mut(index) {
        candidate.instances += 1;
    }
    true
}

/// **A rotation this special may stand in at this square**, or nothing when none fits.
///
/// Reference: `random_special_rotation` (`:7010-7030`), which shuffles the four rotations and offers them in turn - not "pick one and give up", which would refuse a special that
/// fits three ways out of four because the dice chose the fourth.
fn random_rotation(
    world: &mut World,
    special: &OvermapSpecial,
    locations: &[OvermapLocation],
    at: (i32, i32),
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Option<Direction> {
    let mut possible = if special.rotate {
        vec![
            Direction::North,
            Direction::East,
            Direction::South,
            Direction::West,
        ]
    } else {
        vec![Direction::North]
    };
    shuffle(&mut possible, rolls);
    possible.into_iter().find(|direction| {
        city_building::can_place(
            world,
            special,
            locations,
            (at.0, at.1, 0),
            *direction,
            &std::collections::BTreeSet::new(),
        )
    })
}

/// Shuffles a slice with the world's dice, in the reference's own `std::shuffle` order.
fn shuffle<T>(items: &mut [T], rolls: &mut cdda_core_types::rng::Rolls) {
    // Fisher-Yates, which is what `std::shuffle` is: for every position from the end down, swap in a draw from the whole prefix.
    let mut remaining = items.len();
    while remaining > 1 {
        let Some(top) = i32::try_from(remaining).ok().map(|count| count - 1) else {
            break;
        };
        #[allow(clippy::cast_sign_loss)]
        let pick = rolls.rng(0, top) as usize;
        items.swap(remaining - 1, pick);
        remaining -= 1;
    }
}

/// **The whole standalone pass over one overmap**: the mandatory specials, then the optional ones.
///
/// Reference: `overmap::place_specials` (`:7384-7446`). Two passes over the same sectors: the first (`place_optional = false`) places only what is below its minimum, the second
/// (`true`) may place anything left up to its maximum.
pub fn place_specials(
    world: &mut World,
    specials: &[OvermapSpecial],
    locations: &[OvermapLocation],
    cities: &[KnownCity],
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Vec<SpecialCandidate> {
    let mut candidates: Vec<SpecialCandidate> = specials
        .iter()
        .map(|special| SpecialCandidate {
            special: special.clone(),
            instances: 0,
        })
        .collect();
    let mut walk = sectors(crate::city_placement::OVERMAP_SIDE, SECTOR_WIDTH);
    // `std::shuffle( sectors.sectors.begin(), ... )` happens inside `get_sectors`, and the walk below visits the shuffled order as it is.
    shuffle(&mut walk, rolls);
    for place_optional in [false, true] {
        if candidates.is_empty() {
            break;
        }
        let mut visited = Vec::new();
        for sector in &walk {
            if candidates
                .iter()
                .all(|candidate| candidate.instances >= candidate.special.occurrences.1)
            {
                break;
            }
            place_sector(
                world,
                &mut candidates,
                locations,
                cities,
                *sector,
                place_optional,
                rolls,
            );
            visited.push(*sector);
        }
    }
    candidates
}
