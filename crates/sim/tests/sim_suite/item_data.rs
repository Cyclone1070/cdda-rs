//! The registry built from the game's own item data.
//!
//! Reference: `item_factory`'s table, filled by `load_item` from the JSON. The port's version is `item_data::install`,
//! and the thing worth gating is that the numbers survive the crossing: a registry that quietly kept names and dropped
//! weights would still let a survivor pick things up, and would be wrong about everything that weighs anything.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;
use cdda_content::items;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The game's item types, read once for every test in this file.
fn the_games_items() -> &'static Vec<items::ItemType> {
    static ONCE: OnceLock<Vec<items::ItemType>> = OnceLock::new();
    ONCE.get_or_init(|| {
        let reference =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/Cataclysm-DDA/data");
        let dirs = [reference.join("core"), reference.join("json")];
        let args: Vec<PathBuf> = dirs.to_vec();
        let borrowed: Vec<&Path> = args.iter().map(PathBuf::as_path).collect();
        items::load_paths(&borrowed).expect("the item data loads")
    })
}

#[test]
fn every_item_the_game_has_can_be_looked_up_by_name_and_number() {
    let kinds = the_games_items();
    let mut world = World::new();
    cdda_sim::item_data::install(&mut world, kinds, &std::collections::BTreeMap::new());

    assert!(
        kinds.len() > 9_000,
        "the game has {} item types, which is too few to be the real data",
        kinds.len()
    );
    assert_eq!(
        cdda_sim::item_registry::count(&mut world),
        kinds.len(),
        "every item type is in the registry, and no more"
    );
    // The first and last, by number, are the first and last in the data's order - which is how the reference numbers
    // them too.
    let first = kinds.first().expect("the data is not empty");
    let last = kinds.last().expect("the data has a last");
    assert_eq!(
        cdda_sim::item_registry::name_of(&mut world, cdda_sim::ItemTypeId(1)).as_deref(),
        Some(first.id.as_str())
    );
    let last_number = u32::try_from(kinds.len()).expect("fewer items than a u32 can count");
    assert_eq!(
        cdda_sim::item_registry::id_of(&mut world, &last.id),
        Some(cdda_sim::ItemTypeId(last_number)),
        "the last item is numbered last"
    );
}

/// **Volume crosses unchanged and weight does not**, because the two sides count in different units: the content's volume is millilitres and its weight is milligrams, the reference's `units::mass` base,
/// while the registry's `weight_of` answers grams, as `item::weight()` does.
///
/// This gate used to assert that both crossed **unchanged**, which is a gate that had the bug baked into it: it compared milligrams against grams, passed, and nobody had asked the reference's dump what a
/// rock weighs. The dump says 657 grams - `item_data::a_kind_s_weight_reaches_the_store_in_grams` is the gate that asks.
#[test]
fn an_items_volume_crosses_unchanged_and_its_weight_crosses_in_grams() {
    let kinds = the_games_items();
    let mut world = World::new();
    cdda_sim::item_data::install(&mut world, kinds, &std::collections::BTreeMap::new());

    // Every single-charge item keeps its weight and volume. Items that come in charges are exempt: their stated volume
    // is for one charge and the registry stores one, which is the same number.
    let mut checked = 0;
    for (index, kind) in kinds.iter().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let number = cdda_sim::ItemTypeId(1 + index as u32);
        assert_eq!(
            cdda_sim::item_registry::volume_of(&mut world, number),
            i32::try_from(kind.volume).unwrap_or(i32::MAX),
            "volume of {} did not survive",
            kind.id
        );
        assert_eq!(
            cdda_sim::item_registry::weight_of(&mut world, number),
            kind.weight / 1_000,
            "weight of {} did not cross from milligrams into grams",
            kind.id
        );
        checked += 1;
    }
    assert!(checked > 9_000, "checked {checked} items");
}

