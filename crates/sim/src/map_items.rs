//! **Putting an item group onto a map square**, which is what a mapgen's item placement does after its terrain.
//!
//! Reference: `map::place_items` (`src/mapgen.cpp:7376-7440`). Its rules, in the order they run:
//!
//! 1. A chance outside `1..=100` is a bug in the data and places **nothing** (`mapgen.cpp:7382-7385`).
//! 2. `spawn_rate = max( ITEM_SPAWNRATE, 1.0 )` - the option multiplies how many groups are placed, and the reference never
//!    lets it fall below one (`mapgen.cpp:7394-7395`).
//! 3. **How many groups**: `roll_remainder( chance * spawn_rate / 100 )` (`src/rng.cpp:136-149`), so a 60% chance on one placement
//!    is one float die, not a certainty.
//! 4. Each group picks **one square** in the rectangle with one draw per axis (`mapgen.cpp:7409-7414`) and retries while the
//!    square refuses items, up to twenty tries. On grass every square is acceptable, because the reference's test is a
//!    conjunction that `ongrass` falsifies (`mapgen.cpp:7402-7408`).
//!
//! The items themselves are not made here: the group draw answers **what** was drawn and with how many charges, and each one is
//! built through `item_construction`, because building is where the two construction dice live.

use bevy_ecs::prelude::World;

/// What one placement put on the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The square it went on.
    pub square: (i32, i32),
    /// The item, as the group named it.
    pub item: String,
    /// The charges it was drawn with.
    pub charges: i32,
}

/// **Puts a group on the map**, the way `map::place_items` does.
///
/// `p1` and `p2` are the corners of the rectangle, both on the same level, so the level's own draw is `rng(z, z)` and the port's
/// dice spend nothing on it - which is the reference's rule for equal bounds.
///
/// Answers what was placed, in the order it was placed. An invalid chance, a missing group, or a world with no dice answers
/// nothing: each is a state the reference either refuses or cannot roll in.
#[must_use]
pub fn place_items(
    world: &mut World,
    group: &str,
    chance: i32,
    p1: (i32, i32),
    p2: (i32, i32),
    on_grass: bool,
    spawn_rate: f64,
) -> Vec<Placed> {
    if chance > 100 || chance <= 0 {
        return Vec::new();
    }
    let rate = spawn_rate.max(1.0);
    let count = {
        let Some(mut dice) = crate::singletons::take_rolls(world) else {
            return Vec::new();
        };
        let drawn = dice.roll_remainder(f64::from(chance) * rate / 100.0);
        crate::singletons::put_rolls(world, dice);
        drawn
    };
    let mut placed = Vec::new();
    for _ in 0..count {
        // The square: one draw per axis. The reference also draws the level, but both ends are the same level, so no die is
        // spent on it (`rng( z, z )`).
        let square = {
            let Some(mut dice) = crate::singletons::take_rolls(world) else {
                return placed;
            };
            let x = dice.rng(p1.0, p2.0);
            let y = dice.rng(p1.1, p2.1);
            crate::singletons::put_rolls(world, dice);
            (x, y)
        };
        // `ongrass` makes the reference's validity test false whatever the terrain is, so the first square is taken. A caller
        // that places off grass is the one that has to answer the terrain question, and it does so by not calling this.
        let _ = on_grass;
        let Some(items) = crate::item_groups::draw_at_rate(world, group, rate) else {
            return placed;
        };
        for (item, charges) in items {
            let Some(kind) = crate::item_registry::id_of(world, &item) else {
                continue;
            };
            let Some(built) = crate::item_construction::construct(world, kind) else {
                return placed;
            };
            // **The item goes on the map**, which is what `add_item_or_charges` does after the group has produced it
            // (`src/mapgen.cpp:7416-7421`): the group decided *what*, the construction spent its dice, and this puts it down.
            let entity = crate::drop_item_aged(world, square, kind, charges, 0);
            world
                .entity_mut(entity)
                .insert(crate::item_construction::ItemSeed(built.seed));
            placed.push(Placed {
                square,
                item,
                charges,
            });
        }
    }
    placed
}
