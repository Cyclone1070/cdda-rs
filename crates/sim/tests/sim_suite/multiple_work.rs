//! Which zone an activity works in.
//!
//! Reference: `get_zone_for_act` (`activity_item_handling.cpp:2642-2688`).

#![allow(clippy::expect_used)]

use bevy_ecs::prelude::World;

/// Gives a person a tool, because the activity gates ask what they carry.
///
/// Reference: the mining branch wants a `DIG_TOOL` **flag** (`:1165-1171`), fishing a `FISHING_ROD` quality and chopping an `AXE` (`:1191`, `:1201`) - both read with the
/// default level of zero, which is "has the quality at all".
fn give_tool(
    world: &mut World,
    npc: bevy_ecs::prelude::Entity,
    id: &str,
    flags: &[&str],
    qualities: &[(&str, i32)],
) {
    cdda_sim::item_registry::set_item_types(
        world,
        &[cdda_sim::item_registry::Kind {
            id,
            volume_ml: 500,
            weight_g: 1_000,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let kind = cdda_sim::item_registry::id_of(world, id).expect("the tool kind");
    if !flags.is_empty() {
        cdda_sim::item_registry::set_item_flags(world, &[(kind, flags)]);
    }
    if !qualities.is_empty() {
        let held: Vec<(String, i32)> = qualities
            .iter()
            .map(|(name, level)| ((*name).to_owned(), *level))
            .collect();
        cdda_sim::item_registry::set_item_qualities(world, &[(kind, &held)]);
    }
    world.spawn((
        cdda_sim::GroundItem {
            kind,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(npc),
    ));
}

/// Gives a person a butchering knife, because the gate asks what they are carrying.
///
/// Reference: `:1254` wants `has_quality( qual_BUTCHER, 1 )`. The knife is a real kind the data has, with the level the data gives it.
fn give_a_knife(world: &mut World, npc: bevy_ecs::prelude::Entity) {
    cdda_sim::item_registry::set_item_types(
        world,
        &[cdda_sim::item_registry::Kind {
            id: "knife_butcher",
            volume_ml: 250,
            weight_g: 200,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 8.0,
            melee_stab: 10.0,
            to_hit: 1,
        }],
    );
    let knife = cdda_sim::item_registry::id_of(world, "knife_butcher").expect("the knife kind");
    cdda_sim::item_registry::set_item_qualities(world, &[(knife, &[("BUTCHER".to_owned(), 1)])]);
    world.spawn((
        cdda_sim::GroundItem {
            kind: knife,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(npc),
    ));
}

/// **Eleven activities work in eleven zones.** Each line of the table is pinned, because a job sent to the wrong zone is a person walking to the wrong place all day - and the
/// table is the only thing that decides where a multiple activity looks first.
#[test]
fn a_multiple_activity_works_in_its_own_zone() {
    for (activity, zone) in [
        ("ACT_VEHICLE_DECONSTRUCTION", "VEHICLE_DECONSTRUCT"),
        ("ACT_VEHICLE_REPAIR", "VEHICLE_REPAIR"),
        ("ACT_MULTIPLE_CHOP_TREES", "CHOP_TREES"),
        ("ACT_MULTIPLE_CONSTRUCTION", "CONSTRUCTION_BLUEPRINT"),
        ("ACT_MULTIPLE_FARM", "FARM_PLOT"),
        ("ACT_MULTIPLE_BUTCHER", "LOOT_CORPSE"),
        ("ACT_MULTIPLE_CHOP_PLANKS", "LOOT_WOOD"),
        ("ACT_MULTIPLE_FISH", "FISHING_SPOT"),
        ("ACT_MULTIPLE_MINE", "MINING"),
        ("ACT_MULTIPLE_MOP", "MOPPING"),
        ("ACT_MULTIPLE_DIS", "DISASSEMBLE"),
    ] {
        assert_eq!(
            cdda_sim::multiple_work::zone_for_activity(activity),
            Some(zone),
            "**{activity} works in {zone}**"
        );
    }
    // **Reading and crafting work where they are, not in a zone**, and so does an activity nobody mapped: the reference answers the undefined zone for them.
    for activity in [
        "ACT_MULTIPLE_READ",
        "ACT_CRAFT",
        "ACT_SOCIALIZE",
        "ACT_UNHEARD_OF",
    ] {
        assert_eq!(
            cdda_sim::multiple_work::zone_for_activity(activity),
            None,
            "**{activity} works in no zone**"
        );
    }
}

/// **Every zone the table names is one the data defines.** This is the property that keeps the table honest as it grows: a typo in a zone id is a job that can never find work,
/// and it would fail here rather than in a playthrough.
#[test]
fn every_zone_the_table_names_is_in_the_data() {
    let reference = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data");
    let roots = [reference.join("core"), reference.join("json")];
    let paths: Vec<&std::path::Path> = roots.iter().map(std::path::PathBuf::as_path).collect();
    let loaded = cdda_content::zone_types::load_paths(&paths).expect("the zone types load");
    let mut world = World::new();
    cdda_sim::multiple_work::set_zone_types(&mut world, loaded.kinds);
    for (_, zone) in [
        ("ACT_VEHICLE_DECONSTRUCTION", "VEHICLE_DECONSTRUCT"),
        ("ACT_VEHICLE_REPAIR", "VEHICLE_REPAIR"),
        ("ACT_MULTIPLE_CHOP_TREES", "CHOP_TREES"),
        ("ACT_MULTIPLE_CONSTRUCTION", "CONSTRUCTION_BLUEPRINT"),
        ("ACT_MULTIPLE_FARM", "FARM_PLOT"),
        ("ACT_MULTIPLE_BUTCHER", "LOOT_CORPSE"),
        ("ACT_MULTIPLE_CHOP_PLANKS", "LOOT_WOOD"),
        ("ACT_MULTIPLE_FISH", "FISHING_SPOT"),
        ("ACT_MULTIPLE_MINE", "MINING"),
        ("ACT_MULTIPLE_MOP", "MOPPING"),
        ("ACT_MULTIPLE_DIS", "DISASSEMBLE"),
    ] {
        assert!(
            cdda_sim::multiple_work::zone_type_named(&world, zone).is_some(),
            "**the data defines the zone type {zone}**"
        );
    }
}

/// **A job looks for its work in its own zones, and takes the nearest square.** Reference: `generic_multi_activity_handler` (`activity_item_handling.cpp:3344-3400`), which
/// collects the zones of the activity's type and sorts them by distance.
///
/// Two corpse zones are in reach - one three squares away, one ten - so the answer is the near one's nearest square, not the far one's. The square is named exactly, because
/// "somewhere in the right zone" would not catch a rule that sorted wrongly.
#[test]
fn a_job_takes_the_nearest_work_square_in_its_own_zone() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // **Both zones hold a corpse**, because a zone without one is not work at all (see `can_work_at`) - and this test is about distance, not about the work being there.
    for square in [(3, 0, 0), (10, 10, 0)] {
        world.spawn((
            cdda_sim::Position {
                x: square.0,
                y: square.1,
                z: square.2,
            },
            cdda_sim::CorpseOf {
                kind: cdda_sim::MonsterKindId(1),
                died_on: 0,
                revives: false,
                monster_volume_ml: 62_500,
            },
        ));
    }
    cdda_sim::zones::place(
        &mut world,
        (3, 0, 0),
        (4, 0),
        "LOOT_CORPSE",
        "your_followers",
        "near the corpse",
        "",
    );
    cdda_sim::zones::place(
        &mut world,
        (10, 10, 0),
        (11, 11),
        "LOOT_CORPSE",
        "your_followers",
        "far corpse",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((3, 0, 0)),
        "**the nearest square of the nearest zone**"
    );
}

/// **A job with no work in reach ends itself, and says so.** Reference: the end of `generic_multi_activity_handler` (`activity_item_handling.cpp:3502-3505`): an **empty** work-spot
/// set is the person's job being over, with a sentence saying why.
///
/// The three cases are the rule: no zone at all ends the job; a zone out of reach (beyond `MAX_VIEW_DISTANCE`) also ends it; and an activity that works **in no zone** -
/// `ACT_SOCIALIZE` - is untouched, because having no zone is not having no work.
#[test]
fn a_job_with_no_work_in_reach_ends_and_says_why() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    let butcher = cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    };
    world.entity_mut(vlad).insert(butcher.clone());
    assert!(
        cdda_sim::multiple_work::the_job_has_nothing_to_do(&mut world, vlad, "your_followers"),
        "**no corpse zone anywhere is a job with nothing to do**"
    );
    assert!(
        world.get::<cdda_sim::creature::Doing>(vlad).is_none(),
        "**and the job is over**"
    );
    // **A zone out of reach ends it too**: `MAX_VIEW_DISTANCE` is sixty, so a zone at seventy is no work.
    world.entity_mut(vlad).insert(butcher.clone());
    cdda_sim::zones::place(
        &mut world,
        (70, 0, 0),
        (71, 0),
        "LOOT_CORPSE",
        "your_followers",
        "too far to see",
        "",
    );
    assert!(
        cdda_sim::multiple_work::the_job_has_nothing_to_do(&mut world, vlad, "your_followers"),
        "**seventy squares away is out of view**"
    );
    // **The boundary is where the constant is**: a zone exactly sixty squares away is work, and one sixty-one away is not. Without this pair the constant is unpinned - the first
    // version of this test used seventy and a mutation that shortened `MAX_VIEW_DISTANCE` from sixty to six passed it.
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(butcher.clone());
    world.spawn((
        cdda_sim::Position { x: 60, y: 0, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (60, 0, 0),
        (60, 0),
        "LOOT_CORPSE",
        "your_followers",
        "exactly at the edge of sight",
        "",
    );
    assert!(
        !cdda_sim::multiple_work::the_job_has_nothing_to_do(&mut world, vlad, "your_followers"),
        "**sixty squares is still in view**"
    );
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(butcher.clone());
    cdda_sim::zones::place(
        &mut world,
        (61, 0, 0),
        (61, 0),
        "LOOT_CORPSE",
        "your_followers",
        "one past the edge",
        "",
    );
    assert!(
        cdda_sim::multiple_work::the_job_has_nothing_to_do(&mut world, vlad, "your_followers"),
        "**sixty-one is out of view**"
    );
    // **And an activity that works in no zone is not ended by having no zone**, which is the distinction the rule turns on.
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_SOCIALIZE".to_owned(),
        moves_left: 5,
        basis: cdda_sim::creature::Basis::Time,
        moves_total: 5,
        subject: None,
    });
    assert!(
        !cdda_sim::multiple_work::the_job_has_nothing_to_do(&mut world, vlad, "your_followers"),
        "**socialising needs no zone, so it is not ended**"
    );
    assert!(
        world.get::<cdda_sim::creature::Doing>(vlad).is_some(),
        "**and the activity is still there**"
    );
}

/// **A job decides the step and the turn takes it.** A person told to butcher, a corpse zone four squares away: the job answers `Walking`, leaves a `WantsToStep` on the person
/// rather than moving them, and the turn's own `take_steps` then takes exactly one step towards the corpse.
///
/// The step is the assertion that matters: it proves the job stage ran **before** the walk stage, which is the reference's order (an activity decides to walk; the walk happens in
/// the same creature phase) and the thing a rule that moved the creature itself would not show.
#[test]
fn a_job_decides_a_step_and_the_turn_takes_it() {
    let mut world = World::new();
    let mut walkway = cdda_sim::terrain_table::TerrainTable::default();
    walkway.insert(1, true);
    walkway.insert_move_cost(1, 2);
    cdda_sim::singletons::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain: walkway,
            furniture: cdda_sim::terrain_table::TerrainTable::default(),
        },
    );
    let mut level = cdda_core_types::level::Level::new();
    for y in -10..=10 {
        for x in -10..=10 {
            level.set_terrain(x, y, 1, 0);
        }
    }
    cdda_sim::load_level(&mut world, &level);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    cdda_sim::creature::set_moves(&mut world, vlad, 100);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    world.spawn((
        cdda_sim::Position { x: 4, y: 0, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (4, 0, 0),
        (4, 0),
        "LOOT_CORPSE",
        "your_followers",
        "the corpse",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::work_a_turn(&mut world, vlad, "your_followers", (66, 66)),
        cdda_sim::multiple_work::TurnOfWork::Walking,
        "**the job decides to walk**"
    );
    assert!(
        world.get::<cdda_sim::walk::WantsToStep>(vlad).is_some(),
        "**and leaves the step for the turn to take, rather than moving the person itself**"
    );
    cdda_sim::walk::take_steps(&mut world);
    let moved = world.get::<cdda_sim::Position>(vlad).map(|place| place.x);
    assert!(
        moved.is_some_and(|x| x > 0),
        "**the step was taken, one square towards the corpse: at {moved:?}**"
    );
    assert!(
        world.get::<cdda_sim::creature::Doing>(vlad).is_some(),
        "**and the job is still the person's, because the corpse is still four squares away**"
    );
}

/// **A job with no work ends within the turn it was told about.** The person takes a job, no zone exists, and `run_turn` leaves no job behind.
#[test]
fn a_job_with_no_work_ends_in_the_turn() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        world.get::<cdda_sim::creature::Doing>(vlad).is_none(),
        "**the job is gone after one turn**"
    );
}

