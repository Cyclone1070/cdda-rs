//! A bite put into a stomach is absorbed by the turn, which is the wire the food rules were missing.
//!
//! Reference: `Character::consume_effects` (`consumption.cpp:1689-1714`) hands the summary to `stomach.ingest`; `Character::update_stomach`
//! (`character_body.cpp:935-1019`) then absorbs it, and here that is `digest_stage` (`turn.rs`) every five minutes.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use cdda_sim::{EatError, ItemTypeId, MealTally, count_on_square, drop_item, eat};

/// One creature with a body, a clock and the rate table the stage reads.
fn a_creature_who_eats(world: &mut World) -> Entity {
    cdda_sim::calendar::set_turn(world, 0);
    let creature = cdda_sim::creature::spawn_creature(world, "the survivor", (0, 0, 0));
    world
        .entity_mut(creature)
        .insert(cdda_sim::body::Needs::default());
    world
        .entity_mut(creature)
        .insert(cdda_sim::body::BodyClock::default());
    // A living body's rates: the guts release vitamins at `5% * hunger` with a floor of `100/24 * hunger`, so **a zero rate releases nothing at all** - which is what
    // an unconfigured creature would answer and what a test must not accidentally model.
    world
        .entity_mut(creature)
        .insert(cdda_sim::needs::NeedsRatesOf(cdda_sim::needs::NeedsRates {
            kcal: 2_000.0,
            hunger: 1.0,
            thirst: 1.0,
            sleepiness: 1.0,
        }));
    creature
}

/// A food whose only content is one vitamin, which is what a drug looks like to the stomach.
fn a_food_with_a_vitamin(kcal: i64, vitamin: &str) -> (BTreeMap<String, i32>, BTreeSet<String>) {
    let mut vitamins = BTreeMap::new();
    vitamins.insert(vitamin.to_owned(), 100);
    let _ = kcal;
    (vitamins, BTreeSet::new())
}

#[test]
fn a_bite_lands_in_the_stomach_and_the_turn_absorbs_it() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);

    // The vitamin the bite carries has to be a type the store knows, or the reference's own rule skips it.
    let mut table = BTreeMap::new();
    table.insert(
        "vitC".to_owned(),
        cdda_content::vitamins::Vitamin {
            id: "vitC".to_owned(),
            weight_per_unit: Some(1),
            vit_type: "vitamin".to_owned(),
            min: 0,
            max: 1200,
            rate: 1,
        },
    );
    cdda_sim::vitamin_registry::set_vitamin_types(&mut world, &table);

    let (vitamins, flags) = a_food_with_a_vitamin(120, "vitC");
    let facts = cdda_sim::food_summary::ItemFacts {
        weight_g: 100,
        volume_ml: 250,
        count: 1,
        quench: 0,
        stated_kcal: 120,
        stated_vitamins: &vitamins,
    };
    let summary = cdda_sim::eating::eat_a_bite(
        &mut world,
        creature,
        &facts,
        &flags,
        0.0,
        cdda_sim::food_summary::Diet::default(),
        &table,
    )
    .unwrap_or_default();
    let _ = &summary;
    let carried = summary.vitamins.get("vitC").copied().unwrap_or(0);
    assert!(carried > 0, "the bite carries the vitamin: {carried}");
    let stomach = world
        .get::<cdda_sim::body::Needs>(creature)
        .map_or(0, |body| body.stomach.contains_ml());
    assert!(stomach > 0, "and it is in the stomach: {stomach} ml");

    // The stage runs every five minutes, but **solids and vitamins move in whole half hours** (`Character::update_stomach` takes `half_hours`), so this runs the
    // half hour the reference waits for rather than the tick that asks.
    // A stomach hands its release to the **guts**, and the guts hand theirs to the body - two half hours, not one.
    for minute in 0..=61 {
        cdda_sim::calendar::set_turn(&mut world, minute * 60);
        cdda_sim::turn::run_turn(&mut world);
    }
    let (stomach, guts, level) = world
        .get::<cdda_sim::body::Needs>(creature)
        .map(|body| {
            (
                body.stomach.vitamins.clone(),
                body.guts.vitamins.clone(),
                body.vitamins.get("vitC").copied().unwrap_or(0),
            )
        })
        .unwrap_or_default();
    assert!(
        level > 0,
        "and the turn absorbed it into the body: {level} (stomach {stomach:?}, guts {guts:?})"
    );
}
// ---------------------------------------------------------------------------
// The seven tests the record claimed and the tree had lost.
//
// They were written with eat (commit e916ad2d), then deleted when commit be098013 rewrote this file for the stomach wire;
// docs/parity.md still described them. Restored here so the charge-spending rule has the tests it says it has.
// ---------------------------------------------------------------------------

