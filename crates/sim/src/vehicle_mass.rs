//! **What a vehicle weighs.**
//!
//! Reference: `vehicle::calc_mass_center` (`vehicle.cpp:8484-8547`), which sums one mass term for every part and caches it; `vehicle::total_mass` (`vehicle.cpp:3787-3797`)
//! answers the cache. Movement needs the number before it can decide anything: acceleration, braking and collision all read it.
//!
//! A part's term is its **base item's weight** plus the weight of the items it carries, with the part's `cargo_weight_modifier` scaling the carried part. That is the whole
//! rule, and it is the first one in the port that reads what the last rounds built - the parts, the cargo items and their kinds.

use bevy_ecs::prelude::*;

use crate::GroundItem;
use crate::vehicle_cargo::items_in_part;
use crate::vehicles::{Vehicle, part_spec};

/// What one part adds to the vehicle, in grams.
///
/// Reference: the `m_part` term of `calc_mass_center` (`vehicle.cpp:8495-8512`): `base.weight()` plus every carried item's `weight()`, the carried sum scaled by
/// `cargo_weight_modifier` when it is not 100. The port scales with integer arithmetic, so a modifier that does not divide the contents truncates where the reference's
/// floating-point multiply would round - the current data has no such part.
///
/// **Named, not guessed:** the reference also adds the listed tools' weight, a tied-down piece of furniture's mass, and, for a `BOARDABLE` part, its passenger's and
/// monster's weight. The port has none of those inputs yet.
#[must_use]
pub fn part_mass(world: &World, vehicle: Entity, part: usize) -> i64 {
    // **The rider weighs even on a part the data has no spec for**, so its weight is added whether or not the part's own numbers are known.
    let rider = rider_mass(world, vehicle, part);
    let Some(spec) = part_spec(world, vehicle, part) else {
        return rider;
    };
    let base = crate::item_registry::id_in(world, &spec.item)
        .map_or(0, |kind| crate::item_registry::weight_in(world, kind));
    let items: i64 = items_in_part(world, vehicle, part)
        .into_iter()
        .filter_map(|item| world.get::<GroundItem>(item))
        .map(|item| {
            crate::item_registry::weight_in(world, item.kind) * i64::from(item.charges.max(1))
        })
        .sum();
    // The cargo modifier scales the **carried items only**, and the rider is not cargo: `m_part = base + m_part_items * modifier`, then the passenger is added to that
    // (`vehicle.cpp:8495-8520`).
    base + items * spec.cargo_weight_modifier / 100 + rider + fuel_mass(world, vehicle, part)
}

/// What the fuel in a part weighs, in grams.
///
/// Reference: `vehicle::calc_mass_center` (`vehicle.cpp:8484-8547`) adds `vp.part().base.weight()`, and a filled tank's **base item carries the fuel as its contents**, so
/// `item::weight` (`item.cpp:7229-7299`) counts it: a charge-counted type weighs its type's weight **times its charges**. A liquid's charge is one millilitre - gasoline's
/// data is 750 mg and 200 ml, and the reference's car weighs a 60 L tank at 45,000 g more than the empty one (`corpus/vehicle_impact.json`), which is 60,000 charges of 750 mg.
///
/// The per-charge weight is the registry's **milligram** table (`item_registry::bulk_of`), not the gram one, because 750 mg rounds to nothing in grams and a full tank
/// would weigh its empty hull.
fn fuel_mass(world: &World, vehicle: Entity, part: usize) -> i64 {
    let Some(entry) = world
        .get::<Vehicle>(vehicle)
        .and_then(|built| built.parts.get(part))
    else {
        return 0;
    };
    if entry.fuel.is_empty() || entry.charges <= 0 {
        return 0;
    }
    let Some(kind) = crate::item_registry::id_in(world, &entry.fuel) else {
        return 0;
    };
    let (milligrams_per_charge, _volume) = crate::item_registry::bulk_of(world, kind);
    i64::from(entry.charges) * milligrams_per_charge / 1_000
}

/// Where the vehicle's weight sits, in mount coordinates - the reference's `local_center_of_mass`.
///
/// Reference: `vehicle::calc_mass_center` (`vehicle.cpp:8484-8547`) with `use_precalc` false: each part contributes its mass at its mount, the sum is divided by the total, and the
/// answer is **rounded** to a whole mount. A vehicle whose parts weigh nothing answers the origin rather than dividing by zero, which is the reference's own guard.
#[must_use]
pub fn center_of_mass(world: &World, vehicle: Entity) -> (i32, i32) {
    let count = world
        .get::<Vehicle>(vehicle)
        .map_or(0, |built| built.parts.len());
    let mut weighted_x = 0.0;
    let mut weighted_y = 0.0;
    let mut total = 0_i64;
    for part in 0..count {
        let Some(entry) = world
            .get::<Vehicle>(vehicle)
            .and_then(|built| built.parts.get(part))
        else {
            continue;
        };
        let mass = part_mass(world, vehicle, part);
        if mass == 0 {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let mass_f = mass as f64;
        weighted_x += f64::from(entry.x) * mass_f;
        weighted_y += f64::from(entry.y) * mass_f;
        total += mass;
    }
    if total == 0 {
        return (0, 0);
    }
    #[allow(clippy::cast_precision_loss)]
    let total_f = total as f64;
    #[allow(clippy::cast_possible_truncation)]
    let x = (weighted_x / total_f).round() as i32;
    #[allow(clippy::cast_possible_truncation)]
    let y = (weighted_y / total_f).round() as i32;
    (x, y)
}

/// What the whole vehicle weighs, in grams - the reference's `total_mass` cache.
///
/// **Named:** the reference skips a part that is `removed` or a fake part, and its cache can be modified by enchantments. The port has neither removed parts, fake parts nor
/// enchantments on a vehicle yet, so every part counts.
/// **A creature sitting in a part weighs on it.** Reference: `vehicle::calc_mass_center` adds `p->get_weight()` for every part with the boardable feature that has a passenger
/// (`vehicle.cpp:8514-8520`), which is put there by `map::board_vehicle` (`map.cpp:1409-1411`). The port keeps the pair on the creature - a [`crate::vehicles::Riding`] naming its
/// vehicle and seat - and a [`crate::creature::Weight`] on what it weighs, so the rule is one lookup and the store stays the only place the pair lives.
#[must_use]
pub fn rider_mass(world: &World, vehicle: Entity, part: usize) -> i64 {
    world
        .iter_entities()
        .filter(|entity| {
            entity
                .get::<crate::vehicles::Riding>()
                .is_some_and(|riding| riding.vehicle == vehicle && riding.part == part)
        })
        .map(|entity| {
            entity
                .get::<crate::creature::Weight>()
                .map_or(0, |w| w.grams)
        })
        .sum()
}

/// The whole vehicle's weight: every part's own mass, its cargo, and whoever is sitting in it.
///
/// **Named:** the reference skips a part that is `removed` or a fake part, and its cache can be modified by enchantments. The port has neither removed parts, fake parts nor
/// enchantments on a vehicle yet, so every part counts.
#[must_use]
pub fn mass(world: &World, vehicle: Entity) -> i64 {
    let count = world
        .get::<Vehicle>(vehicle)
        .map_or(0, |built| built.parts.len());
    (0..count).map(|part| part_mass(world, vehicle, part)).sum()
}