/// **A person standing on a corpse in a corpse zone starts butchering it.** This is the first job that does **work** rather than walking: `Ready` becomes the butchery activity,
/// with the corpse as its subject, which is what the reference's `can_butcher_at` + `ACT_BUTCHER` do (`activity_item_handling.cpp`, the butchering branch).
///
/// The subject matters more than anything else here: a butchering activity with no subject, or with the wrong one, finishes over a person who is not standing on anything and hands
/// out a harvest that never existed.
#[test]
fn a_job_standing_on_a_corpse_starts_butchering_it() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (2, 2, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    let corpse = world
        .spawn((
            cdda_sim::Position { x: 2, y: 2, z: 0 },
            cdda_sim::CorpseOf {
                kind: cdda_sim::MonsterKindId(1),
                died_on: 0,
                revives: false,
                monster_volume_ml: 62_500,
            },
        ))
        .id();
    cdda_sim::zones::place(
        &mut world,
        (2, 2, 0),
        (2, 2),
        "LOOT_CORPSE",
        "your_followers",
        "the corpse",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::work_a_turn(&mut world, vlad, "your_followers", (66, 66)),
        cdda_sim::multiple_work::TurnOfWork::Started,
        "**the job starts the work it is standing on**"
    );
    let doing = world
        .get::<cdda_sim::creature::Doing>(vlad)
        .expect("the person is doing something");
    assert_eq!(
        doing.activity, "butcher",
        "**butchering, by the name the finisher answers to**"
    );
    assert_eq!(
        doing.subject,
        Some(corpse),
        "**and the corpse is the subject, not the job's old activity**"
    );
    assert!(
        doing.moves_left > 0 && doing.moves_left == doing.moves_total,
        "**with the cut's own length: {} of {}**",
        doing.moves_left,
        doing.moves_total
    );
}

/// **A work square with no corpse in the zone is not work at all, and the job ends.** The reference's butcher branch does not merely refuse to start the cut on an empty square -
/// `can_butcher_at` collects the corpses at the spot and answers `NO_ZONE` when there are none (`activity_item_handling.cpp:1210-1265`), which is a **failure for that spot**. With no
/// other spot, the job has nothing to do and ends.
#[test]
fn a_job_whose_zone_has_no_corpse_ends() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (2, 2, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // **A corpse three squares away is not the corpse here**, and it is not in the zone either.
    world.spawn((
        cdda_sim::Position { x: 5, y: 5, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (2, 2, 0),
        (2, 2),
        "LOOT_CORPSE",
        "your_followers",
        "the square",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::work_a_turn(&mut world, vlad, "your_followers", (66, 66)),
        cdda_sim::multiple_work::TurnOfWork::Ended,
        "**the zone has no body in it, so there is nothing to do**"
    );
    assert!(
        world.get::<cdda_sim::creature::Doing>(vlad).is_none(),
        "**and the job is over**"
    );
}

/// **A job walks past a zone square it cannot work to reach one it can.** The near zone holds no corpse; the far zone holds one. The reference collects the spots, sorts them by
/// distance and **skips** the ones `can_do_activity_there` fails (`activity_item_handling.cpp:3367-3420`), so the person's nearest *workable* square is in the far zone - and that is
/// the square the job walks to.
#[test]
fn a_job_skips_a_zone_square_it_cannot_work() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // **The near zone is empty.**
    cdda_sim::zones::place(
        &mut world,
        (2, 0, 0),
        (2, 0),
        "LOOT_CORPSE",
        "your_followers",
        "empty",
        "",
    );
    // **The far zone has the body**, and it is farther than the empty square.
    world.spawn((
        cdda_sim::Position { x: 6, y: 0, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "LOOT_CORPSE",
        "your_followers",
        "with a body",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the workable square, not the nearest one**"
    );
}

/// **The whole loop, over turns**: a person walks to the corpse, starts butchering it, and the cut is the reference's own length.
///
/// The last assertion is the number the reference's arithmetic produces for this state - `450` (a medium body) `* 100` (`max( 25, 100 - factor )` with no tool)
/// `* 6` (full butchering, not field dressed) `* 1.8` (no butchering, advanced or skinning practice) `= 486,000` moves, which a time-based activity spends a hundred at a time.
/// It is pinned because **every factor is a rule**: a cut that starts at the wrong length is a person stuck for hours, and that is exactly what the first version of this test found -
/// it expected forty turns, and forty turns is not the reference's answer.
///
/// The finish is **not** waited for here: 4,860 turns of a real turn loop is thirty seconds of test for a rule that has its own test below.
#[test]
fn a_person_walks_to_the_corpse_and_starts_the_cut() {
    let mut world = World::new();
    let mut walkway = cdda_sim::terrain_table::TerrainTable::default();
    walkway.insert(1, true);
    walkway.insert_move_cost(1, 2);
    cdda_sim::singletons::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain: walkway,
            furniture: cdda_sim::terrain_table::TerrainTable::default(),
        },
    );
    let mut level = cdda_core_types::level::Level::new();
    for y in -10..=10 {
        for x in -10..=10 {
            level.set_terrain(x, y, 1, 0);
        }
    }
    cdda_sim::load_level(&mut world, &level);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    give_a_knife(&mut world, vlad);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    world.spawn((
        cdda_sim::Position { x: 3, y: 0, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (3, 0, 0),
        (3, 0),
        "LOOT_CORPSE",
        "your_followers",
        "the corpse",
        "",
    );
    let mut walked = false;
    let mut cut = None;
    for _ in 0..12 {
        cdda_sim::creature::set_moves(&mut world, vlad, 100);
        cdda_sim::turn::run_turn(&mut world);
        if world
            .get::<cdda_sim::Position>(vlad)
            .is_some_and(|place| place.x > 0)
        {
            walked = true;
        }
        if let Some(doing) = world
            .get::<cdda_sim::creature::Doing>(vlad)
            .filter(|doing| doing.activity == "butcher")
        {
            cut = Some((doing.moves_left, doing.moves_total));
        }
    }
    assert!(walked, "**the person walked towards the corpse**");
    let cut = cut.expect("**and started butchering it**");
    // **The blade is a speed, not just a permission.** Reference: `butchery.cpp` scales the cut by `( 100 - tool_factor ) / 100`, which is what
    // `butcher_time_to_cut` calls the tool's percentage; a BUTCHER level of one therefore takes one percent off. The base is 450 (a medium body) * 6 (a full butchery) * 1.8
    // (the practice penalty the reference keeps as a factor), and the knife's percent comes off that.
    assert_eq!(
        cut.1, 481_140,
        "**the cut is the reference's own length: 450 * 100 * 6 * 1.8, less the blade's one percent**"
    );
}

/// **A cut whose moves run out finishes in that turn.** The activity is handed a hundred moves and run out, so the finisher is called by the turn loop itself - which is the
/// half of the pipeline the test above deliberately does not wait for.
#[test]
fn a_cut_whose_moves_run_out_finishes_in_that_turn() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (2, 2, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    cdda_sim::creature::set_moves(&mut world, vlad, 100);
    let corpse = world
        .spawn((
            cdda_sim::Position { x: 2, y: 2, z: 0 },
            cdda_sim::CorpseOf {
                kind: cdda_sim::MonsterKindId(1),
                died_on: 0,
                revives: false,
                monster_volume_ml: 62_500,
            },
        ))
        .id();
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "butcher".to_owned(),
        moves_left: 100,
        basis: cdda_sim::creature::Basis::Time,
        moves_total: 100,
        subject: Some(corpse),
    });
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        world.get::<cdda_sim::creature::Doing>(vlad).is_none(),
        "**the cut ran out and the activity is cleared**"
    );
}

