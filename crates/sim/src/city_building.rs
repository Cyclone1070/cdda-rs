//! **Which building a town puts on a square.**
//!
//! Reference: `overmap::pick_random_building_to_place` (`overmap.cpp:6164-6205`). A town's buildings are not drawn evenly: **shops** cluster near the middle, **parks** spread out
//! through the town, and **houses** fill what is left, and the distance that decides which of the three a square gets is not the square's distance but a **rolled** one - the
//! region's `shop_radius` and `park_radius` each pulled by a normal roll, so two towns of the same size do not have the same shape.
//!
//! Three rules, in the reference's order:
//!
//! 1. **How far shops and parks reach this time** (`:6170-6178`): `max( radius, normal_roll( radius, sigma ) )` when the sigma is positive. Taking the maximum is what stops a
//!    low roll from putting shops in the countryside: the radius is a floor, not a centre.
//! 2. **Which bin to draw from** (`:6180-6191`): shops while the rolled shop distance reaches the square, then parks while the rolled park distance does, then houses.
//! 3. **Which special in that bin** (`:6194-6203`): drawn by weight, and **rejected** while it is a unique already placed or its `city_size` does not contain this town's size.
//!    A rejected draw is redrawn, not replaced - the bin's own weights are the answer, and a `CITY_UNIQUE` building that has been used does not become something else.
//!
//! [`pick_building`] is that rule, and it answers `None` only when the bin is empty or every draw keeps being rejected, which is a data problem the reference would spin on.

use cdda_content::overmap_special::{CitySettings, OvermapSpecial};
use cdda_core_types::rng::Rolls;

/// How far from the middle **shops** reach this town: `max( radius, normal_roll( radius, sigma ) )`.
///
/// Reference: `overmap.cpp:6170-6173`. With a sigma of zero or less the radius stands as written - the reference only rolls when the spread is positive, which is the data's way
/// of saying "no spread" rather than "no shops".
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn rolled_radius(radius: i32, sigma: i32, rolls: &mut Rolls) -> i32 {
    if sigma <= 0 {
        return radius;
    }
    let rolled = rolls.normal_roll(f64::from(radius), f64::from(sigma));
    // `static_cast<int>` truncates towards zero; the cast is the reference's own and is why the truncation is allowed here rather than tidied into a round.
    let rolled = rolled as i32;
    radius.max(rolled)
}

/// Draws one special from a weighted bin, in the data's order, or `None` when the bin is empty.
///
/// Reference: `building_bin::pick` (`regional_settings.h:49-52`) with `weighted_int_list::pick`, which rolls a number in the bin's total weight and walks the entries. Entries are
/// **not** sorted first: the data's order is the tie-breaking order, and reordering them would change which special a given roll picks.
#[must_use]
pub fn pick_from_bin<'a>(
    bin: &'a [(String, i32)],
    specials: &'a [OvermapSpecial],
    rolls: &mut Rolls,
) -> Option<&'a OvermapSpecial> {
    let total: i32 = bin.iter().map(|(_, weight)| (*weight).max(0)).sum();
    if total <= 0 {
        return None;
    }
    let mut rolled = rolls.rng(1, total);
    for (id, weight) in bin {
        if *weight <= 0 {
            continue;
        }
        rolled -= weight;
        if rolled <= 0 {
            return specials.iter().find(|special| &special.id == id);
        }
    }
    None
}

/// **Which building a square at this distance from the town's middle gets.**
///
/// Reference: `overmap::pick_random_building_to_place` (`overmap.cpp:6164-6205`). `town_dist` is the square's distance from the town's centre as the caller measures it (the
/// reference passes `trig_dist * 100 / max( size, 1 )`, so it is a percentage of the town's radius), and `town_size` is the town's own size, which a special's `city_size` interval
/// must contain.
///
/// `placed_unique` is the set of `CITY_UNIQUE` specials this town already holds. The reference also asks the **overmap buffer** about `GLOBALLY_UNIQUE` and `OVERMAP_UNIQUE`
/// specials, which is a question about other overmaps; the port has one overmap, so the same set answers both and a caller with more overmaps would pass it.
#[must_use]
pub fn pick_building<'a>(
    specials: &'a [OvermapSpecial],
    city: &'a CitySettings,
    town_dist: i32,
    town_size: i32,
    placed_unique: &std::collections::BTreeSet<String>,
    rolls: &mut Rolls,
) -> Option<&'a OvermapSpecial> {
    let shop_distance = rolled_radius(city.shop_radius, city.shop_sigma, rolls);
    let park_distance = rolled_radius(city.park_radius, city.park_sigma, rolls);
    let bin = if shop_distance > town_dist {
        &city.shops
    } else if park_distance > town_dist {
        &city.parks
    } else {
        &city.houses
    };
    // **A rejected draw is drawn again** (`:6194-6203`): the reference's do/while asks the same bin until it gets a special that is neither taken nor the wrong size for this
    // town. The bound is the port's own: a bin whose every entry is rejected would spin forever in the reference, and an answer of "none" is better than hanging.
    for _ in 0..(bin.len().max(1) * 4) {
        let special = pick_from_bin(bin, specials, rolls)?;
        let taken = placed_unique.contains(&special.id);
        let wrong_size = town_size < special.city_sizes.0 || town_size > special.city_sizes.1;
        if !taken && !wrong_size {
            return Some(special);
        }
    }
    None
}
