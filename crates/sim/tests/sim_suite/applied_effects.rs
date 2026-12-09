//! The effects a creature is wearing, on the creature.
//!
//! Reference: `Creature::effects` with `add_effect` and `remove_effect` (`creature.cpp:1731-1856`, `:1985-2010`). Before
//! this, `effects.rs` knew what repeated application does to an effect's numbers and there was nowhere to keep the
//! answer - the rule existed and nothing wore it.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;
use cdda_sim::applied_effects::{self, AppliedEffects};
use cdda_sim::effects::ActiveEffect;

fn an_effect(id: &str, duration: i64) -> ActiveEffect {
    ActiveEffect {
        id: id.to_owned(),
        intensity: 1,
        duration,
        permanent: false,
    }
}

#[test]
fn an_effect_of_the_same_kind_replaces_rather_than_piles_up() {
    let mut world = World::new();
    let creature = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));

    applied_effects::add(&mut world, creature, an_effect("effect_vomit", 6));
    applied_effects::add(&mut world, creature, an_effect("effect_vomit", 9));

    let worn = world
        .get::<AppliedEffects>(creature)
        .expect("the creature wears it");
    assert_eq!(worn.0.len(), 1, "one effect of a kind, not two");
    assert_eq!(worn.0[0].duration, 9, "the newer one is what is worn");
    assert!(applied_effects::has(&world, creature, "effect_vomit"));
    assert!(!applied_effects::has(&world, creature, "effect_bleed"));
}

#[test]
fn a_turn_takes_a_turn_off_every_effect_and_removes_the_ones_that_run_out() {
    let mut world = World::new();
    let creature = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    applied_effects::add(&mut world, creature, an_effect("effect_vomit", 2));
    applied_effects::add(&mut world, creature, an_effect("effect_bleed", 1));
    let mut forever = an_effect("effect_permanent_thing", 5);
    forever.permanent = true;
    applied_effects::add(&mut world, creature, forever);

    assert_eq!(
        applied_effects::spend_a_turn(&mut world, creature),
        1,
        "the one-turn bleeding ended on the first turn"
    );
    assert_eq!(
        applied_effects::spend_a_turn(&mut world, creature),
        1,
        "and the two-turn vomit on the second"
    );
    assert!(applied_effects::has(
        &world,
        creature,
        "effect_permanent_thing"
    ));
    assert_eq!(
        applied_effects::intensity_of(&world, creature, "effect_permanent_thing"),
        Some(1),
        "a permanent effect still says how strong it is"
    );
    assert_eq!(
        applied_effects::spend_a_turn(&mut world, creature),
        0,
        "a permanent effect never comes off"
    );
}

#[test]
fn taking_off_an_effect_answers_whether_there_was_one() {
    let mut world = World::new();
    let creature = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    applied_effects::add(&mut world, creature, an_effect("effect_vomit", 4));
    assert!(applied_effects::remove(
        &mut world,
        creature,
        "effect_vomit"
    ));
    assert!(!applied_effects::remove(
        &mut world,
        creature,
        "effect_vomit"
    ));
    assert!(
        world
            .get::<AppliedEffects>(creature)
            .is_some_and(|worn| worn.0.is_empty())
    );
}

/// Effects age in the turn loop, not only when a test ages them.
///
/// Reference: `Character::process_turn` processes the character's effects at the start of its turn
/// (`character.cpp:3930-3960`), which is why an effect applied for three turns is gone after three turns and not after
/// three visits from a test. Without this wiring the component existed and nothing in the game ever grew or shed it - the
/// same class of mistake as a distraction path with no caller.
#[test]
fn an_effect_runs_out_as_the_turns_pass() {
    use cdda_sim::applied_effects::{self, AppliedEffects};

    let mut world = World::new();
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    applied_effects::add(
        &mut world,
        survivor,
        ActiveEffect {
            id: "effect_vomit".to_owned(),
            intensity: 1,
            duration: 3,
            permanent: false,
        },
    );

    cdda_sim::turn::run_turn(&mut world);
    assert!(
        applied_effects::has(&world, survivor, "effect_vomit"),
        "one turn of three spent"
    );
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        applied_effects::has(&world, survivor, "effect_vomit"),
        "two of three"
    );
    assert_eq!(
        world
            .get::<AppliedEffects>(survivor)
            .and_then(|worn| worn.0.first())
            .map(|worn| worn.duration),
        Some(1),
        "two turns spent, one left"
    );
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        !applied_effects::has(&world, survivor, "effect_vomit"),
        "gone after three turns, without anyone telling it to go"
    );
    assert!(
        world
            .get::<AppliedEffects>(survivor)
            .is_some_and(|worn| worn.0.is_empty())
    );
}

