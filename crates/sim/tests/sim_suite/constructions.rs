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
                pre_specials: Vec::new(),
                post_specials: Vec::new(),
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
                pre_specials: Vec::new(),
                post_specials: Vec::new(),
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
            pre_specials: Vec::new(),
            post_specials: Vec::new(),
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

/// A site where the blueprint insists the tile be empty: flat ground with nothing standing on it.
fn an_empty_tile_site(pre_special: &str) -> (World, bevy_ecs::prelude::Entity) {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_floor".to_owned(), 9), ("t_rubble".to_owned(), 10)],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [("t_floor".to_owned(), vec!["FLAT".to_owned()])],
    );
    let floor = cdda_sim::terrain_types::code_of(&world, "t_floor").expect("the floor");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), floor);
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_bench".to_owned(),
            group: "build_bench".to_owned(),
            time: 10_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: vec![pre_special.to_owned()],
            post_specials: Vec::new(),
        }],
    );
    let builder = cdda_sim::creature::spawn_creature(&mut world, "Builder", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, builder, "builder");
    world.entity_mut(builder).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_CONSTRUCTION".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    let zone = cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "CONSTRUCTION_BLUEPRINT",
        "your_followers",
        "the bench",
        "",
    );
    cdda_sim::zones::set_blueprint(&mut world, zone, "constr_bench");
    (world, builder)
}

/// **A blueprint that insists the tile be empty is not work on a tile with something on it.**
///
/// Reference: `construct::check_empty` (`construction.cpp:1471-1479`), the `pre_special` the data names on 226 of its constructions: **flat ground**, no furniture, nobody standing
/// there, no trap and nothing on the floor. The reference runs every named check before `has_pre_terrain` (`:1176-1184`).
#[test]
fn an_empty_tile_check_refuses_a_tile_with_something_on_it() {
    let (mut world, builder) = an_empty_tile_site("check_empty");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, builder, "your_followers"),
        Some((6, 0, 0)),
        "**an empty flat tile is work**"
    );
    // **Something lying on the floor stops it**: a bench is not built in a heap of rubble.
    let rubble = cdda_sim::terrain_types::code_of(&world, "t_rubble").expect("the rubble");
    let stone = world
        .spawn((
            cdda_sim::GroundItem {
                kind: cdda_sim::ItemTypeId::default(),
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::Position { x: 6, y: 0, z: 0 },
        ))
        .id();
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, builder, "your_followers"),
        None,
        "**a rock on the tile is not an empty tile**"
    );
    world.despawn(stone);
    // **And the ground has to be flat**: the reference's first question in `check_empty`.
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), rubble);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, builder, "your_followers"),
        None,
        "**rough ground is not flat ground**"
    );
}

/// **A check the port has no rule for answers no**, which is what an unknown check must do.
///
/// Reference: the rest of the `construct::` family (`check_support`, `check_unblocked`, `check_up_OK`, the stair and wiring checks). They are declared unported, and the alternative -
/// treating an unknown name as passed - would walk a worker to a site nobody has checked.
#[test]
fn a_check_without_a_rule_answers_no() {
    let (mut world, builder) = an_empty_tile_site("check_support");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, builder, "your_followers"),
        None,
        "**a check nobody can run is not a check that passed**"
    );
}