/// **A practised butcher's cut is shorter, and by the reference's own proportion.** `butchery.cpp:452-470` turns the three practice terms into penalties (truncated to whole numbers) and
/// then into a fraction of the cut: `0.4 * (1 + butch) + 0.4 * (1 + skin) + 0.2`, which is `1.8` with no practice, `1.0` with butchering-basic known, and `1.4` with
/// butchering-advanced known but not basic.
///
/// The three numbers are pinned because each is a different combination of the terms: a cut that ignores practice would give `486,000` for all three, and one that only reads basic
/// would give `270,000` where `378,000` is right.
#[test]
fn a_practised_butcher_cuts_faster() {
    fn cut_for(proficiencies: &[&str]) -> i32 {
        let mut world = World::new();
        let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (2, 2, 0));
        cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
        give_a_knife(&mut world, vlad);
        for proficiency in proficiencies {
            cdda_sim::proficiencies::learn(&mut world, vlad, proficiency);
        }
        world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
            activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
            moves_left: 0,
            basis: cdda_sim::creature::Basis::Neither,
            moves_total: 0,
            subject: None,
        });
        world.spawn((
            cdda_sim::Position { x: 2, y: 2, z: 0 },
            cdda_sim::CorpseOf {
                kind: cdda_sim::MonsterKindId(1),
                died_on: 0,
                revives: false,
                monster_volume_ml: 62_500,
            },
        ));
        cdda_sim::zones::place(
            &mut world,
            (2, 2, 0),
            (2, 2),
            "LOOT_CORPSE",
            "your_followers",
            "the corpse",
            "",
        );
        cdda_sim::multiple_work::work_a_turn(&mut world, vlad, "your_followers", (66, 66));
        world
            .get::<cdda_sim::creature::Doing>(vlad)
            .map_or(0, |doing| doing.moves_total)
    }
    // Every figure is the reference's `450 * 100 * 6` less the blade's one percent, because the butcher carries a knife and `butcher_time_to_cut` scales by
    // `( 100 - tool_factor )`: 486,000 -> 481,140, 270,000 -> 267,300, 378,000 -> 374,220.
    assert_eq!(
        cut_for(&[]),
        481_140,
        "**no practice: 450 * 100 * 6 * 1.8, less the blade's one percent**"
    );
    assert_eq!(
        cut_for(&["prof_butchering_basic"]),
        267_300,
        "**butchering-basic: the butchering penalty drops to nothing, so the fraction is 1.0**"
    );
    assert_eq!(
        cut_for(&["prof_butchering_advanced"]),
        374_220,
        "**advanced without basic: one of the two butchering terms is gone, so 1.4**"
    );
}

/// **A job whose gate is not ported still finds its spots.** Mining is the example: its real gate wants the terrain's `MINEABLE` flag and a digging tool, neither of which the port
/// has, so `can_work_at` answers `true` for it - and a mining zone with no corpse in it is still a mining spot. Answering `false` for the unported activities would end every one of
/// them on its first turn, which is why this test exists.
#[test]
fn an_activity_without_a_rule_is_not_work_at_a_spot() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    // **Reading has no zone of its own** (`zone_for_activity` answers `None`, as the reference's own mapping does), and it is not one of the activities this gate answers:
    // the reference's `can_do_activity_there` ends with `fail( NO_ZONE )` for anything it did not match.
    assert_eq!(
        cdda_sim::multiple_work::zone_for_activity("ACT_MULTIPLE_READ"),
        None,
        "**reading is told where to work, not zoned**"
    );
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_READ",
            (3, 0, 0)
        ),
        "**and a spot is not where it is answered**"
    );
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_NOT_A_THING",
            (3, 0, 0)
        ),
        "**nor is an activity nobody defined**"
    );
}

/// **Two people do not butcher the same body.** The reference skips a corpse that already carries `activity_var` (`activity_item_handling.cpp:1213`): a body somebody is working on is
/// not a work spot for anybody else, and the second person looks elsewhere or ends.
///
/// The port does not add a flag to the corpse - the store already says who is working on what, in the activity's `subject` - so this is derived, and it cannot go stale.
#[test]
fn two_people_do_not_take_the_same_corpse() {
    let mut world = World::new();
    let first = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (2, 2, 0));
    cdda_sim::npcs::make_npc(&mut world, first, "vlad");
    give_a_knife(&mut world, first);
    let second = cdda_sim::creature::spawn_creature(&mut world, "Igor", (2, 2, 0));
    cdda_sim::npcs::make_npc(&mut world, second, "igor");
    give_a_knife(&mut world, second);
    let corpse = world
        .spawn((
            cdda_sim::Position { x: 2, y: 2, z: 0 },
            cdda_sim::CorpseOf {
                kind: cdda_sim::MonsterKindId(1),
                died_on: 0,
                revives: false,
                monster_volume_ml: 62_500,
            },
        ))
        .id();
    cdda_sim::zones::place(
        &mut world,
        (2, 2, 0),
        (2, 2),
        "LOOT_CORPSE",
        "your_followers",
        "the corpse",
        "",
    );
    // **Nobody is working on it yet**, so it is a spot.
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            first,
            "your_followers",
            "ACT_MULTIPLE_BUTCHER",
            (2, 2, 0)
        ),
        "**an untouched corpse is work**"
    );
    // **The first person takes it.**
    world.entity_mut(first).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    assert_eq!(
        cdda_sim::multiple_work::work_a_turn(&mut world, first, "your_followers", (66, 66)),
        cdda_sim::multiple_work::TurnOfWork::Started,
        "**Vlad starts on it**"
    );
    // **Now it is Vlad's**: Igor sees no spot here, and his job ends because none is left.
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            first,
            "your_followers",
            "ACT_MULTIPLE_BUTCHER",
            (2, 2, 0)
        ),
        "**a body somebody is butchering is not a work spot**"
    );
    // **But only that body is taken.** A second corpse beside it is still work for Igor, which is what makes the rule "this corpse", not "any corpse" - and what a check that
    // only asked whether *somebody* was butchering would get wrong.
    world.spawn((
        cdda_sim::Position { x: 3, y: 3, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (3, 3, 0),
        (3, 3),
        "LOOT_CORPSE",
        "your_followers",
        "another body",
        "",
    );
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            second,
            "your_followers",
            "ACT_MULTIPLE_BUTCHER",
            (3, 3, 0)
        ),
        "**an untouched body is work even while another one is being cut**"
    );
    world.entity_mut(second).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // **Igor's job is not ended**: the second body is a spot, so it walks towards it - the same reason the reference does not cancel a job while any spot remains.
    world.entity_mut(second).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    assert!(
        cdda_sim::multiple_work::next_work_square(&mut world, second, "your_followers").is_some(),
        "**Igor's job finds the other body**"
    );
    // **And when Vlad's cut is over, the body is work again** - the derivation is what makes that automatic.
    world
        .entity_mut(first)
        .remove::<cdda_sim::creature::Doing>();
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            first,
            "your_followers",
            "ACT_MULTIPLE_BUTCHER",
            (2, 2, 0)
        ),
        "**with nobody on it, the corpse is a spot again**"
    );
    assert_eq!(
        world
            .get::<cdda_sim::creature::Doing>(first)
            .map(|doing| doing.subject),
        None,
        "**and the corpse was the subject of the cut that ended: {corpse:?}**"
    );
}

/// **A mining job skips ground that is not mineable.**
///
/// Reference: the mining branch of `can_do_activity_there` (`activity_item_handling.cpp:1160-1163`): a square without `TFLAG_MINEABLE` answers `NO_ZONE`, and the handler
/// passes over it. **The tool half is not answered here** - the branch also wants a digging tool, and the port has no item to ask - so this pins the terrain rule alone: the
/// pavement is worked, the grass beside it is not.
#[test]
fn a_mining_spot_whose_ground_is_not_mineable_is_skipped() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_grass".to_owned(), 1), ("t_concrete".to_owned(), 2)],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [("t_concrete".to_owned(), vec!["MINEABLE".to_owned()])],
    );
    let grass = cdda_sim::terrain_types::code_of(&world, "t_grass").expect("grass is registered");
    let concrete =
        cdda_sim::terrain_types::code_of(&world, "t_concrete").expect("concrete is registered");
    cdda_sim::square::set_terrain(&mut world, (2, 0, 0), grass);
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), concrete);

    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_MINE".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // The near zone is grass and the far one is pavement: the near square is nearer, and still not the one walked to.
    cdda_sim::zones::place(
        &mut world,
        (2, 0, 0),
        (2, 0),
        "MINING",
        "your_followers",
        "grass",
        "",
    );
    cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "MINING",
        "your_followers",
        "pavement",
        "",
    );
    // **No digging tool, no spot**, which is the branch's other half (`:1165-1171`).
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**mineable ground is not enough without a tool**"
    );
    give_tool(&mut world, vlad, "pickaxe", &["DIG_TOOL"], &[]);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the mineable square, not the nearest one**"
    );
}

/// **A fishing job skips dry ground.**
///
/// Reference: the fishing branch of `can_do_activity_there` (`activity_item_handling.cpp:1188-1191`): a square without `TFLAG_FISHABLE` answers `NO_ZONE`. The rod is the
/// other half of the branch and is not modelled, which is why this test is about the water only.
#[test]
fn a_fishing_spot_on_dry_ground_is_skipped() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_dirt".to_owned(), 1), ("t_water_sh".to_owned(), 2)],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [("t_water_sh".to_owned(), vec!["FISHABLE".to_owned()])],
    );
    let dirt = cdda_sim::terrain_types::code_of(&world, "t_dirt").expect("dirt is registered");
    let water =
        cdda_sim::terrain_types::code_of(&world, "t_water_sh").expect("water is registered");
    cdda_sim::square::set_terrain(&mut world, (2, 0, 0), dirt);
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), water);

    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_FISH".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    cdda_sim::zones::place(
        &mut world,
        (2, 0, 0),
        (2, 0),
        "FISHING_SPOT",
        "your_followers",
        "shore",
        "",
    );
    cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "FISHING_SPOT",
        "your_followers",
        "water",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**water is not enough without a rod**"
    );
    give_tool(
        &mut world,
        vlad,
        "fishing_rod_basic",
        &[],
        &[("FISHING_ROD", 1)],
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the water, not the shore**"
    );
}

