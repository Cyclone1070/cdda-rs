//! What a monster is when it is not real.
//!
//! Reference: `mtype::HALLUCINATION` (`monstergenerator.cpp` and `monster.cpp`), the flag a hallucinated monster carries, and
//! `game::remove_nonlocal_monsters` / the hallucination culling that follows a good look at one. The port keeps the flag as a **component** so "is this real"
//! is a query rather than a special case in whatever reads the monster next.

use bevy_ecs::prelude::*;

/// **The mark is [`crate::creature::Hallucination`]'s**, re-exported here because this module is where a hallucinated monster is made.
pub use crate::creature::Hallucination;

/// **The lease is [`crate::summoned::Summoned`]'s**, and this module has no second copy of it.
///
/// There were two components for one deadline and two expiries that disagreed about what expiry does - one killed the creature through `creature::hurt` and the other despawned
/// it. The reference kills: `decrement_summon_timer` calls `die( &get_map(), nullptr )` (`creature.cpp:2249-2274`). This module's `summon_until` and `expire_summonings` are kept
/// only as the names its callers already use, and both go through the one rule.
pub use crate::summoned::Summoned;

/// Notes that a monster was summoned until a given turn.
pub fn summon_until(world: &mut World, creature: Entity, until: i64) {
    let now = crate::calendar::of(world).map_or(0, |calendar| calendar.turn);
    world.entity_mut(creature).insert(Summoned {
        ends_on: until.max(now),
    });
}

/// Removes every summon whose time has come at `now`, answering how many went.
///
/// A caller that supplies `now` is asking the question about a moment that is not the clock's, so the deadline is compared here and the killing is still done by
/// [`crate::summoned::expire`]'s rule through the same `hurt`.
pub fn expire_summonings(world: &mut World, now: i64) -> usize {
    let gone: Vec<Entity> = {
        let mut query = world.query::<(Entity, &Summoned)>();
        query
            .iter(world)
            .filter(|(_, summoned)| summoned.ends_on <= now)
            .map(|(entity, _)| entity)
            .collect()
    };
    for entity in &gone {
        let health = crate::creature::health_of(world, *entity).unwrap_or(0);
        #[allow(clippy::cast_precision_loss)]
        crate::creature::hurt(world, *entity, health.max(0) as f32 + 1.0);
        // **The lease is served**: a corpse that still carried a deadline would be killed again by the next call and counted twice, which is a bug this test caught.
        world.entity_mut(*entity).remove::<Summoned>();
    }
    gone.len()
}

/// Whether a creature is a hallucination.
#[must_use]
pub fn is_hallucination(world: &World, creature: Entity) -> bool {
    world.get::<Hallucination>(creature).is_some()
}

/// Every hallucination in the store, which a test or a dump reads.
#[must_use]
pub fn hallucinations(world: &World) -> Vec<Entity> {
    let Some(mut query) = world.try_query::<(Entity, &Hallucination)>() else {
        return Vec::new();
    };
    query.iter(world).map(|(entity, _)| entity).collect()
}