/// **An effect can be asked what flags its type carries.** Reference: the anchored-teleport guard asks whether a creature has an effect with `DIMENSIONAL_ANCHOR` or
/// `TELEPORT_LOCK` (`teleport.cpp:191-201`). The flags live on the **type**, not on the worn copy, so the question is a lookup of the type the id names.
#[test]
fn an_effect_carries_the_flags_of_its_type() {
    let mut world = World::new();
    let mut kind = cdda_sim::effect_registry::bare("effect_anchored");
    kind.flags.insert("TELEPORT_LOCK".to_owned());
    cdda_sim::effect_registry::set_effect_types(&mut world, &[kind]);

    let anchored = world.spawn_empty().id();
    let free = world.spawn_empty().id();
    applied_effects::add(&mut world, anchored, an_effect("effect_anchored", 10));

    assert!(
        applied_effects::has_flag(&world, anchored, "TELEPORT_LOCK"),
        "**the anchored creature carries the lock**"
    );
    assert!(
        !applied_effects::has_flag(&world, anchored, "DIMENSIONAL_ANCHOR"),
        "but not a flag its type does not have"
    );
    assert!(
        !applied_effects::has_flag(&world, free, "TELEPORT_LOCK"),
        "and an unanchored creature does not"
    );
}

/// **An effect takes off what its data says it removes**, which is how the data's own cancellations work.
///
/// Reference: `Creature::process_effects` collects each worn effect's `get_removes_effects()` onto a removal list (`creature.cpp:2096-2100`) and applies
/// it after the whole pass. The pair here is the data's own: `valium` removes `shakes` (`data/json/effects.json`), and nothing in the port read that field
/// before this round - the registry carried it and no rule asked.
#[test]
fn an_effect_takes_off_what_its_data_says_it_removes() {
    let mut world = bevy_ecs::world::World::new();
    let mut valium = cdda_sim::effect_registry::bare("valium");
    valium.removes_effects = vec!["shakes".to_owned()];
    let shakes = cdda_sim::effect_registry::bare("shakes");
    cdda_sim::effect_registry::set_effect_types(&mut world, &[valium, shakes]);
    let survivor = world.spawn_empty().id();
    for id in ["valium", "shakes"] {
        cdda_sim::applied_effects::add(
            &mut world,
            survivor,
            cdda_sim::effects::ActiveEffect {
                id: id.to_owned(),
                intensity: 1,
                duration: 10,
                permanent: false,
            },
        );
    }
    let off = cdda_sim::applied_effects::spend_a_turn(&mut world, survivor);
    assert_eq!(off, 1, "**exactly one effect came off**");
    let left: Vec<String> = cdda_sim::applied_effects::worn(&world, survivor)
        .into_iter()
        .map(|effect| effect.id)
        .collect();
    assert_eq!(left, vec!["valium".to_owned()], "**the calmer one stays**");
}

/// **An effect can kill, and a creature that resists it is harder to kill with it.**
///
/// Reference: `Creature::process_effects` asks each worn effect's `kill_roll( resists_effect( e ) )` (`creature.cpp:2110-2112`); `effect::kill_roll` reads the
/// type's `kill_chance` or, when resisted, its `red_kill_chance` (`effect.cpp:1634-1645`). The test gives the effect a certain death and no resisted chance, which is
/// the shape the data uses for the few effects that kill outright.
#[test]
fn an_effect_can_kill_and_a_resist_can_spare_the_creature() {
    let mut world = bevy_ecs::world::World::new();
    let mut plague = cdda_sim::effect_registry::bare("plague");
    plague.kill_chance = vec![(1, 1)];
    plague.resist_effects = vec!["resist".to_owned()];
    let resist = cdda_sim::effect_registry::bare("resist");
    cdda_sim::effect_registry::set_effect_types(&mut world, &[plague, resist]);
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));
    let doomed = world.spawn_empty().id();
    let spared = world.spawn_empty().id();
    for creature in [doomed, spared] {
        cdda_sim::creature::set_health(&mut world, creature, 10);
        cdda_sim::applied_effects::add(
            &mut world,
            creature,
            cdda_sim::effects::ActiveEffect {
                id: "plague".to_owned(),
                intensity: 1,
                duration: 10,
                permanent: false,
            },
        );
    }
    // **The spare is wearing the effect that resists the plague**, which is the data's own shape: `resist_effects` names an effect, not a trait.
    cdda_sim::applied_effects::add(
        &mut world,
        spared,
        cdda_sim::effects::ActiveEffect {
            id: "resist".to_owned(),
            intensity: 1,
            duration: 10,
            permanent: false,
        },
    );
    assert!(cdda_sim::applied_effects::resists_effect(
        &world, spared, "plague"
    ));
    assert!(!cdda_sim::applied_effects::resists_effect(
        &world, doomed, "plague"
    ));
    assert!(cdda_sim::applied_effects::roll_kills(&mut world, doomed));
    assert!(
        !cdda_sim::applied_effects::roll_kills(&mut world, spared),
        "**a resisted effect with no resisted chance never kills**"
    );
    assert!(
        cdda_sim::creature::health_of(&world, doomed).is_some_and(|hp| hp <= 0),
        "**the doomed creature is dead**"
    );
    assert!(
        cdda_sim::creature::health_of(&world, spared).is_some_and(|hp| hp > 0),
        "**the spared one is not**"
    );
}