/// **A finished appliance is built out of the item it was made of.**
///
/// Reference: `construct::done_appliance` (`construction.cpp:1774-1796`) takes the record's single component, maps the base item to the appliance part made of it
/// (`vpart_appliance_from_item`, `veh_appliance.cpp:72-81`) and places that one-part hull (`place_appliance`, `:83-120`). An appliance **is** a vehicle with an appliance part, which is
/// why it shows up in the vehicle store rather than in a registry of its own.
#[test]
fn a_finished_appliance_is_a_vehicle_with_one_part() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "standing_lamp",
            volume_ml: 2_000,
            weight_g: 3_000,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 4.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let lamp = cdda_sim::item_registry::id_of(&mut world, "standing_lamp").expect("the lamp");
    let mut store = cdda_sim::vehicles::VehicleStore::default();
    store.parts.insert(
        "ap_standing_lamp".to_owned(),
        cdda_content::vehicles::PartSpec {
            id: "ap_standing_lamp".to_owned(),
            item: "standing_lamp".to_owned(),
            durability: 40,
            flags: ["APPLIANCE".to_owned()].into_iter().collect(),
            ..cdda_content::vehicles::PartSpec::default()
        },
    );
    // **Two other parts that are not this appliance**: a frame, and an appliance made of something else. The mapping must find the part whose base item is the lamp, not the first
    // part in the store and not the first appliance in it.
    for (id, item, flags) in [
        ("ap_floodlight", "floodlight", vec!["APPLIANCE".to_owned()]),
        ("frame", "frame", Vec::new()),
    ] {
        store.parts.insert(
            id.to_owned(),
            cdda_content::vehicles::PartSpec {
                id: id.to_owned(),
                item: item.to_owned(),
                durability: 40,
                flags: flags.into_iter().collect(),
                ..cdda_content::vehicles::PartSpec::default()
            },
        );
    }
    let holder = cdda_sim::singletons::singleton::<
        cdda_sim::vehicles::VehicleStore,
        cdda_sim::vehicles::TheVehicleStore,
    >(&mut world);
    world.entity_mut(holder).insert(store);
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_lamp".to_owned(),
            group: "build_lamp".to_owned(),
            time: 1_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: vec![cdda_sim::item_registry::Alternatives(vec![(lamp, 1)])],
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: vec!["done_appliance".to_owned()],
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    let held = world
        .spawn((
            cdda_sim::GroundItem {
                kind: lamp,
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::creature::Carried(mason),
        ))
        .id();
    let lamp_build = cdda_sim::constructions::id_of(&world, "constr_lamp").expect("the lamp build");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, lamp_build),
        "**the lamp is in his hands**"
    );
    let partial = cdda_sim::constructions::partial_at(&world, (6, 0, 0)).expect("the record");
    assert_eq!(
        partial.components,
        vec![(lamp, 1)],
        "**and the record keeps what it spent**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**the work is done**"
    );
    let appliance =
        cdda_sim::vehicles::at(&world, (6, 0, 0)).expect("**an appliance stands there**");
    let hull = world
        .get::<cdda_sim::vehicles::Vehicle>(appliance)
        .expect("it is a vehicle");
    assert_eq!(hull.parts.len(), 1, "**of one part**");
    assert_eq!(
        hull.parts.first().map(|part| part.part.as_str()),
        Some("ap_standing_lamp"),
        "**the part made of the lamp**"
    );
    assert!(
        cdda_sim::constructions::partial_at(&world, (6, 0, 0)).is_none(),
        "**and the record is gone**"
    );
    assert!(
        world.get_entity(held).is_err(),
        "**the item became the appliance, it is not still in a hand**"
    );
}

/// **A mark is a trap**: the two constructions that only mark a tile leave a trap on it.
///
/// Reference: `construct::done_mark_firewood` and `construct::done_mark_practice_target` (`construction.cpp:2038-2046`), each a single `trap_set` - the firewood source and the practice
/// target. The port has traps on squares already, so the rule is the one line the reference is.
#[test]
fn a_mark_is_a_trap_on_the_tile() {
    let mut world = World::new();
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_mark_firewood".to_owned(),
            group: "mark_firewood".to_owned(),
            time: 1_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: vec!["done_mark_firewood".to_owned()],
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    let mark = cdda_sim::constructions::id_of(&world, "constr_mark_firewood").expect("the mark");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, mark),
        "**a mark needs nothing in hand**"
    );
    assert!(
        cdda_sim::square::trap_at(&world, (6, 0, 0)).is_none(),
        "**and leaves nothing behind while it is being made**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**the mark is made**"
    );
    assert_eq!(
        cdda_sim::square::trap_at(&world, (6, 0, 0)).as_deref(),
        Some("firewood_source"),
        "**and the tile says what it is for**"
    );
}

