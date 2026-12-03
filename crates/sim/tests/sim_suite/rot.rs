//! How rotten a food is: `item::get_relative_rot` (`item.cpp:8092-8098`), `rot / shelf life`.
//!
//! The shelf life is the comestible slot's `spoils` (`item::get_shelf_life`, `item.cpp:8080-8090`), which the loader carries in turns; the rot is the turns a
//! [`cdda_sim::GroundItem`] has lain somewhere. The reference scales that accumulation by the square's temperature (`item::calc_rot`, `item.cpp:8205-8244`); the
//! temperature half is declared, the ratio is this module.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_sim::item_registry::set_item_spoils;
use cdda_sim::rot::{has_rotten_away, hourly_rotpoints_at_temp, relative_rot, rot_of};
use cdda_sim::{GroundItem, ItemTypeId, drop_item};

#[test]
fn half_a_shelf_life_is_half_rotten() {
    assert!(
        (relative_rot(43_200, 86_400) - 0.5).abs() < 1e-6,
        "a day into a day's shelf life is half rotten"
    );
}

#[test]
fn a_shelf_life_that_never_ends_never_rots() {
    assert_eq!(relative_rot(1_000_000, 0), 0.0, "a rock does not spoil");
}

#[test]
fn the_age_on_the_square_sets_the_rot() {
    let mut world = World::new();
    set_item_spoils(&mut world, &[(ItemTypeId(1), 86_400)]);
    let item = drop_item(&mut world, (2, 2), ItemTypeId(1), 1);
    world
        .get_mut::<GroundItem>(item)
        .expect("the item is on the square")
        .age = 21_600;
    assert!(
        (rot_of(&world, item) - 0.25).abs() < 1e-6,
        "six hours into a day's shelf life"
    );
}

/// The game's item types, read once for the corpus gate.
fn the_games_items() -> &'static Vec<cdda_content::items::ItemType> {
    static ONCE: std::sync::OnceLock<Vec<cdda_content::items::ItemType>> =
        std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let reference = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../references/Cataclysm-DDA/data");
        let dirs = [reference.join("core"), reference.join("json")];
        let paths: Vec<&std::path::Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
        cdda_content::items::load_paths(&paths).expect("the item data loads")
    })
}

#[test]
fn the_install_fills_the_shelf_lives_from_the_game_s_data() {
    let mut world = World::new();
    cdda_sim::item_data::install(
        &mut world,
        the_games_items(),
        &std::collections::BTreeMap::new(),
    );
    let meat = cdda_sim::item_registry::id_of(&mut world, "meat").expect("meat is in the data");
    assert_eq!(
        cdda_sim::item_registry::spoils_of(&world, meat),
        86_400,
        "meat keeps a day: the dump's own spoils_in"
    );
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("rock is in the data");
    assert_eq!(
        cdda_sim::item_registry::spoils_of(&world, rock),
        0,
        "a rock does not spoil"
    );
}

// ---------------------------------------------------------------------------
// The temperature the rot runs at: `item::calc_hourly_rotpoints_at_temp` (`item.cpp:8184-8203`).
// ---------------------------------------------------------------------------

/// 65 F, the reference's own anchor, in the Celsius the port's weather speaks.
const AT_65_F: f32 = 18.333_336;

#[test]
fn sixty_five_fahrenheit_gives_one_rot_point_a_second() {
    assert!(
        (hourly_rotpoints_at_temp(AT_65_F) - 3_600.0).abs() < 1.0,
        "3,600 rot points an hour, which is one a second"
    );
}

#[test]
fn every_sixteen_fahrenheit_warmer_doubles_the_rate() {
    let at_65 = hourly_rotpoints_at_temp(AT_65_F);
    let at_81 = hourly_rotpoints_at_temp(27.222_225);
    assert!(
        (at_81 / at_65 - 2.0).abs() < 0.01,
        "16 F warmer doubles it: {at_81} vs {at_65}"
    );
}

#[test]
fn freezing_stops_the_rot() {
    assert_eq!(hourly_rotpoints_at_temp(0.0), 0.0, "at 32 F");
    assert_eq!(hourly_rotpoints_at_temp(-10.0), 0.0, "and below it");
}

