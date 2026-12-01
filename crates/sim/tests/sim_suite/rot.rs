//! How rotten a food is: `item::get_relative_rot` (`item.cpp:8092-8098`), `rot / shelf life`.
//!
//! The shelf life is the comestible slot's `spoils` (`item::get_shelf_life`, `item.cpp:8080-8090`), which the loader carries in turns; the rot is the turns a
//! [`cdda_sim::GroundItem`] has lain somewhere. The reference scales that accumulation by the square's temperature (`item::calc_rot`, `item.cpp:8205-8244`); the
//! temperature half is declared, the ratio is this module.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_sim::item_registry::set_item_spoils;
use cdda_sim::rot::{relative_rot, rot_of};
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
