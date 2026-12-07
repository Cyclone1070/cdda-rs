//! **A forest chunk is not finished until its items are on it** (`src/mapgen_functions.cpp:1175-1183`, `1202-1205`).

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use bevy_ecs::prelude::*;
use cdda_core_types::rng::{Recording, Rolls};
use cdda_sim::forest_chunk::finish;
use cdda_sim::item_registry::{Kind, set_item_types};
use cdda_sim::liquid_source::set_liquid_sources;
use std::collections::BTreeMap;

const DIRT: u32 = 1;
const PUDDLE: u32 = 2;

fn world() -> World {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[
            Kind {
                id: "stick",
                volume_ml: 100,
                weight_g: 100,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            Kind {
                id: "water",
                volume_ml: 10,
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
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("water is registered");
    set_liquid_sources(&mut world, BTreeMap::from([(PUDDLE, (water, (40, 240)))]));
    let mut groups = BTreeMap::new();
    groups.insert(
        "forest_test".to_string(),
        cdda_content::item_group_draw::Definition {
            id: "forest_test".to_string(),
            distribution: true,
            entries: vec![cdda_content::item_group_draw::Entry::Item {
                id: "stick".to_string(),
                probability: 100,
                count: (1, 1),
                charges: (-1, -1),
                container: None,
                event: None,
            }],
        },
    );
    cdda_sim::item_groups::set_groups(&mut world, groups);
    world
}

fn code_of(name: &str) -> Option<u32> {
    match name {
        "t_dirt" => Some(DIRT),
        "t_puddle" => Some(PUDDLE),
        _ => None,
    }
}

/// The chunk's terrain, then its items: the puddle square holds water (built, so seed and variant first), and the biome's
/// placement runs **after** every square.
#[test]
fn a_finished_chunk_holds_its_liquid_and_its_biome_items() {
    let mut world = world();
    let drawn = vec![
        vec![Some("t_dirt".to_string()), Some("t_puddle".to_string())],
        vec![Some("t_dirt".to_string()), Some("t_dirt".to_string())],
    ];
    cdda_sim::singletons::put_rolls(
        &mut world,
        Rolls::replaying(
            Recording::parse(
                "int 0 2147483647 9001\nbits 11\nint 40 240 120\n\
                 real 0 1 0.1\nint 0 1 1\nint 0 1 0\nint 0 99 10\n\
                 real 0 1 0.0\nint 0 2147483647 9002\nbits 12\n",
            )
            .expect("a recording"),
        ),
    );
    let finished = finish(
        &mut world,
        &drawn,
        (0, 0, 0),
        &code_of,
        "forest_test",
        60,
        1.0,
    );
    assert_eq!(finished.squares, 4, "every square of the chunk");
    assert_eq!(
        finished.items.len(),
        1,
        "one placement: {:?}",
        finished.items
    );
    assert_eq!(finished.items[0].square, (1, 0), "the axis draws name it");
    assert_eq!(finished.items[0].item, "stick");
    let water = cdda_sim::items_at(&mut world, (1, 0));
    assert_eq!(water.len(), 2, "the water and the stick: {water:?}");
    let left = cdda_sim::singletons::take_rolls(&mut world).expect("the dice came back");
    assert_eq!(left.recording_remaining(), Some(0), "every die in order");
}
