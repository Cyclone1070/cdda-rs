//! **Building an item**, which the reference cannot do without dice.
//!
//! Reference: `item::item( const itype *type, time_point turn, int qty )` (`src/item.cpp:311`). Two draws happen on **every** construction, before any
//! rule that reads the type:
//!
//! 1. `int seed = rng( 0, INT_MAX )` - a default member initialiser on `item::seed` (`src/item.h:3346`, "a random seed for layering and other
//!    options"). It runs before the constructor body, so it is always first and no type can skip it.
//! 2. `select_itype_variant()` (`src/item.cpp:9872-9886`) builds a `weighted_int_list` and calls `pick()`, and `weighted_list::pick()` draws
//!    `rng_bits()` **before** looking at whether the list is empty (`src/weighted_list.h:127-129`). An item with no variants - nearly all of them -
//!    still spends the full 32-bit draw.
//!
//! Measured over the reference's own dump (`corpus/items/measures.json`, 9,912 types): 9,688 types spend exactly two dice, and the rest are the types
//! whose construction nests (a gun's built-in mods, a magazine's ammunition), each nested item paying its own two.
//!
//! **The port has no variant model yet.** No `Kind` carries variants, so the bit draw is made and the chosen variant is `None` - the stream matches the
//! reference exactly for the types that have no variants, and the variant choice is declared in `docs/parity.md` as not ported.

use bevy_ecs::prelude::{Component, World};

use crate::ItemTypeId;

/// What building an item produced beyond its type: the seed it carries and the variant it took, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Construction {
    /// The random seed the reference gives every item (`src/item.h:3346`).
    pub seed: i32,
    /// **Unused for now**: the port has no variant model, so this is always `None` even though the die is spent.
    pub variant: Option<usize>,
}

/// The seed an item was built with, so a later rule that wants one (`get_rand_seed`) does not draw again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemSeed(pub i32);

/// Builds an item of `kind`, spending the two dice every construction spends.
///
/// Answers `None` when the world has no dice for the same reason the rest of the port does: a rule that rolls cannot run without the stream it is
/// rolling on, and inventing a seed would make every item differ from the reference while looking built.
#[must_use]
pub fn construct(world: &mut World, _kind: ItemTypeId) -> Option<Construction> {
    let mut rolls = crate::singletons::take_rolls(world)?;
    let seed = rolls.rng(0, i32::MAX);
    // The variant pick happens **whatever the list holds**, which is the rule (`weighted_list.h:127-129`); the port's items carry no variants, so the
    // bit is spent and the answer is none.
    let _bits = rolls.rng_bits();
    crate::singletons::put_rolls(world, rolls);
    Some(Construction {
        seed,
        variant: None,
    })
}
