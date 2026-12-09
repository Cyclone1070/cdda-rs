//! **What a block leaves of a blow.**
//!
//! Reference: `Character::block_hit`'s damage loop (`melee.cpp:2106-2140`). The score becomes a multiplier on a logistic curve, the stance's flat bonus is spent before
//! it, elemental damage through an item is divided by five, and `no_resist` damage ignores all of it. The rules are pure arithmetic over a damage list, so they are
//! tested without a world and the store that calls them comes next.

use cdda_content::damage_types::DamageType;

/// What one damage type survived, and what the block stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct Blocked {
    /// The damage that reached the body, per type, in the order it was dealt.
    pub surviving: Vec<(String, f64)>,
    /// How much the block stopped in total.
    pub stopped: f64,
    /// The share of the total that got through, which the reference computes as `( total - blocked ) / total` and describes to the player.
    pub through: f64,
}

/// **The fraction of physical damage a block of this score lets through.**
///
/// Reference: `const float physical_block_multiplier = logarithmic_range( 0, 40, block_score );` (`melee.cpp:2109`). The curve is the ported `logarithmic_range`, and the
/// reference's own comment states the feel: a beginner around 10 blocks about 15%, a proficient character at 20 about 45%, an expert in the high twenties about 80%.
#[must_use]
pub fn physical_multiplier(score: i32) -> f64 {
    crate::melee::logarithmic_range(0, 40, score)
}

/// **Applies a block to a blow.**
///
/// `score` is [`crate::martial_arts::block_score_of`]'s answer, `flat` the stance's block bonus (`mabuff_block_bonus`), `item_blocking` whether the block is made with an
/// item (a weapon or a worn shield) rather than a limb, and `conductive` whether that item conducts - which is what decides if a shock is blocked.
///
/// The order is the reference's and it matters: **the flat bonus is spent before the multiplier**, so ten points of stance against ten points of blunt leaves nothing
/// to multiply, and **the multiplier only touches `physical && melee_only`** damage - a bullet is physical and passes at full value.
#[must_use]
pub fn damage_blocked(
    score: i32,
    flat: f64,
    item_blocking: bool,
    conductive: bool,
    damage: &[(String, f64)],
    kinds: &[DamageType],
) -> Blocked {
    let multiplier = physical_multiplier(score);
    let mut flat_left = flat;
    let mut surviving = Vec::with_capacity(damage.len());
    let mut total = 0.0;
    let mut stopped = 0.0;
    for (kind, amount) in damage {
        total += amount;
        let Some(kind_of) = kinds.iter().find(|type_of| &type_of.id == kind) else {
            // **A type the port has no data for is not blocked**: guessing its flags would be inventing a rule the data did not state.
            surviving.push((kind.clone(), *amount));
            continue;
        };
        let left = if kind_of.physical && kind_of.melee_only {
            let eaten = flat_left.min(*amount);
            flat_left -= eaten;
            stopped += eaten;
            let after_flat = amount - eaten;
            let kept = after_flat * multiplier;
            stopped += after_flat - kept;
            kept
        } else if !kind_of.physical && !kind_of.no_resist {
            // Reference: a shock is blocked only by an item that does not conduct; every other elemental unit is divided by five **only when the block is an item's**.
            let can_block = if kind == "electric" {
                !conductive
            } else {
                true
            };
            if item_blocking && can_block {
                let kept = amount / 5.0;
                stopped += amount - kept;
                kept
            } else {
                *amount
            }
        } else {
            *amount
        };
        surviving.push((kind.clone(), left));
    }
    let through = if total > f64::EPSILON {
        (total - stopped) / total
    } else {
        0.0
    };
    Blocked {
        surviving,
        stopped,
        through,
    }
}