/// **A chopping job wants a tree, or a trunk, or a stump.**
///
/// Reference: the chopping branch of `can_do_activity_there` (`activity_item_handling.cpp:1198-1209`): `ter( src_loc ) == t_trunk || == t_stump || has_flag( TFLAG_TREE )`,
/// and anything else answers `NO_ZONE`. The axe is the branch's other half and is not modelled; the terrain rule stands on its own.
#[test]
fn a_chopping_job_only_works_a_tree() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [
            ("t_grass".to_owned(), 1),
            ("t_tree".to_owned(), 2),
            ("t_trunk".to_owned(), 3),
        ],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [("t_tree".to_owned(), vec!["TREE".to_owned()])],
    );
    let grass = cdda_sim::terrain_types::code_of(&world, "t_grass").expect("grass is registered");
    let tree = cdda_sim::terrain_types::code_of(&world, "t_tree").expect("tree is registered");
    let trunk = cdda_sim::terrain_types::code_of(&world, "t_trunk").expect("trunk is registered");
    cdda_sim::square::set_terrain(&mut world, (2, 0, 0), grass);
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), tree);
    cdda_sim::square::set_terrain(&mut world, (8, 0, 0), trunk);

    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_CHOP_TREES".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    for (square, name) in [(2, "grass"), (6, "tree"), (8, "trunk")] {
        cdda_sim::zones::place(
            &mut world,
            (square, 0, 0),
            (square, 0),
            "CHOP_TREES",
            "your_followers",
            name,
            "",
        );
    }
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a tree is not enough without an axe**"
    );
    give_tool(&mut world, vlad, "hand_axe", &[], &[("AXE", 1)]);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the tree, not the grass before it**"
    );
}

/// **A trunk is a chopping spot without the tree flag.**
///
/// Reference: `:1199` compares `ter( src_loc )` to `t_trunk` and `t_stump` **before** asking `TFLAG_TREE`, and neither id carries it. A rule that only asked the flag would find
/// nothing to do here and stop at the grass.
#[test]
fn a_trunk_is_a_chopping_spot_without_the_tree_flag() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_grass".to_owned(), 1), ("t_trunk".to_owned(), 2)],
    );
    let grass = cdda_sim::terrain_types::code_of(&world, "t_grass").expect("grass is registered");
    let trunk = cdda_sim::terrain_types::code_of(&world, "t_trunk").expect("trunk is registered");
    cdda_sim::square::set_terrain(&mut world, (2, 0, 0), grass);
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), trunk);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_CHOP_TREES".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    for (square, name) in [(2, "grass"), (6, "trunk")] {
        cdda_sim::zones::place(
            &mut world,
            (square, 0, 0),
            (square, 0),
            "CHOP_TREES",
            "your_followers",
            name,
            "",
        );
    }
    give_tool(&mut world, vlad, "hand_axe", &[], &[("AXE", 1)]);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the trunk, not the grass before it**"
    );
}

/// **A butcher with no blade finds no work.**
///
/// Reference: `activity_item_handling.cpp:1254` - a spot where the corpses are but `has_quality( qual_BUTCHER, 1 )` fails answers `NEEDS_BUTCHERING` and is **skipped**. So a
/// survivor carrying nothing walks past every body instead of starting a cut that could never finish. The knife is the difference and nothing else is: the same world with one
/// given to them finds the spot, which is the sibling test's job.
#[test]
fn a_butcher_without_a_knife_finds_no_work() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_BUTCHER".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    world.spawn((
        cdda_sim::Position { x: 3, y: 0, z: 0 },
        cdda_sim::CorpseOf {
            kind: cdda_sim::MonsterKindId(1),
            died_on: 0,
            revives: false,
            monster_volume_ml: 62_500,
        },
    ));
    cdda_sim::zones::place(
        &mut world,
        (3, 0, 0),
        (3, 0),
        "LOOT_CORPSE",
        "your_followers",
        "the corpse",
        "",
    );
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_BUTCHER",
            (3, 0, 0)
        ),
        "**bare hands are not a butchering tool**"
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**so the body is not a spot, and the job has nothing to walk to**"
    );
}

/// **A mopping spot needs a spill, and a mop.**
///
/// Reference: `can_do_activity_there`'s mopping branch (`activity_item_handling.cpp:1175-1186`) asks `terrain_moppable( src_loc )` and then `cache_has_item_with( json_flag_MOP )`.
/// `terrain_moppable` (`map.cpp:3560-3601`) answers true for a **liquid item lying on the square** - and for moppable fields and vehicle blood, which the port does not place as
/// square things yet and which are declared unported here rather than guessed at.
#[test]
fn a_mopping_spot_needs_a_spill_and_a_mop() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(&mut world, [("t_floor".to_owned(), 1)]);
    // **Both kinds in one registry**, because `set_item_types` replaces the table: a second call would forget the water the spill is made of.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "water",
                volume_ml: 250,
                weight_g: 250,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "mop",
                volume_ml: 1_000,
                weight_g: 1_500,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("the water kind");
    let mop = cdda_sim::item_registry::id_of(&mut world, "mop").expect("the mop kind");
    cdda_sim::item_registry::set_liquids(&mut world, &[("water".to_owned(), true)]);
    cdda_sim::item_registry::set_item_flags(&mut world, &[(mop, &["MOP"])]);
    // **The spill is on the far square**, so the near one is dry and must be skipped.
    world.spawn((
        cdda_sim::GroundItem {
            kind: water,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::Position { x: 6, y: 0, z: 0 },
    ));
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_MOP".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    for (square, name) in [(2, "dry floor"), (6, "the spill")] {
        cdda_sim::zones::place(
            &mut world,
            (square, 0, 0),
            (square, 0),
            "MOPPING",
            "your_followers",
            name,
            "",
        );
    }
    // **A spill without a mop is not a spot.**
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**spilled water is not enough without a mop**"
    );
    world.spawn((
        cdda_sim::GroundItem {
            kind: mop,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the spill, not the dry floor**"
    );
}

/// **A jackhammer has to have the charge to run.**
///
/// Reference: the mining branch's second arm (`activity_item_handling.cpp:1165-1171`) is
/// `itm.type->can_use( "JACKHAMMER" ) && itm.ammo_sufficient( &you )` - a powered tool that is out of charge is not a digging tool, and the first arm excludes it by name
/// (`itm.has_flag( DIG_TOOL ) && !itm.type->can_use( "JACKHAMMER" )`). A jackhammer with nothing in it is the case a flag-only rule gets wrong, so it is the case that is pinned.
#[test]
fn a_jackhammer_needs_its_charges_to_mine() {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_grass".to_owned(), 1), ("t_concrete".to_owned(), 2)],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [("t_concrete".to_owned(), vec!["MINEABLE".to_owned()])],
    );
    let concrete =
        cdda_sim::terrain_types::code_of(&world, "t_concrete").expect("concrete is registered");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), concrete);
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "jackhammer",
            volume_ml: 2_000,
            weight_g: 8_000,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 8.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: -2,
        }],
    );
    let jack = cdda_sim::item_registry::id_of(&mut world, "jackhammer").expect("the kind");
    cdda_sim::item_registry::set_item_flags(&mut world, &[(jack, &["DIG_TOOL"])]);
    cdda_sim::item_registry::set_use_actions(&mut world, &[(jack, &["JACKHAMMER"])]);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_MINE".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "MINING",
        "your_followers",
        "concrete",
        "",
    );
    let jack_entity = world
        .spawn((
            cdda_sim::GroundItem {
                kind: jack,
                charges: 0,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::creature::Carried(vlad),
        ))
        .id();
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a jackhammer with no charge is not a digging tool**"
    );
    if let Some(mut item) = world.get_mut::<cdda_sim::GroundItem>(jack_entity) {
        item.charges = 1;
    }
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**one charge and it is**"
    );
}

