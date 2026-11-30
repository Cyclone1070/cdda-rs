//! **How far a square is from a town**: the three questions the reference asks of a city before a special may stand somewhere.
//!
//! Reference: `city::get_distance_from` (`city.cpp:95-98`), `overmap::get_nearest_city` (`overmap.cpp:4157-4171`), `overmap::approx_distance_to_city` (`:4260-4275`) and
//! `overmap_special::can_belong_to_city` (`:2917-2933`). They are small and they are load-bearing: every standalone special's placement, and every building a town picks, is
//! weighed by one of them.
//!
//! The distance has a subtlety worth stating: a city's distance from a square is **its radius subtracted**, floored at zero - a square inside a town of size five is at zero, not at
//! the distance to its middle. A `CITY_DISTANCE` range is therefore about the **edge** of a town, not its centre.

/// A town as the distance rules need it: where its middle is, and how big it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownCity {
    /// The town's middle, in overmap tiles.
    pub centre: (i32, i32),
    /// The town's radius, in overmap tiles.
    pub size: i32,
}

impl KnownCity {
    /// **How far this town's edge is from a square**, which is `max( trig_dist - size, 0 )`.
    ///
    /// Reference: `city.cpp:97` - `std::max( static_cast<int>( trig_dist( p, tripoint_om_omt{ pos, 0 } ) ) - size, 0 )`. The distance is the **real** one truncated, then the
    /// town's radius taken off: a square inside the town is at zero, and the truncation happens before the subtraction, not after it.
    #[must_use]
    pub fn distance_from(&self, at: (i32, i32)) -> i32 {
        let dx = f64::from(at.0 - self.centre.0);
        let dy = f64::from(at.1 - self.centre.1);
        #[allow(clippy::cast_possible_truncation)]
        let distance = (dx * dx + dy * dy).sqrt() as i32;
        (distance - self.size).max(0)
    }
}

/// **The nearest town to a square**, and how far its edge is.
///
/// Reference: `overmap.cpp:4157-4171` - a walk over every city keeping the closest, starting from a distance of **999** and a null result, so a square further than 999 from every
/// town has **no** nearest town rather than the furthest one. That sentinel is the reference's and the port keeps it.
#[must_use]
pub fn nearest_city(cities: &[KnownCity], at: (i32, i32)) -> Option<(usize, i32)> {
    let mut best: Option<(usize, i32)> = None;
    let mut distance = 999;
    for (index, city) in cities.iter().enumerate() {
        let dist = city.distance_from(at);
        if dist < distance {
            distance = dist;
            best = Some((index, dist));
        }
    }
    best
}

/// **The distance to the closest town, when it is within a limit**, or nothing when no town is that near.
///
/// Reference: `overmap.cpp:4260-4275`. A square inside a town answers **zero immediately**, without looking at the rest; otherwise the walk keeps the smallest distance that is
/// within `max_dist`, and answers nothing when none is. The early zero matters: it is what makes "inside a town" a different answer from "on its edge".
#[must_use]
pub fn approx_distance_to_city(cities: &[KnownCity], at: (i32, i32), max_dist: i32) -> Option<i32> {
    let mut found: Option<i32> = None;
    for city in cities {
        let dist = city.distance_from(at);
        if dist == 0 {
            return Some(0);
        }
        if dist <= max_dist {
            found = Some(found.map_or(dist, |best| best.min(dist)));
        }
    }
    found
}

/// **May this special stand here, as far as the towns are concerned?**
///
/// Reference: `overmap.cpp:2917-2933`, in its own order:
/// 1. a special that does not need a town (`requires_city`, `:2911-2915`) may stand anywhere, so it answers yes **without looking at the towns at all**;
/// 2. with a nearest town, its **size** must be within the special's `city_sizes`;
/// 3. when the special's `CITY_DISTANCE` maximum is beyond the overmap's own side, the reference only cares that the square is **further than the minimum** from any town - it asks
///    for a town within the minimum and refuses if one is there;
/// 4. otherwise it asks for a town within the maximum and requires the distance to be **greater than the minimum**.
#[must_use]
pub fn can_belong_to_city(
    special: &cdda_content::overmap_special::OvermapSpecial,
    cities: &[KnownCity],
    at: (i32, i32),
    overmap_side: i32,
) -> bool {
    // `requires_city()`: a special with no minimum city size and a distance ceiling past the whole overmap asks nothing of the towns.
    let requires_city = special.city_sizes.0 > 0 || special.city_distance.1 < overmap_side.max(0);
    if !requires_city {
        return true;
    }
    // `constraints_.city_size.contains( cit.size )` - the **nearest** town's size, not any town's.
    let Some(size) = nearest_city(cities, at).and_then(|(nearest, _)| cities.get(nearest)) else {
        return false;
    };
    let size = size.size;
    if size < special.city_sizes.0 || size > special.city_sizes.1 {
        return false;
    }
    if special.city_distance.1 > overmap_side {
        // Only that the square is more than the minimum away from any town.
        return approx_distance_to_city(cities, at, special.city_distance.0).is_none();
    }
    approx_distance_to_city(cities, at, special.city_distance.1)
        .is_some_and(|dist| special.city_distance.0 < dist)
}
