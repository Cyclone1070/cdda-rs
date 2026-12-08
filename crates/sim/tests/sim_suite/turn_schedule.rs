//! The turn runs as a schedule, and the order it declares is the order it executes.
//!
//! Reference: `game::do_turn` (`src/do_turn.cpp:642-655`) runs the scent, then what fell, then the
//! fields, then `monmove` - which is where creatures act - and only then rebuilds the light. The port states that order once, as system sets, so a stage
//! cannot be quietly reordered by moving a line in a function.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_sim::turn::{TurnStage, run_turn, trace_of};

#[test]
fn the_stages_run_in_the_order_the_schedule_declares() {
    let mut world = World::new();
    run_turn(&mut world);

    assert_eq!(
        trace_of(&mut world),
        TurnStage::order().to_vec(),
        "the executed order is the declared order"
    );
}

#[test]
fn the_declared_order_is_the_one_the_reference_names() {
    // Written out by hand, because this is the assertion a reordering has to break.
    assert_eq!(
        TurnStage::order(),
        [
            // **The map is brought up to date first**, the way `game::update_map` runs at the top of `do_turn`: every later stage reads squares, and a chunk that has not
            // been drawn has no ground in it.
            TurnStage::Map,
            // Events that have come due run before the world's own stages, the way `game::process_events` does (`do_turn.cpp`).
            TurnStage::Scheduled,
            TurnStage::Scent,
            // A sound is over before anything falls and before any creature walks: `sounds::process_sound` settles a creature's memory of a noise inside the turn that
            // made it.
            TurnStage::Sounds,
            TurnStage::Falling,
            // Vehicles move after the ground has settled under them and before the fields act: `do_turn.cpp:653-655` runs `process_falling`, `vehmove`, `process_fields`.
            TurnStage::Vehicles,
            TurnStage::Fields,
            // The world's things age after the fields have acted and before the creatures take their step: `do_turn.cpp:655-656` runs
            // `process_fields` then `process_items`.
            TurnStage::Items,
            TurnStage::Creatures,
            TurnStage::Light,
        ],
        "the due events, then scent, then what was heard, then what fell, then the fields, then the creatures, then the light"
    );
}

#[test]
fn a_turn_does_not_rebuild_its_schedule() {
    // A schedule is a thing a turn *runs*, not a thing a turn *is*. Rebuilding it every turn cost 160 ms of wall clock for 90 us of work - the playtest gate paid it for
    // 1,080 turns in one scenario and 1,070 seconds in total.
    let mut world = World::new();
    cdda_sim::turn::run_turn(&mut world);
    let after_first = cdda_sim::turn::schedules_built();

    for _ in 0..5 {
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        cdda_sim::turn::schedules_built(),
        after_first,
        "**five more turns built no more schedules**"
    );
}

/// **Vehicles take their turn between the falling ground and the fields.** Reference: `do_turn.cpp:653-655` runs `process_falling`, then `vehmove`, then `process_fields`.
#[test]
fn the_vehicles_take_their_turn_between_falling_and_fields() {
    let order = TurnStage::order();
    let falling = order
        .iter()
        .position(|stage| *stage == cdda_sim::turn::TurnStage::Falling)
        .expect("falling runs");
    let vehicles = order
        .iter()
        .position(|stage| *stage == cdda_sim::turn::TurnStage::Vehicles)
        .expect("**the vehicles have a stage of their own**");
    let fields = order
        .iter()
        .position(|stage| *stage == cdda_sim::turn::TurnStage::Fields)
        .expect("fields run");
    assert!(falling < vehicles, "**the ground settles first**");
    assert!(
        vehicles < fields,
        "**and the fields act after the vehicles**"
    );
}