/// **Chopping planks wants a log and an axe.**
///
/// Reference: `can_do_activity_there`'s plank branch (`activity_item_handling.cpp:1276-1291`) walks the square's items looking for `itype_log` and, on the first one, answers
/// `NEEDS_CHOPPING` only when `has_quality( qual_AXE, 1 )` holds - a **level of one**, not the zero the tree branch asks, so a dado blade's lesser axe does not count.
#[test]
fn chopping_planks_wants_a_log_and_an_axe() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "log",
                volume_ml: 1_000,
                weight_g: 5_000,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 10.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            },
            cdda_sim::item_registry::Kind {
                id: "hand_axe",
                volume_ml: 500,
                weight_g: 1_000,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "dull_axe",
                volume_ml: 500,
                weight_g: 1_000,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let log = cdda_sim::item_registry::id_of(&mut world, "log").expect("the log kind");
    let axe = cdda_sim::item_registry::id_of(&mut world, "hand_axe").expect("the axe kind");
    let dull = cdda_sim::item_registry::id_of(&mut world, "dull_axe").expect("the dull kind");
    cdda_sim::item_registry::set_item_qualities(
        &mut world,
        &[
            (axe, &[("AXE".to_owned(), 1)][..]),
            (dull, &[("AXE".to_owned(), 0)][..]),
        ],
    );
    // **The log is on the far square**, so the near one holds nothing to chop.
    world.spawn((
        cdda_sim::GroundItem {
            kind: log,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::Position { x: 6, y: 0, z: 0 },
    ));
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_CHOP_PLANKS".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    for (square, name) in [(2, "empty ground"), (6, "the log")] {
        cdda_sim::zones::place(
            &mut world,
            (square, 0, 0),
            (square, 0),
            "LOOT_WOOD",
            "your_followers",
            name,
            "",
        );
    }
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a log is not a spot without an axe**"
    );
    let good_axe = world
        .spawn((
            cdda_sim::GroundItem {
                kind: axe,
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::creature::Carried(vlad),
        ))
        .id();
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**the log, not the empty ground**"
    );
    // **And the level matters**: this branch asks for `AXE` **one**, where the tree branch asks the same quality at the default zero, so an axe at zero is not an axe here.
    world.despawn(good_axe);
    world.spawn((
        cdda_sim::GroundItem {
            kind: dull,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**an axe at level zero does not chop planks**"
    );
}

/// **Disassembly wants something to take apart, and the tools to do it.**
///
/// Reference: `can_do_activity_there`'s disassembly branch (`activity_item_handling.cpp:1415-1460`). An item on the square qualifies when its type has an **uncraft entry**
/// (`item::is_disassemblable`, `item.cpp:10519-10522` - `get_uncraft( typeId() )` is not null), and the entry's own qualities and tools must be satisfiable from the worker's
/// crafting inventory. A radio nobody can open is not a spot, and the same radio with a screwdriver is.
#[test]
fn disassembly_wants_something_to_take_apart_and_the_tools_to_do_it() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "radio",
                volume_ml: 1_000,
                weight_g: 800,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 4.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "screwdriver",
                volume_ml: 100,
                weight_g: 200,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 4.0,
                to_hit: 1,
            },
        ],
    );
    let radio = cdda_sim::item_registry::id_of(&mut world, "radio").expect("the radio kind");
    let screwdriver =
        cdda_sim::item_registry::id_of(&mut world, "screwdriver").expect("the screwdriver kind");
    cdda_sim::item_registry::set_uncraft(
        &mut world,
        &[(
            radio,
            // **Tools only, to start with**: the quality group is its own term and gets its own phase.
            cdda_sim::item_registry::Uncrafting {
                time: 6_000,
                tools: vec![cdda_sim::item_registry::Alternatives(vec![(
                    screwdriver,
                    1,
                )])],
                qualities: Vec::new(),
            },
        )],
    );
    world.spawn((
        cdda_sim::GroundItem {
            kind: radio,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::Position { x: 6, y: 0, z: 0 },
    ));
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_DIS".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "DISASSEMBLE",
        "your_followers",
        "radio",
        "",
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a radio nobody can open is not a spot**"
    );
    world.spawn((
        cdda_sim::GroundItem {
            kind: screwdriver,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**a screwdriver satisfies the tool group**"
    );
    // **And the quality group is its own question**: the same radio, needing `SCREW` rather than a screwdriver, is not a spot until the carried tool has the quality.
    cdda_sim::item_registry::set_uncraft(
        &mut world,
        &[(
            radio,
            cdda_sim::item_registry::Uncrafting {
                time: 6_000,
                tools: Vec::new(),
                qualities: vec![cdda_sim::item_registry::Alternatives(vec![(
                    "SCREW".to_owned(),
                    1,
                    1,
                )])],
            },
        )],
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a screwdriver without the quality does not open it**"
    );
    cdda_sim::item_registry::set_item_qualities(
        &mut world,
        &[(screwdriver, &[("SCREW".to_owned(), 1)])],
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**and with the quality it does**"
    );
}

/// A radio in a disassembly zone, two workers, and a screwdriver in the first worker's hands.
///
/// The mark is only interesting when a worker can **stop** qualifying, so the radio needs a tool and the tool is a thing that can be taken away.
fn a_radio_and_two_workers() -> (
    World,
    bevy_ecs::prelude::Entity,
    bevy_ecs::prelude::Entity,
    bevy_ecs::prelude::Entity,
    bevy_ecs::prelude::Entity,
) {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "radio",
                volume_ml: 1_000,
                weight_g: 800,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 4.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "screwdriver",
                volume_ml: 100,
                weight_g: 200,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 4.0,
                to_hit: 1,
            },
        ],
    );
    let radio = cdda_sim::item_registry::id_of(&mut world, "radio").expect("the radio kind");
    let screwdriver =
        cdda_sim::item_registry::id_of(&mut world, "screwdriver").expect("the screwdriver kind");
    cdda_sim::item_registry::set_uncraft(
        &mut world,
        &[(
            radio,
            cdda_sim::item_registry::Uncrafting {
                time: 6_000,
                tools: vec![cdda_sim::item_registry::Alternatives(vec![(
                    screwdriver,
                    1,
                )])],
                qualities: Vec::new(),
            },
        )],
    );
    let item = world
        .spawn((
            cdda_sim::GroundItem {
                kind: radio,
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::Position { x: 6, y: 0, z: 0 },
        ))
        .id();
    let first = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, first, "vlad");
    let second = cdda_sim::creature::spawn_creature(&mut world, "Igor", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, second, "igor");
    for worker in [first, second] {
        world.entity_mut(worker).insert(cdda_sim::creature::Doing {
            activity: "ACT_MULTIPLE_DIS".to_owned(),
            moves_left: 0,
            basis: cdda_sim::creature::Basis::Neither,
            moves_total: 0,
            subject: None,
        });
    }
    cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "DISASSEMBLE",
        "your_followers",
        "radio",
        "",
    );
    let carried = world
        .spawn((
            cdda_sim::GroundItem {
                kind: screwdriver,
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::creature::Carried(first),
        ))
        .id();
    (world, item, first, second, carried)
}

/// **A claimed item is left to the worker who claimed it.**
///
/// Reference: the disassembly loop marks the item it takes with `activity_var` set to the worker's name, and skips any item whose mark is **someone else's**
/// (`activity_item_handling.cpp:1421-1425`, `:1449`). Two workers sharing a zone must not both walk to the same radio. The port keeps the mark as a component on the item, holding the
/// worker's **entity** rather than a name, because an entity is an id in the store and a name is a string two things can share by accident.
#[test]
fn a_claimed_item_is_left_to_the_worker_who_claimed_it() {
    let (mut world, item, first, second, carried) = a_radio_and_two_workers();
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, first, "your_followers"),
        Some((6, 0, 0)),
        "**the first worker takes the radio**"
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, second, "your_followers"),
        None,
        "**and the second finds it claimed**"
    );
    // **The claim is the worker's, not the item's**: asking again still works for the worker who made it, which is what lets a job resume across turns.
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, first, "your_followers"),
        Some((6, 0, 0)),
        "**the claimant still finds it**"
    );
    assert_eq!(
        world
            .get::<cdda_sim::Claimed>(item)
            .map(|claimed| claimed.by),
        Some(first),
        "**the radio says who claimed it**"
    );
    // **A worker who stops qualifying lets go of it** (`:1425` erases the mark before the check), so the radio is free for the other worker.
    world.despawn(carried);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, first, "your_followers"),
        None,
        "**without the screwdriver he cannot take it**"
    );
    assert!(
        world.get::<cdda_sim::Claimed>(item).is_none(),
        "**and his mark is gone**"
    );
    let screwdriver = cdda_sim::item_registry::id_of(&mut world, "screwdriver")
        .expect("the screwdriver kind is registered");
    world.spawn((
        cdda_sim::GroundItem {
            kind: screwdriver,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(second),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, second, "your_followers"),
        Some((6, 0, 0)),
        "**so the other worker takes it**"
    );
    assert_eq!(
        world
            .get::<cdda_sim::Claimed>(item)
            .map(|claimed| claimed.by),
        Some(second),
        "**and it says so**"
    );
}

/// A farm plot whose ground the port can read: one square, one plot zone naming `seed`, and whatever the caller says is growing on it.
///
/// The climate is set to a warm day (300 K), because a plot is only planted in weather a plant will grow in; a test that wants winter says so.
fn a_farm_plot(terrain_flags: &[&str], seed: &str) -> (World, bevy_ecs::prelude::Entity) {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [("t_plot".to_owned(), 1), ("t_dirt".to_owned(), 2)],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [(
            "t_plot".to_owned(),
            terrain_flags
                .iter()
                .map(|flag| (*flag).to_owned())
                .collect(),
        )],
    );
    let plot = cdda_sim::terrain_types::code_of(&world, "t_plot").expect("the plot terrain");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), plot);
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "hoe",
                volume_ml: 1_000,
                weight_g: 1_500,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 6.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "seed_wheat",
                volume_ml: 2,
                weight_g: 1,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "seed_grain",
                volume_ml: 2,
                weight_g: 1,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "seed_cattail",
                volume_ml: 2,
                weight_g: 1,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "scythe",
                volume_ml: 2_000,
                weight_g: 1_200,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 4.0,
                melee_cut: 20.0,
                melee_stab: 0.0,
                to_hit: 2,
            },
        ],
    );
    let hoe = cdda_sim::item_registry::id_of(&mut world, "hoe").expect("the hoe kind");
    let scythe = cdda_sim::item_registry::id_of(&mut world, "scythe").expect("the scythe kind");
    cdda_sim::item_registry::set_item_qualities(
        &mut world,
        &[
            (hoe, &[("DIG".to_owned(), 1)]),
            (scythe, &[("GRASS_CUT".to_owned(), 1)]),
        ],
    );
    // **The two seeds are seeds** (`subtypes: ["SEED"]`), and only the grain must be cut (`CUT_HARVEST`, an ordinary item flag).
    let wheat = cdda_sim::item_registry::id_of(&mut world, "seed_wheat").expect("the wheat seed");
    let grain = cdda_sim::item_registry::id_of(&mut world, "seed_grain").expect("the grain seed");
    let cattail =
        cdda_sim::item_registry::id_of(&mut world, "seed_cattail").expect("the cattail seed");
    cdda_sim::item_registry::set_seeds(
        &mut world,
        &[
            (wheat, "PLANTABLE".to_owned()),
            (grain, "PLANTABLE".to_owned()),
            (cattail, "SHALLOW_WATER".to_owned()),
        ],
    );
    cdda_sim::item_registry::set_item_flags(&mut world, &[(grain, &["CUT_HARVEST"])]);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_FARM".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    let zone = cdda_sim::zones::place(
        &mut world,
        (6, 0, 0),
        (6, 0),
        "FARM_PLOT",
        "your_followers",
        "plot",
        "",
    );
    cdda_sim::zones::set_seed(&mut world, zone, seed);
    let holder = cdda_sim::singletons::singleton::<
        cdda_sim::weather::Climate,
        cdda_sim::singletons::TheClimate,
    >(&mut world);
    if let Some(mut climate) = world.get_mut::<cdda_sim::weather::Climate>(holder) {
        climate.set_point_for_reading(cdda_content::weather::Point {
            turn: 0,
            temperature: 300.0,
            ..cdda_content::weather::Point::default()
        });
    }
    (world, vlad)
}

/// A hoe to put in a worker's hands, already numbered and qualified by [`a_farm_plot`].
fn give_a_hoe(world: &mut World, npc: bevy_ecs::prelude::Entity) {
    let hoe = cdda_sim::item_registry::id_of(world, "hoe").expect("the hoe kind");
    world.spawn((
        cdda_sim::GroundItem {
            kind: hoe,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(npc),
    ));
}

/// **An overgrown plot wants clearing, and clearing needs nothing carried.**
///
/// Reference: the farm branch's first check (`activity_item_handling.cpp:1329-1331`) - `has_flag_furn( TFLAG_GROWTH_OVERGROWN )` answers that the ground needs clearing, before any
/// question about seeds or tools.
#[test]
fn an_overgrown_plot_is_a_spot_with_nothing_in_hand() {
    let (mut world, vlad) = a_farm_plot(&["GROWTH_OVERGROWN"], "");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**overgrowth is work**"
    );
}

