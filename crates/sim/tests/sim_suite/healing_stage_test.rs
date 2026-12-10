//! **The body mends in a turn, not only in a test**: the healing stage runs in the schedule, after the needs that move the clocks it reads.
//!
//! Reference: `Character::update_body`, which updates the needs and then calls `mend( ... )` on the same turn.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;
use cdda_core_types::level::Level;
use cdda_sim::Prototypes;
use cdda_sim::body::part_health::damage_part;

/// A world with a store table of parts, a sub-part hanging off one of them, and one anatomy naming them.
fn a_world(parts: &[(&str, i32, bool)], sub_parts: &[(&str, &str)], anatomy: &[&str]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(|(id, hp, vital)| cdda_content::body_parts::BodyPartType {
            id: (*id).to_owned(),
            name: (*id).to_owned(),
            base_hp: *hp,
            vital: *vital,
            ..Default::default()
        })
        .collect();
    let subs = sub_parts
        .iter()
        .map(|(id, parent)| cdda_content::sub_body_parts::SubBodyPart {
            id: (*id).to_owned(),
            parent: (*parent).to_owned(),
            side: "BOTH".to_owned(),
            secondary: false,
            max_coverage: 0,
        })
        .collect();
    cdda_sim::body_part_data::install(&mut world, table, subs);
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "test_anatomy".to_owned(),
            parts: anatomy.iter().map(|id| (*id).to_owned()).collect(),
        }],
    );
    world
}

/// The body this world's anatomy describes.
fn a_body(world: &World) -> cdda_sim::creature::Body {
    cdda_sim::creature::body_from_store(world, "test_anatomy")
        .expect("**the anatomy is in the store**")
}

/// A world with the tables and a floor to stand on.
fn a_floor() -> World {
    let mut world = a_world(
        &[("torso", 60, true), ("arm_r", 60, false)],
        &[],
        &["torso", "arm_r"],
    );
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
    world
}

/// **One turn takes one step of mending**, and the part keeps it.
#[test]
fn a_turn_mends_a_broken_limb() {
    let mut world = a_floor();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    let mut body = a_body(&world);
    let arm = body.part_mut("arm_r").expect("the arm");
    arm.hp_cur = 0;
    arm.mending = Some(cdda_sim::regeneration::MendingLimb {
        id: "arm_r".to_owned(),
        broken: true,
        splinted: true,
        mending_turns: None,
        max_turns: 100,
    });
    world.entity_mut(me).insert(body);

    cdda_sim::turn::run_turn(&mut world);

    let body = world.get::<cdda_sim::creature::Body>(me).expect("the body");
    assert!(
        body.part("arm_r")
            .and_then(|part| part.mending.as_ref())
            .and_then(|limb| limb.mending_turns)
            .is_some(),
        "**the turn took a step of mending**"
    );
}

/// **A body with nothing to mend is left alone**, which is what keeps the stage from rewriting every creature every turn.
#[test]
fn a_whole_body_is_left_alone() {
    let mut world = a_floor();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    let body = a_body(&world);
    world.entity_mut(me).insert(body);
    cdda_sim::turn::run_turn(&mut world);
    let after = world.get::<cdda_sim::creature::Body>(me).expect("the body");
    assert_eq!(after.parts.len(), 2, "**nothing was invented**");
    assert_eq!(after.part("arm_r").expect("the arm").hp_cur, 60);
    assert!((damage_part(60, 5)).1 == 5, "**and the clamp still holds**");
}
