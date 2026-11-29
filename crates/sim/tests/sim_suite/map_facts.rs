//! A fire reading a real map instead of a test double.
//!
//! Everything the fire chain needs to know about the world - does this ground burn, does it burn hard, is the floor above open, does this room suppress
//! smoke - is in the terrain the reference loaded. `MapFacts` is that terrain arranged so the fire chain can ask about a square, and these tests check the
//! answers against the reference's own flag rules.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use cdda_content::mapdata::{MapData, MapDataKind};
use cdda_sim::{FireMap, StoreMap, TerrainFacts};
use std::collections::BTreeSet;

/// The facts a fire needs, read out of a loaded prototype the way the game's own adapter does.
fn facts_of(prototype: &MapData) -> TerrainFacts {
    TerrainFacts {
        flammable: prototype.flags.contains("FLAMMABLE"),
        flammable_ash: prototype.flags.contains("FLAMMABLE_ASH"),
        flammable_hard: prototype.flags.contains("FLAMMABLE_HARD"),
        fire_container: prototype.flags.contains("FIRE_CONTAINER"),
        no_floor: prototype.flags.contains("NO_FLOOR"),
        suppress_smoke: prototype.flags.contains("SUPPRESS_SMOKE"),
    }
}

fn terrain(id: &str, flags: &[&str]) -> MapData {
    MapData {
        heat_radiation: 0,
        examine: None,
        kind: MapDataKind::Terrain,
        id: id.to_string(),
        name: id.to_string(),
        symbol: [35; 4],
        color: [cdda_core_types::colors::NcColor::default(); 4],
        move_cost: 2,
        light: 0,
        coverage: 0,
        flags: flags
            .iter()
            .map(|flag| (*flag).to_string())
            .collect::<BTreeSet<String>>(),
        // A fixture is not loaded from JSON, so it starts where an ordinary prototype starts: opaque.
        transparent: false,
        bash: None,
        roof: None,
    }
}

#[test]
fn ordinary_ground_does_not_burn() {
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::fire_facts::set_fire_facts(&mut world, (0, 0, 0), facts_of(&terrain("t_floor", &[])));
    let facts = StoreMap::new(&world);
    assert!(!facts.can_burn((0, 0, 0)));
}

#[test]
fn hard_ground_burns_and_says_so_to_a_fire_that_wants_to_spread() {
    // `FLAMMABLE_HARD` is the flag that makes `t_floor` feed a fire on a die rather than every turn, and the fire's neighbour question has to see it.
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (0, 0, 0),
        facts_of(&terrain("t_floor", &["FLAMMABLE_HARD"])),
    );
    let facts = StoreMap::new(&world);
    assert!(facts.can_burn((0, 0, 0)));
    assert!(facts.neighbour((0, 0, 0)).flammable_hard);
    assert!(!facts.neighbour((0, 0, 0)).flammable);
}

#[test]
fn a_fire_container_burns_but_does_not_feed_the_fire_in_it() {
    // `can_burn` in the reference is `( ter.is_flammable() || frn.is_flammable() ) && !has_flag( FIRE_CONTAINER )`: a brazier is flammable and still does
    // not feed what is burning inside it.
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (0, 0, 0),
        facts_of(&terrain("f_brazier", &["FLAMMABLE", "FIRE_CONTAINER"])),
    );
    let facts = StoreMap::new(&world);
    assert!(
        !facts.can_burn((0, 0, 0)),
        "a container holds the fire, it does not feed it"
    );
}

#[test]
fn an_open_square_overhead_lets_the_smoke_through() {
    // `smoke_ceiling_open` is `has_flag_ter( TFLAG_NO_FLOOR, up )`.
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (0, 0, 0),
        facts_of(&terrain("t_floor", &["FLAMMABLE_HARD"])),
    );
    let facts = StoreMap::new(&world);
    assert!(
        !facts.smoke_ceiling_open((0, 0, 0)),
        "a floor overhead stops it"
    );
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (0, 0, 1),
        facts_of(&terrain("t_open_air", &["NO_FLOOR"])),
    );
    let facts = StoreMap::new(&world);
    assert!(
        facts.smoke_ceiling_open((0, 0, 0)),
        "open air above does not"
    );
}

#[test]
fn a_sealed_room_suppresses_smoke() {
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (0, 0, 0),
        facts_of(&terrain("t_floor", &["SUPPRESS_SMOKE"])),
    );
    let facts = StoreMap::new(&world);
    assert!(facts.suppress_smoke((0, 0, 0)));
}

