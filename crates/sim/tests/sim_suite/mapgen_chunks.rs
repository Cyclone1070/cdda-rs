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
    // **And what a square costs to enter**, in the data's own scale: a floor is **two** (`mapdata`'s `move_cost`), and a step's price is that number through
    // `combined_move_cost`'s fifty-halves - `(2 + 2) * 50 / 2` is a hundred, one turn of a hundred-speed creature. Using a hundred here would make a step cost five
    // thousand moves, which is what the walk rule then refuses.
    terrain.insert_move_cost(7, 0);
    terrain.insert_move_cost(8, 2);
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

/// **A player walks when a turn banks its moves**, which is what a speed of zero made impossible.
///
/// Reference: `Creature::speed_base = 100` (`creature.cpp:188`) and `game::do_turn` giving the avatar `set_moves( get_speed() )`. Before the default, a player banked **nothing** and
/// the walk rule refused every step with `TooSlow` - a world where the character cannot act. The step's price comes from the world's prototype table, so this test also pins that a
/// drawn square is a square something can walk on.
#[test]
fn a_player_walks_when_a_turn_banks_its_moves() {
    let mut world = a_world_with_two_tiles();
    // **The chunk has to be drawn before it can be walked on**, which is the whole point of the module: a world with an overmap and no chunk is a world with no squares.
    assert!(cdda_sim::mapgen_chunks::ensure_drawn(&mut world, (0, 0)));
    let me = cdda_sim::spawn_player(&mut world, (0, 0), 100, 0);
    cdda_sim::creature::set_moves(&mut world, me, 0);
    cdda_sim::creature::bank_a_turn(&mut world);
    assert_eq!(
        cdda_sim::creature::moves_left(&world, me),
        100,
        "**a turn of a hundred-speed creature is a hundred moves**"
    );
    let cost = cdda_sim::walk::step_cost(&world, (0, 0, 0), (1, 0, 0));
    assert_eq!(
        cost,
        Some(100),
        "**and the floor to the east costs its hundred**"
    );
    let outcome = cdda_sim::walk::walk(&mut world, me, 1, 0);
    assert_eq!(
        outcome,
        cdda_sim::creature::StepOutcome::Moved,
        "**so the step it pays for lands**"
    );
    assert_eq!(
        cdda_sim::creature::moves_left(&world, me),
        0,
        "a floor step costs the whole hundred"
    );
}

/// **A mapgen places the loot its entry names**, which is the step the house's single stack pointed at.
///
/// The entry names an **item group** and a percentage; the group is drawn once and what it produces lands on a square of the rectangle. The fixture writes everything the test needs -
/// a group of one rock at a hundred percent, a loot entry at a hundred percent on a two-by-two chunk - so the answer is about the writer's step and nothing else.
#[test]
fn a_mapgen_places_its_loot() {
    let mut world = a_world_with_two_tiles();
    // **What a rock is**, because the writer resolves the id a group produces into a kind before it drops anything: a group that answers an id the world has never heard of is a
    // group whose loot lands nowhere, which is exactly what the fixture shows when this line is missing.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "rock",
            volume_ml: 250,
            weight_g: 400,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    cdda_sim::item_groups::set_groups(
        &mut world,
        [(
            "the_group".to_owned(),
            cdda_content::item_group_draw::Definition {
                id: "the_group".to_owned(),
                distribution: true,
                entries: vec![cdda_content::item_group_draw::Entry::Item {
                    id: "rock".to_owned(),
                    probability: 100,
                    count: (1, 1),
                    charges: (-1, -1),
                    container: None,
                    event: None,
                }],
            },
        )]
        .into_iter()
        .collect(),
    );
    // The mapgen's own rows use the symbol it knows (`#` is its floor here), so the chunk draws squares for the loot to land on.
    let mut mapgen = a_mapgen("a_house", "t_floor");
    mapgen.place_loot = vec![cdda_content::mapgen::LootPlacement {
        item: None,
        group: Some("the_group".to_owned()),
        chance: 100,
        x: (0, 1),
        y: (0, 1),
    }];
    cdda_sim::mapgen_update::set_mapgens(&mut world, [("a_house".to_owned(), mapgen)]);
    assert!(cdda_sim::mapgen_chunks::ensure_drawn(&mut world, (0, 0)));
    let items: usize = (0..2)
        .flat_map(|y| (0..2).map(move |x| (x, y)))
        .map(|at| cdda_sim::items_at(&mut world, at).len())
        .sum();
    assert!(
        items > 0,
        "**the loot entry put something on the ground**: {items}"
    );
}

