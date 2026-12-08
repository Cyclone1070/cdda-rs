//! A saved world is a world that comes back.

//! A saved world is a world that comes back.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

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

/// A save is a file, and a file that came back is a session that survives a process.
#[test]
fn a_file_on_disk_holds_the_world() {
    let mut world = World::new();
    world.spawn((
        Position { x: 5, y: 6, z: 0 },
        cdda_sim::square::Terrain { code: 42 },
        cdda_sim::creature::Health { hp: 7, max_hp: 12 },
    ));
    let path = std::env::temp_dir().join("cdda-sim-save-round-trip.txt");
    cdda_sim::save::save_to_file(&mut world, &path).expect("the file");
    let mut loaded = World::new();
    assert_eq!(
        cdda_sim::save::load_from_file(&mut loaded, &path).expect("the save"),
        1
    );
    let mut query = loaded.query::<(&cdda_sim::square::Terrain, &cdda_sim::creature::Health)>();
    let (terrain, health) = query.iter(&loaded).next().expect("the one entity");
    assert_eq!(terrain.code, 42, "the ground came back");
    assert_eq!(
        (health.hp, health.max_hp),
        (7, 12),
        "and what was hurt came back hurt"
    );
    let _ = std::fs::remove_file(&path);
}

/// An item on the ground is part of the world: what it is, how many, how long it has lain there, and how damaged.
#[test]
fn the_things_on_the_ground_come_back() {
    let mut world = World::new();
    world.spawn((
        Position { x: 2, y: 2, z: 0 },
        cdda_sim::GroundItem {
            kind: cdda_sim::ItemTypeId(77),
            charges: 3,
            age: 40,
            burnt: 0,
            damage: 2,
            burn: None,
        },
    ));
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let mut query = loaded.query::<&cdda_sim::GroundItem>();
    let item = query.iter(&loaded).next().expect("the item came back");
    assert_eq!(
        (item.kind.0, item.charges, item.age, item.damage),
        (77, 3, 40, 2)
    );
}

/// **The derived index is rebuilt, not saved**: a loaded world answers "who is on this square" again.
#[test]
fn a_loaded_world_has_its_index_back() {
    let mut world = World::new();
    world.spawn(Position { x: 3, y: 4, z: 0 });
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let index = cdda_sim::singletons::index(&loaded).expect("a rebuilt index");
    assert_eq!(
        index.at_level(3, 4, 0).len(),
        1,
        "the survivor is on his square"
    );
}

/// **A loaded world has a player in it**: the markers that say "this one is the survivor" survive the trip.
#[test]
fn the_survivor_is_still_the_survivor() {
    let mut world = World::new();
    let avatar = world
        .spawn((
            Position { x: 1, y: 1, z: 0 },
            cdda_sim::missions::TheAvatar,
            cdda_sim::Player,
        ))
        .id();
    let _ = avatar;
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    assert!(
        cdda_sim::missions::avatar(&loaded).is_some(),
        "the survivor came back"
    );
}

/// **The survivor comes back with his state**, not just his position: what he can spend this turn, what he has in him,
/// and what he is paying attention with.
#[test]
fn the_survivor_comes_back_with_his_state() {
    let mut world = World::new();
    world.spawn((
        Position { x: 0, y: 0, z: 0 },
        cdda_sim::creature::Moves { left: 87 },
        cdda_sim::creature::Stamina {
            cur: 900.0,
            max: 1000.0,
        },
        cdda_sim::skills::Focus(42),
    ));
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let mut query = loaded.query::<(&cdda_sim::creature::Moves, &cdda_sim::skills::Focus)>();
    let (moves, focus) = query.iter(&loaded).next().expect("the survivor");
    assert_eq!((moves.left, focus.0), (87, 42));
    let mut stamina = loaded.query::<&cdda_sim::creature::Stamina>();
    let stamina = stamina.iter(&loaded).next().expect("his stamina");
    assert!(
        (stamina.cur - 900.0).abs() < f64::EPSILON && (stamina.max - 1000.0).abs() < f64::EPSILON
    );
}

/// A chair is part of the world: what is standing on a square comes back with it.
#[test]
fn the_furniture_comes_back() {
    let mut world = World::new();
    world.spawn((
        Position { x: 9, y: 9, z: 0 },
        cdda_sim::square::Furniture { code: 12 },
    ));
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let mut query = loaded.query::<&cdda_sim::square::Furniture>();
    assert_eq!(query.iter(&loaded).next().expect("the chair").code, 12);
}