#[test]
fn above_a_hundred_and_five_fahrenheit_the_rate_is_flat() {
    let at_105 = hourly_rotpoints_at_temp(40.555_557);
    let hotter = hourly_rotpoints_at_temp(60.0);
    assert!((hotter - at_105).abs() < 0.01, "the rate stops climbing");
    assert!(
        (at_105 - 3_600.0 * 2.0f32.powf(2.5)).abs() < 1.0,
        "the ceiling is 3,600 * 2^2.5, about 20,364.67"
    );
}

#[test]
fn between_freezing_and_the_dropoff_the_whole_rate_is_linear() {
    // 35 F sits between freezing (32) and the dropoff (38): 600 * 2^(-27/16) * (35 - 32).
    let at_35 = hourly_rotpoints_at_temp(1.666_666_7);
    assert!(
        (at_35 - 600.0 * (-27.0f32 / 16.0).exp2() * 3.0).abs() < 0.5,
        "the short linear run to zero at freezing"
    );
}

#[test]
fn food_rots_away_past_twice_its_shelf_life() {
    assert!(
        !has_rotten_away(200, 100),
        "twice exactly is not **past** twice: the reference asks `> 2.0`"
    );
    assert!(has_rotten_away(201, 100), "one turn past is");
    assert!(
        !has_rotten_away(1_000_000, 0),
        "a rock never rots away, however old"
    );
}

#[test]
fn a_food_rots_away_on_the_floor_and_stays_in_a_pack() {
    let mut world = World::new();
    cdda_sim::calendar::set_turn(&mut world, 1);
    set_item_spoils(&mut world, &[(ItemTypeId(1), 100)]);
    let floor = drop_item(&mut world, (2, 2), ItemTypeId(1), 1);
    world
        .get_mut::<GroundItem>(floor)
        .expect("the item is on the square")
        .age = 250;
    let creature = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let packed = drop_item(&mut world, (2, 2), ItemTypeId(1), 1);
    world
        .get_mut::<GroundItem>(packed)
        .expect("the item is on the square")
        .age = 250;
    world
        .entity_mut(packed)
        .insert(cdda_sim::creature::Carried(creature));
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        world.get_entity(floor).is_err(),
        "the food on the floor rotted away"
    );
    assert!(
        world.get_entity(packed).is_ok(),
        "the one in the pack stays: the reference only removes `carrier == nullptr`"
    );
}

#[test]
fn a_food_carries_the_monster_it_leaves_behind() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_rot_spawns(
        &mut world,
        &[(
            ItemTypeId(1),
            cdda_sim::item_registry::RotSpawn {
                monster: "mon_chicken_chick".to_owned(),
                group: "GROUP_NULL".to_owned(),
                chance: 70.0,
                amount: (1, 1),
            },
        )],
    );
    let spawn =
        cdda_sim::item_registry::rot_spawn_of(&world, ItemTypeId(1)).expect("the egg's record");
    assert_eq!(spawn.monster, "mon_chicken_chick");
    assert!((spawn.chance - 70.0).abs() < 1e-9, "seventy percent");
    assert!(
        cdda_sim::item_registry::rot_spawn_of(&world, ItemTypeId(2)).is_none(),
        "an item with no slot answers none"
    );
}

/// The monster type the corpus zombie dump states, for the spawn rule to make a real creature from.
fn zombie_type() -> cdda_content::monsters::MonsterType {
    use cdda_json::{Value, parse};
    use std::path::Path;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/monsters/monsters.json");
    let text = std::fs::read(path).expect("the monster dump exists");
    let value = parse(&text).expect("the dump is valid JSON");
    let Value::Object(root) = value else {
        panic!("the dump root is not an object");
    };
    let Some(Value::Array(prototypes)) = root.get("prototypes") else {
        panic!("the dump has no prototypes");
    };
    cdda_content::monsters::load_objects(prototypes)
        .expect("the dump loads")
        .into_iter()
        .find(|one| one.id == "mon_zombie")
        .expect("the corpus has a zombie")
}

