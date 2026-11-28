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

/// A world with one wall to build: it consumes four planks, wants a hammer held, and leaves a floor.
fn a_wall_to_build() -> (World, bevy_ecs::prelude::Entity, u32) {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_soil".to_owned(), 3), ("t_floor".to_owned(), 9)],
    );
    let soil = cdda_sim::terrain_types::code_of(&world, "t_soil").expect("the soil");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), soil);
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "plank",
                volume_ml: 1_000,
                weight_g: 500,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 4.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "hammer",
                volume_ml: 500,
                weight_g: 600,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 8.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 1,
            },
        ],
    );
    let plank = cdda_sim::item_registry::id_of(&mut world, "plank").expect("the plank");
    let hammer = cdda_sim::item_registry::id_of(&mut world, "hammer").expect("the hammer");
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_wall".to_owned(),
            group: "build_wall".to_owned(),
            time: 60_000,
            pre_terrain: vec!["t_soil".to_owned()],
            post_terrain: Some("t_floor".to_owned()),
            required_skills: Vec::new(),
            components: vec![cdda_sim::item_registry::Alternatives(vec![(plank, 4)])],
            tools: vec![cdda_sim::item_registry::Alternatives(vec![(hammer, -1)])],
            qualities: Vec::new(),
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    for _ in 0..4 {
        world.spawn((
            cdda_sim::GroundItem {
                kind: plank,
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::creature::Carried(mason),
        ));
    }
    world.spawn((
        cdda_sim::GroundItem {
            kind: hammer,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(mason),
    ));
    (world, mason, soil)
}

/// **Building takes the materials when it starts and leaves the result when the work is done.**
///
/// Reference: `place_construction` (`construction.cpp:1300-1330`) consumes one item of each component group and the tools, then puts a `partial_con` on the tile with the construction's
/// id; `ACT_BUILD`'s work advances that record until the construction's `time` is spent, and `complete_construction` (`:1334-1380`) writes what it makes.
#[test]
fn a_build_takes_the_materials_then_leaves_the_result() {
    let (mut world, mason, soil) = a_wall_to_build();
    let wall = cdda_sim::constructions::id_of(&world, "constr_wall").expect("the wall");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, wall),
        "**the mason has the planks and the hammer**"
    );
    let plank = cdda_sim::item_registry::id_of(&mut world, "plank").expect("the plank");
    let carried = cdda_sim::creature::carried_items(&mut world, mason);
    assert!(
        carried.iter().all(|(kind, _)| *kind != plank),
        "**the planks are spent**: {carried:?}"
    );
    assert_eq!(
        carried.len(),
        1,
        "**but the hammer is still in his hands**: a tool is held, not used up"
    );
    let partial = cdda_sim::constructions::partial_at(&world, (6, 0, 0)).expect("the partial wall");
    assert_eq!(partial.counter, 0, "and no work has gone into it yet");
    // **A turn of work is time, not a jump**: the wall stands only when its own time is spent.
    assert!(
        !cdda_sim::constructions::work(&mut world, (6, 0, 0), 30_000),
        "**half an hour is not an hour**"
    );
    assert_eq!(
        cdda_sim::square::terrain_at(&world, (6, 0, 0)),
        Some(soil),
        "**the ground is unchanged so far**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 30_000),
        "**the second half finishes it**"
    );
    let floor = cdda_sim::terrain_types::code_of(&world, "t_floor").expect("the floor");
    assert_eq!(
        cdda_sim::square::terrain_at(&world, (6, 0, 0)),
        Some(floor),
        "**and the wall's own result is the tile now**"
    );
    assert!(
        cdda_sim::constructions::partial_at(&world, (6, 0, 0)).is_none(),
        "**with nothing half-built left behind**"
    );
}

/// **A tool that spends charges pays them; a tool merely held does not.**
///
/// Reference: `place_construction`'s `consume_tools` (`construction.cpp:1325-1327`) - a `tool_comp` with a positive count is charges spent, and one with a count of `-1` is the tool
/// itself, held. The two are different questions and the hammer answers both.
#[test]
fn a_charged_tool_spends_its_charges() {
    let (mut world, mason, _soil) = a_wall_to_build();
    let hammer = cdda_sim::item_registry::id_of(&mut world, "hammer").expect("the hammer");
    // **The hammer pays two charges**: a saw or a drill is the same rule, and a hammer with charges is the one construction tool the data gives them.
    let wall = cdda_sim::constructions::id_of(&world, "constr_wall").expect("the wall");
    let mut building = cdda_sim::constructions::of(&world, wall)
        .cloned()
        .expect("the wall");
    building.tools = vec![cdda_sim::item_registry::Alternatives(vec![(hammer, 2)])];
    cdda_sim::constructions::set_constructions(&mut world, &[building]);
    let wall = cdda_sim::constructions::id_of(&world, "constr_wall").expect("the wall again");
    // The hammer in hand had one charge; give it five so two can be spent.
    let held: Vec<bevy_ecs::prelude::Entity> = {
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &cdda_sim::GroundItem)>();
        query
            .iter(&world)
            .filter(|(_, item)| item.kind == hammer)
            .map(|(entity, _)| entity)
            .collect()
    };
    for entity in held {
        if let Some(mut item) = world.get_mut::<cdda_sim::GroundItem>(entity) {
            item.charges = 5;
        }
    }
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, wall),
        "**the hammer can pay**"
    );
    let charges: i32 = cdda_sim::creature::carried_items(&mut world, mason)
        .into_iter()
        .filter(|(kind, _)| *kind == hammer)
        .map(|(_, charges)| charges)
        .sum();
    assert_eq!(charges, 3, "**five charges less the two it spent**");
}
