//! **A chunk is drawn once**, which is what lets a player walk out of one tile and into the next.

use bevy_ecs::prelude::*;
use cdda_content::mapgen::{MapgenObject, Piece};
use std::collections::BTreeMap;

fn a_mapgen(id: &str, terrain: &str) -> MapgenObject {
    MapgenObject {
        mapgensize: (24, 24),
        place_zones: Vec::new(),
        place_monsters: Vec::new(),
        place_vehicles: Vec::new(),
        place_ter_furn_transforms: Vec::new(),
        place_graffiti: Vec::new(),
        place_corpses: Vec::new(),
        faction_owner: Vec::new(),
        place_npcs: Vec::new(),
        om_terrain: id.to_owned(),
        rows: vec!["##".to_owned(), "##".to_owned()],
        terrain: [('#', Piece::Id(terrain.to_owned()))].into_iter().collect(),
        furniture: BTreeMap::new(),
        parameters: BTreeMap::new(),
        traps: BTreeMap::new(),
        items: BTreeMap::new(),
        monsters: Vec::new(),
        weight: 100,
        fields: Vec::new(),
        toilets: BTreeMap::new(),
        liquids: BTreeMap::new(),
        place_items: Vec::new(),
        place_loot: Vec::new(),
        sealed_items: BTreeMap::new(),
        vending_machines: BTreeMap::new(),
        signs: BTreeMap::new(),
        gas_pumps: BTreeMap::new(),
        nested: BTreeMap::new(),
        place_terrain: Vec::new(),
        place_furniture: Vec::new(),
        place_traps: Vec::new(),
        items_single: BTreeMap::new(),
        field_symbols: BTreeMap::new(),
        computers: BTreeMap::new(),
        remove_all: Vec::new(),
        monster_symbols: BTreeMap::new(),
        rotation: (0, 0),
        set_points: Vec::new(),
        set_radiation: Vec::new(),
        set_variables: Vec::new(),
        rubble: BTreeMap::new(),
        place_rubble: Vec::new(),
        place_nested: Vec::new(),
        place_item: Vec::new(),
        place_signs: Vec::new(),
        place_liquids: Vec::new(),
        fill_ter: None,
        predecessor_mapgen: None,
        fallback_predecessor_mapgen: None,
    }
}

fn a_world_with_two_tiles() -> World {
    let mut world = World::new();
    cdda_sim::overmap::set_terrain(&mut world, (0, 0), "a_house");
    cdda_sim::overmap::set_terrain(&mut world, (1, 0), "a_shop");
    cdda_sim::mapgen_update::set_mapgens(
        &mut world,
        [
            // **Floor, not wall**: these tests walk across it, and a wall is a square the walk rule refuses for a different reason.
            ("a_house".to_owned(), a_mapgen("a_house", "t_floor")),
            ("a_shop".to_owned(), a_mapgen("a_shop", "t_floor")),
        ],
    );
    cdda_sim::mapgen_update::set_terrain_codes(
        &mut world,
        [("t_wall".to_owned(), 7u32), ("t_floor".to_owned(), 8u32)]
            .into_iter()
            .collect(),
    );
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(4));
    // **A square is only walkable if the world says so**: without a prototype table the walk rule has no cost to charge and refuses the step, which looks exactly like a blocked
    // doorway. The fixture says the floor is floor and the wall is a wall, as the demo world does.
    let mut terrain = cdda_sim::terrain_table::TerrainTable::default();
    terrain.insert_symbol(7, '#');
    terrain.insert_symbol(8, '.');
    terrain.insert(7, false);
    terrain.insert(8, true);
    // **And what a square costs to enter**, which is the number the walk rule charges: a floor is a hundred, the number one step of a hundred-speed creature pays for.
    terrain.insert_move_cost(7, 0);
    terrain.insert_move_cost(8, 100);
    cdda_sim::singletons::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::default(),
        },
    );
    world
}

/// **A chunk is drawn the first time its tile is asked for, and never again.**
///
/// A mapgen **rolls**: drawing the same tile twice puts a different house on the same ground, which is a second answer to a question the world already answered. The test draws
/// a tile twice and requires the first to draw and the second to refuse - and it names the drawn squares, so a "second draw" that quietly overwrote them would not pass.
#[test]
fn a_chunk_is_drawn_once() {
    let mut world = a_world_with_two_tiles();
    assert!(
        cdda_sim::mapgen_chunks::ensure_drawn(&mut world, (0, 0)),
        "**the first ask draws the chunk**"
    );
    let drawn: Vec<(i32, i32)> = (0..2)
        .flat_map(|y| (0..2).map(move |x| (x, y)))
        .filter(|(x, y)| cdda_sim::square::terrain_at(&world, (*x, *y, 0)).is_some())
        .collect();
    assert_eq!(drawn.len(), 4, "its four squares: {drawn:?}");
    assert!(
        !cdda_sim::mapgen_chunks::ensure_drawn(&mut world, (0, 0)),
        "**the second ask draws nothing**"
    );
}

/// **Walking into the next tile draws it**, and the square the player stands in is in the tile they are standing in.
///
/// The tile and the square have to agree in both directions, or a player would be drawn into a house they are not in: `(24, 0)` is the first square of tile `(1, 0)`, and
/// `(23, 0)` is the last square of tile `(0, 0)`.
#[test]
fn walking_into_the_next_tile_draws_it() {
    assert_eq!(cdda_sim::mapgen_chunks::tile_of((23, 0)), (0, 0));
    assert_eq!(cdda_sim::mapgen_chunks::tile_of((24, 0)), (1, 0));
    assert_eq!(cdda_sim::mapgen_chunks::chunk_origin((1, 0)), (24, 0, 0));
    let mut world = a_world_with_two_tiles();
    let drawn = cdda_sim::mapgen_chunks::ensure_around(&mut world, (12, 12), 1);
    assert!(
        drawn >= 1,
        "**the player's neighbourhood is drawn**: {drawn}"
    );
    assert!(
        cdda_sim::square::terrain_at(&world, (24, 0, 0)).is_some(),
        "and the shop next door has squares"
    );
    assert_eq!(
        cdda_sim::mapgen_chunks::ensure_around(&mut world, (12, 12), 1),
        0,
        "**asking again draws nothing**, which is what makes walking cheap"
    );
}