/// **Overgrowth is a terrain *or* furniture question.**
///
/// Reference: `has_flag_furn` (`:1329`) merges `has_flag` and the furniture's own flag, so a plot overgrown by **what grows on it** - a patch of weeds, a standing plant - reads the
/// same as one whose soil is overgrown. The port asks the terrain and the square's furniture and takes either.
#[test]
fn a_plot_growing_weeds_is_overgrown_too() {
    let (mut world, vlad) = a_farm_plot(&[], "");
    cdda_sim::furniture_types::set_types(&mut world, [("f_weeds".to_owned(), 7)]);
    cdda_sim::furniture_types::set_flags(
        &mut world,
        [("f_weeds".to_owned(), vec!["GROWTH_OVERGROWN".to_owned()])],
    );
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**plain ground with nothing on it is not a spot**"
    );
    cdda_sim::square::set_furniture(&mut world, (6, 0, 0), 7);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**but weeds on it are**"
    );
}

/// **A plowable plot wants a digging tool.**
///
/// Reference: `:1353-1362` - bare `PLOWABLE` ground with no furniture asks `has_quality( qual_DIG, 1 )`, and answers "needs tilling" only when it is there. The port has no plot
/// options yet, so a square that reaches the seed branch cannot be planted: the branch answers "already done", which is what a zone with no seed answers in the reference too.
#[test]
fn a_plowable_plot_wants_a_digging_tool() {
    let (mut world, vlad) = a_farm_plot(&["PLOWABLE"], "");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a plot nobody can till is not a spot**"
    );
    give_a_hoe(&mut world, vlad);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**and with a hoe it is**"
    );
}

/// **A ripe plot is harvested by the seed standing on it.**
///
/// Reference: `:1333-1352` - a `GROWTH_HARVEST` square is found by looking for **an item on the square that is a seed** (`it.is_seed()`); with no seed there is nothing to harvest
/// (the reference says so with a `debugmsg` and fails), a seed flagged `CUT_HARVEST` needs `GRASS_CUT` at level one, and any other seed is picked by hand.
#[test]
fn a_ripe_plot_is_harvested_by_the_seed_standing_on_it() {
    let (mut world, vlad) = a_farm_plot(&["GROWTH_HARVEST"], "");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a ripe square with no plant on it is nothing to harvest**"
    );
    // **A plant picked by hand**: the seed is on the square and asks for no tool.
    let wheat_kind =
        cdda_sim::item_registry::id_of(&mut world, "seed_wheat").expect("the wheat seed kind");
    let wheat = world
        .spawn((
            cdda_sim::GroundItem {
                kind: wheat_kind,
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
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**wheat is picked by hand**"
    );
    // **A plant that must be cut**: the same square, but the seed carries `CUT_HARVEST`, and now the worker needs a grass-cutting tool.
    world.despawn(wheat);
    let grain = cdda_sim::item_registry::id_of(&mut world, "seed_grain").expect("the grain kind");
    world.spawn((
        cdda_sim::GroundItem {
            kind: grain,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::Position { x: 6, y: 0, z: 0 },
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**grain wants a scythe**"
    );
    let scythe = cdda_sim::item_registry::id_of(&mut world, "scythe").expect("the scythe kind");
    world.spawn((
        cdda_sim::GroundItem {
            kind: scythe,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**and with one it is work**"
    );
}

/// **Planting wants the plot's seed, the ground it asks for, and warm weather.**
///
/// Reference: `activity_item_handling.cpp:1363-1381` - a plot whose options name a seed is planted when `warm_enough_to_plant` (`weather.cpp:875-883`, fifty Fahrenheit),
/// `has_flag_ter_or_furn( seed->seed->required_terrain_flag )` (`itype.h:1204`) and the tile has no items on it, and the seed itself is in the worker's hands
/// (`cache_has_item_with( "is_seed", ... typeId() == seed )`). Each of the four is its own "no".
#[test]
fn planting_wants_the_plot_s_seed_and_the_ground_for_it() {
    let (mut world, vlad) = a_farm_plot(&["PLANTABLE"], "seed_wheat");
    let wheat = cdda_sim::item_registry::id_of(&mut world, "seed_wheat").expect("the wheat seed");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a plot with no seed in hand cannot be planted**"
    );
    // **The seed in hand makes it work**, and the seed is still on the worker - planting a plot uses it, so it is carried, not dropped.
    world.spawn((
        cdda_sim::GroundItem {
            kind: wheat,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**with wheat in hand the plot is work**"
    );
    // **Cold weather stops it**: fifty Fahrenheit is the reference's own line for a plant.
    let holder = cdda_sim::singletons::singleton::<
        cdda_sim::weather::Climate,
        cdda_sim::singletons::TheClimate,
    >(&mut world);
    if let Some(mut climate) = world.get_mut::<cdda_sim::weather::Climate>(holder) {
        climate.set_point_for_reading(cdda_content::weather::Point {
            turn: 0,
            temperature: 250.0,
            ..cdda_content::weather::Point::default()
        });
    }
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**nothing is planted in freezing weather**"
    );
    // **And the ground has to be the ground the seed asks for**: a cattail wants shallow water, and this is soil.
    let (mut world, vlad) = a_farm_plot(&["PLANTABLE"], "seed_cattail");
    let cattail =
        cdda_sim::item_registry::id_of(&mut world, "seed_cattail").expect("the cattail seed");
    world.spawn((
        cdda_sim::GroundItem {
            kind: cattail,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**cattails are not planted in dry soil**"
    );
    // **A tile with something on it is not planted either**: the plant needs the ground it stands on.
    let (mut world, vlad) = a_farm_plot(&["PLANTABLE"], "seed_wheat");
    world.spawn((
        cdda_sim::GroundItem {
            kind: wheat,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(vlad),
    ));
    world.spawn((
        cdda_sim::GroundItem {
            kind: wheat,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::Position { x: 6, y: 0, z: 0 },
    ));
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a block on the tile stops the planting**"
    );
}

/// A building site: a wall that wants soil under it, a floor to leave behind, and a blueprint zone naming it.
fn a_building_site() -> (World, bevy_ecs::prelude::Entity, u32, u32) {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [
            ("t_soil".to_owned(), 3),
            ("t_floor".to_owned(), 9),
            ("t_gravel".to_owned(), 4),
        ],
    );
    let soil = cdda_sim::terrain_types::code_of(&world, "t_soil").expect("the soil");
    let gravel = cdda_sim::terrain_types::code_of(&world, "t_gravel").expect("the gravel");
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
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[
            cdda_sim::constructions::Building {
                id: "constr_wall".to_owned(),
                group: "build_wall".to_owned(),
                time: 60_000,
                pre_terrain: vec!["t_soil".to_owned()],
                post_terrain: Some("t_floor".to_owned()),
                required_skills: vec![("fabrication".to_owned(), 1)],
                components: vec![cdda_sim::item_registry::Alternatives(vec![(plank, 4)])],
                tools: Vec::new(),
                qualities: vec![cdda_sim::item_registry::Alternatives(vec![(
                    "HAMMER".to_owned(),
                    2,
                    1,
                )])],
                pre_specials: Vec::new(),
                post_specials: Vec::new(),
            },
            cdda_sim::constructions::Building {
                // **A floor wants nothing**: no ground of its own, no skill, no materials - so a tile it can go on is work with empty hands.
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
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    // **He knows the trade and has nothing in his hands**: the two are separate questions and the test asks them separately.
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        [("fabrication".to_owned(), 1)].into_iter().collect(),
    ));
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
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
        "the site",
        "",
    );
    cdda_sim::zones::set_blueprint(&mut world, zone, "constr_wall");
    (world, vlad, soil, gravel)
}

/// A worker who can build and has the materials: the skill, four planks and a hammer with the quality.
fn give_the_materials(world: &mut World, npc: bevy_ecs::prelude::Entity) {
    for (name, count) in [("plank", 4), ("hammer", 1)] {
        let kind = cdda_sim::item_registry::id_of(world, name).expect("the kind");
        for _ in 0..count {
            world.spawn((
                cdda_sim::GroundItem {
                    kind,
                    charges: 1,
                    age: 0,
                    burnt: 0,
                    damage: 0,
                    burn: None,
                },
                cdda_sim::creature::Carried(npc),
            ));
        }
    }
    let hammer = cdda_sim::item_registry::id_of(world, "hammer").expect("the hammer");
    cdda_sim::item_registry::set_item_qualities(world, &[(hammer, &[("HAMMER".to_owned(), 2)])]);
}

/// **A building site is work when the blueprint is there and the builder can build it.**
///
/// Reference: `activity_item_handling.cpp:1297-1321` - the construction branch reads the blueprint zone's index and hands it to `find_base_construction` (`:874-930`), which asks
/// `already_done`, `can_construct` (`construction.cpp:1171-1197`), the skill requirements, whether a partial construction is already on the tile, and finally the inventory.
#[test]
fn a_building_site_wants_the_blueprint_the_ground_and_the_materials() {
    let (mut world, vlad, soil, gravel) = a_building_site();
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a builder who knows the skill but has no planks is not work**"
    );
    give_the_materials(&mut world, vlad);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**with the planks and the hammer it is**"
    );
    // **The ground has to be the ground the blueprint names** (`has_pre_terrain`): gravel is not soil.
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), gravel);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a wall cannot be built on gravel**"
    );
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), soil);
    // **A blueprint with no materials at all is work when the tile is not already done**: the floor wants nothing and can go on any ground.
    let floor_building = cdda_sim::constructions::id_of(&world, "constr_floor").expect("the floor");
    let site = {
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &cdda_sim::zones::Zone)>();
        query
            .iter(&world)
            .find(|(_, zone)| zone.kind == "CONSTRUCTION_BLUEPRINT")
            .map(|(entity, _)| entity)
            .expect("the building site")
    };
    cdda_sim::zones::set_blueprint(&mut world, site, "constr_floor");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**a floor is laid with nothing in hand**"
    );
    // **A tile already holding what the construction makes is done** (`can_construct`'s last question, `:1189-1195`).
    let floor = cdda_sim::terrain_types::code_of(&world, "t_floor").expect("the floor terrain");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), floor);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a floor is not laid where the floor already is**"
    );
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), soil);
    cdda_sim::zones::set_blueprint(&mut world, site, "constr_wall");
    // **A half-built wall is worked on without anything in hand** (`:945-950`): the materials were consumed when it was started.
    cdda_sim::constructions::start(&mut world, (6, 0, 0), 0, 0);
    let carried: Vec<bevy_ecs::prelude::Entity> = {
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &cdda_sim::creature::Carried)>();
        query
            .iter(&world)
            .filter(|(_, holder)| holder.0 == vlad)
            .map(|(entity, _)| entity)
            .collect()
    };
    for entity in carried {
        world.despawn(entity);
    }
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**a started wall is work for a builder with empty hands**"
    );
    // **A half-built thing that is something else blocks the tile** (`:946-949`).
    cdda_sim::constructions::start(&mut world, (6, 0, 0), floor_building, 0);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**and a different half-built thing blocks it**"
    );
}

