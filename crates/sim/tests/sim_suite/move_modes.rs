//! **The movement modes**, and what each does to the price of a step.
//!
//! Source: `corpus/move-modes.json` (`--dump-move-modes`), the oracle's copy of `data/json/move_modes.json`. Running is a multiplier of two and a step
//! costs `1.0 / 2` of what a walk costs (`character.cpp:10530-10534`); crouching is half a walk's speed and twice its price; prone is a fifth and five times.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::Path;

fn modes() -> Vec<cdda_content::move_modes::MoveMode> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/move-modes.json");
    let text = std::fs::read(&path).expect("the move mode dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::move_modes::load_dump(&value).expect("a modes array")
}

/// **A run costs half of what a walk costs**, which is the whole point of the mode: the survivor pays fewer moves for the same square and burns for it.
#[test]
fn a_run_halves_the_price_of_a_step() {
    use cdda_sim::creature::spawn_creature;
    let mut world = bevy_ecs::world::World::new();
    let all = modes();
    assert_eq!(all.len(), 4, "the game ships four movement modes");
    cdda_sim::move_modes::set_move_modes(&mut world, &all);
    let survivor = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    world.entity_mut(survivor).insert(cdda_sim::walk::LimbCost {
        move_speed: 1.0,
        footing: 1.0,
        flat_ground: 1.0,
    });
    assert_eq!(
        cdda_sim::walk::price_of_step(&world, survivor, 100),
        100,
        "**walking pays the square's own price**"
    );
    world
        .entity_mut(survivor)
        .insert(cdda_sim::move_modes::Moving("run".to_owned()));
    assert_eq!(
        cdda_sim::walk::price_of_step(&world, survivor, 100),
        50,
        "**running is half the price**"
    );
    world
        .entity_mut(survivor)
        .insert(cdda_sim::move_modes::Moving("prone".to_owned()));
    assert_eq!(
        cdda_sim::walk::price_of_step(&world, survivor, 100),
        500,
        "**a crawl is five times**"
    );
}

/// **A run burns seven times the wind of a walk**, and half as many movement points for a square - so a kilometre run is dearer than the walk it replaces but
/// cheaper than walking the same time.
///
/// Reference: `burn_move_stamina` multiplies the ratio by `move_mode->stamina_mult()` and the burn by `get_modifier( character_modifier_move_mode_move_cost_mod )`
/// (`character.cpp:7006-7010`); the dump says running carries seven and two.
#[test]
fn a_run_burns_seven_times_the_wind() {
    use cdda_sim::creature::spawn_creature;
    let mut world = bevy_ecs::world::World::new();
    let all = modes();
    cdda_sim::move_modes::set_move_modes(&mut world, &all);
    let survivor = spawn_creature(&mut world, "the runner", (0, 0, 0));
    world
        .entity_mut(survivor)
        .insert(cdda_sim::creature::Stamina {
            cur: 1000.0,
            max: 1000.0,
        });
    let walked = cdda_sim::regeneration::burn(&mut world, survivor, 100);
    world
        .entity_mut(survivor)
        .insert(cdda_sim::creature::Stamina {
            cur: 1000.0,
            max: 1000.0,
        });
    world
        .entity_mut(survivor)
        .insert(cdda_sim::move_modes::Moving("run".to_owned()));
    let ran = cdda_sim::regeneration::burn(&mut world, survivor, 100);
    assert_eq!(walked, 15, "**a hundred movement points of walking**");
    // 100 * 15 / 100 * 1 (rested) * 7 (mode) * 2 (speed) = 210.
    assert_eq!(
        ran, 210,
        "**the same movement points at a run: seven times the stamina, and twice the speed the burn scales by**"
    );
}