/// meat: 46 nutr, no quench, one charge a serving.
/// soup: 30 nutr, 20 quench, five charges a serving.
fn nutrition(kind: ItemTypeId) -> (i32, i32, i32) {
    match kind.0 {
        1 => (46, 0, 1),
        2 => (30, 20, 5),
        _ => (0, 0, 0),
    }
}

#[test]
fn a_bite_of_food_costs_one_charge_and_feeds() {
    let mut world = World::new();
    drop_item(&mut world, (5, 5), ItemTypeId(1), 4);
    let meal = eat(&mut world, (5, 5), ItemTypeId(1), nutrition).expect("there is meat");
    assert_eq!(meal.nutr, 46);
    assert_eq!(meal.charges, 1);
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        3,
        "three left"
    );
}

#[test]
fn a_serving_of_soup_costs_five_charges() {
    let mut world = World::new();
    drop_item(&mut world, (5, 5), ItemTypeId(2), 12);
    let meal = eat(&mut world, (5, 5), ItemTypeId(2), nutrition).expect("there is soup");
    assert_eq!(meal.charges, 5, "one serving is five charges");
    assert_eq!(count_on_square(&mut world, (5, 5), ItemTypeId(2)), 7);
    assert_eq!(meal.quench, 20);
}

#[test]
fn the_last_serving_empties_the_square() {
    let mut world = World::new();
    drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    assert!(eat(&mut world, (5, 5), ItemTypeId(1), nutrition).is_ok());
    assert!(
        world
            .query::<&cdda_sim::GroundItem>()
            .iter(&world)
            .next()
            .is_none(),
        "nothing left"
    );
}

#[test]
fn a_partial_serving_is_not_a_serving() {
    let mut world = World::new();
    drop_item(&mut world, (5, 5), ItemTypeId(2), 3);
    let error = eat(&mut world, (5, 5), ItemTypeId(2), nutrition).expect_err("three is not five");
    assert_eq!(
        error,
        EatError::NotEnoughCharges {
            available: 3,
            needed: 5
        }
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(2)),
        3,
        "nothing was spent"
    );
}

#[test]
fn a_rock_is_not_food() {
    let mut world = World::new();
    drop_item(&mut world, (5, 5), ItemTypeId(9), 1);
    assert_eq!(
        eat(&mut world, (5, 5), ItemTypeId(9), nutrition),
        Err(EatError::NotFood)
    );
}

#[test]
fn an_empty_square_has_nothing_to_eat() {
    let mut world = World::new();
    assert_eq!(
        eat(&mut world, (5, 5), ItemTypeId(1), nutrition),
        Err(EatError::NotThere)
    );
}

#[test]
fn the_tally_adds_up_over_a_meal() {
    let mut world = World::new();
    drop_item(&mut world, (5, 5), ItemTypeId(1), 2);
    drop_item(&mut world, (5, 5), ItemTypeId(2), 5);
    let mut tally = MealTally::default();
    tally.eat(eat(&mut world, (5, 5), ItemTypeId(1), nutrition).expect("meat"));
    tally.eat(eat(&mut world, (5, 5), ItemTypeId(2), nutrition).expect("soup"));
    assert_eq!(
        tally,
        MealTally {
            nutr: 76,
            quench: 20
        }
    );
}

// ---------------------------------------------------------------------------
// The wire: a serving on the square becomes a bite in the stomach, and the charge is spent only if the bite lands.
// ---------------------------------------------------------------------------

