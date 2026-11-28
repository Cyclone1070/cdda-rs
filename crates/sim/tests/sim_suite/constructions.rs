//! What the store knows about **building things**: the data's constructions, numbered, and the half-built thing standing on a square.
#![allow(clippy::expect_used)]

use bevy_ecs::prelude::*;

/// A construction the store can look up: a wall that wants soil and a floor that will sit anywhere.
fn two_constructions(world: &mut World) -> (u32, u32) {
    cdda_sim::terrain_types::set_types(
        world,
        [("t_soil".to_owned(), 3), ("t_floor".to_owned(), 9)],
    );
    let soil = cdda_sim::terrain_types::code_of(world, "t_soil").expect("the soil terrain");
    let floor = cdda_sim::terrain_types::code_of(world, "t_floor").expect("the floor terrain");
    cdda_sim::constructions::set_constructions(
        world,
        &[
            cdda_sim::constructions::Building {
                id: "constr_wall".to_owned(),
                group: "build_wall".to_owned(),
                time: 60_000,
                // **The tiles it may be built on**, as the store numbers them; empty means anywhere.
                pre_terrain: vec!["t_soil".to_owned()],
                post_terrain: Some("t_floor".to_owned()),
                required_skills: vec![("fabrication".to_owned(), 1)],
                components: Vec::new(),
                tools: Vec::new(),
                qualities: Vec::new(),
            },
            cdda_sim::constructions::Building {
                id: "constr_floor".to_owned(),
                group: "build_floor".to_owned(),
                time: 30_000,
                pre_terrain: Vec::new(),
                post_terrain: Some("t_floor".to_owned()),
                required_skills: Vec::new(),
                components: Vec::new(),
                tools: Vec::new(),
                qualities: Vec::new(),
            },
        ],
    );
    (soil, floor)
}

/// **The store knows the data's constructions by name, and what tile each wants.**
///
/// Reference: `construction::load` (`construction.cpp:2180-2260`) and the finalisation that numbers them: a construction's identity is its position in the factory, and both the
/// zone's option (`blueprint_options::get_index`) and a half-built thing (`partial_con::id`) are that number.
#[test]
fn a_construction_is_found_by_its_name_and_knows_its_ground() {
    let mut world = World::new();
    let (_soil, _floor) = two_constructions(&mut world);
    let wall = cdda_sim::constructions::id_of(&world, "constr_wall").expect("the wall");
    let found = cdda_sim::constructions::of(&world, wall).expect("the wall's record");
    assert_eq!(found.time, 60_000, "an hour of work");
    assert_eq!(
        found.pre_terrain,
        vec!["t_soil".to_owned()],
        "it stands on soil"
    );
    assert_eq!(
        found.post_terrain,
        Some("t_floor".to_owned()),
        "and leaves a floor"
    );
    assert_eq!(
        found.required_skills,
        vec![("fabrication".to_owned(), 1)],
        "which a builder must know"
    );
    // **A construction that names no ground can go anywhere**, which is the reference's empty `pre_terrain`.
    let any = cdda_sim::constructions::id_of(&world, "constr_floor").expect("the floor");
    assert!(
        cdda_sim::constructions::of(&world, any)
            .expect("the floor's record")
            .pre_terrain
            .is_empty(),
        "a floor wants no particular ground"
    );
    assert!(
        cdda_sim::constructions::id_of(&world, "constr_nonsense").is_none(),
        "and a name nobody defined is not a construction"
    );
}

/// **A half-built thing sits on the square it is being built on.**
///
/// Reference: `partial_con` (`map.h`), which the map keeps per square with the construction's id and a counter: `partial_con_at( src_loc )` is how the work-spot gate knows a
/// square is already in progress, and `part_con->id` is what it compares against the blueprint's index (`activity_item_handling.cpp:1299-1304`, `:945-950`).
#[test]
fn a_half_built_thing_sits_on_its_square() {
    let mut world = World::new();
    let (soil, _) = two_constructions(&mut world);
    let wall = cdda_sim::constructions::id_of(&world, "constr_wall").expect("the wall");
    let ground = world.spawn((cdda_sim::Position { x: 4, y: 0, z: 0 },)).id();
    cdda_sim::square::set_terrain(&mut world, (4, 0, 0), soil);
    assert!(
        cdda_sim::constructions::partial_at(&world, (4, 0, 0)).is_none(),
        "nothing is being built there yet"
    );
    cdda_sim::constructions::start(&mut world, (4, 0, 0), wall, 0);
    let partial =
        cdda_sim::constructions::partial_at(&world, (4, 0, 0)).expect("the half-built wall");
    assert_eq!(partial.construction, wall, "it is the wall");
    assert_eq!(partial.counter, 0, "and no work has gone into it");
    let _ = ground;
}