/// **A step asked for before a turn happens inside that turn.** The port's input seam is a component - `WantsToStep` - and the creatures stage consumes it, which is what
/// makes a scripted playtest able to walk at all: nothing outside a turn has to call the walk function by hand.
#[test]
fn a_step_asked_for_before_a_turn_is_taken_during_it() {
    const FLOOR: u32 = 1;
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(&mut world, [("t_floor".to_owned(), FLOOR)]);
    let mut terrain = cdda_sim::terrain_table::TerrainTable::new();
    terrain.insert(FLOOR, true);
    terrain.insert_move_cost(FLOOR, 2);
    cdda_sim::singletons::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::new(),
        },
    );
    for y in 0..=10 {
        for x in 0..=10 {
            cdda_sim::square::set_terrain(&mut world, (x, y, 0), FLOOR);
        }
    }
    let walker = world
        .spawn((
            cdda_sim::Position { x: 4, y: 4, z: 0 },
            cdda_sim::creature::Moves { left: 1000 },
            cdda_sim::walk::WantsToStep { dx: 1, dy: 0 },
        ))
        .id();

    run_turn(&mut world);

    let at = world
        .get::<cdda_sim::Position>(walker)
        .map(|at| (at.x, at.y));
    assert_eq!(
        at,
        Some((5, 4)),
        "**the step asked for happened in the turn**"
    );
    assert!(
        world.get::<cdda_sim::walk::WantsToStep>(walker).is_none(),
        "and the wish is spent, so a turn does not repeat it"
    );
}

#[test]
fn an_item_lying_in_the_world_gets_a_turn_older() {
    let mut world = World::new();
    let item = cdda_sim::drop_item(&mut world, (2, 2), cdda_sim::ItemTypeId(1), 1);
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(item)
            .expect("the item is on the square")
            .age,
        0,
        "a fresh thing has lain there no time at all"
    );
    run_turn(&mut world);
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(item)
            .expect("the item is on the square")
            .age,
        1,
        "one turn older"
    );
    run_turn(&mut world);
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(item)
            .expect("the item is on the square")
            .age,
        2,
        "two turns older"
    );
}

/// **A cenobite does not mind the pain.** Reference: `Character::calc_focus_equilibrium` (`character.cpp:3868-3881`) subtracts the perceived pain from morale
/// *unless* the creature has `CENOBITE` - the reference's `!has_trait( trait_CENOBITE )` - so the focus it settles at is untouched.
#[test]
fn a_cenobite_does_not_mind_the_pain() {
    let mut world = World::new();
    cdda_sim::calendar::set_turn(&mut world, 60);
    let creature = cdda_sim::creature::spawn_creature(&mut world, "the cenobite", (0, 0, 0));
    world
        .entity_mut(creature)
        .insert(cdda_sim::skills::Focus(0));
    world
        .entity_mut(creature)
        .insert(cdda_sim::creature::Pain(40));
    world
        .entity_mut(creature)
        .insert(cdda_sim::mutations::Mutations(vec!["CENOBITE".to_owned()]));
    run_turn(&mut world);
    assert_eq!(
        world
            .get::<cdda_sim::skills::Focus>(creature)
            .map(|focus| focus.0),
        Some(10),
        "the pain is ignored, so the equilibrium is 100 and focus drifts a tenth of the way"
    );
}

/// **Without the trait the pain counts.** Forty pain puts the equilibrium at sixty, so the same drift gives six.
#[test]
fn pain_pulls_the_focus_down() {
    let mut world = World::new();
    cdda_sim::calendar::set_turn(&mut world, 60);
    let creature = cdda_sim::creature::spawn_creature(&mut world, "the hurt survivor", (0, 0, 0));
    world
        .entity_mut(creature)
        .insert(cdda_sim::skills::Focus(0));
    world
        .entity_mut(creature)
        .insert(cdda_sim::creature::Pain(40));
    run_turn(&mut world);
    assert_eq!(
        world
            .get::<cdda_sim::skills::Focus>(creature)
            .map(|focus| focus.0),
        Some(6),
        "40 pain puts the equilibrium at 60"
    );
}