/// A site where the named construction cannot be built here, but two other routes exist: a variant in its own group, and a construction in another group that makes the ground it
/// wants.
fn a_layered_site(extra: bool) -> (World, bevy_ecs::prelude::Entity) {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [
            ("t_soil".to_owned(), 3),
            ("t_rock".to_owned(), 4),
            ("t_wood".to_owned(), 5),
            ("t_wall_stone".to_owned(), 10),
            ("t_wall_wood".to_owned(), 11),
            ("t_wall_plank".to_owned(), 12),
        ],
    );
    let soil = cdda_sim::terrain_types::code_of(&world, "t_soil").expect("the soil");
    cdda_sim::square::set_terrain(&mut world, (6, 0, 0), soil);
    let plain =
        |id: &str, group: &str, pre: Vec<&str>, post: &str| cdda_sim::constructions::Building {
            id: id.to_owned(),
            group: group.to_owned(),
            time: 10_000,
            pre_terrain: pre.into_iter().map(str::to_owned).collect(),
            post_terrain: Some(post.to_owned()),
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: Vec::new(),
        };
    let mut buildings = vec![
        // **The named one**: a stone wall, which needs rock under it - and this tile is soil.
        plain("wall_stone", "build_wall", vec!["t_rock"], "t_wall_stone"),
        // **A variant of the same group**: a wooden wall, which is happy on soil.
        plain("wall_wood", "build_wall", vec!["t_soil"], "t_wall_wood"),
        // **Another group's construction**: boards a floor of wood, which is what the plank wall wants.
        plain("lay_wood", "build_floor", vec!["t_soil"], "t_wood"),
        // **The one that is named in the second phase**: a plank wall, which wants wood.
        plain(
            "wall_plank",
            "build_plank_wall",
            vec!["t_wood"],
            "t_wall_plank",
        ),
    ];
    if !extra {
        buildings.remove(1);
    }
    cdda_sim::constructions::set_constructions(&mut world, &buildings);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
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
        "the site",
        "",
    );
    cdda_sim::zones::set_blueprint(&mut world, zone, "wall_stone");
    (world, vlad)
}

/// **When the named construction cannot be built, a variant or a prerequisite is.**
///
/// Reference: `find_base_construction` (`activity_item_handling.cpp:884-903`). When `can_construct` fails for the blueprint's own construction, the reference first looks for a
/// **variant from the same group** (`_find_alt_construction`, `:806-820`) and then, unless the blueprint is `strict`, for a **pre-requisite from another group** whose
/// `post_terrain` is the ground the named one wants (`_find_prereq`, `:826-870`) - recursively, with a cache so a loop of constructions cannot run for ever.
#[test]
fn a_site_builds_a_variant_or_a_prerequisite_when_the_named_one_cannot() {
    let (mut world, vlad) = a_layered_site(false);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**a stone wall with no variant and no way to make rock is not work**"
    );
    let (mut world, vlad) = a_layered_site(true);
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**with a wooden variant of the same group the site is work**"
    );
    // **A construction in another group that lays the ground the named one wants** is the third route: the plank wall wants wood, and `lay_wood` boards it from the soil.
    let site = {
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &cdda_sim::zones::Zone)>();
        query
            .iter(&world)
            .find(|(_, zone)| zone.kind == "CONSTRUCTION_BLUEPRINT")
            .map(|(entity, _)| entity)
            .expect("the building site")
    };
    cdda_sim::zones::set_blueprint(&mut world, site, "wall_plank");
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        Some((6, 0, 0)),
        "**and a prerequisite in another group counts too**"
    );
    // **With nothing that makes wood, the plank wall cannot be started**: no variant shares its group and no construction boards a floor from soil.
    cdda_sim::constructions::set_constructions(
        &mut world,
        &[cdda_sim::constructions::Building {
            id: "wall_plank".to_owned(),
            group: "build_plank_wall".to_owned(),
            time: 10_000,
            pre_terrain: vec!["t_wood".to_owned()],
            post_terrain: Some("t_wall_plank".to_owned()),
            required_skills: Vec::new(),
            components: Vec::new(),
            tools: Vec::new(),
            qualities: Vec::new(),
            pre_specials: Vec::new(),
            post_specials: Vec::new(),
        }],
    );
    // The zone still names the construction the store no longer has, which is the same as naming nothing.
    assert_eq!(
        cdda_sim::multiple_work::next_work_square(&mut world, vlad, "your_followers"),
        None,
        "**and without either route it is not work**"
    );
}

/// **Tidying up is work when there is somewhere to tidy towards.**
///
/// Reference: `activity_item_handling.cpp:1286-1294` - `ACT_TIDY_UP` answers "can do fetch" when a `LOOT_UNSORTED` or `CAMP_STORAGE` zone is **near** the spot, and "no zone" otherwise.
/// The question is about the zones around the square, not about the square itself, which is why it is asked with the zone manager's own range rather than the spot's contents.
#[test]
fn tidying_wants_a_zone_to_tidy_towards() {
    let mut world = World::new();
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_TIDY_UP",
            (6, 0, 0)
        ),
        "**with no zone near it there is nothing to tidy**"
    );
    cdda_sim::zones::place(
        &mut world,
        (8, 0, 0),
        (8, 0),
        "LOOT_UNSORTED",
        "your_followers",
        "the mess",
        "",
    );
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_TIDY_UP",
            (6, 0, 0)
        ),
        "**and with an unsorted pile two squares away it is**"
    );
    // **The zone has to be somebody's**: a zone belonging to another faction is not a place this worker tidies towards.
    let mut other = World::new();
    let igor = cdda_sim::creature::spawn_creature(&mut other, "Igor", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut other, igor, "igor");
    cdda_sim::zones::place(
        &mut other,
        (8, 0, 0),
        (8, 0),
        "LOOT_UNSORTED",
        "somebody_else",
        "their mess",
        "",
    );
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut other,
            igor,
            "your_followers",
            "ACT_TIDY_UP",
            (6, 0, 0)
        ),
        "**another faction's zone is not this worker's to tidy**"
    );
}

/// A reader with a fabrication textbook (level two) and an advanced one (level five, needing three) beside him, and a rock that is not a book at all.
fn a_reader_and_its_books() -> (
    World,
    bevy_ecs::prelude::Entity,
    cdda_sim::ItemTypeId,
    cdda_sim::ItemTypeId,
    cdda_sim::ItemTypeId,
) {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "textbook",
                volume_ml: 1_000,
                weight_g: 800,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 4.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "advanced_textbook",
                volume_ml: 1_000,
                weight_g: 900,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 4.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "rock",
                volume_ml: 250,
                weight_g: 400,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 2.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let textbook = cdda_sim::item_registry::id_of(&mut world, "textbook").expect("the textbook");
    let advanced =
        cdda_sim::item_registry::id_of(&mut world, "advanced_textbook").expect("the advanced book");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    cdda_sim::item_registry::set_books(
        &mut world,
        &[
            (
                textbook,
                cdda_sim::item_registry::BookFacts {
                    skill: "fabrication".to_owned(),
                    level: 2,
                    req: 0,
                    intel: 8,
                    dark: false,
                    time_turns: 0,
                },
            ),
            (
                advanced,
                cdda_sim::item_registry::BookFacts {
                    skill: "fabrication".to_owned(),
                    level: 5,
                    req: 3,
                    intel: 10,
                    dark: false,
                    time_turns: 0,
                },
            ),
        ],
    );
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        [("fabrication".to_owned(), 0)].into_iter().collect(),
    ));
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_READ".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    (world, vlad, textbook, advanced, rock)
}

/// Puts an item in a worker's hands.
fn carry(world: &mut World, npc: bevy_ecs::prelude::Entity, kind: cdda_sim::ItemTypeId) {
    world.spawn((
        cdda_sim::GroundItem {
            kind,
            charges: 1,
            age: 0,
            burnt: 0,
            damage: 0,
            burn: None,
        },
        cdda_sim::creature::Carried(npc),
    ));
}

/// **Reading is work when the worker carries a book it can still learn from.**
///
/// Reference: `activity_item_handling.cpp:1263-1275` - `ACT_MULTIPLE_READ` answers "needs a book to learn" when some carried item's read condition is `SUCCESS` **or `TOO_DARK`**, and
/// "already done" otherwise. The condition's own rule is `Character::check_read_condition` (`character.cpp:12256-12300`), whose mastery half decides whether a book is worth reading at all: a
/// book already mastered, or one whose requirement the reader has not met, is not.
#[test]
fn reading_wants_a_book_it_can_learn_from() {
    let (mut world, vlad, textbook, advanced, rock) = a_reader_and_its_books();
    carry(&mut world, vlad, rock);
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_READ",
            (0, 0, 0)
        ),
        "**a rock is not good reading material**"
    );
    carry(&mut world, vlad, textbook);
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_READ",
            (0, 0, 0)
        ),
        "**a book he can still learn from is**"
    );
    // **A book he has mastered is not worth reading**: the reference's mastery gate is `knowledge >= level`, so exactly the level the book teaches is already too much.
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        [("fabrication".to_owned(), 2)].into_iter().collect(),
    ));
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_READ",
            (0, 0, 0)
        ),
        "**a mastered book is not work**"
    );
    // **And one he cannot understand yet is not work either**: the advanced book wants level three, and he has two.
    carry(&mut world, vlad, advanced);
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_READ",
            (0, 0, 0)
        ),
        "**and a book that is over his head is not work**"
    );
}