/// Meat's numbers: 100 g, 250 ml, one to a bite, 46 kcal.
fn meat_facts(vitamins: &BTreeMap<String, i32>) -> cdda_sim::food_summary::ItemFacts<'_> {
    cdda_sim::food_summary::ItemFacts {
        weight_g: 100,
        volume_ml: 250,
        count: 1,
        quench: 0,
        stated_kcal: 46,
        stated_vitamins: vitamins,
    }
}

#[test]
fn a_serving_on_the_square_lands_in_the_stomach_and_spends_its_charges() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    drop_item(&mut world, (5, 5), ItemTypeId(1), 4);
    let vitamins = BTreeMap::new();
    let registry = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&vitamins);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(1),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 1,
    };
    let summary = cdda_sim::eating::eat_a_serving(&mut world, creature, &serving, &registry)
        .expect("a serving of meat");
    assert!(summary.calories > 0, "the bite carries calories");
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        3,
        "one charge spent"
    );
    let stomach = world
        .get::<cdda_sim::body::Needs>(creature)
        .map_or(0, |body| body.stomach.contains_ml());
    assert!(stomach > 0, "and the bite is in the stomach: {stomach} ml");
}

#[test]
fn a_serving_that_cannot_be_swallowed_spends_nothing() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    drop_item(&mut world, (5, 5), ItemTypeId(2), 3);
    let vitamins = BTreeMap::new();
    let registry = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&vitamins);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(2),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 5,
    };
    let error = cdda_sim::eating::eat_a_serving(&mut world, creature, &serving, &registry)
        .expect_err("three charges are not a five-charge serving");
    assert_eq!(
        error,
        EatError::NotEnoughCharges {
            available: 3,
            needed: 5
        }
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(2)),
        3,
        "nothing was spent"
    );
    let stomach = world
        .get::<cdda_sim::body::Needs>(creature)
        .map_or(0, |body| body.stomach.contains_ml());
    assert_eq!(stomach, 0, "and nothing was swallowed");
}

// ---------------------------------------------------------------------------
// How long a bite takes: `Character::get_consume_time`'s food and drink rates.
// ---------------------------------------------------------------------------

#[test]
fn a_bite_of_food_takes_five_millilitres_a_second() {
    use cdda_sim::eating::{ComestibleType, consume_seconds};
    assert_eq!(consume_seconds(250, 0, 1, ComestibleType::Food, false), 50);
    assert_eq!(consume_seconds(250, 0, 5, ComestibleType::Food, false), 10);
}

#[test]
fn a_drink_takes_fifteen_millilitres_a_second() {
    use cdda_sim::eating::{ComestibleType, consume_seconds};
    assert_eq!(consume_seconds(250, 0, 5, ComestibleType::Drink, false), 3);
    assert_eq!(consume_seconds(250, 0, 1, ComestibleType::Drink, false), 16);
}

#[test]
fn a_zero_volume_falls_back_to_the_type_and_never_below_a_second() {
    use cdda_sim::eating::{ComestibleType, consume_seconds};
    assert_eq!(consume_seconds(0, 100, 1, ComestibleType::Food, false), 20);
    assert_eq!(consume_seconds(1, 0, 1, ComestibleType::Other, false), 1);
    assert_eq!(consume_seconds(0, 0, 1, ComestibleType::Drink, false), 1);
}

#[test]
fn the_eat_verb_forces_the_food_rate() {
    use cdda_sim::eating::{ComestibleType, consume_seconds};
    assert_eq!(consume_seconds(250, 0, 5, ComestibleType::Drink, true), 10);
}

// ---------------------------------------------------------------------------
// The slot already says food or drink; the rule reads it.
// ---------------------------------------------------------------------------

