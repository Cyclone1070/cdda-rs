//! A saved world is a world that comes back.

//! A saved world is a world that comes back.

#![allow(clippy::panic, clippy::expect_used)]

use bevy_ecs::prelude::*;
use cdda_sim::Position;

/// **Invariant I9**: what a save holds is what a load gets.
///
/// The reference has no save tests at all (blocker B2), so this is the port's own promise: a world with a survivor and
/// scenery, written out and read back, says the same thing - and a save the port cannot read is refused rather than
/// half-loaded, which is the failure mode that makes a corrupted save look like a game bug.
#[test]
fn a_world_survives_being_saved_and_loaded() {
    let mut world = World::new();
    let avatar = world.spawn(Position { x: 3, y: 4, z: 0 }).id();
    let rock = world.spawn(Position { x: 7, y: 1, z: -1 }).id();

    let saved = cdda_sim::save::save(&mut world);
    assert!(saved.starts_with(cdda_sim::save::HEADER), "{saved}");

    let mut loaded = World::new();
    let count = cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    assert_eq!(count, 2, "both entities came back");

    let mut query = loaded.query::<&Position>();
    let positions: Vec<(i32, i32, i32)> = query.iter(&loaded).map(|p| (p.x, p.y, p.z)).collect();
    assert!(
        positions.contains(&(3, 4, 0)),
        "the survivor came back where he was: {positions:?}"
    );
    assert!(
        positions.contains(&(7, 1, -1)),
        "so did the rock, on its own level: {positions:?}"
    );
    let _ = (avatar, rock);
}

/// A save this port did not write is refused whole, not half-read.
#[test]
fn a_foreign_save_is_refused() {
    let mut world = World::new();
    let Err(error) = cdda_sim::save::load(&mut world, "cdda-world 99\nentity 0\n") else {
        panic!("a save from a format this port does not know was accepted");
    };
    assert!(error.contains("cdda-world 99"), "{error}");
}