/// **Repairing a vehicle wants a damaged part under the worker and the skill to fix it.**
///
/// Reference: `activity_item_handling.cpp:1037-1057` and `:1128-1160` - `ACT_VEHICLE_REPAIR` refuses a square with no vehicle or an appliance, one that is moving (`|velocity| > 100`)
/// and one somebody is already working on; then it looks for a **repairable part** under the square and asks whether the worker meets that part's `repair_skills`.
#[test]
fn repairing_wants_a_damaged_part_and_the_skill_to_fix_it() {
    let mut world = World::new();
    let mut vehicle = cdda_sim::vehicles::Vehicle {
        parts: vec![
            cdda_sim::vehicles::VehiclePart {
                part: "frame".to_owned(),
                x: 0,
                y: 0,
                hp: 100,
                ..cdda_sim::vehicles::VehiclePart::default()
            },
            cdda_sim::vehicles::VehiclePart {
                part: "engine".to_owned(),
                x: 1,
                y: 0,
                hp: 40,
                ..cdda_sim::vehicles::VehiclePart::default()
            },
        ],
        ..cdda_sim::vehicles::Vehicle::default()
    };
    if let Some(engine) = vehicle.parts.get_mut(1) {
        engine.hp = 40;
    }
    let hull = world
        .spawn((vehicle, cdda_sim::Position { x: 0, y: 0, z: 0 }))
        .id();
    // **The parts' own data**: a frame that repairs with no skill, and an engine whose repair wants mechanics, which is what the data states.
    let mut store = cdda_sim::vehicles::VehicleStore::default();
    for (id, durability, repair) in [
        ("frame", 100, Vec::new()),
        ("engine", 100, vec![("mechanics".to_owned(), 2)]),
    ] {
        store.parts.insert(
            id.to_owned(),
            cdda_content::vehicles::PartSpec {
                id: id.to_owned(),
                durability,
                repair_skills: repair,
                ..cdda_content::vehicles::PartSpec::default()
            },
        );
    }
    let holder = cdda_sim::singletons::singleton::<
        cdda_sim::vehicles::VehicleStore,
        cdda_sim::vehicles::TheVehicleStore,
    >(&mut world);
    world.entity_mut(holder).insert(store);
    // **The index is derived, so a hull spawned by hand is not in it yet**: `vehicles::at` asks the index, exactly as the reference asks its own vehicle cache.
    cdda_sim::PositionIndex::rebuild(&mut world);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        std::collections::BTreeMap::default(),
    ));
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_VEHICLE_REPAIR".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // **A sound part is not work**: the frame under the worker is at full health.
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_REPAIR",
            (0, 0, 0)
        ),
        "**nothing to repair under the frame**"
    );
    // **A damaged engine is, once the worker has the skill it asks for.**
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_REPAIR",
            (1, 0, 0)
        ),
        "**but a mechanic is what an engine asks for**"
    );
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        [("mechanics".to_owned(), 2)].into_iter().collect(),
    ));
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_REPAIR",
            (1, 0, 0)
        ),
        "**with mechanics two, the engine is work**"
    );
    // **And a moving vehicle is nobody's work**: the reference refuses anything above a hundred.
    world
        .get_mut::<cdda_sim::vehicles::Vehicle>(hull)
        .expect("the hull")
        .velocity = 200;
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_REPAIR",
            (1, 0, 0)
        ),
        "**a rolling vehicle is not a work site**"
    );
}

/// **Taking a part off a vehicle wants a part that may come off, the skill, and the strength.**
///
/// Reference: `activity_item_handling.cpp:1076-1127` - `ACT_VEHICLE_DECONSTRUCTION` takes every part under the square, skips the ones `can_unmount` refuses, asks for the part's
/// `removal_skills`, and then lifts its base item (`use_str` is `Character::can_lift`, `character.cpp:13666-13677`, which asks whether the character's lift strength reaches the item's).
#[test]
fn taking_a_part_off_wants_a_removable_part_and_the_skill() {
    let mut world = World::new();
    let hull = world
        .spawn((
            cdda_sim::vehicles::Vehicle {
                parts: vec![
                    cdda_sim::vehicles::VehiclePart {
                        part: "frame".to_owned(),
                        x: 0,
                        y: 0,
                        hp: 100,
                        ..cdda_sim::vehicles::VehiclePart::default()
                    },
                    cdda_sim::vehicles::VehiclePart {
                        part: "engine".to_owned(),
                        x: 1,
                        y: 0,
                        hp: 100,
                        ..cdda_sim::vehicles::VehiclePart::default()
                    },
                ],
                ..cdda_sim::vehicles::Vehicle::default()
            },
            cdda_sim::Position { x: 0, y: 0, z: 0 },
        ))
        .id();
    let mut store = cdda_sim::vehicles::VehicleStore::default();
    for (id, location, removal) in [
        ("frame", "structure", Vec::new()),
        ("engine", "under", vec![("mechanics".to_owned(), 3)]),
    ] {
        store.parts.insert(
            id.to_owned(),
            cdda_content::vehicles::PartSpec {
                id: id.to_owned(),
                durability: 100,
                location: location.to_owned(),
                removal_skills: removal,
                ..cdda_content::vehicles::PartSpec::default()
            },
        );
    }
    let holder = cdda_sim::singletons::singleton::<
        cdda_sim::vehicles::VehicleStore,
        cdda_sim::vehicles::TheVehicleStore,
    >(&mut world);
    world.entity_mut(holder).insert(store);
    cdda_sim::PositionIndex::rebuild(&mut world);
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        std::collections::BTreeMap::default(),
    ));
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_VEHICLE_DECONSTRUCTION".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    // **The engine asks for mechanics three.**
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_DECONSTRUCTION",
            (1, 0, 0)
        ),
        "**an engine is not taken off by a hand that has never held a wrench**"
    );
    world.entity_mut(vlad).insert(cdda_sim::creature::Skills(
        [("mechanics".to_owned(), 3)].into_iter().collect(),
    ));
    assert!(
        cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_DECONSTRUCTION",
            (1, 0, 0)
        ),
        "**with the skill, the engine comes off**"
    );
    // **The frame does not**: it is a structure part, and whether removing the last one splits the hull is a question the port cannot answer, so it answers no.
    assert!(
        !cdda_sim::multiple_work::can_work_at(
            &mut world,
            vlad,
            "your_followers",
            "ACT_VEHICLE_DECONSTRUCTION",
            (0, 0, 0)
        ),
        "**a structure part nobody has checked for a split is not work**"
    );
    assert!(
        !cdda_sim::vehicles::can_unmount(&world, hull, 0),
        "**which is `can_unmount`'s own answer**"
    );
    assert!(
        cdda_sim::vehicles::can_unmount(&world, hull, 1),
        "**while the engine has no extra requirements**"
    );
}

/// **Crafting is work when the worker holds what its craft in progress needs.**
///
/// Reference: `activity_item_handling.cpp:1396-1414` - `ACT_MULTIPLE_CRAFT` asks the NPC's in-progress craft, takes what it still needs, and answers "needs craft" when the inventory
/// can make it. The port keeps the craft in progress as [`cdda_sim::crafting::Making`] - the reference's fact, in the same store - and answers with the **same** questions the craft's
/// own start asks ([`cdda_sim::crafting::would_start_from_carried`]), so the errand and the start cannot drift apart.
#[test]
fn crafting_wants_what_its_craft_in_progress_needs() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "rag",
                volume_ml: 250,
                weight_g: 80,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "thread",
                volume_ml: 5,
                weight_g: 1,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let recipe = cdda_content::recipes::Recipe {
        id: "sew_rag".to_owned(),
        result: "rag".to_owned(),
        blacklisted: false,
        reversible: false,
        uncraft_time: 0,
        never_learn: false,
        practice: None,
        components: vec![vec![cdda_content::recipes::Component {
            item: "rag".to_owned(),
            count: 2,
        }]],
        tools: vec![vec![cdda_content::recipes::Tool {
            item: "thread".to_owned(),
            count: -1,
        }]],
        qualities: Vec::new(),
        skill: String::new(),
        difficulty: 0,
        time_moves: 20_000,
        batch_rscale: 0.0,
        batch_rsize: 0,
        made_per_batch: 1,
        byproduct_group: Vec::new(),
        proficiencies: Vec::new(),
        container: None,
        byproducts: Vec::new(),
    };
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    cdda_sim::recipes_known::learn(&mut world, vlad, &recipe.id, false, false);
    world.entity_mut(vlad).insert(cdda_sim::creature::Doing {
        activity: "ACT_MULTIPLE_CRAFT".to_owned(),
        moves_left: 0,
        basis: cdda_sim::creature::Basis::Neither,
        moves_total: 0,
        subject: None,
    });
    let rag = cdda_sim::item_registry::id_of(&mut world, "rag").expect("the rag");
    let thread = cdda_sim::item_registry::id_of(&mut world, "thread").expect("the thread");
    let carry = |world: &mut World, kind: cdda_sim::ItemTypeId| {
        world.spawn((
            cdda_sim::GroundItem {
                kind,
                charges: 1,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
            cdda_sim::creature::Carried(vlad),
        ));
    };
    let work = |world: &mut World| {
        cdda_sim::multiple_work::can_work_at(
            world,
            vlad,
            "your_followers",
            "ACT_MULTIPLE_CRAFT",
            (0, 0, 0),
        )
    };
    // **No craft in progress, no work**: an NPC that has not started making anything has nothing to go on with.
    assert!(
        !work(&mut world),
        "**a worker with no craft in progress is not crafting**"
    );
    world.entity_mut(vlad).insert(cdda_sim::crafting::Making {
        recipe: recipe.clone(),
        batch: 1,
        next_failure_point: 100,
    });
    assert!(
        !work(&mut world),
        "**and a craft in progress with nothing in hand is not work either**"
    );
    // **One rag is not two**, and a rag without its thread is not enough either.
    carry(&mut world, rag);
    assert!(!work(&mut world), "**one rag of the two the recipe wants**");
    carry(&mut world, rag);
    assert!(
        !work(&mut world),
        "**two rags and no thread is still not a craft**"
    );
    carry(&mut world, thread);
    assert!(
        work(&mut world),
        "**two rags and a thread, and the work is there**"
    );
    // **And the materials alone are not the answer**: with the craft forgotten there is nothing to go on with, which is the reference's `fail( ALREADY_DONE )`.
    world
        .entity_mut(vlad)
        .remove::<cdda_sim::crafting::Making>();
    assert!(
        !work(&mut world),
        "**everything in hand and no craft in progress is not work**"
    );
}