#[test]
fn the_comestible_slot_says_food_or_drink_and_the_rule_reads_it() {
    use cdda_sim::eating::ComestibleType;
    use std::collections::BTreeMap;

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/items/comestibles.json");
    let bytes = std::fs::read(&path).expect("the comestibles recording");
    let value = cdda_json::parse(&bytes).expect("valid json");
    let cdda_json::Value::Object(root) = value else {
        panic!("an object")
    };
    let Some(cdda_json::Value::Array(types)) = root.get("types") else {
        panic!("a types array")
    };
    let mut counts: BTreeMap<ComestibleType, usize> = BTreeMap::new();
    let mut meat = None;
    let mut water = None;
    for entry in types {
        let cdda_json::Value::Object(object) = entry else {
            panic!("an entry")
        };
        let (Some(cdda_json::Value::Str(id)), Some(cdda_json::Value::Str(kind))) =
            (object.get("id"), object.get("comestible_type"))
        else {
            panic!("an id and a comestible_type")
        };
        let mapped = ComestibleType::from_slot(kind);
        *counts.entry(mapped).or_default() += 1;
        if id == "meat" {
            meat = Some(mapped);
        }
        if id == "water" {
            water = Some(mapped);
        }
    }
    assert_eq!(counts.get(&ComestibleType::Food), Some(&1_212), "food");
    assert_eq!(counts.get(&ComestibleType::Drink), Some(&269), "drink");
    assert_eq!(meat, Some(ComestibleType::Food), "meat is food");
    assert_eq!(water, Some(ComestibleType::Drink), "water is a drink");
}

// ---------------------------------------------------------------------------
// The bite takes time on the turn, and an interruption before the swallow spends nothing.
// ---------------------------------------------------------------------------

fn begin_meat(
    world: &mut World,
    creature: bevy_ecs::entity::Entity,
    item: bevy_ecs::entity::Entity,
    registry: &BTreeMap<String, cdda_content::vitamins::Vitamin>,
) {
    let stated = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&stated);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(1),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 1,
    };
    cdda_sim::eating::begin_eating(
        world,
        creature,
        item,
        &serving,
        cdda_sim::eating::ComestibleType::Food,
        0,
        registry,
    )
    .expect("a bite starts");
}

fn stomach_of(world: &bevy_ecs::world::World, creature: bevy_ecs::entity::Entity) -> i64 {
    world
        .get::<cdda_sim::body::Needs>(creature)
        .map_or(0, |body| body.stomach.contains_ml())
}

#[test]
fn eating_takes_the_consume_time_before_the_swallow() {
    use cdda_sim::creature::{Basis, Doing};

    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    let item = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let registry = BTreeMap::new();
    begin_meat(&mut world, creature, item, &registry);

    let doing = world.get::<Doing>(creature).expect("busy");
    assert_eq!(doing.activity, "consume");
    assert_eq!(
        doing.moves_total, 5_000,
        "250 mL at 5 mL/s is 50 s, a hundred moves a second"
    );
    assert_eq!(doing.moves_left, 5_000);
    assert_eq!(doing.basis, Basis::Time);
    assert_eq!(doing.subject, Some(item));
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        1,
        "nothing spent yet"
    );
    assert_eq!(stomach_of(&world, creature), 0, "nothing swallowed yet");

    for _ in 0..50 {
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        0,
        "the charge is spent at the end"
    );
    assert!(
        stomach_of(&world, creature) > 0,
        "and the bite is in the stomach"
    );
}

#[test]
fn an_interrupted_meal_spends_nothing() {
    use cdda_sim::creature::Doing;

    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    let item = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let registry = BTreeMap::new();
    begin_meat(&mut world, creature, item, &registry);
    for _ in 0..25 {
        cdda_sim::turn::run_turn(&mut world);
    }
    assert!(
        cdda_sim::creature::stop_doing(&mut world, creature),
        "it was busy"
    );
    assert!(
        world.get::<Doing>(creature).is_none(),
        "the activity is gone"
    );
    assert!(
        world.get::<cdda_sim::eating::Consuming>(creature).is_none(),
        "and its state with it"
    );
    for _ in 0..50 {
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        1,
        "nothing was spent"
    );
    assert_eq!(stomach_of(&world, creature), 0, "and nothing was swallowed");
}

// ---------------------------------------------------------------------------
// A food that is also a container spills what it holds before it is eaten.
// ---------------------------------------------------------------------------

