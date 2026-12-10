//! **The float-weighted pick, which is how a body decides which part a blow lands on.**
//!
//! Reference: `weighted_list<double, T>::pick_ent` (`weighted_list.h:284-295`). The ticket is a **fraction of `UINT_MAX` scaled by the total**, not a walk that subtracts - and the two differ at the ends: a ticket of `UINT_MAX`
//! reaches the total exactly, so the **last** entry that carries weight wins, while the integer list's `( randi % total ) + 1` walk cannot reach past the last accumulation.

#![allow(clippy::expect_used, clippy::panic)]

/// Picks an index from a list of weights by a raw ticket, the way the reference's `weighted_float_list` does.
///
/// The walk accumulates from the first entry and answers the first whose running total **reaches** the ticket, so a zero-weight entry in front of a weighted one is never chosen.
#[must_use]
pub fn weighted_float_pick(weights: &[f64], bits: u32) -> Option<usize> {
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let picked = f64::from(bits) / f64::from(u32::MAX) * total;
    let mut accumulated = 0.0;
    for (index, weight) in weights.iter().enumerate() {
        accumulated += weight;
        if accumulated >= picked {
            return Some(index);
        }
    }
    // **The reference answers the last index here**, because `picked` can equal the total and the loop falls through.
    weights.len().checked_sub(1)
}
