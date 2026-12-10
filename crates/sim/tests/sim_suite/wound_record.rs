//! **Where a wound is kept**: on the part, not in a second record with the sign flipped.
//!
//! Reference: `bodypart`'s `hp_cur` (`bodypart.h:502-503`). The port used to keep a `Wounds` map of *lost* hit points beside the body, which is the same number as `hp_max - hp_cur` in the other
//! direction - the second source of truth the architecture forbids. It is now the body's when there is a body, and the map is only what a **bodiless** creature has.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// A world with one arm, and one anatomy naming it.
fn a_world() -> World {
    let mut world = World::new();
    let parts = vec![cdda_content::body_parts::BodyPartType {
        id: "arm_r".to_owned(),
        name: "arm_r".to_owned(),
        base_hp: 60,
        ..Default::default()
    }];
    cdda_sim::body_part_data::install(&mut world, parts, Vec::new());
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "human_anatomy".to_owned(),
            parts: vec!["arm_r".to_owned()],
        }],
    );
    world
}

/// **A wound is the part's lost hit points**, read from the body and not from a second map.
#[test]
fn a_wound_is_the_parts_lost_hit_points() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    cdda_sim::creature::wound(&mut world, me, "arm_r", 10);
    assert_eq!(
        cdda_sim::creature::wound_on(&world, me, "arm_r"),
        10,
        "**ten lost**"
    );
    let body = world.get::<cdda_sim::creature::Body>(me).expect("the body");
    assert_eq!(
        body.part("arm_r").expect("the arm").hp_cur,
        50,
        "**and the part says so directly**"
    );
    assert!(
        world.get::<cdda_sim::creature::Wounds>(me).is_none(),
        "**with no second record beside it**"
    );
}

/// **A creature with no body keeps its wounds in the map**, because there is no part to put them on - the one case the map is for.
#[test]
fn a_bodiless_creature_keeps_a_map() {
    let mut world = World::new();
    let it = world.spawn_empty().id();
    cdda_sim::creature::wound(&mut world, it, "torso", 7);
    assert_eq!(cdda_sim::creature::wound_on(&world, it, "torso"), 7);
    assert!(world.get::<cdda_sim::creature::Wounds>(it).is_some());
}

/// **A creature with a body takes a blow on its parts, not in a pool beside them.**
///
/// Reference: `Creature::deal_damage` gives the damage to the part (`apply_damage`'s `mod_part_hp_cur( bp, -dam )`, `character.cpp:8301`), and a character has no second pool to spend - `hp` is the *monster's* member
/// (`monster.h`). A bodiless creature keeps the pool, because that is the only place its damage can go.
#[test]
fn a_body_takes_the_blow_and_a_pool_does_not() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Health { hp: 80, max_hp: 80 });
    cdda_sim::creature::hurt_by(&mut world, me, 10.0, None);
    assert_eq!(
        cdda_sim::creature::health_of(&world, me),
        Some(80),
        "**the pool is untouched: a body does not have one**"
    );
    let bodiless = world.spawn_empty().id();
    world
        .entity_mut(bodiless)
        .insert(cdda_sim::creature::Health { hp: 80, max_hp: 80 });
    cdda_sim::creature::hurt_by(&mut world, bodiless, 10.0, None);
    assert_eq!(
        cdda_sim::creature::health_of(&world, bodiless),
        Some(70),
        "**and the creature with nowhere else to put it spends the pool**"
    );
}