/// **A thing that rots away leaves the monsters its data names.** Reference: `map::rotten_item_spawn` (`map.cpp:8331-8361`): a creature already on the square stops it,
/// then the chance decides and the amount says how many. The rule is `spawn_from_rot`; the group half is declared.
#[test]
fn a_rotting_thing_leaves_the_monsters_its_data_names() {
    let mut world = World::new();
    cdda_sim::monster_catalog::set_types(&mut world, vec![zombie_type()]);
    cdda_sim::monster_registry::set_monster_types(
        &mut world,
        &[cdda_sim::monster_registry::MonsterKind {
            id: "mon_zombie",
            hp: 80,
        }],
    );
    let certainty = cdda_sim::item_registry::RotSpawn {
        monster: "mon_zombie".to_owned(),
        group: "GROUP_NULL".to_owned(),
        chance: 100.0,
        amount: (2, 2),
    };
    cdda_sim::item_registry::set_item_rot_spawns(&mut world, &[(ItemTypeId(1), certainty.clone())]);
    let item = drop_item(&mut world, (4, 4), ItemTypeId(1), 1);
    let mut rolls = cdda_core_types::rng::Rolls::new(7);
    assert_eq!(
        cdda_sim::rot::spawn_from_rot(&mut world, item, &mut rolls),
        2,
        "a certainty of two makes two"
    );
    let standing = world
        .query::<(&cdda_sim::Position, &cdda_sim::creature::CreatureKind)>()
        .iter(&world)
        .filter(|(at, _)| (at.x, at.y) == (4, 4))
        .count();
    assert_eq!(standing, 2, "and they stand on the square the food was on");
    let never = cdda_sim::item_registry::RotSpawn {
        chance: 0.0,
        ..certainty
    };
    // **A creature already on the square stops the spawn** (`map.cpp:8333-8335`): the two zombies just made are enough company.
    let crowded = cdda_sim::item_registry::RotSpawn {
        chance: 100.0,
        ..cdda_sim::item_registry::rot_spawn_of(&world, ItemTypeId(1)).expect("the certainty")
    };
    cdda_sim::item_registry::set_item_rot_spawns(&mut world, &[(ItemTypeId(3), crowded)]);
    let beside = drop_item(&mut world, (4, 4), ItemTypeId(3), 1);
    assert_eq!(
        cdda_sim::rot::spawn_from_rot(&mut world, beside, &mut rolls),
        0,
        "nothing crawls out where a creature already stands"
    );
    cdda_sim::item_registry::set_item_rot_spawns(&mut world, &[(ItemTypeId(2), never)]);
    let other = drop_item(&mut world, (6, 6), ItemTypeId(2), 1);
    assert_eq!(
        cdda_sim::rot::spawn_from_rot(&mut world, other, &mut rolls),
        0,
        "a zero chance makes nothing"
    );
}

/// **A frozen thing does not rot.** Reference: `item::calc_rot` (`item.cpp:8205-8212`): `calc_hourly_rotpoints_at_temp` (`:8184-8203`) is zero at or below freezing, so a
/// thing below freezing keeps its age while the world turns. The port ages a turn a turn at the 65 F rate; the gate is exact, the slope above freezing is declared.
#[test]
fn a_frozen_thing_does_not_rot() {
    let mut world = World::new();
    cold_enough(&mut world, 268.0);
    let cold = drop_item(&mut world, (0, 0), ItemTypeId(1), 1);
    for _ in 0..5 {
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        world.get::<GroundItem>(cold).expect("the frozen food").age,
        0,
        "five turns below freezing leave the age where it was"
    );
    cold_enough(&mut world, 300.0);
    let warm = drop_item(&mut world, (1, 1), ItemTypeId(1), 1);
    for _ in 0..5 {
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        world.get::<GroundItem>(warm).expect("the warm food").age,
        5,
        "and five turns above freezing are five turns of age"
    );
}

/// Puts the weather at one temperature, in kelvin, which is what the square asks for.
fn cold_enough(world: &mut World, kelvin: f64) {
    let holder = cdda_sim::singletons::singleton::<
        cdda_sim::weather::Climate,
        cdda_sim::singletons::TheClimate,
    >(world);
    if let Some(mut climate) = world.get_mut::<cdda_sim::weather::Climate>(holder) {
        climate.set_point_for_reading(cdda_content::weather::Point {
            turn: 0,
            temperature: kelvin,
            ..cdda_content::weather::Point::default()
        });
    }
}