#[test]
fn a_food_that_is_a_container_spills_its_contents_before_it_is_eaten() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    let bottle = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let water = drop_item(&mut world, (5, 5), ItemTypeId(2), 1);
    assert!(
        cdda_sim::containment::put_inside(&mut world, water, bottle),
        "the water goes in the bottle"
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(2)),
        0,
        "what is inside is not lying on the square"
    );

    let vitamins = BTreeMap::new();
    let registry = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&vitamins);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(1),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 1,
    };
    cdda_sim::eating::eat_a_serving(&mut world, creature, &serving, &registry)
        .expect("the bottle is food");

    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(2)),
        1,
        "the water spilled onto the square rather than going with the bottle"
    );
    assert!(
        cdda_sim::containment::contents_of(&world, bottle).is_empty(),
        "and the bottle was emptied first"
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        0,
        "the bottle itself was eaten"
    );
}

// ---------------------------------------------------------------------------
// A serving that is inside a container on the square is drunk from it.
// ---------------------------------------------------------------------------

#[test]
fn a_serving_inside_a_container_is_eaten_from_it() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    let bottle = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let content = drop_item(&mut world, (5, 5), ItemTypeId(2), 2);
    assert!(
        cdda_sim::containment::put_inside(&mut world, content, bottle),
        "the serving goes in the bottle"
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(2)),
        0,
        "what is inside is not lying on the square"
    );
    let vitamins = BTreeMap::new();
    let registry = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&vitamins);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(2),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 1,
    };
    cdda_sim::eating::eat_a_serving(&mut world, creature, &serving, &registry)
        .expect("the serving inside the bottle is there");
    let contents = cdda_sim::containment::contents_of(&world, bottle);
    assert_eq!(contents.len(), 1, "the serving is still inside");
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(contents[0])
            .map(|item| item.charges),
        Some(1),
        "one charge was spent"
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        1,
        "the bottle stayed on the square"
    );
}

#[test]
fn the_last_charge_empties_the_container() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    let bottle = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let content = drop_item(&mut world, (5, 5), ItemTypeId(2), 1);
    assert!(cdda_sim::containment::put_inside(
        &mut world, content, bottle
    ));
    let vitamins = BTreeMap::new();
    let registry = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&vitamins);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(2),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 1,
    };
    cdda_sim::eating::eat_a_serving(&mut world, creature, &serving, &registry)
        .expect("the last serving is there");
    assert!(
        cdda_sim::containment::contents_of(&world, bottle).is_empty(),
        "the item is gone once its last charge is spent"
    );
    assert_eq!(
        count_on_square(&mut world, (5, 5), ItemTypeId(1)),
        1,
        "and the bottle stays"
    );
}

#[test]
fn a_serving_two_containers_deep_is_still_reachable() {
    let mut world = World::new();
    let creature = a_creature_who_eats(&mut world);
    let crate_ = drop_item(&mut world, (5, 5), ItemTypeId(1), 1);
    let jar = drop_item(&mut world, (5, 5), ItemTypeId(2), 1);
    let water = drop_item(&mut world, (5, 5), ItemTypeId(3), 2);
    assert!(cdda_sim::containment::put_inside(&mut world, jar, crate_));
    assert!(cdda_sim::containment::put_inside(&mut world, water, jar));
    let vitamins = BTreeMap::new();
    let registry = BTreeMap::new();
    let flags = BTreeSet::new();
    let facts = meat_facts(&vitamins);
    let serving = cdda_sim::eating::Serving {
        square: (5, 5),
        kind: ItemTypeId(3),
        facts,
        flags: &flags,
        relative_rot: 0.0,
        diet: cdda_sim::food_summary::Diet::default(),
        charges_to_use: 1,
    };
    cdda_sim::eating::eat_a_serving(&mut world, creature, &serving, &registry)
        .expect("the serving two containers deep is reachable");
    let jar_contents = cdda_sim::containment::contents_of(&world, jar);
    assert_eq!(jar_contents.len(), 1, "the serving is still in the jar");
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(jar_contents[0])
            .map(|item| item.charges),
        Some(1),
        "one charge was spent"
    );
}