/// **Taking a tile apart leaves what the tile says it leaves.**
///
/// Reference: `construct::done_deconstruct` (`construction.cpp:1798-1856`), the terrain half: the tile's own `deconstruct` gives what it becomes (`ter_set`) and what it drops, and the
/// reference spawns the drop before changing the tile. The port's version is the same two steps in the same order, read from the `deconstruct` block the terrain dump now records.
#[test]
fn taking_a_tile_apart_leaves_its_drop_and_its_new_ground() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_wall".to_owned(), 3), ("t_floor".to_owned(), 9)],
    );
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "2x4",
            volume_ml: 1_000,
            weight_g: 500,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 4.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    cdda_sim::terrain_types::set_deconstructs(
        &mut world,
        [(
            "t_wall".to_owned(),
            cdda_content::terrain::Deconstruct {
                set: Some("t_floor".to_owned()),
                drop: vec![("2x4".to_owned(), 2)],
                above: false,
                skill: None,
            },
        )],
    );
    let wall = cdda_sim::terrain_types::code_of(&world, "t_wall").expect("the wall");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), wall);
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_take_apart".to_owned(),
            group: "take_apart".to_owned(),
            time: 1_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: vec!["done_deconstruct".to_owned()],
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    let take_apart =
        cdda_sim::constructions::id_of(&world, "constr_take_apart").expect("the takedown");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, take_apart),
        "**taking a wall apart needs nothing in hand**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**and the takedown is work like any other**"
    );
    let floor = cdda_sim::terrain_types::code_of(&world, "t_floor").expect("the floor");
    assert_eq!(
        cdda_sim::square::terrain_at(&world, (6, 0, 0)),
        Some(floor),
        "**the wall is the floor the tile says it becomes**"
    );
    // **And what it drops is on the ground where it fell**: the block says two 2x4s, which the drop call places as one stack on the square.
    let plank = cdda_sim::item_registry::id_of(&mut world, "2x4").expect("the 2x4");
    let mut query = world.query::<(&cdda_sim::GroundItem, &cdda_sim::Position)>();
    let on_the_floor: Vec<i32> = query
        .iter(&world)
        .filter(|(item, at)| item.kind == plank && (at.x, at.y, at.z) == (6, 0, 0))
        .map(|(item, _)| item.charges)
        .collect();
    assert_eq!(
        on_the_floor,
        vec![2],
        "**two 2x4s, as the tile's own block says**"
    );
}

/// **A cupboard comes apart before the floor it stands on does.**
///
/// Reference: `construct::done_deconstruct` (`construction.cpp:1816-1823`) takes the **furniture** when one stands on the square and only falls through to the terrain when none
/// does. The furniture's own record names what it becomes - an empty `furn_set` leaves nothing standing, which the port writes as code zero - and what it drops.
#[test]
fn furniture_comes_apart_before_the_floor() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(&mut world, [("t_floor".to_owned(), 9)]);
    cdda_sim::furniture_types::set_types(
        &mut world,
        [("f_cupboard".to_owned(), 4), ("f_bookcase".to_owned(), 5)],
    );
    cdda_sim::furniture_types::set_deconstructs(
        &mut world,
        [
            (
                "f_cupboard".to_owned(),
                cdda_content::terrain::Deconstruct {
                    set: Some("f_bookcase".to_owned()),
                    drop: vec![("2x4".to_owned(), 3)],
                    above: false,
                    skill: None,
                },
            ),
            (
                "f_bookcase".to_owned(),
                cdda_content::terrain::Deconstruct {
                    // **Nothing left standing**: the reference's empty `furn_set` is `furn_str_id::NULL_ID()`, which the port writes as code zero.
                    set: None,
                    drop: vec![("nail".to_owned(), 7)],
                    above: false,
                    skill: None,
                },
            ),
        ],
    );
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "2x4",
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
                id: "nail",
                volume_ml: 10,
                weight_g: 5,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 1.0,
                to_hit: 0,
            },
        ],
    );
    let floor = cdda_sim::terrain_types::code_of(&world, "t_floor").expect("the floor");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), floor);
    let cupboard = cdda_sim::furniture_types::code_of(&world, "f_cupboard").expect("the cupboard");
    cdda_sim::square::set_furniture(&mut world, (6, 0, 0), cupboard);
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_take_apart".to_owned(),
            group: "take_apart".to_owned(),
            time: 1_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: vec!["done_deconstruct".to_owned()],
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    let take_apart =
        cdda_sim::constructions::id_of(&world, "constr_take_apart").expect("the takedown");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, take_apart),
        "**the cupboard is what is being taken apart**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**and the work finishes**"
    );
    // **The cupboard is the bookcase the record names**, and the floor is untouched.
    let bookcase = cdda_sim::furniture_types::code_of(&world, "f_bookcase").expect("the bookcase");
    assert_eq!(
        cdda_sim::square::furniture_at(&world, (6, 0, 0)),
        Some(bookcase),
        "**a cupboard becomes the bookcase its record names**"
    );
    assert_eq!(
        cdda_sim::square::terrain_at(&world, (6, 0, 0)),
        Some(floor),
        "**and the floor it stood on is still there**"
    );
    // **And what it dropped is on the ground**: three 2x4s.
    let plank = cdda_sim::item_registry::id_of(&mut world, "2x4").expect("the 2x4");
    let mut query = world.query::<(&cdda_sim::GroundItem, &cdda_sim::Position)>();
    let dropped: Vec<(cdda_sim::ItemTypeId, i32)> = query
        .iter(&world)
        .filter(|(_, at)| (at.x, at.y, at.z) == (6, 0, 0))
        .map(|(item, _)| (item.kind, item.charges))
        .collect();
    assert_eq!(dropped, vec![(plank, 3)], "**three 2x4s and nothing else**");
    // **Taking the bookcase apart leaves nothing standing**, which is the empty `furn_set`'s meaning.
    let bookcase_build = cdda_sim::constructions::id_of(&world, "constr_take_apart").expect("it");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, bookcase_build),
        "**the bookcase is next**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**and it comes apart**"
    );
    assert!(
        cdda_sim::square::furniture_at(&world, (6, 0, 0)).is_none(),
        "**with nothing left standing**"
    );
}

