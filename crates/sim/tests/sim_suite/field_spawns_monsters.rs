//! **A field that spawns monsters leaves them on the map**, which is the one thing the port could not do before: the gate, the group and the
//! square were all ported and none of them had a caller in the world.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;

fn a_world() -> World {
    let mut world = World::new();
    for x in 8..=12 {
        for y in 8..=12 {
            cdda_sim::square::set_terrain(&mut world, (x, y, 0), 1);
        }
    }
    let mut terrain = cdda_sim::terrain_table::TerrainTable::default();
    terrain.insert(1, true);
    terrain.insert_move_cost(1, 2);
    cdda_sim::singletons::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::default(),
        },
    );
    let dirs = [std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json")];
    let dirs: Vec<&std::path::Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
    let groups = cdda_content::monster_groups::load_paths(&dirs).expect("the groups load");
    // **Every monster the group can deal**, because a group names more than one and a kind the registry does not know is a spawn the world drops.
    let flat = cdda_content::monster_groups::flatten("GROUP_ZOMBIE", &groups);
    let kinds: Vec<cdda_sim::monster_registry::MonsterKind<'_>> = flat
        .iter()
        .map(|id| cdda_sim::monster_registry::MonsterKind {
            id: id.as_str(),
            hp: 30,
        })
        .collect();
    cdda_sim::monster_registry::set_monster_types(&mut world, &kinds);
    cdda_sim::monster_groups::set_groups(&mut world, groups);
    world
}

/// **The field's ask becomes creatures**, one per monster the group gave back, each standing where the placement put it.
#[test]
fn a_field_that_triggers_leaves_its_monsters_on_the_map() {
    let mut world = a_world();
    let pending = cdda_sim::PendingSpawn {
        group: "GROUP_ZOMBIE".to_owned(),
        chance: 1,
        count: 3,
        radius: 2,
        square: (10, 10, 0),
    };
    let mut rolls = cdda_core_types::rng::Rolls::new(4242);
    let made = cdda_sim::monster_spawning::spawn_the_monsters_a_field_asked_for(
        &mut world, &pending, &mut rolls,
    );
    assert_eq!(made.len(), 3, "every monster the group was asked for");
    let mut query =
        world.query_filtered::<&cdda_sim::Position, With<cdda_sim::creature::CreatureKind>>();
    let squares: Vec<(i32, i32)> = query.iter(&world).map(|at| (at.x, at.y)).collect();
    assert_eq!(
        squares.len(),
        3,
        "and every one of them is a creature: {squares:?}"
    );
    for (x, y) in &squares {
        assert!(
            (8..=12).contains(x) && (8..=12).contains(y),
            "{x},{y} stayed inside the radius"
        );
    }
}

/// **A group the world does not have spawns nothing**, rather than inventing a monster: the ask is answered with creatures or with none.
#[test]
fn a_group_table_the_world_lacks_spawns_nothing() {
    let mut world = World::new();
    let pending = cdda_sim::PendingSpawn {
        group: "GROUP_ZOMBIE".to_owned(),
        chance: 1,
        count: 3,
        radius: 2,
        square: (10, 10, 0),
    };
    let mut rolls = cdda_core_types::rng::Rolls::new(4242);
    assert!(
        cdda_sim::monster_spawning::spawn_the_monsters_a_field_asked_for(
            &mut world, &pending, &mut rolls
        )
        .is_empty()
    );
}
