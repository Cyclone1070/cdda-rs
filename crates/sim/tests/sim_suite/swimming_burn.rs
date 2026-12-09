//! **What swimming costs in wind**: the third term of the burn ratio.
//!
//! Reference: `Character::burn_move_stamina` (`character.cpp:6994-7003`). A character standing in deep water who cannot walk on it and is not under it
//! adds `100 / pow( 1.1, swimming skill )` to the burn ratio - a hundred at no skill, sixty-two at five, thirty-eight at ten. The upstream stamina
//! case does not exercise it, so this is transcribed from the source expression and gated behaviourally: dry land, shallow water, waterwalking and
//! walking along the bottom each cost nothing extra.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// A world with deep water and dry floor, and a character standing in one of them.
fn water_world(terrain: &str) -> (World, Entity) {
    let mut world = World::new();
    cdda_sim::terrain_types::set_types(
        &mut world,
        [
            ("t_water".to_owned(), 1),
            ("t_water_sh".to_owned(), 2),
            ("t_floor".to_owned(), 3),
            ("t_bottom".to_owned(), 4),
        ],
    );
    cdda_sim::terrain_types::set_flags(
        &mut world,
        [
            (
                "t_water".to_owned(),
                vec!["SWIMMABLE".to_owned(), "DEEP_WATER".to_owned()],
            ),
            ("t_water_sh".to_owned(), vec!["SWIMMABLE".to_owned()]),
            ("t_floor".to_owned(), Vec::new()),
            // **A bottom you can walk along**: `WALK_UNDERWATER` lets a character walk it, and `GOES_DOWN` is what says the square has a floor below the surface.
            (
                "t_bottom".to_owned(),
                vec!["DEEP_WATER".to_owned(), "GOES_DOWN".to_owned()],
            ),
        ],
    );
    let code = match terrain {
        "t_water" => 1,
        "t_water_sh" => 2,
        "t_bottom" => 4,
        _ => 3,
    };
    world.spawn((
        cdda_sim::square::Terrain { code },
        cdda_sim::Position { x: 0, y: 0, z: 0 },
    ));
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Stamina {
        cur: 1_000.0,
        max: 1_000.0,
    });
    // **The index is what answers a square**: without a rebuild the terrain is an entity the store holds and no square lookup finds.
    cdda_sim::PositionIndex::rebuild(&mut world);
    (world, me)
}

/// **A hundred movement points in deep water burns a hundred more per turn** at no swimming skill, which is the expression's own first figure.
#[test]
fn deep_water_costs_a_hundred_extra_at_no_skill() {
    let (mut world, me) = water_world("t_water");
    assert_eq!(cdda_sim::regeneration::swimming_burn(&world, me), 100);
    // The base rate plus the hundred, with the tank full so the stamina modifier is one.
    assert_eq!(cdda_sim::regeneration::burn(&mut world, me, 100), 115);
}

/// **A swimmer pays less**: `100 / pow(1.1, skill)`, so five points is sixty-two and ten is thirty-eight.
#[test]
fn a_swimmer_pays_less() {
    for (skill, expected) in [(0, 100), (5, 62), (10, 38)] {
        let (mut world, me) = water_world("t_water");
        cdda_sim::skills_of::set_level(&mut world, me, "swimming", skill);
        assert_eq!(
            cdda_sim::regeneration::swimming_burn(&world, me),
            expected,
            "**skill {skill}**"
        );
    }
}

/// **Only deep water costs it**: a shallow crossing is a walk, and a floor is a floor.
#[test]
fn shallow_water_and_dry_land_cost_nothing_extra() {
    for terrain in ["t_water_sh", "t_floor"] {
        let (world, me) = water_world(terrain);
        assert_eq!(
            cdda_sim::regeneration::swimming_burn(&world, me),
            0,
            "**{terrain}**"
        );
    }
}

/// **Whatever lets a character not swim costs nothing extra**, which is the reference's two negations: waterwalking, and walking along the bottom when the
/// square has a floor below the surface.
#[test]
fn waterwalking_and_walking_the_bottom_cost_nothing_extra() {
    let (mut world, me) = water_world("t_water");
    cdda_sim::creature_flags::add_flag(&mut world, me, "WATERWALKING");
    assert_eq!(
        cdda_sim::regeneration::swimming_burn(&world, me),
        0,
        "**waterwalking is not swimming**"
    );
    let (mut world, me) = water_world("t_bottom");
    cdda_sim::creature_flags::add_flag(&mut world, me, "WALK_UNDERWATER");
    assert_eq!(
        cdda_sim::regeneration::swimming_burn(&world, me),
        0,
        "**a bottom to walk on is not swimming either**"
    );
}