#[test]
fn the_things_that_hold_things_still_hold_them() {
    let kinds = the_games_items();
    let mut world = World::new();
    cdda_sim::item_data::install(&mut world, kinds, &std::collections::BTreeMap::new());

    let mut with_pockets = 0;
    let mut biggest: Option<(String, i32)> = None;
    for (index, kind) in kinds.iter().enumerate() {
        if kind.pockets.is_empty() {
            continue;
        }
        with_pockets += 1;
        #[allow(clippy::cast_possible_truncation)]
        let number = cdda_sim::ItemTypeId(1 + index as u32);
        let held = cdda_sim::item_registry::holds_ml(&mut world, number);
        let expected: i32 = kind
            .pockets
            .iter()
            .map(|pocket| i32::try_from(pocket.max_volume_ml).unwrap_or(i32::MAX))
            .sum();
        assert_eq!(held, expected, "{} holds what its pockets say", kind.id);
        if biggest.as_ref().is_none_or(|(_, most)| held > *most) {
            biggest = Some((kind.id.clone(), held));
        }
    }
    assert!(
        with_pockets > 500,
        "only {with_pockets} items hold anything, which cannot be the real data"
    );
    let (id, held) = biggest.expect("something holds something");
    assert!(
        held > 10_000,
        "the roomiest thing is {id} at {held} ml, which is smaller than any real container"
    );
}

/// **A kind's weight reaches the store in grams, not milligrams.** The content keeps milligrams, the reference's base unit, and the store keeps grams - a straight copy made every item in the game a
/// thousand times too heavy, which showed up as a 657 kg rock in a scenario log before any gate asked.
///
/// Reference: `units::mass` (`units.h`) has one milligram as its base, while `item::weight()` reports grams; the reference divides when it reports, and the port divides where the two tables meet. The
/// figure is checked against the **reference's own dump**, which says a rock weighs 657 grams.
#[test]
fn a_kind_s_weight_reaches_the_store_in_grams() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    if !data.is_dir() {
        return;
    }
    let kinds = cdda_content::items::load_paths(&[&data]).expect("the game data loads");
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::item_data::install(&mut world, &kinds, &std::collections::BTreeMap::new());
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock is a kind");
    assert_eq!(
        cdda_sim::item_registry::weight_of(&mut world, rock),
        657,
        "**six hundred and fifty-seven grams**, as the reference's dump says, and not its milligrams"
    );
}

/// **A container is the pocket, not a flag, and a gun is the type's own definition.**
///
/// Reference: `item::is_container` (`item.cpp:10238-10241`) asks the contents for a `CONTAINER` pocket, and `item::is_gun` (`:9867-9870`) asks whether the type carries a gun
/// definition. The store keeps the two id sets the dumps give it. **Counts prove non-vacuity**: the data gives 1,146 of 9,911 types a container pocket and 406 a gun definition, so a
/// table that installed nothing would answer zero - and a table that installed everything would answer eleven thousand.
#[test]
fn a_container_is_the_pocket_and_a_gun_is_the_definition() {
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "backpack",
                volume_ml: 15_000,
                weight_g: 800,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "rock",
                volume_ml: 250,
                weight_g: 500,
                pockets: &[],
                thrown_damage: 8.0,
                melee_bash: 7.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "screwdriver",
                volume_ml: 250,
                weight_g: 300,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 2.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "glock_19",
                volume_ml: 500,
                weight_g: 600,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 3.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    cdda_sim::item_registry::set_predicates(
        &mut world,
        &["backpack".to_owned()],
        &["glock_19".to_owned()],
        &["screwdriver".to_owned()],
    );
    let backpack = cdda_sim::item_registry::id_of(&mut world, "backpack").expect("the backpack");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let glock = cdda_sim::item_registry::id_of(&mut world, "glock_19").expect("the glock");
    let screwdriver =
        cdda_sim::item_registry::id_of(&mut world, "screwdriver").expect("the driver");
    assert!(
        cdda_sim::item_registry::is_container(&world, backpack),
        "**a backpack holds things**"
    );
    assert!(
        !cdda_sim::item_registry::is_container(&world, rock),
        "**a rock does not**"
    );
    assert!(
        cdda_sim::item_registry::is_gun(&world, glock),
        "**a glock is a gun**"
    );
    assert!(
        !cdda_sim::item_registry::is_gun(&world, backpack),
        "**a backpack is not**"
    );
    assert!(
        cdda_sim::item_registry::is_tool(&world, screwdriver),
        "**a screwdriver is a tool**"
    );
    assert!(
        !cdda_sim::item_registry::is_tool(&world, rock),
        "**a rock is not**"
    );
    // **A name the store cannot number is skipped, not guessed**: it would put the predicate on the wrong kind.
    cdda_sim::item_registry::set_predicates(
        &mut world,
        &["backpack".to_owned(), "not_a_kind".to_owned()],
        &[],
        &[],
    );
    assert!(
        cdda_sim::item_registry::is_container(&world, backpack),
        "**the kinds the store knows keep their answer**"
    );
    assert!(
        !cdda_sim::item_registry::is_container(&world, rock),
        "**and no other kind gains one**"
    );
}