/// **A square is still on fire after a round trip.** The save carries the field's strength and age; the type's limits
/// (how strong it can get, how fast it decays) are the registry's and are rebuilt on the way back in.
#[test]
fn a_square_is_still_on_fire_after_a_round_trip() {
    let mut world = World::new();
    cdda_sim::field_registry::set_field_names(&mut world, &[("fd_fire", 0, 3)]);
    let fire = cdda_sim::field_registry::id_of(&mut world, "fd_fire").expect("the field table");
    cdda_sim::add_field_strength(&mut world, (4, 5, 0), fire, 2);
    let saved = cdda_sim::save::save(&mut world);
    assert!(
        saved.contains("field 4 5 0"),
        "the fire is in the file: {saved}"
    );

    let mut loaded = World::new();
    cdda_sim::field_registry::set_field_names(&mut loaded, &[("fd_fire", 0, 3)]);
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let mut query = loaded.query::<(&cdda_sim::Position, &cdda_sim::Field)>();
    let (position, field) = query.iter(&loaded).next().expect("the fire came back");
    assert_eq!((position.x, position.y, position.z), (4, 5, 0));
    assert_eq!(field.id, fire, "it is the same kind of fire");
    assert_eq!(field.entry.intensity(), 2, "and as strong as it was");
}

/// **A save full of fields refuses a world without the field table**, rather than building every fire from a default cap.
#[test]
fn a_fire_cannot_be_rebuilt_without_its_table() {
    let mut world = World::new();
    cdda_sim::field_registry::set_field_names(&mut world, &[("fd_fire", 0, 3)]);
    let fire = cdda_sim::field_registry::id_of(&mut world, "fd_fire").expect("the field table");
    cdda_sim::add_field_strength(&mut world, (1, 1, 0), fire, 1);
    let saved = cdda_sim::save::save(&mut world);
    let mut bare = World::new();
    let Err(error) = cdda_sim::save::load(&mut bare, &saved) else {
        panic!("a save full of fields loaded without the table that gives them limits");
    };
    assert!(error.contains("field table is not installed"), "{error}");
}

/// A wall that has been hit is still a wall that has been hit: damage is state between hits, not a property of the square.
#[test]
fn a_damaged_square_comes_back_damaged() {
    let mut world = World::new();
    world.spawn((
        Position { x: 6, y: 6, z: 0 },
        cdda_sim::square::BashDamage(37),
    ));
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let mut query = loaded.query::<&cdda_sim::square::BashDamage>();
    assert_eq!(query.iter(&loaded).next().expect("the damage").0, 37);
}

/// **A burned creature is still burned**: the effects a creature is wearing come back with their strength and their
/// time left, and a permanent one comes back permanent.
#[test]
fn the_effects_a_creature_wears_come_back() {
    let mut world = World::new();
    world.spawn((
        Position { x: 0, y: 0, z: 0 },
        cdda_sim::applied_effects::AppliedEffects(vec![
            cdda_sim::effects::ActiveEffect {
                id: "bite".to_owned(),
                intensity: 2,
                duration: 5,
                permanent: false,
            },
            cdda_sim::effects::ActiveEffect {
                id: "bleed".to_owned(),
                intensity: 1,
                duration: 0,
                permanent: true,
            },
        ]),
    ));
    let saved = cdda_sim::save::save(&mut world);
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let mut query = loaded.query::<&cdda_sim::applied_effects::AppliedEffects>();
    let effects = query.iter(&loaded).next().expect("the effects");
    assert_eq!(effects.0.len(), 2);
    assert_eq!(effects.0[0].id, "bite");
    assert_eq!((effects.0[0].intensity, effects.0[0].duration), (2, 5));
    assert!(
        effects.0[1].permanent,
        "the permanent one is still permanent"
    );
}

/// **A world comes back at the time it left**: the clock is part of the save, not an accident of when the process started.
#[test]
fn the_clock_comes_back_with_the_world() {
    let mut world = World::new();
    cdda_sim::calendar::set_turn(&mut world, 12_345);
    cdda_sim::calendar::set_season_length(&mut world, 30);
    cdda_sim::calendar::set_start_of_cataclysm(&mut world, 100);
    let saved = cdda_sim::save::save(&mut world);
    assert!(saved.contains("clock 12345 30 100"), "{saved}");
    let mut loaded = World::new();
    cdda_sim::save::load(&mut loaded, &saved).expect("the save this port wrote");
    let calendar = cdda_sim::calendar::of(&loaded).expect("a calendar");
    assert_eq!(calendar.turn, 12_345);
    assert_eq!(calendar.season_length_days, 30);
    assert_eq!(calendar.start_of_cataclysm, 100);
}
