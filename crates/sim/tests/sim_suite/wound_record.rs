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
