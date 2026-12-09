//! The effects a creature is wearing, on the creature.
//!
//! Reference: `Creature::effects` (`src/creature.h`), a map from effect type to `effect`, with `add_effect`
//! (`creature.cpp:1731-1856`) putting things in it and `remove_effect` taking them out. [`crate::effects`] already knew
//! what repeated application does to an effect's numbers; what was missing was somewhere to keep the result, which is
//! this: one component on the creature, no table beside it.

use bevy_ecs::prelude::*;

use crate::effects::ActiveEffect;

/// Every effect a creature is wearing.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct AppliedEffects(pub Vec<ActiveEffect>);

/// Every effect a creature is wearing.
#[must_use]
pub fn worn(world: &World, creature: Entity) -> Vec<ActiveEffect> {
    world
        .get::<AppliedEffects>(creature)
        .map_or_else(Vec::new, |worn| worn.0.clone())
}

/// Puts an effect on a creature.
///
/// Reference: `Creature::add_effect` - an effect the creature does not have is added, and one it does have has its
/// numbers changed instead, which is what [`ActiveEffect::new`] already decides.
pub fn add(world: &mut World, creature: Entity, effect: ActiveEffect) {
    let Some(mut worn) = world.get_mut::<AppliedEffects>(creature) else {
        world
            .entity_mut(creature)
            .insert(AppliedEffects(vec![effect]));
        return;
    };
    if let Some(existing) = worn.0.iter_mut().find(|worn| worn.id == effect.id) {
        *existing = effect;
    } else {
        worn.0.push(effect);
    }
}

/// Takes an effect off a creature, answering whether it had one.
///
/// Reference: `Creature::remove_effect( efftype_id )` (`creature.cpp:1985-2010`), which removes every effect of that type
/// and touches nothing else.
pub fn remove(world: &mut World, creature: Entity, id: &str) -> bool {
    let Some(mut worn) = world.get_mut::<AppliedEffects>(creature) else {
        return false;
    };
    let before = worn.0.len();
    worn.0.retain(|worn| worn.id != id);
    worn.0.len() != before
}

/// Whether a creature is wearing an effect.
#[must_use]
pub fn has(world: &World, creature: Entity, id: &str) -> bool {
    world
        .get::<AppliedEffects>(creature)
        .is_some_and(|worn| worn.0.iter().any(|worn| worn.id == id))
}

/// Whether a creature is wearing an effect whose **type** carries a flag.
///
/// Reference: the anchored-teleport guard asks for `has_effect_with_flag( json_flag_DIMENSIONAL_ANCHOR )` and
/// `has_effect_with_flag( json_flag_TELEPORT_LOCK )` (`teleport.cpp:191-201`), which is a question about the effect's type rather than the worn copy: a worn effect carries an id
/// and its numbers, and the flags are what the data said about that id.
#[must_use]
pub fn has_flag(world: &World, creature: Entity, flag: &str) -> bool {
    world.get::<AppliedEffects>(creature).is_some_and(|worn| {
        worn.0.iter().any(|worn| {
            crate::effect_registry::kind_named(world, &worn.id)
                .is_some_and(|kind| kind.flags.iter().any(|own| own == flag))
        })
    })
}

/// How strong an effect is on a creature, or nothing when it is not wearing it.
#[must_use]
pub fn intensity_of(world: &World, creature: Entity, id: &str) -> Option<i32> {
    world
        .get::<AppliedEffects>(creature)
        .and_then(|worn| worn.0.iter().find(|worn| worn.id == id))
        .map(|worn| worn.intensity)
}

/// Spends one turn of every effect on a creature, and takes off the ones that have run out.
///
/// Reference: `Creature::process_effects`, which decrements each effect's duration and removes the expired ones; a
/// permanent effect is one with no duration to spend. Answers how many effects came off, which is what makes the rule
/// testable without reading the component back.
pub fn spend_a_turn(world: &mut World, creature: Entity) -> usize {
    // **What the worn effects take off others**, gathered before anything is spent (`creature.cpp:2096-2100`): the reference pushes each worn
    // effect's `removes_effects` onto a removal list and applies it after the whole pass, so an effect that removes another does it in the turn it is
    // worn. The list is read off the registry first, because the effects themselves must be borrowed mutably to be spent.
    let worn_ids: Vec<String> = world
        .get::<AppliedEffects>(creature)
        .map(|worn| worn.0.iter().map(|effect| effect.id.clone()).collect())
        .unwrap_or_default();
    let removals: Vec<String> = worn_ids
        .iter()
        .flat_map(|id| {
            crate::effect_registry::kind_named(world, id)
                .map(|kind| kind.removes_effects.clone())
                .unwrap_or_default()
        })
        .collect();
    let Some(mut worn) = world.get_mut::<AppliedEffects>(creature) else {
        return 0;
    };
    let before = worn.0.len();
    for effect in &mut worn.0 {
        if !effect.permanent {
            effect.duration -= 1;
        }
    }
    worn.0
        .retain(|effect| effect.permanent || effect.duration > 0);
    if !removals.is_empty() {
        worn.0.retain(|effect| !removals.contains(&effect.id));
    }
    before - worn.0.len()
}

/// **Whether a creature shrugs an effect off**, by wearing one that resists it or by having a trait that does.
///
/// Reference: `Creature::resists_effect` (`creature.cpp:2132-2144`) walks the effect type's `resist_effects` asking `has_effect`, then its `resist_traits` asking
/// `has_trait`. Both lists are the data's (`effect.cpp:1550-1554`), and both questions are over components the creature already carries - so this is a read, not a
/// new store.
#[must_use]
pub fn resists_effect(world: &World, creature: Entity, id: &str) -> bool {
    let Some(kind) = crate::effect_registry::kind_named(world, id) else {
        return false;
    };
    let by_effect = kind
        .resist_effects
        .iter()
        .any(|other| has(world, creature, other));
    by_effect
        || kind
            .resist_traits
            .iter()
            .any(|trait_id| crate::mutations::has(world, creature, trait_id))
}

/// **Whether the effects a creature is wearing kill it this turn.** Reference: `Creature::process_effects` asks each worn effect's
/// `kill_roll( resists_effect( e ) )` (`creature.cpp:2110-2112`), and an effect that answers true kills the creature outright (`die( &here )`).
///
/// The die comes from the store's own roll source rather than from a thread-local: the reference's `x_in_y` reads `rng` and the port keeps the same generator on an
/// entity, so a test that installs a seed can say what the answer is. Answers whether the creature died.
pub fn roll_kills(world: &mut World, creature: Entity) -> bool {
    let Some(rolls) = crate::singletons::take_rolls(world) else {
        return false;
    };
    let mut rolls = rolls;
    let worn = self::worn(world, creature);
    let mut died = false;
    for effect in &worn {
        let Some(kind) = crate::effect_registry::kind_named(world, &effect.id) else {
            continue;
        };
        let reduced = resists_effect(world, creature, &effect.id);
        if crate::effects::kill_roll(&kind, u8::from(reduced), effect.intensity, &mut rolls) {
            died = true;
            break;
        }
    }
    crate::singletons::put_rolls(world, rolls);
    if died {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a creature's hit points are a small count, and the blow is its own size"
        )]
        let wound = crate::creature::health_of(world, creature).map_or(1.0, |hp| hp as f32);
        crate::creature::hurt(world, creature, wound.max(1.0));
    }
    died
}
