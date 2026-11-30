//! **Putting the forests down**: the overmap pass that turns empty ground into forest.
//!
//! Reference: `overmap::place_forests` (`overmap.cpp:5001-5027`). For every square of the overmap it asks three questions in the reference's order:
//!
//! 1. is the square still the **default ground**? A square anything else has claimed - a road, a town's building, a river - is not a forest, and the pass skips it. That is why
//!    the pass runs **before** the cities: a town planted first would leave a clearing where the forest would have been, and one planted after clears the forest that was there.
//! 2. what is the forest noise at that square, plus the world's forest size adjustment?
//! 3. is it above the thick threshold (thick forest) or only above the thin one (forest)?
//!
//! The noise itself is [`cdda_core_types::noise::forest_noise`], which is the reference's own two-layer field with the seed on the third axis.

use bevy_ecs::prelude::World;

use cdda_core_types::overmap::ForestSettings;

/// **Places the forests over an overmap's empty ground**, answering how many squares became forest.
///
/// `default_ground` is the terrain an unclaimed square reads as (the region's `default_oter`); `forest_size_adjust` is the world's own adjustment, which the reference derives from
/// the overmap's position and two options and then clamps (``overmap.cpp:5941-5966``). The port takes it as a value because those options are not ported - a caller that has them
/// passes them, and a caller that does not passes zero, which is the reference's own starting value.
///
/// `seed` is the world's seed: the noise's third axis is `seed % 32768`, which is how the reference separates two worlds with the same coordinates.
pub fn place_forests(
    world: &mut World,
    settings: &ForestSettings,
    forest_size_adjust: f32,
    seed: u32,
    default_ground: &str,
) -> usize {
    let mut planted = 0;
    for x in 0..crate::city_placement::OVERMAP_SIDE {
        for y in 0..crate::city_placement::OVERMAP_SIDE {
            // `if( oter != default_oter_id ) continue;` - and an unset square **is** the default, because the store only holds what something wrote.
            let unclaimed = crate::overmap::terrain_at(world, (x, y))
                .is_none_or(|terrain| terrain == default_ground);
            if !unclaimed {
                continue;
            }
            let noise = cdda_core_types::noise::forest_noise(x, y, seed) + forest_size_adjust;
            if noise > settings.threshold_thick {
                crate::overmap::set_terrain(world, (x, y), "forest_thick");
                planted += 1;
            } else if noise > settings.threshold {
                crate::overmap::set_terrain(world, (x, y), "forest");
                planted += 1;
            }
        }
    }
    planted
}