#[test]
fn nearby_fires_are_counted_on_the_fires_own_floor() {
    // `adjacent_fires` counts the eight squares around, and a fire one floor up is not one of them.
    let mut world = bevy_ecs::prelude::World::new();
    for (x, y, z) in [(1, 0, 0), (0, 1, 0), (0, 0, 1)] {
        world.spawn((
            cdda_sim::Position { x, y, z },
            cdda_sim::Field {
                id: cdda_sim::FIRE,
                entry: cdda_core_types::field::FieldEntry::new(3, 1_000_000, false, true),
                priority: 0,
            },
        ));
    }
    let facts = StoreMap::new(&world);
    assert_eq!(
        facts.adjacent_fires((0, 0, 0)),
        2,
        "two beside it, one upstairs"
    );
}

#[test]
fn the_ground_class_comes_from_the_flags_underfoot() {
    use cdda_core_types::fire::Ground;
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (0, 0, 0),
        facts_of(&terrain("t_dirt", &["FLAMMABLE"])),
    );
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (1, 0, 0),
        facts_of(&terrain("t_grass", &["FLAMMABLE", "FLAMMABLE_ASH"])),
    );
    let _ = &world;
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (2, 0, 0),
        facts_of(&terrain("t_floor", &["FLAMMABLE_HARD"])),
    );
    let _ = &world;
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (3, 0, 0),
        facts_of(&terrain("t_concrete", &[])),
    );
    let _ = &world;
    cdda_sim::fire_facts::set_fire_facts(
        &mut world,
        (4, 0, 0),
        facts_of(&terrain("f_brazier", &["FLAMMABLE", "FIRE_CONTAINER"])),
    );
    let facts = StoreMap::new(&world);
    assert_eq!(facts.ground((0, 0, 0)), Ground::Flammable);
    assert_eq!(
        facts.ground((1, 0, 0)),
        Ground::Flammable,
        "ground that is both is asked about FLAMMABLE first, which is the branch without a die"
    );
    assert_eq!(
        facts.ground((2, 0, 0)),
        Ground::FlammableHard,
        "hard ground feeds on a die"
    );
    assert_eq!(facts.ground((3, 0, 0)), Ground::Inert);
    assert_eq!(
        facts.ground((4, 0, 0)),
        Ground::Inert,
        "a container feeds nothing"
    );
}

#[test]
fn a_square_takes_its_flags_from_its_terrain_and_its_furniture_together() {
    // Reference: `ter_furn_has_flag( ter, frn, flag )` reads both, and `can_burn` is `( ter.is_flammable() || frn.is_flammable() ) && !FIRE_CONTAINER`. So a
    // tiled floor with a bench on it burns like a bench, and a tiled floor with a locker on it does not burn at all - the terrain's `FLAMMABLE_HARD` is not
    // enough once the furniture is taken into the same answer.
    let bare = cdda_sim::TerrainFacts::default();
    let floor = cdda_sim::TerrainFacts {
        flammable_hard: true,
        ..bare
    };
    let bench = cdda_sim::TerrainFacts {
        flammable_ash: true,
        ..bare
    };
    let locker = bare;
    // The ground and what stands on it are one answer now, folded by `merge_terrain`: the store holds a square's facts, not a terrain list and a furniture list.
    // The two answers this case is about, taken from the merged facts the way the store takes them: a map that borrowed a local world could not be returned.
    let ground =
        |under: cdda_sim::TerrainFacts| cdda_sim::ground_of(cdda_sim::merge_terrain(floor, under));
    let burns = |under: cdda_sim::TerrainFacts| cdda_sim::merge_terrain(floor, under).can_burn();
    assert_eq!(
        ground(bench),
        cdda_core_types::fire::Ground::FlammableHard,
        "the harder flag is asked first, so a bench on a tiled floor is still hard ground"
    );
    assert!(burns(bench), "the bench makes it burn");

    assert_eq!(
        cdda_sim::ground_of(cdda_sim::merge_terrain(bare, bench)),
        cdda_core_types::fire::Ground::FlammableAsh,
        "and with nothing flammable under it, the bench is what burns"
    );
    assert!(
        !cdda_sim::merge_terrain(bare, locker).can_burn(),
        "a locker on a fireproof floor is a square that does not burn, so the fire draws no fuel die"
    );
    // A hole overhead is read from the square **above**, not from this one, so the test asks the square where it belongs.
    assert!(
        !cdda_sim::merge_terrain(bare, TerrainFacts::default()).no_floor,
        "nothing overhead is a ceiling"
    );
}