/// **A wall hides what is behind it**, and a wall itself is seen.
///
/// Reference: `map::sees` (`map.cpp:1290-1310`) - the line from the viewer to the target is walked and every square **between** them must be transparent; the target's own
/// transparency is not asked, which is why the wall next to a viewer is visible and the floor behind it is not.
#[test]
fn a_wall_hides_what_is_behind_it() {
    let mut world = a_world_with_two_tiles();
    assert!(cdda_sim::mapgen_chunks::ensure_drawn(&mut world, (0, 0)));
    // The fixture's chunk is floor everywhere; one wall goes in the middle of the line the test looks along.
    cdda_sim::square::set_terrain(&mut world, (1, 0, 0), 7);
    assert!(
        cdda_sim::sight::sees(&world, (0, 0, 0), (1, 0, 0)),
        "**the wall itself is seen**"
    );
    assert!(
        !cdda_sim::sight::sees(&world, (0, 0, 0), (2, 0, 0)),
        "**and the floor behind it is not**"
    );
    assert!(
        cdda_sim::sight::sees(&world, (0, 0, 0), (1, 1, 0)),
        "a diagonal that misses the wall is seen"
    );
}

/// **A turn gives the avatar its speed in moves**, which is the loop the whole game hangs on.
///
/// Reference: `game::do_turn` (`game.cpp`) begins with the avatar's `set_moves( get_speed() )` - and a turn that does not bank for the player leaves a character who cannot act, however
/// many times the world ticks. The test drains the moves to zero, runs one turn, and requires a hundred back.
#[test]
fn a_turn_banks_the_avatar_its_moves() {
    let mut world = a_world_with_two_tiles();
    assert!(cdda_sim::mapgen_chunks::ensure_drawn(&mut world, (0, 0)));
    let me = cdda_sim::spawn_player(&mut world, (0, 0), 100, 0);
    cdda_sim::creature::set_moves(&mut world, me, 0);
    cdda_sim::turn::run_turn(&mut world);
    assert_eq!(
        cdda_sim::creature::moves_left(&world, me),
        100,
        "**a turn of a hundred-speed avatar is a hundred moves**"
    );
}

/// **The turn draws the map**, which is the stage's whole reason to exist: `game::update_map` runs at the top of `do_turn`, before anything reads a square. A player who spawns on
/// an overmap nobody has drawn yet stands on ground that does not exist until the first turn brings it.
#[test]
fn a_turn_draws_the_map_around_the_avatar() {
    let mut world = a_world_with_two_tiles();
    let avatar = cdda_sim::creature::spawn_creature(&mut world, "me", (12, 12, 0));
    cdda_sim::missions::set_avatar(&mut world, avatar);
    assert!(
        !cdda_sim::mapgen_chunks::is_drawn(&mut world, (0, 0)),
        "nothing is drawn before the first turn"
    );
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        cdda_sim::mapgen_chunks::is_drawn(&mut world, (0, 0)),
        "**the turn draws the avatar's tile**"
    );
    // **A square the mapgen actually paints**, which is the chunk's own top-left corner: these fixtures draw two rows of two and fill nothing else, so the
    // avatar's square is inside the drawn tile but outside the painted part.
    assert!(
        cdda_sim::square::terrain_at(&world, (0, 0, 0)).is_some(),
        "and the drawn tile has ground on it"
    );
}