/// **Boarding a window leaves the curtains and the rod behind.**
///
/// Reference: `construct::done_window_curtains` (`construction.cpp:2008-2018`) spawns four nails, two sheets, a stick and a string where the worker stands. The worker stands on the
/// square it works, which is where the port puts them.
#[test]
fn boarding_a_window_hands_back_the_curtains() {
    let mut world = World::new();
    let kinds = ["nail", "sheet", "stick", "string_36"];
    let mut registry = Vec::new();
    for id in kinds {
        registry.push(cdda_sim::item_registry::Kind {
            id,
            volume_ml: 100,
            weight_g: 50,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 1.0,
            to_hit: 0,
        });
    }
    cdda_sim::item_registry::set_item_types(&mut world, &registry);
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_board_up".to_owned(),
            group: "board_up".to_owned(),
            time: 1_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: vec!["done_window_curtains".to_owned()],
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    let board_up = cdda_sim::constructions::id_of(&world, "constr_board_up").expect("the boarding");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, board_up),
        "**boarding up needs nothing in hand**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**and the window is boarded**"
    );
    // **Four nails, two sheets, a stick and a string**, by kind, all on the square.
    let mut found: Vec<(String, i32)> = Vec::new();
    for id in kinds {
        let kind = cdda_sim::item_registry::id_of(&mut world, id).expect("the kind");
        let mut query = world.query::<(&cdda_sim::GroundItem, &cdda_sim::Position)>();
        let charges: i32 = query
            .iter(&world)
            .filter(|(item, at)| item.kind == kind && (at.x, at.y, at.z) == (6, 0, 0))
            .map(|(item, _)| item.charges)
            .sum();
        found.push((id.to_owned(), charges));
    }
    assert_eq!(
        found,
        vec![
            ("nail".to_owned(), 4),
            ("sheet".to_owned(), 2),
            ("stick".to_owned(), 1),
            ("string_36".to_owned(), 1),
        ],
        "**the curtains and the rod, in the numbers the reference gives**"
    );
}

/// **A dug grave is a closed coffin**, which is the whole of what the no-spawn rule writes.
///
/// Reference: `construct::done_dig_grave_nospawn` (`construction.cpp:1953-1958`): the furniture becomes `f_coffin_c`, and the reference sends an `exhumes_grave` event - the port has
/// no event bus, so that half is declared rather than imitated.
#[test]
fn a_dug_grave_is_a_closed_coffin() {
    let mut world = World::new();
    cdda_sim::furniture_types::set_types(&mut world, [("f_coffin_c".to_owned(), 11)]);
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "constr_dig_grave".to_owned(),
            group: "dig_grave".to_owned(),
            time: 1_000,
            pre_terrain: Vec::new(),
            post_terrain: None,
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: vec!["done_dig_grave_nospawn".to_owned()],
        }],
    );
    let mason = cdda_sim::creature::spawn_creature(&mut world, "Mason", (5, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, mason, "mason");
    let dig = cdda_sim::constructions::id_of(&world, "constr_dig_grave").expect("the grave");
    assert!(
        cdda_sim::constructions::begin(&mut world, (6, 0, 0), mason, dig),
        "**digging needs nothing in hand**"
    );
    assert!(
        cdda_sim::constructions::work(&mut world, (6, 0, 0), 1_000),
        "**and the grave is dug**"
    );
    let coffin = cdda_sim::furniture_types::code_of(&world, "f_coffin_c").expect("the coffin");
    assert_eq!(
        cdda_sim::square::furniture_at(&world, (6, 0, 0)),
        Some(coffin),
        "**a closed coffin stands where the grave was dug**"
    );
}
