//! **The movement modes**, and what each does to the price of a step.
//!
//! Source: `corpus/move-modes.json` (`--dump-move-modes`), the oracle's copy of `data/json/move_modes.json`. Running is a multiplier of two and a step
//! costs `1.0 / 2` of what a walk costs (`character.cpp:10530-10534`); crouching is half a walk's speed and twice its price; prone is a fifth and five times.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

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

/// **The loop the last two rounds built closes on itself**: a run is wind, wind is price, and the price of a later step is dearer than the price of an earlier one.
///
/// Reference: `run_cost` divides by `stamina_move_cost_mod`, which is `( stamina / stamina_max + 1 ) / 2` (`character.cpp:7006-7010` reads the same modifier for the burn, and
/// `character.cpp:10530` for the price), so a survivor with a tenth of its wind pays `2 / 1.1` - 82 percent more - for the same square. This test walks a runner
/// across a floor and requires the price to grow with every step, which no single rule in the port could have produced on its own.
#[test]
fn a_runner_pays_more_for_the_last_square_than_the_first() {
    use cdda_core_types::level::Level;
    use cdda_sim::creature::{Stamina, spawn_creature};
    use cdda_sim::terrain_table::TerrainTable;
    let mut world = bevy_ecs::world::World::new();
    let mut level = Level::new();
    for x in 0..12 {
        level.set_terrain(x, 0, 1, 1);
    }
    cdda_sim::load_level(&mut world, &level);
    let mut terrain = TerrainTable::new();
    terrain.insert(1, true);
    // **A floor square is two points**: combined_move_cost bills in hundredths, so two and two is a step of a hundred.
    terrain.insert_move_cost(1, 2);
    cdda_sim::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain,
            furniture: TerrainTable::new(),
        },
    );
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));
    let all = modes();
    cdda_sim::move_modes::set_move_modes(&mut world, &all);
    let runner = spawn_creature(&mut world, "the runner", (0, 0, 0));
    world.entity_mut(runner).insert(Stamina {
        cur: 1000.0,
        max: 1000.0,
    });
    world
        .entity_mut(runner)
        .insert(cdda_sim::move_modes::Moving("run".to_owned()));
    // **A body that can pay for a step**: a creature straight out of the spawner has no moves of its own until a turn gives it some.
    world
        .entity_mut(runner)
        .insert(cdda_sim::creature::Moves { left: 1000 });
    world.entity_mut(runner).insert(cdda_sim::walk::LimbCost {
        move_speed: 1.0,
        footing: 1.0,
        flat_ground: 1.0,
    });
    let mut prices = Vec::new();
    for step in 0..6 {
        // **A turn's moves**, which the walk costs: a creature without any cannot take the step at all.
        cdda_sim::creature::give_moves(&mut world, runner, 1000);
        let price = cdda_sim::walk::price_of_step(&world, runner, 100);
        prices.push(price);
        let outcome = cdda_sim::walk::walk(&mut world, runner, 1, 0);
        assert_eq!(
            outcome,
            cdda_sim::creature::StepOutcome::Moved,
            "**step {step} at a price of {price}**"
        );
    }
    assert_eq!(
        prices.first().copied(),
        Some(50),
        "**a rested runner pays half of a hundred**"
    );
    for pair in prices.windows(2) {
        assert!(
            pair[1] >= pair[0],
            "**a step is never cheaper than the one before it**: {prices:?}"
        );
    }
    assert!(
        prices.last().copied().unwrap_or(0) > 50,
        "**and the last square costs more than the first**: {prices:?}"
    );
}
