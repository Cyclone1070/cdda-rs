//! **Spending charges**, which is what a tool is for.
//!
//! Reference: `Character::consume_charges` (`src/character.cpp:7237-7279`). Four rules, and the third is the one a reader does not expect: charges are refused for a
//! non-tool, a non-food and a non-medication; a comestible is spent down and **destroyed** when it runs out; a tool that requires no ammo (`ammo_required` is
//! `charges_to_use`, `src/item.cpp:11551`) is **destroyed** by its first use; anything else spends charges and lives.

use bevy_ecs::prelude::{Entity, World};

/// What spending did, which is not a bool because "spent a charge" and "the thing is gone" are different answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spent {
    /// It was refused: a negative or zero amount, or a thing that spends nothing (the reference debug-messages and returns false).
    Refused,
    /// The charges came off and the thing is still there.
    Charges,
    /// The thing was destroyed by the spending: a comestible eaten up, or a tool that never needed charges.
    Destroyed,
}

/// Spends `amount` of a thing's charges, by the reference's rule.
///
/// Reference: `Character::consume_charges` (`src/character.cpp:7237-7279`). `amount` is what a caller decided one use costs - the reference passes
/// `it->type->charges_to_use()` - so this function asks only what the thing is, never how expensive the use is.
pub fn consume_charges(world: &mut World, thing: Entity, amount: i32) -> Spent {
    if amount <= 0 {
        return Spent::Refused;
    }
    let Some(item) = world.get::<crate::GroundItem>(thing).cloned() else {
        return Spent::Refused;
    };
    let is_tool = crate::item_registry::is_tool(world, item.kind);
    let is_comestible =
        crate::item_registry::traits_of(world, item.kind).is_some_and(|(_, edible)| edible);
    // The reference refuses a thing that is none of the three, and says so: spending charges on a rock is a caller's bug, not a free no-op.
    if !is_tool && !is_comestible {
        return Spent::Refused;
    }
    if is_comestible {
        let left = item.charges - amount;
        if left <= 0 {
            let _ = world.despawn(thing);
            return Spent::Destroyed;
        }
        if let Some(mut stack) = world.get_mut::<crate::GroundItem>(thing) {
            stack.charges = left;
        }
        return Spent::Charges;
    }
    // **A tool that needs no charges is destroyed by its first use**, which is the reference's own reading of `ammo_required` being zero (`src/character.cpp:7262-7274`).
    if crate::item_registry::charges_to_use(world, item.kind) == 0 {
        let _ = world.despawn(thing);
        return Spent::Destroyed;
    }
    if let Some(mut stack) = world.get_mut::<crate::GroundItem>(thing) {
        stack.charges -= amount;
    }
    Spent::Charges
}

/// **How many uses are left in a thing**, with the reference's sentinel: a thousand for anything that needs no ammo.
///
/// Reference: `item::shots_remaining` (`src/item.cpp:11322-11332`) - `ammo_remaining / ammo_required`, and `1000` when `ammo_required` is zero, which is why a thing that spends
/// nothing can always be "used" and is destroyed instead. `ammo_required` is `charges_to_use` (`src/item.cpp:11551`).
#[must_use]
pub fn uses_remaining(world: &World, thing: Entity) -> i32 {
    let Some(item) = world.get::<crate::GroundItem>(thing) else {
        return 0;
    };
    let required = crate::item_registry::charges_to_use(world, item.kind);
    if required == 0 {
        1000
    } else {
        item.charges / required
    }
}

/// Whether a thing can pay for `qty` uses, by the reference's three branches.
///
/// Reference: `item::ammo_sufficient` (`src/item.cpp:11569-11582`): a thing counted in charges answers from its charges, a **comestible answers yes** whatever `qty` is (it is eaten as
/// a whole), and everything else answers from [`uses_remaining`]. The order matters: a charge-counted food takes the first branch, not the second.
#[must_use]
pub fn has_enough_for(world: &World, thing: Entity, qty: i32) -> bool {
    let Some(item) = world.get::<crate::GroundItem>(thing) else {
        return false;
    };
    let (counted, edible) =
        crate::item_registry::traits_of(world, item.kind).unwrap_or((false, false));
    if counted {
        return item.charges >= qty;
    }
    if edible {
        return true;
    }
    uses_remaining(world, thing) >= qty
}

/// Uses a thing once: refused when the charges are not there, otherwise spent by [`consume_charges`].
///
/// Reference: `Character::invoke_item` asks `ammo_sufficient` before it spends anything, so a tool with a charge short does nothing rather than going negative.
pub fn use_once(world: &mut World, thing: Entity) -> Spent {
    let cost = world.get::<crate::GroundItem>(thing).map_or(0, |item| {
        crate::item_registry::charges_to_use(world, item.kind)
    });
    if !has_enough_for(world, thing, 1) {
        return Spent::Refused;
    }
    consume_charges(world, thing, cost.max(1))
}
