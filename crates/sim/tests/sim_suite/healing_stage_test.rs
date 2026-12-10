//! **The body mends in a turn, not only in a test**: the healing stage runs in the schedule, after the needs that move the clocks it reads.
//!
//! Reference: `Character::update_body` (`character.cpp`), which updates the needs and then calls `mend( ... )` on the same turn. The port puts that in the creatures stage, chained after `needs` so a
//! creature's food clock and its mending see the same turn.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;
use cdda_core_types::level::Level;
use cdda_sim::Prototypes;
use cdda_sim::body::part_health::BodyHealth;
use cdda_sim::regeneration::MendingLimb;

/// A world with the tables a body needs, and one creature standing on a clear square.
fn a_world() -> (World, Entity) {
    let mut world = World::new();
    let mut level = Level::new();
    for x in 0..3 {
        for y in 0..3 {
            level.set_terrain(x, y, 1, 1);
        }
    }
    cdda_sim::load_level(&mut world, &level);
    let mut terrain = cdda_sim::terrain_table::TerrainTable::new();
    terrain.insert(1, true);
    terrain.insert_move_cost(1, 2);
    cdda_sim::set_prototypes(
        &mut world,
        Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::new(),
        },
    );
    let parts = vec![
        cdda_content::body_parts::BodyPartType {
            id: "torso".to_owned(),
            base_hp: 60,
            vital: true,
            ..Default::default()
        },
        cdda_content::body_parts::BodyPartType {
            id: "arm_r".to_owned(),
            base_hp: 60,
            ..Default::default()
        },
    ];
    cdda_sim::body_part_data::install(&mut world, parts, Vec::new());
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    (world, me)
}

/// **One turn takes one step of mending**: a broken splinted arm goes from nothing to a count, and the count is in the store afterwards.
#[test]
fn a_turn_mends_a_broken_limb() {
    let (mut world, me) = a_world();
    let mut body = BodyHealth::of(&world, &["torso", "arm_r"]);
    body.part_mut("arm_r").expect("the arm").hp_cur = 0;
    body.mending.push(MendingLimb {
        id: "arm_r".to_owned(),
        broken: true,
        splinted: true,
        mending_turns: None,
        max_turns: 100,
    });
    world.entity_mut(me).insert(body);

    cdda_sim::turn::run_turn(&mut world);

    let body = world.get::<BodyHealth>(me).expect("the body");
    assert!(
        body.mending
            .first()
            .is_some_and(|limb| limb.mending_turns.is_some()),
        "**the turn took a step of mending**"
    );
}

/// **A body with nothing to mend is left alone**, which is what keeps the stage from rewriting every creature's health every turn.
#[test]
fn a_whole_body_is_left_alone() {
    let (mut world, me) = a_world();
    let body = BodyHealth::of(&world, &["torso", "arm_r"]);
    world.entity_mut(me).insert(body);
    let before = world.get::<BodyHealth>(me).expect("the body").parts.len();
    cdda_sim::turn::run_turn(&mut world);
    let after = world.get::<BodyHealth>(me).expect("the body");
    assert_eq!(after.parts.len(), before);
    assert!(after.mending.is_empty(), "**nothing was invented**");
    assert_eq!(after.part("arm_r").expect("the arm").hp_cur, 60);
}
