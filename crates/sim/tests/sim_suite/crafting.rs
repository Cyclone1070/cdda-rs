//! Starting a craft.
//!
//! Reference: `Character::start_craft` assigns `ACT_CRAFT` with `recipe::batch_time( guy, batch, 1.0, 0 )` moves, and
//! `Character::making_would_work` refuses when the components are not on hand. The two halves belong together: a craft
//! that started without its components would silently produce something from nothing, and one that started with no
//! duration would finish before it began.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;
use cdda_content::recipes::Recipe;
use cdda_sim::crafting::{Craft, Making, begin_craft, workbench_speed};
use cdda_sim::creature::{Basis, Doing, moves_left, set_speed, spawn_creature};

/// What a crafter has, with all four questions answered by the given closures.
fn supplies_tools<'a>(
    components: impl Fn(&str) -> i32 + 'a,
    held: impl Fn(&str) -> i32 + 'a,
    charges: impl Fn(&str) -> i32 + 'a,
    qualities: impl Fn(&str, i32) -> i32 + 'a,
) -> cdda_sim::crafting::Supplies<'a> {
    cdda_sim::crafting::Supplies {
        components: Box::leak(Box::new(components)),
        held: Box::leak(Box::new(held)),
        charges: Box::leak(Box::new(charges)),
        qualities: Box::leak(Box::new(qualities)),
        known: &(|_: &str| true),
    }
}

/// What a crafter has, with the components filled in and nothing else.
///
/// The tool and quality questions answer zero, which is what the recipes in these tests ask for: none of them names a tool or a quality.
fn supplies_with<'a>(components: impl Fn(&str) -> i32 + 'a) -> cdda_sim::crafting::Supplies<'a> {
    cdda_sim::crafting::Supplies {
        components: Box::leak(Box::new(components)),
        held: &(|_: &str| 0),
        charges: &(|_: &str| 0),
        qualities: &(|_: &str, _: i32| 0),
        // These recipes are about what is on hand, not about knowledge: a crafter is taken to know what it is making unless a test says otherwise.
        known: &(|_: &str| true),
    }
}

/// A name table with the given numbers filled in, the way a loaded registry would be.
fn names_for(entries: &[(u32, &str)]) -> cdda_sim::item_registry::ItemNames {
    let highest = entries.iter().map(|(number, _)| *number).max().unwrap_or(0);
    let mut names = cdda_sim::item_registry::ItemNames {
        names: vec![String::new(); highest as usize + 1],
        by_name: std::collections::BTreeMap::new(),
        volumes_ml: vec![0; highest as usize + 1],
        weights_g: vec![0; highest as usize + 1],
        holds_ml: vec![0; highest as usize + 1],
        pockets: Vec::new(),
        pocket_ranges: vec![(0, 0); highest as usize + 1],
        thrown_damage: Vec::new(),
        melee_bash: Vec::new(),
        melee_cut: Vec::new(),
        melee_stab: Vec::new(),
        to_hit: Vec::new(),
    };
    for (number, name) in entries {
        if let Some(slot) = names.names.get_mut(*number as usize) {
            (*name).clone_into(slot);
        }
        names
            .by_name
            .insert((*name).to_owned(), cdda_sim::ItemTypeId(*number));
    }
    names
}

fn recipe(time_moves: i64, needs: &str, count: i32) -> Recipe {
    Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        flags: Vec::new(),
        batch_rscale: 0.0,
        batch_rsize: 0,
        made_per_batch: 1,
        byproduct_group: Vec::new(),
        proficiencies: Vec::new(),
        container: None,
        byproducts: Vec::new(),
        id: "test_recipe".to_owned(),
        result: "thing".to_owned(),
        blacklisted: false,
        reversible: false,
        uncraft_time: 0,
        never_learn: false,
        practice: None,
        book_learn: Vec::new(),
        components: vec![vec![cdda_content::recipes::Component {
            item: needs.to_owned(),
            count,
        }]],
        tools: Vec::new(),
        qualities: Vec::new(),
        skill: String::new(),
        difficulty: 0,
        time_moves,
    }
}

#[test]
fn a_craft_begins_with_the_time_the_recipe_says() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let recipe = recipe(20_000, "rag", 2);

    assert_eq!(
        begin_craft(
            &mut world,
            crafter,
            &recipe,
            1,
            &supplies_with(|item| i32::from(item == "rag") * 2)
        ),
        Craft::Started,
        "two rags are on hand and the recipe wants two"
    );

    let doing = world
        .get::<Doing>(crafter)
        .expect("the craft is now what it is doing");
    assert_eq!(doing.activity, "craft");
    assert_eq!(
        doing.moves_left, 20_000,
        "twenty thousand moves, as the recipe says"
    );
    assert_eq!(
        doing.basis,
        Basis::Speed,
        "a craft goes at the crafter's pace"
    );
    assert_eq!(
        world.get::<Making>(crafter).map(|making| making.batch),
        Some(1)
    );
}

#[test]
fn a_batch_multiplies_the_time() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let recipe = recipe(5_000, "rag", 1);

    assert_eq!(
        begin_craft(&mut world, crafter, &recipe, 3, &supplies_with(|_| 3)),
        Craft::Started
    );
    assert_eq!(
        world.get::<Doing>(crafter).map(|doing| doing.moves_left),
        Some(15_000),
        "three batches is three times the time"
    );
}

#[test]
fn a_craft_without_its_components_does_not_start() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let recipe = recipe(20_000, "rag", 2);

    assert_eq!(
        begin_craft(
            &mut world,
            crafter,
            &recipe,
            1,
            &supplies_with(|item| i32::from(item == "rag"))
        ),
        Craft::MissingComponents,
        "one rag is not two"
    );
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "and nothing was started"
    );
    assert!(world.get::<Making>(crafter).is_none());
}

#[test]
fn a_busy_crafter_cannot_start_something_else() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    world.entity_mut(crafter).insert(Doing {
        moves_total: 0,
        activity: "pickup".to_owned(),
        moves_left: 100,
        basis: Basis::Speed,
        subject: None,
    });
    let recipe = recipe(20_000, "rag", 1);
    assert_eq!(
        begin_craft(&mut world, crafter, &recipe, 1, &supplies_with(|_| 99)),
        Craft::Busy
    );
}

#[test]
fn a_recipe_with_no_time_is_refused_rather_than_finished_instantly() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let recipe = recipe(0, "rag", 1);
    assert_eq!(
        begin_craft(&mut world, crafter, &recipe, 1, &supplies_with(|_| 99)),
        Craft::NoTimeToMakeIt,
        "no recipe in the data is instant, so a zero is a reader that failed, not a fast recipe"
    );
    assert!(world.get::<Doing>(crafter).is_none());
}

#[test]
fn the_craft_takes_the_turns_it_said_it_would() {
    use cdda_core_types::level::Level;
    use cdda_sim::terrain_table::TerrainTable;
    use cdda_sim::{Prototypes, singletons};

    let mut world = World::new();
    let mut level = Level::new();
    for x in 0..4 {
        level.set_terrain(x, 0, 1, 1);
    }
    cdda_sim::load_level(&mut world, &level);
    let mut terrain = TerrainTable::new();
    terrain.insert(1, true);
    terrain.insert_move_cost(1, 2);
    // Bright, because a craft with no blindness flag is refused in the dark (`crafting.cpp:130-151`).
    terrain.insert_light(1, 120.0);
    cdda_sim::set_prototypes(
        &mut world,
        Prototypes {
            terrain,
            furniture: TerrainTable::new(),
        },
    );
    cdda_sim::cast_lights_with(&mut world);
    singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));

    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    set_speed(&mut world, crafter, 100, 0);
    // Three hundred moves is three turns at a hundred a turn.
    let recipe = recipe(300, "rag", 1);
    assert_eq!(
        begin_craft(&mut world, crafter, &recipe, 1, &supplies_with(|_| 1)),
        Craft::Started
    );

    cdda_sim::turn::run_turn(&mut world);
    cdda_sim::turn::run_turn(&mut world);
    assert!(
        world.get::<Doing>(crafter).is_some(),
        "two turns is not three"
    );
    assert!(
        moves_left(&world, crafter) <= 0,
        "and each turn was spent on the work"
    );

    cdda_sim::turn::run_turn(&mut world);
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "the third turn finishes what the recipe said would take three"
    );
}

/// A recipe is satisfied by what the creature is really holding.
///
/// The last round's `begin_craft` took the count as a closure, so any caller could answer for any number: a rule about
/// availability that no store ever had to back. This walks the join - items carried as entities, counted by the id the
/// data uses, then handed to the availability rule - and refuses when one is short.
#[test]
fn a_recipe_is_satisfied_by_what_is_in_hand_and_nothing_else() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // Kind 7 is "rag" in this test's registry; kind 9 is a rock, which no recipe here wants.
    // The names a world's registry would hold, written out: kind 7 is "rag", kind 9 a rock nobody here wants.
    let names = names_for(&[(7, "rag"), (9, "rock")]);
    let recipe = recipe(20_000, "rag", 2);

    // One rag in each hand, as two separate entities.
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(7), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    let carried =
        cdda_sim::inventory::carried_by_id(&mut world, crafter, |kind| names.name_of(kind));
    assert_eq!(carried.get("rag"), Some(&2), "two rags are in hand");

    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started,
        "and the recipe wants two"
    );

    // A second creature with one rag is short, and the same rule refuses it.
    let other = spawn_creature(&mut world, "another survivor", (1, 0, 0));
    let rag = cdda_sim::drop_item(&mut world, (1, 0), cdda_sim::ItemTypeId(7), 1);
    world.entity_mut(rag).remove::<cdda_sim::Position>();
    world
        .entity_mut(rag)
        .insert(cdda_sim::creature::Carried(other));
    cdda_sim::recipes_known::learn(&mut world, other, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, other, &recipe, 1, &names),
        Craft::MissingComponents,
        "one rag is not two"
    );
}

/// Finishing a craft takes what it used and puts what it made in your hands.
///
/// Reference: `activity_handlers::craft_finish` -> `recipe::create_results`. The two halves have to agree: a craft
/// that produced without consuming would fill the world with free goods, and one that consumed without producing
/// would be indistinguishable from a bug until you looked at your hands.
#[test]
fn finishing_a_craft_consumes_the_components_and_makes_the_result() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(7, "rag"), (11, "rope")]);
    // Two rags and a recipe that wants them.
    let mut rags = Vec::new();
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(7), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
        rags.push(rag);
    }
    let mut recipe = recipe(100, "rag", 2);
    recipe.result = "rope".to_owned();
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );

    let made = cdda_sim::crafting::finish_craft(&mut world, crafter, &names);

    assert_eq!(made.as_deref(), Some("rope"), "a rope was made");
    assert!(
        rags.iter().all(|rag| world.get_entity(*rag).is_err()),
        "and both rags were used up"
    );
    let carried =
        cdda_sim::inventory::carried_by_id(&mut world, crafter, |kind| names.name_of(kind));
    assert_eq!(carried.get("rag"), None, "no rags left");
    assert_eq!(
        carried.get("rope"),
        None,
        "and the rope is not in the hands of a survivor with no pockets - it was dropped"
    );
    assert_eq!(
        cdda_sim::items_at(&mut world, (0, 0)).len(),
        1,
        "on the square the survivor stands on"
    );
    assert!(
        world.get::<Making>(crafter).is_none(),
        "and the craft is over"
    );
}

#[test]
fn a_craft_that_lost_its_components_makes_nothing_and_takes_nothing() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(7, "rag"), (11, "rope")]);
    let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(7), 1);
    world.entity_mut(rag).remove::<cdda_sim::Position>();
    world
        .entity_mut(rag)
        .insert(cdda_sim::creature::Carried(crafter));
    let mut recipe = recipe(100, "rag", 2);
    recipe.result = "rope".to_owned();
    // Started with two, then one was dropped.
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::MissingComponents,
        "this world only ever had one rag, so the craft never starts"
    );
    assert_eq!(
        cdda_sim::crafting::finish_craft(&mut world, crafter, &names),
        None,
        "and finishing nothing makes nothing"
    );
    let carried =
        cdda_sim::inventory::carried_by_id(&mut world, crafter, |kind| names.name_of(kind));
    assert_eq!(carried.get("rag"), Some(&1), "the rag is still there");
}

/// A crafted thing goes where a found thing goes.
///
/// Reference: `Character::i_add` -> `add_item`, which stashes the result in a pocket like any other item. The port
/// spawned its result straight into the hands, which was the one place in the item layer that contradicted the pocket
/// rule: a survivor with pockets could craft something and have it exist nowhere.
#[test]
fn a_crafted_thing_lands_in_a_pocket() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // A pack with one two-litre pocket, and the rope is half a litre.
    let pack = cdda_sim::pockets::Pocket {
        capacity_ml: 2_000,
        watertight: false,
        airtight: false,
        max_weight_g: 0,
        max_item_ml: None,
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    let kinds = [
        (String::from("rag"), 250, 100, Vec::new()),
        (String::from("rope"), 500, 200, Vec::new()),
        (String::from("pack"), 1_000, 500, vec![pack]),
    ];
    let registry: Vec<cdda_sim::item_registry::Kind<'_>> = kinds
        .iter()
        .map(
            |(id, volume, weight, pockets)| cdda_sim::item_registry::Kind {
                id,
                volume_ml: *volume,
                weight_g: *weight,
                pockets,
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            },
        )
        .collect();
    cdda_sim::item_registry::set_item_types(&mut world, &registry);
    let names = cdda_sim::item_registry::snapshot(&mut world);

    let worn = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(3), 1);
    world.entity_mut(worn).remove::<cdda_sim::Position>();
    world
        .entity_mut(worn)
        .insert(cdda_sim::creature::WornBy(crafter));
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }

    let mut recipe = recipe(100, "rag", 2);
    recipe.result = "rope".to_owned();
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    assert_eq!(
        cdda_sim::crafting::finish_craft(&mut world, crafter, &names).as_deref(),
        Some("rope")
    );

    let made = {
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &cdda_sim::GroundItem)>();
        query
            .iter(&world)
            .find(|(_, item)| item.kind == cdda_sim::ItemTypeId(2))
            .map(|(entity, _)| entity)
            .expect("the rope exists")
    };
    let pocket = world
        .get::<cdda_sim::creature::InPocket>(made)
        .copied()
        .expect("and it is in the pack's pocket, not loose in the hands");
    assert_eq!(pocket.worn, worn, "the pack is what holds it");
    assert_eq!(pocket.index, 0);
}

/// What fits nowhere in your pockets lands at your feet.
///
/// Reference: `Character::i_add_or_drop` - the craft finish adds the result, the add fails for want of a pocket, and the
/// thing goes on the ground rather than into the character's hands. The previous round left it in hand and declared the
/// difference; this closes it, because the port does have a square to drop onto.
#[test]
fn what_fits_no_pocket_lands_at_your_feet() {
    use cdda_core_types::level::Level;
    use cdda_sim::terrain_table::TerrainTable;
    use cdda_sim::{Prototypes, singletons};

    let mut world = World::new();
    let mut level = Level::new();
    for x in 0..4 {
        level.set_terrain(x, 0, 1, 1);
    }
    cdda_sim::load_level(&mut world, &level);
    let mut terrain = TerrainTable::new();
    terrain.insert(1, true);
    terrain.insert_move_cost(1, 2);
    // Bright, because a craft with no blindness flag is refused in the dark (`crafting.cpp:130-151`).
    terrain.insert_light(1, 120.0);
    cdda_sim::set_prototypes(
        &mut world,
        Prototypes {
            terrain,
            furniture: TerrainTable::new(),
        },
    );
    cdda_sim::cast_lights_with(&mut world);
    singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));

    let names = cdda_sim::item_registry::ItemNames {
        names: vec![String::new(), "rag".to_owned(), "rope".to_owned()],
        by_name: [
            ("rag".to_owned(), cdda_sim::ItemTypeId(1)),
            ("rope".to_owned(), cdda_sim::ItemTypeId(2)),
        ]
        .into_iter()
        .collect(),
        volumes_ml: vec![0, 250, 500],
        weights_g: vec![0, 100, 200],
        holds_ml: vec![0, 0, 0],
        pockets: Vec::new(),
        pocket_ranges: vec![(0, 0), (0, 0), (0, 0)],
        thrown_damage: Vec::new(),
        melee_bash: Vec::new(),
        melee_cut: Vec::new(),
        melee_stab: Vec::new(),
        to_hit: Vec::new(),
    };
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "rag",
                volume_ml: 250,
                weight_g: 100,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            },
            cdda_sim::item_registry::Kind {
                id: "rope",
                volume_ml: 500,
                weight_g: 200,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            },
        ],
    );

    let crafter = spawn_creature(&mut world, "the survivor", (2, 0, 0));
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (2, 0), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    let mut recipe = recipe(100, "rag", 2);
    recipe.result = "rope".to_owned();
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    assert_eq!(
        cdda_sim::crafting::finish_craft(&mut world, crafter, &names).as_deref(),
        Some("rope")
    );

    let carried =
        cdda_sim::inventory::carried_by_id(&mut world, crafter, |kind| names.name_of(kind));
    assert_eq!(
        carried.get("rope"),
        None,
        "it is not in the survivor's hands or pockets"
    );
    let on_the_floor = cdda_sim::items_at(&mut world, (2, 0));
    assert_eq!(
        on_the_floor.len(),
        1,
        "it is on the square the survivor stood on"
    );
}

/// A recipe whose tool is missing does not start, and starts once it is on hand.
///
/// Reference: `Character::making_would_work` refuses when `deduped_requirements().can_make_with_inventory` says no, and that rule
/// covers **tools and qualities as well as components** (`requirements.cpp:932-990`). The port's `begin_craft` looked only at components,
/// so a recipe needing a hammer started with bare hands - a rule that could not be caught being wrong.
#[test]
fn a_craft_without_its_tool_does_not_start() {
    use cdda_content::recipes::{Component, Recipe, Tool};
    let recipe = Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        flags: Vec::new(),
        id: "test_recipe".to_owned(),
        result: "test_result".to_owned(),
        blacklisted: false,
        reversible: false,
        uncraft_time: 0,
        never_learn: false,
        practice: None,
        book_learn: Vec::new(),
        components: vec![vec![Component {
            item: "rag".to_owned(),
            count: 2,
        }]],
        // Reference: a **negative** count is a tool that is needed and not spent (`requirements.cpp:952-990`); a positive count is charges.
        tools: vec![vec![Tool {
            item: "hammer".to_owned(),
            count: -1,
        }]],
        qualities: Vec::new(),
        skill: String::new(),
        difficulty: 0,
        time_moves: 1_000,
        batch_rscale: 0.0,
        batch_rsize: 0,
        made_per_batch: 1,
        byproduct_group: Vec::new(),
        proficiencies: Vec::new(),
        container: None,
        byproducts: Vec::new(),
    };
    let mut world = World::new();
    let crafter = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let rags = |item: &str| i32::from(item == "rag") * 4;
    let hands = |_: &str| 0;
    let nothing = |_: &str| 0;
    assert_eq!(
        cdda_sim::crafting::begin_craft(
            &mut world,
            crafter,
            &recipe,
            1,
            &supplies_tools(rags, hands, nothing, |_, _| 0),
        ),
        cdda_sim::crafting::Craft::MissingTools,
        "the hammer is not on hand"
    );
    assert!(
        world.get::<cdda_sim::crafting::Making>(crafter).is_none(),
        "and nothing was started"
    );
    let with_hammer = |item: &str| i32::from(item == "hammer");
    assert_eq!(
        cdda_sim::crafting::begin_craft(
            &mut world,
            crafter,
            &recipe,
            1,
            &supplies_tools(rags, with_hammer, nothing, |_, _| 0),
        ),
        cdda_sim::crafting::Craft::Started,
        "with the tool it starts"
    );
}

/// A recipe that needs a quality refuses without an item that has it, and starts with one.
///
/// Reference: `quality_requirement::has` (`requirements.cpp:932-940`): an item whose quality is **at least** the level counts, and there must be that many carried.
/// The quality belongs to the item **type**, so the test installs one and asks through the carried-stack path the game itself uses.
#[test]
fn a_craft_that_needs_a_quality_asks_the_items_that_carry_it() {
    use cdda_content::recipes::{Component, Quality, Recipe};
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "hammer")]);
    let recipe = Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        flags: Vec::new(),
        id: "pound_a_rag".to_owned(),
        result: "rag".to_owned(),
        blacklisted: false,
        reversible: false,
        uncraft_time: 0,
        never_learn: false,
        practice: None,
        book_learn: Vec::new(),
        components: vec![vec![Component {
            item: "rag".to_owned(),
            count: 1,
        }]],
        tools: Vec::new(),
        qualities: vec![vec![Quality {
            quality: "HAMMER".to_owned(),
            level: 2,
            count: 1,
        }]],
        skill: String::new(),
        difficulty: 0,
        time_moves: 1_000,
        batch_rscale: 0.0,
        batch_rsize: 0,
        made_per_batch: 1,
        byproduct_group: Vec::new(),
        proficiencies: Vec::new(),
        container: None,
        byproducts: Vec::new(),
    };
    let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
    world.entity_mut(rag).remove::<cdda_sim::Position>();
    world
        .entity_mut(rag)
        .insert(cdda_sim::creature::Carried(crafter));
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::MissingQualities,
        "a rag is not a hammer"
    );
    let hammer = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(2), 1);
    world.entity_mut(hammer).remove::<cdda_sim::Position>();
    world
        .entity_mut(hammer)
        .insert(cdda_sim::creature::Carried(crafter));
    cdda_sim::item_registry::set_item_qualities(
        &mut world,
        &[(cdda_sim::ItemTypeId(2), &[("HAMMER".to_owned(), 3)])],
    );
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started,
        "a level-three hammer satisfies a level-two requirement"
    );
}

/// A recipe that benefits from batching takes less than `time * batch`, by the reference's own curve.
///
/// Reference: `recipe::batch_time` (`recipe.cpp:108-146`). The port had the arithmetic in `batch_time_moves` and **never called it from a craft**: `begin_craft`
/// multiplied, so every one of the data's 1,148 batching recipes was charged full price. The numbers below are the reference's curve computed by hand:
/// `time 1000`, `batch_time_factors [25, 8]`, batch 4 is **3549** moves, not 4000.
#[test]
fn a_batch_that_saves_time_is_charged_the_reference_curve() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let mut batch_recipe = recipe(1_000, "rag", 1);
    batch_recipe.batch_rscale = 0.25;
    batch_recipe.batch_rsize = 8;
    assert_eq!(
        cdda_sim::crafting::begin_craft(
            &mut world,
            crafter,
            &batch_recipe,
            4,
            &supplies_with(|_| 99)
        ),
        Craft::Started
    );
    assert_eq!(
        world.get::<Doing>(crafter).map(|doing| doing.moves_left),
        Some(3_549),
        "a quarter off at the curve's far end, summed over four items"
    );
    // The same recipe without the factors is the plain product, which is the rule the port used to apply to everything.
    let plain = recipe(1_000, "rag", 1);
    let other = spawn_creature(&mut world, "the other", (1, 0, 0));
    assert_eq!(
        cdda_sim::crafting::begin_craft(&mut world, other, &plain, 4, &supplies_with(|_| 99)),
        Craft::Started
    );
    assert_eq!(
        world.get::<Doing>(other).map(|doing| doing.moves_left),
        Some(4_000),
        "no factors, no saving"
    );
}

/// A recipe the crafter has never learned does not start, and starts once it is learned.
///
/// Reference: `Character::can_make` refuses when `!has_recipe( r )` (`crafting.cpp:602-616`) and `has_recipe` is `knows_recipe || group_available`
/// (`character_crafting.cpp:23-27`). The port let a caller hand in any recipe it liked, so knowledge was never asked and a survivor could make what it had never
/// learned from a book.
#[test]
fn a_recipe_that_was_never_learned_does_not_start() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag")]);
    let recipe = recipe(1_000, "rag", 1);
    let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 4);
    world.entity_mut(rag).remove::<cdda_sim::Position>();
    world
        .entity_mut(rag)
        .insert(cdda_sim::creature::Carried(crafter));
    let unknown =
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names);
    assert_eq!(unknown, Craft::UnknownRecipe, "the book was never read");
    assert!(
        world.get::<Making>(crafter).is_none(),
        "and nothing was started"
    );
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    let learned =
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names);
    assert_eq!(
        learned,
        Craft::Started,
        "learned, and with the rag in hand, it starts"
    );
}

/// Making something with a tool that burns charges spends them, and a held tool is never spent.
///
/// Reference: `Character::craft_consume_tools` (`crafting.cpp:2352-2400`) spends `count * batch_size` charges of a tool encoded by charges, and
/// `consume_tools` (`crafting.cpp:2458-2482`) takes them from the stack that carries them. A tool encoded as **held** (`count <= 0`) is never spent - that is the
/// whole difference between the two encodings. The port checked the charges at the start and then never spent them, so a battery-powered recipe was free.
#[test]
fn a_tool_that_burns_charges_has_them_spent_and_a_held_one_does_not() {
    use cdda_content::recipes::{Component, Recipe, Tool};
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "battery")]);
    let recipe = Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        flags: Vec::new(),
        batch_rscale: 0.0,
        batch_rsize: 0,
        made_per_batch: 1,
        byproduct_group: Vec::new(),
        proficiencies: Vec::new(),
        container: None,
        byproducts: Vec::new(),
        id: "electrified_rag".to_owned(),
        result: "rag".to_owned(),
        blacklisted: false,
        reversible: false,
        uncraft_time: 0,
        never_learn: false,
        practice: None,
        book_learn: Vec::new(),
        components: vec![vec![Component {
            item: "rag".to_owned(),
            count: 1,
        }]],
        // A positive count is charges spent; a negative one is the tool being needed and kept.
        tools: vec![
            vec![Tool {
                item: "battery".to_owned(),
                count: 5,
            }],
            vec![Tool {
                item: "rag".to_owned(),
                count: -1,
            }],
        ],
        qualities: Vec::new(),
        skill: String::new(),
        difficulty: 0,
        time_moves: 100,
    };
    let battery = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(2), 12);
    world.entity_mut(battery).remove::<cdda_sim::Position>();
    world
        .entity_mut(battery)
        .insert(cdda_sim::creature::Carried(crafter));
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 2, &names),
        Craft::Started,
        "12 charges cover two batches of five"
    );
    // The names are the test's own table, so the finish is asked with them rather than with the world's (empty) registry.
    let made = cdda_sim::crafting::finish_craft(&mut world, crafter, &names);
    assert_eq!(made.as_deref(), Some("rag"), "the rag was made");
    let left: i32 = {
        let mut query = world.query::<(&cdda_sim::creature::Carried, &cdda_sim::GroundItem)>();
        query
            .iter(&world)
            .filter(|(carried, stack)| {
                carried.0 == crafter && names.name_of(stack.kind).as_deref() == Some("battery")
            })
            .map(|(_, stack)| stack.charges)
            .sum()
    };
    assert_eq!(left, 2, "two batches of five came out of the twelve");
}

/// Making something teaches the skill the recipe names, by the craft's own tick count, scaled by focus, and not past the recipe's cap.
///
/// Reference: `craft_skill_gain` is called with `time_to_craft_moves / 100` ticks (`activity_actor.cpp:4232-4238`) and calls `practice( skill, ticks, skill_cap )`
/// (`crafting.cpp:1032`); `practice` scales by focus, multiplies by a hundred and refuses once the practical level is above `recipe::get_skill_cap` - `difficulty *
/// 1.25` (`recipe.cpp:70-77`). The port finished a craft and taught nothing.
#[test]
fn a_craft_teaches_the_skill_it_names() {
    let mut world = room(true);
    let crafter = spawn_creature(&mut world, "the survivor", (5, 5, 0));
    let names = names_for(&[(1, "rag")]);
    let mut learned = recipe(3_600, "rag", 1);
    learned.skill = "survival".to_owned();
    learned.difficulty = 1;
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    cdda_sim::recipes_known::learn(&mut world, crafter, &learned.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &learned, 1, &names),
        Craft::Started
    );
    let exercise_before = cdda_sim::skills_of::exercise_of(&world, crafter, "survival");
    // The practice is laid on **as the work is done** (`activity_actor.cpp:4232-4238`), so the test drives the turns; a craft that jumped to its end would teach nothing.
    for _ in 0..40 {
        cdda_sim::creature::give_moves(&mut world, crafter, 100);
        cdda_sim::turn::run_turn(&mut world);
    }
    let exercise_after = cdda_sim::skills_of::exercise_of(&world, crafter, "survival");
    assert!(
        exercise_after > exercise_before,
        "the craft taught something: {exercise_before} then {exercise_after}"
    );
    // 3,600 moves is thirty-six ticks; the experience behind the accessor is kept in hundredths, so a hundred focus turns thirty-six ticks into thirty-six
    // points - the same number the reference's `practice` would lay on.
    assert_eq!(
        exercise_after - exercise_before,
        36,
        "the tick count is the craft's own"
    );
    // The cap is `difficulty * 1.25`, so a level above it earns nothing. The activity the finish ended is cleared first, because a crafter mid-activity is busy.
    cdda_sim::creature::stop_doing(&mut world, crafter);
    cdda_sim::skills_of::set_level(&mut world, crafter, "survival", 2);
    let mut again = recipe(3_600, "rag", 1);
    again.skill = "survival".to_owned();
    again.difficulty = 1;
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &again, 1, &names),
        Craft::Started
    );
    let capped_before = cdda_sim::skills_of::exercise_of(&world, crafter, "survival");
    cdda_sim::crafting::finish_craft(&mut world, crafter, &names);
    assert_eq!(
        cdda_sim::skills_of::exercise_of(&world, crafter, "survival"),
        capped_before,
        "level two is above a level-one recipe's cap"
    );
}

/// A recipe can make more than one thing at a time, and a recipe that states charges gives each result that many.
///
/// Reference: `recipe::create_results` (`recipe.cpp:790-825`) makes **`result_mult` results per batch item**, and `create_result` (`recipe.cpp:754`) sets each to
/// `charges ? *charges : the item's own count`. The port made exactly one result per batch and ignored both numbers, so 61 recipes that make more, and the 1,035 that
/// state charges, all produced a single thing.
#[test]
fn a_recipe_that_makes_more_than_one_makes_that_many() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "cord")]);
    // Two at a time, three apiece, and each result is its own thing.
    let mut many = recipe(100, "rag", 1);
    many.result = "cord".to_owned();
    many.made_per_batch = 3;
    let mut batteries = recipe(100, "rag", 1);
    batteries.result = "cord".to_owned();
    // A hundred things per batch, which is the reference's own product of two results holding fifty charges each.
    batteries.made_per_batch = 100;
    for recipe in [&many, &batteries] {
        // A batch of two needs two rags, because the components scale with the batch.
        for _ in 0..2 {
            let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
            world.entity_mut(rag).remove::<cdda_sim::Position>();
            world
                .entity_mut(rag)
                .insert(cdda_sim::creature::Carried(crafter));
        }
        cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
        assert_eq!(
            cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, recipe, 2, &names),
            Craft::Started
        );
        assert_eq!(
            cdda_sim::crafting::finish_craft(&mut world, crafter, &names).as_deref(),
            Some("cord")
        );
        cdda_sim::creature::stop_doing(&mut world, crafter);
    }
    // The results may be in a pocket or on the floor, and both are the same answer to "what was made".
    let made: i32 = {
        let mut query = world.query::<&cdda_sim::GroundItem>();
        query
            .iter(&world)
            .filter(|stack| names.name_of(stack.kind).as_deref() == Some("cord"))
            .map(|stack| stack.charges)
            .sum()
    };
    assert_eq!(
        made,
        2 * 3 + 2 * 2 * 50,
        "six cords, then a hundred charges' worth"
    );
}

/// A craft leaves its byproducts behind, `count * batch` of each.
///
/// Reference: `recipe::create_byproducts` (`recipe.cpp:872-900`) through `create_byproducts_legacy`, which makes `count * batch` of every byproduct. **694 recipes in
/// the core data carry byproducts**, and the port dropped them all on the floor - a recipe that makes a knife and its sheath gave only the knife.
#[test]
fn a_craft_leaves_its_byproducts_behind() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "cord"), (3, "scrap")]);
    let mut recipe = recipe(100, "rag", 1);
    recipe.result = "cord".to_owned();
    recipe.byproducts = vec![("scrap".to_owned(), 2)];
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 2, &names),
        Craft::Started
    );
    assert_eq!(
        cdda_sim::crafting::finish_craft(&mut world, crafter, &names).as_deref(),
        Some("cord")
    );
    let count_of = |wanted: &str, world: &mut World| -> i32 {
        let mut query = world.query::<&cdda_sim::GroundItem>();
        query
            .iter(world)
            .filter(|stack| names.name_of(stack.kind).as_deref() == Some(wanted))
            .map(|stack| stack.charges)
            .sum()
    };
    assert_eq!(count_of("cord", &mut world), 2, "one cord per batch");
    assert_eq!(count_of("scrap", &mut world), 4, "two scraps per batch");
}

/// A byproduct group is drawn per batch between the data's two ends.
///
/// Reference: `byproduct_group` (`recipe.cpp:380-386`) is an inline item group whose counts are ranges - `{"item": "arrow_wood_heavy", "count": [0, 4]}` - and
/// `create_byproducts` draws from it, which is why a practice recipe leaves four arrows on one craft and six on the next. The port read no group at all, so a
/// practising archer recovered nothing.
#[test]
fn a_byproduct_group_is_drawn_between_its_ends() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "cord"), (3, "arrow")]);
    let mut recipe = recipe(100, "rag", 1);
    recipe.result = "cord".to_owned();
    recipe.byproduct_group = vec![("arrow".to_owned(), 0, 4)];
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    let mut totals = Vec::new();
    for seed in 0..8 {
        let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 2);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
        cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(seed));
        assert_eq!(
            cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 2, &names),
            Craft::Started
        );
        let arrows_before = {
            let mut query = world.query::<&cdda_sim::GroundItem>();
            query
                .iter(&world)
                .filter(|stack| names.name_of(stack.kind).as_deref() == Some("arrow"))
                .map(|stack| stack.charges)
                .sum::<i32>()
        };
        cdda_sim::crafting::finish_craft(&mut world, crafter, &names);
        let arrows_after = {
            let mut query = world.query::<&cdda_sim::GroundItem>();
            query
                .iter(&world)
                .filter(|stack| names.name_of(stack.kind).as_deref() == Some("arrow"))
                .map(|stack| stack.charges)
                .sum::<i32>()
        };
        let drawn = arrows_after - arrows_before;
        assert!(
            (0..=8).contains(&drawn),
            "two batches of a 0..4 group land between none and eight, seed {seed} gave {drawn}"
        );
        totals.push(drawn);
        cdda_sim::creature::stop_doing(&mut world, crafter);
    }
    assert!(
        totals.iter().any(|drawn| *drawn < 8),
        "the draws are rolls rather than always the maximum: {totals:?}"
    );
}

/// A recipe that names a container makes **the container**, with what it made inside it.
///
/// Reference: `create_result` (`recipe.cpp:768-771`): when the recipe is `contained`, the result is wrapped by `item::in_container( container, amount, sealed )` and the
/// recipe produces **one** thing - the container. The port made the food and lost the can, so 302 batches of the products gate disagreed with the reference.
#[test]
fn a_contained_recipe_makes_the_container_with_the_thing_inside() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "jar")]);
    let mut recipe = recipe(100, "rag", 1);
    recipe.result = "rag".to_owned();
    recipe.container = Some("jar".to_owned());
    let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
    world.entity_mut(rag).remove::<cdda_sim::Position>();
    world
        .entity_mut(rag)
        .insert(cdda_sim::creature::Carried(crafter));
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    let made = cdda_sim::crafting::finish_craft(&mut world, crafter, &names);
    assert_eq!(
        made.as_deref(),
        Some("rag"),
        "the thing that was made is still what the craft says it made"
    );
    let jars: Vec<bevy_ecs::entity::Entity> = {
        let mut query = world.query::<(bevy_ecs::entity::Entity, &cdda_sim::GroundItem)>();
        query
            .iter(&world)
            .filter(|(_, stack)| names.name_of(stack.kind).as_deref() == Some("jar"))
            .map(|(entity, _)| entity)
            .collect()
    };
    assert_eq!(jars.len(), 1, "one jar came out of it");
    let Some(&jar) = jars.first() else {
        unreachable!("the assertion above proves a jar was made");
    };
    let inside = cdda_sim::containment::contents_of(&world, jar);
    assert_eq!(inside.len(), 1, "and the rag is inside it");
    let held = inside.first().copied();
    assert_eq!(
        held.and_then(|item| world.get::<cdda_sim::GroundItem>(item))
            .and_then(|stack| names.name_of(stack.kind)),
        Some("rag".to_owned())
    );
    assert!(
        held.is_some_and(|item| world.get::<cdda_sim::Position>(item).is_none()),
        "what is in the jar is not lying on the floor beside it"
    );
}

/// Tool charges are spent as the work goes, a twentieth at a time, and a finished craft has spent exactly what it owed.
///
/// Reference: `craft_consume_tools` (`crafting.cpp:2362-2381`): the start takes `charges * batch / 20` **plus** the remainder `( charges * batch ) % 20`, every
/// fifth-percent step takes another twentieth, and the step that completes the craft is skipped (`activity_actor.cpp:4250-4253`) - which is what the start's
/// remainder was holding. A craft of a hundred charges therefore spends five when it starts, five at every step, and exactly a hundred by the end.
#[test]
fn tool_charges_are_spent_a_twentieth_at_a_time() {
    let mut world = World::new();
    // The charges are spent by the **turn**, and the turn reads the world's own registry - so the test installs one rather than handing a local table to the rules.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "rag",
                volume_ml: 250,
                weight_g: 5,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            },
            cdda_sim::item_registry::Kind {
                id: "hammer",
                volume_ml: 500,
                weight_g: 900,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            },
        ],
    );
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let names = names_for(&[(1, "rag"), (2, "hammer")]);
    // Twenty thousand moves is two hundred turns, so a tenth of it is a fifth of the way - the point where two steps have been crossed.
    let mut many = recipe(20_000, "rag", 1);
    many.result = "rag".to_owned();
    many.tools = vec![vec![cdda_content::recipes::Tool {
        item: "hammer".to_owned(),
        count: 100,
    }]];
    cdda_sim::recipes_known::learn(&mut world, crafter, &many.id, false, false);
    let rag = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(1), 1);
    world.entity_mut(rag).remove::<cdda_sim::Position>();
    world
        .entity_mut(rag)
        .insert(cdda_sim::creature::Carried(crafter));
    let hammer = cdda_sim::drop_item(&mut world, (0, 0), cdda_sim::ItemTypeId(2), 100);
    world.entity_mut(hammer).remove::<cdda_sim::Position>();
    world
        .entity_mut(hammer)
        .insert(cdda_sim::creature::Carried(crafter));

    let charges_left = |world: &mut World| {
        let mut query = world.query::<(&cdda_sim::GroundItem, &cdda_sim::creature::Carried)>();
        query
            .iter(world)
            .filter(|(stack, carried)| {
                carried.0 == crafter && names.name_of(stack.kind).as_deref() == Some("hammer")
            })
            .map(|(stack, _)| stack.charges)
            .sum::<i32>()
    };
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &many, 1, &names),
        Craft::Started
    );
    assert_eq!(
        charges_left(&mut world),
        95,
        "starting the craft takes its twentieth before any work is done"
    );

    // Twenty turns of a hundred moves is a tenth of the work, which is two fifth-percent steps and two twentieths of the charges.
    for _ in 0..20 {
        // **The turn banks the hundred**, so the fixture does not hand one over as well: two hundred a turn would be two turns of work in one, which is what this test measured
        // when the bank was added and the fixture still gave its own.
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        charges_left(&mut world),
        85,
        "two tenths of the work is two twentieths of the charges"
    );

    for _ in 0..200 {
        // **The turn banks the hundred**, so the fixture does not hand one over as well: two hundred a turn would be two turns of work in one, which is what this test measured
        // when the bank was added and the fixture still gave its own.
        cdda_sim::turn::run_turn(&mut world);
    }
    assert_eq!(
        charges_left(&mut world),
        0,
        "the craft has finished and paid for every charge it owed"
    );
}

/// A miserable crafter is slower, and *harder* work is more frustrating rather than less.
///
/// Reference: `Character::morale_crafting_speed_multiplier` (`crafting.cpp:209-233`):
///
/// ```text
/// if( morale >= 0 ) return 1.0f;                                   // no bonus for being happy
/// float morale_mult = max( 1.0f, 2.0f * rec.difficulty / max( 1.0f, skill_level ) );
/// for( each required skill ) morale_mult *= max( 1.0f, 2.0f * difficulty / max( 1.0f, level ) );
/// float morale_effect = 1.0f + ( morale_mult * morale ) / -50.0f;
/// return 1.0f / morale_effect;
/// ```
///
/// **The comment states the ladder - "Halve speed at -50 effective morale, quarter at -150"** - and the arithmetic arrives there from two sides: a crafter whose skill meets the difficulty has
/// `morale_mult` 1, and the same −50 then halves their speed; a crafter whose skill is *below* the difficulty has `morale_mult` above 1, so **the same misery costs them more**. The gate asserts both.
#[test]
fn a_miserable_crafter_is_slower_and_harder_work_costs_more() {
    use cdda_sim::crafting::morale_speed_multiplier;

    assert!(
        (morale_speed_multiplier(0, 5, 5, &[]) - 1.0).abs() < 1e-6,
        "**no bonus for being happy**: at zero morale the multiplier is one"
    );
    assert!(
        (morale_speed_multiplier(50, 5, 5, &[]) - 1.0).abs() < 1e-6,
        "and none at +50 either"
    );

    // The multiplier is `2 * difficulty / skill`, so it reaches one only when the skill is **twice** the difficulty - not merely at it.
    assert!(
        (morale_speed_multiplier(-50, 5, 5, &[]) - 1.0 / 3.0).abs() < 1e-6,
        "**skill equal to the difficulty gives a multiplier of two, so -50 costs more than half**: 1 / ( 1 + 2 )"
    );
    assert!(
        (morale_speed_multiplier(-50, 5, 10, &[]) - 0.5).abs() < 1e-6,
        "**halve speed at -50** with the skill twice the difficulty, which is where the reference's comment holds exactly"
    );
    assert!(
        (morale_speed_multiplier(-150, 5, 10, &[]) - 0.25).abs() < 1e-6,
        "and quarter at -150"
    );

    // Skill below the difficulty: 2 * 5 / 2 = 5, so the same -50 costs five times as much.
    let under_skilled = morale_speed_multiplier(-50, 5, 2, &[]);
    assert!(
        under_skilled < 0.2,
        "**harder work is more frustrating**: the same -50 leaves {under_skilled} of the speed"
    );

    // A required skill carries the same term, so a recipe with one adds to the frustration.
    let with_extra = morale_speed_multiplier(-50, 5, 6, &[(5, 5)]);
    assert!(
        with_extra < 0.5,
        "a second required skill at the difficulty doubles the multiplier: {with_extra}"
    );
}

/// Working in the dark is impossible unless the recipe says otherwise, and then it is a skill ladder.
///
/// Reference: `Character::lighting_craft_speed_multiplier` (`crafting.cpp:170-207`):
///
/// ```text
/// float darkness = fine_detail_vision_mod( p ) - 4.0f;    // negative is bright, +7 is pitch black
/// if( darkness <= 0 ) return 1.0f;
/// if( CRAFT_IN_DARKNESS ) return 1.0f;
/// if( darkness > 0 && !rec_blind ) return 0.0f;           // cannot craft this in the dark at all
/// if( blind_easy )  return skill ? 1 - ( darkness / ( 7/0.75 ) ) * max( 0, 2 - exceeds ) / 2 : 1.0f;
/// if( blind_hard && ( !skill || exceeds >= 2 ) )
///                   return skill ? 1 - ( darkness / ( 7/0.75 ) ) * max( 0, 8 - exceeds ) / 6 : 0.5f;
/// return 0.0f;                                            // **dark, and you could do it with more skill**
/// ```
///
/// **The last `return 0.0f` is a refusal and not a multiplier**: a `BLIND_HARD` recipe whose crafter is below the skill it needs produces **zero**, which is the same answer as never having the flag - so the
/// flag only helps a crafter who is skilled enough for it to help. The gate pins that, and the two ladders' ends: `blind_easy` reaches full speed two levels above the requirement, `blind_hard` six.
#[test]
fn working_in_the_dark_is_a_skill_ladder_or_a_refusal() {
    use cdda_sim::crafting::lighting_speed_multiplier;

    use cdda_sim::crafting::Blindness;

    // One recipe, described once: no flags, a skill, nothing special in the dark.
    let plain = cdda_sim::crafting::DarkRecipe {
        craft_in_darkness: false,
        blindness: Blindness::No,
        skill_used: true,
    };
    let bright = |vision: f32| lighting_speed_multiplier(vision, &plain, 0);

    assert!(
        (bright(4.0) - 1.0).abs() < 1e-6,
        "vision 4 is `darkness` 0, the edge of bright"
    );
    assert!(
        (bright(2.0) - 1.0).abs() < 1e-6,
        "and brighter is still one: **no bonus for light**"
    );
    assert!(
        (bright(11.0) - 0.0).abs() < 1e-6,
        "**pitch black with no flag is a refusal**, not a slow craft"
    );
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                craft_in_darkness: true,
                ..plain
            },
            0
        ) - 1.0)
            .abs()
            < 1e-6,
        "unless the crafter can see in the dark"
    );

    // blind_easy: 100% at the requirement, 25% at pitch black, full speed two levels up.
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Easy,
                ..plain
            },
            0
        ) - 0.25)
            .abs()
            < 1e-6,
        "cheap in the dark: a quarter speed at the requirement"
    );
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Easy,
                ..plain
            },
            2
        ) - 1.0)
            .abs()
            < 1e-6,
        "two levels above it, no penalty at all"
    );
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Easy,
                skill_used: false,
                ..plain
            },
            0
        ) - 1.0)
            .abs()
            < 1e-6,
        "a recipe with no skill loses nothing in the dark"
    );

    // blind_hard: needs the requirement plus two before it is even allowed.
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Hard,
                ..plain
            },
            1
        ) - 0.0)
            .abs()
            < 1e-6,
        "**one level short is a refusal**"
    );
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Hard,
                ..plain
            },
            2
        ) - 0.25)
            .abs()
            < 1e-6,
        "at requirement plus two, a quarter speed"
    );
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Hard,
                ..plain
            },
            8
        ) - 1.0)
            .abs()
            < 1e-6,
        "and six levels above it, full speed"
    );
    assert!(
        (lighting_speed_multiplier(
            11.0,
            &cdda_sim::crafting::DarkRecipe {
                blindness: Blindness::Hard,
                skill_used: false,
                ..plain
            },
            0
        ) - 0.5)
            .abs()
            < 1e-6,
        "a hard-in-the-dark recipe with no skill is a flat half"
    );
}

/// A workbench only helps until the workpiece outgrows it, and pain costs speed one percent a point.
///
/// Reference: `Character::crafting_speed_multiplier` (`crafting.cpp:303-320`) is the **product** of morale, light, the limb score and pain, floored at zero; the pain term is
/// `rec.has_flag( AFFECTED_BY_PAIN ) ? max( 0.0f, 1.0f - perceived_pain / 100.0f ) : 1.0f`. And `lerped_multiplier` (`crafting.cpp:235-246`) takes a workbench from **full speed up to its allowed mass or
/// volume**, down to **25%** at a tonne or a full tile, and interpolates between.
///
/// **The two clamps point opposite ways and both matter:** pain *floors* at zero (a hundred pain costs everything, two hundred cannot cost more), while the workbench *bottoms out* at 0.25 rather than
/// reaching zero - an oversized workpiece is slow, not impossible.
#[test]
fn pain_costs_a_percent_a_point_and_a_workbench_bottoms_out_at_a_quarter() {
    use cdda_sim::crafting::{crafting_speed_multiplier, lerped_multiplier, pain_speed_multiplier};

    assert!(
        (pain_speed_multiplier(0) - 1.0).abs() < 1e-6,
        "no pain, no cost"
    );
    assert!(
        (pain_speed_multiplier(50) - 0.5).abs() < 1e-6,
        "half the speed at half the bar"
    );
    assert!(
        (pain_speed_multiplier(100) - 0.0).abs() < 1e-6,
        "**a hundred pain costs everything**"
    );
    assert!(
        (pain_speed_multiplier(250) - 0.0).abs() < 1e-6,
        "and more pain cannot cost less than nothing"
    );

    // The product, floored at zero.
    assert!(
        (crafting_speed_multiplier(0.5, 0.5, 1.0, 0.5) - 0.125).abs() < 1e-6,
        "four terms multiply"
    );
    assert!(
        (crafting_speed_multiplier(0.0, 1.0, 1.0, 1.0) - 0.0).abs() < 1e-6,
        "any zero term means no progress"
    );

    // The workbench ladder.
    assert!(
        (lerped_multiplier(500.0, 1000.0, 1_000_000.0) - 1.0).abs() < 1e-6,
        "under the allowed mass: full speed"
    );
    assert!(
        (lerped_multiplier(1000.0, 1000.0, 1_000_000.0) - 1.0).abs() < 1e-6,
        "**exactly the allowed mass is still full speed**"
    );
    assert!(
        (lerped_multiplier(1_000_000.0, 1000.0, 1_000_000.0) - 0.25).abs() < 1e-6,
        "at a tonne it bottoms out at a quarter"
    );
    assert!(
        (lerped_multiplier(5_000_000.0, 1000.0, 1_000_000.0) - 0.25).abs() < 1e-6,
        "**and heavier stays a quarter, never zero**"
    );
    assert!(
        (lerped_multiplier(500_500.0, 1000.0, 1_000_000.0) - 0.625).abs() < 0.001,
        "halfway between is 0.625"
    );
}

/// How many levels a crafter is past a recipe's requirements - and a skill met exactly does not cap the answer.
///
/// Reference: `SkillLevelMap::exceeds_recipe_requirements` (`skill.cpp:606-613`) and `compare_skill_requirements` (`skill.cpp:591-604`):
///
/// ```text
/// int over = rec.skill_used ? get_skill_level( rec.skill_used ) - rec.difficulty : 0;
/// for( elem : compare_skill_requirements( rec.required_skills ) ) over = std::min( over, elem.second );
/// // and compare skips every entry whose diff is **zero**:  if( diff != 0 ) res[...] = diff;
/// ```
///
/// **The `diff != 0` filter is the rule that hides**, not the `min`: a required skill met **exactly** is dropped from the comparison instead of contributing a zero, so it cannot cap a crafter who is well
/// past the main skill. A port that compared against zero would answer 0 where the reference answers 2, and every caller of this number - both darkness ladders in
/// `lighting_craft_speed_multiplier` - would then refuse a craft the reference allows.
#[test]
fn a_skill_met_exactly_does_not_cap_the_excess() {
    use cdda_sim::crafting::exceeds_recipe_requirements;

    assert_eq!(
        exceeds_recipe_requirements(Some(5), 3, &[]),
        2,
        "two levels past the main skill"
    );
    assert_eq!(
        exceeds_recipe_requirements(Some(5), 3, &[(5, 5)]),
        2,
        "**a required skill met exactly is dropped, not counted as zero**"
    );
    assert_eq!(
        exceeds_recipe_requirements(Some(5), 3, &[(5, 4)]),
        1,
        "a required skill one level over caps at one"
    );
    assert_eq!(
        exceeds_recipe_requirements(Some(5), 3, &[(2, 4)]),
        -2,
        "**and one below caps the whole answer**, even under the main skill's excess"
    );
    assert_eq!(
        exceeds_recipe_requirements(None, 0, &[(5, 4)]),
        0,
        "a recipe with no main skill starts at zero and a met requirement leaves it there"
    );
    assert_eq!(
        exceeds_recipe_requirements(None, 0, &[(2, 4)]),
        -2,
        "but a short one still pulls it down"
    );
}

/// A recipe is attemptable if the hands know it **or** the head does.
///
/// Reference: `has_recipe_requirements` (`skill.cpp:630-632`) is `exceeds_recipe_requirements( rec ) >= 0 || theoretical_recipe_requirements( rec )`, and the theory half (`skill.cpp:615-626`) asks the
/// same questions about **knowledge level** instead of practical level - for the main skill and every required skill alike.
///
/// **The `||` is the whole rule**: a character whose practical skill has rusted below the requirement can still make the thing if their knowledge is intact, which is what a survivor who has read the
/// book but not practised lately relies on. A port that asked only the practical question would lock them out.
#[test]
fn a_recipe_is_attemptable_if_the_hands_know_it_or_the_head_does() {
    use cdda_sim::crafting::{has_recipe_requirements, theoretical_recipe_requirements};

    assert!(
        theoretical_recipe_requirements(Some(5), 5, &[]),
        "**knowledge exactly at the requirement is enough**"
    );
    assert!(
        !theoretical_recipe_requirements(Some(4), 5, &[]),
        "one level short is not"
    );
    assert!(
        !theoretical_recipe_requirements(Some(9), 5, &[(4, 5)]),
        "and a required skill short is not either, whatever the main skill"
    );
    assert!(
        theoretical_recipe_requirements(None, 0, &[(4, 4)]),
        "a recipe with no main skill only needs its required skills"
    );

    assert!(
        has_recipe_requirements(2, false),
        "practical excess is enough on its own"
    );
    assert!(
        has_recipe_requirements(-3, true),
        "**and knowledge carries a crafter whose practical level is short**"
    );
    assert!(
        !has_recipe_requirements(-1, false),
        "but neither one means no"
    );
}

/// A recipe marked never-learn is refused by the teaching path, unless the caller overrides it.
///
/// Reference: `Character::learn_recipe` (`character_crafting.cpp:32-40`):
///
/// ```text
/// if( rec->never_learn && !override_never_learn ) return;   // nothing is taught, and nothing is said
/// learned_recipes->include( rec );
/// ```
///
/// **The refusal is silent and complete**: the recipe is not added, and the set is not created either, so a character who was only ever offered never-learn recipes carries no component at all - which
/// is the same "missing means none" rule the identification set follows. The override exists because **reading a book** can teach a recipe the character could not otherwise learn.
#[test]
fn a_never_learn_recipe_is_refused_unless_overridden() {
    use cdda_sim::recipes_known::{KnownRecipes, knows, learn};

    let mut world = World::new();
    let learner = world.spawn_empty().id();

    assert!(
        !learn(&mut world, learner, "practice_make_rag", true, false),
        "**never-learn and no override: refused**"
    );
    assert!(
        !knows(&world, learner, "practice_make_rag"),
        "and it is not known"
    );
    assert!(
        world.get::<KnownRecipes>(learner).is_none(),
        "**a refusal creates no set at all**, so the refusal leaves no trace"
    );

    assert!(
        learn(&mut world, learner, "practice_make_rag", true, true),
        "the override teaches it anyway"
    );
    assert!(
        knows(&world, learner, "practice_make_rag"),
        "and now it is known"
    );

    assert!(
        learn(&mut world, learner, "rag", false, false),
        "an ordinary recipe needs no override"
    );
    assert!(knows(&world, learner, "rag"));
}

/// A practice recipe's difficulty follows the crafter, inside the range the data gives it.
///
/// Reference: `recipe::get_difficulty` (`recipe.cpp:61-68`) - a **practice** recipe, one whose `practice_data` is set, answers
/// `clamp( crafter's skill level, practice_data->min_difficulty, practice_data->max_difficulty )`, while any other recipe answers its own stated `difficulty`.
///
/// **The clamp is what makes practice recipes keep teaching**: they are never too easy and never out of reach, because the difficulty *is* the crafter's level once they are inside the range. The same
/// file's `get_skill_cap` (`:70-77`) is the other half - a practice recipe stops at `skill_limit - 1`, and an ordinary one at `difficulty * 1.25` truncated.
#[test]
fn a_practice_recipe_follows_the_crafter_within_its_range() {
    use cdda_sim::crafting::{practice_difficulty, skill_cap};

    assert_eq!(
        practice_difficulty(4, 2, 6),
        4,
        "inside the range, the crafter's level is the difficulty"
    );
    assert_eq!(practice_difficulty(1, 2, 6), 2, "below it, the minimum");
    assert_eq!(practice_difficulty(9, 2, 6), 6, "above it, the maximum");

    assert_eq!(
        skill_cap(Some(6), 0),
        5,
        "a practice recipe caps at its skill limit minus one"
    );
    assert_eq!(
        skill_cap(None, 4),
        5,
        "and an ordinary difficulty of four caps at five"
    );
    assert_eq!(
        skill_cap(None, 5),
        6,
        "**six and a quarter truncates to six**, not seven"
    );
}

/// A helper who understands the craft earns twice what a watcher does, and the halves are rolled rather than dropped.
///
/// Reference: `Character::craft_skill_gain` (`crafting.cpp:981-1033`): an assistant or bystander whose skill **reaches the recipe's difficulty** practises `roll_remainder( ticks / 2.0 )`, and one below it
/// practises `roll_remainder( ticks / 10.0 )`. `roll_remainder` (`rng.cpp:222-233`) keeps the fraction as a **chance**: it truncates and then bumps by one when a uniform draw falls under the remainder.
///
/// **The `/2` against the `/10` is the whole reward for understanding the work** - five times the practice for a helper at or above the difficulty - and the remainder is not rounded away, which is why the
/// gate asserts both an exact case and the fractional spread across seeds.
#[test]
fn a_helper_who_understands_earns_five_times_the_practice() {
    use cdda_core_types::rng::Rolls;
    use cdda_sim::crafting::helper_practice_ticks;

    let mut rolls = Rolls::new(1);
    assert_eq!(
        helper_practice_ticks(10, true, &mut rolls),
        5,
        "ten ticks, understanding: five whole"
    );
    assert_eq!(
        helper_practice_ticks(10, false, &mut rolls),
        1,
        "**and one, not none**, for a watcher"
    );
    assert_eq!(
        helper_practice_ticks(20, true, &mut rolls),
        10,
        "twenty: ten"
    );
    assert_eq!(helper_practice_ticks(20, false, &mut rolls), 2, "and two");

    // The fraction is a chance: 11 / 2 is 5.5, so the answer is five or six and both must appear.
    let mut seen = (0, 0);
    for seed in 0..200 {
        let mut rolls = Rolls::new(seed);
        match helper_practice_ticks(11, true, &mut rolls) {
            5 => seen.0 += 1,
            6 => seen.1 += 1,
            other => panic!("11 / 2 must roll five or six, got {other}"),
        }
    }
    assert!(
        seen.0 > 40 && seen.1 > 40,
        "**the half is rolled, not dropped**: {seen:?} across 200 seeds"
    );
}

/// A craft hands out one practice tick per turn of work, counted off the progress bar as it moves.
///
/// Reference: `craft_activity_actor::do_turn` (`activity_actor.cpp:4229-4240`):
///
/// ```text
/// const double total_practice_ticks = rec.time_to_craft_moves( crafter, ignore_proficiencies ) / 100.0;
/// const int ticks_per_practice = 10000000.0 / total_practice_ticks;
/// int num_practice_ticks = craft.item_counter / ticks_per_practice - old_counter / ticks_per_practice;
/// ```
///
/// **Three integer divisions stacked on a double**: moves are hundredths of a turn, so a recipe's moves over 100 are its practice ticks; the counter is out of ten million, so `ticks_per_practice` is the
/// counter steps between ticks - **truncated to an int**; and the two counter readings are divided as **ints** before subtracting, which is what makes the answer a count of whole ticks rather than a
/// difference of fractions.
#[test]
fn a_craft_hands_out_one_practice_tick_per_turn_of_work() {
    use cdda_sim::crafting::practice_ticks;

    // An hour's recipe: 360,000 moves, 3,600 practice ticks, so the counter steps 2,777 per tick.
    assert_eq!(
        practice_ticks(360_000, 0, 500_000),
        180,
        "the first five percent is 180 ticks"
    );
    assert_eq!(
        practice_ticks(360_000, 0, 10_000_000),
        3601,
        "**and a whole one is 3,601, not 3,600** - the truncation lands on the generous side"
    );
    assert_eq!(
        practice_ticks(360_000, 10_000_000, 10_000_000),
        0,
        "no movement, no practice"
    );
    assert_eq!(
        practice_ticks(360_000, 9_997_200, 10_000_000),
        1,
        "the last step still counts: 3,600 against 3,601"
    );
    assert_eq!(
        practice_ticks(0, 0, 10_000_000),
        0,
        "and a recipe with no time cannot divide by zero: the port answers none"
    );
}

/// A practice recipe's craft stops teaching at its own skill limit, not at the ordinary cap.
///
/// Reference: `Character::craft_skill_gain` (`crafting.cpp:1032`) practises to `making.get_skill_cap()`, and `recipe::get_skill_cap` (`recipe.cpp:70-77`) answers `skill_limit - 1` for a practice recipe
/// and `difficulty * 1.25` otherwise. The craft turn hook must therefore ask **the recipe**, not its difficulty - a practice recipe with a limit of four caps at three however high its difficulty is.
#[test]
fn a_practice_recipe_caps_its_craft_at_its_own_limit() {
    use cdda_content::recipes::Practice;

    let mut practice = recipe(60, "", 1);
    practice.practice = Some(Practice {
        min_difficulty: 0,
        max_difficulty: 5,
        skill_limit: 4,
    });
    practice.difficulty = 9;
    assert_eq!(
        practice.teaching_cap(),
        3,
        "**the limit minus one wins over the difficulty**"
    );

    let ordinary = recipe(60, "", 1);
    #[allow(clippy::cast_possible_truncation)]
    let ordinary_cap = (f64::from(ordinary.difficulty) * 1.25) as i32;
    assert_eq!(
        ordinary.teaching_cap(),
        ordinary_cap,
        "and an ordinary recipe keeps its 1.25 cap"
    );
}

/// A finished practice craft stops practising at the recipe's own limit, however hard the recipe says it is.
///
/// Reference: `craft_skill_gain` (`crafting.cpp:1032`) practises to `making.get_skill_cap()`, and `recipe::get_skill_cap` (`recipe.cpp:70-77`) answers **`skill_limit - 1`** for a practice recipe.
/// The craft's turn hook therefore has to ask **the recipe**; asking its `difficulty` would let a practice recipe train past the limit the data set.
#[test]
fn a_finished_practice_craft_stops_at_its_limit() {
    use cdda_content::recipes::Practice;

    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let mut practice = recipe(200_000, "", 0);
    practice.skill = "fabrication".to_owned();
    practice.difficulty = 9;
    practice.practice = Some(Practice {
        min_difficulty: 0,
        max_difficulty: 9,
        skill_limit: 2,
    });
    cdda_sim::recipes_known::learn(&mut world, crafter, &practice.id, false, false);
    let supplies = supplies_with(|_| 0);
    assert_eq!(
        cdda_sim::crafting::begin_craft(&mut world, crafter, &practice, 1, &supplies),
        Craft::Started,
        "a practice craft starts"
    );

    // Two hundred thousand moves is two thousand practice ticks - far more than enough practice to pass level two if nothing stopped it. Each turn is a hundred
    // moves, granted by hand because the turn loop that would grant them is the reference's `game::do_turn`, which the port's tests drive directly.
    for _ in 0..4_000 {
        cdda_sim::creature::give_moves(&mut world, crafter, 100);
        if cdda_sim::creature::spend_a_turn_on(&mut world, crafter) {
            break;
        }
    }

    // `practice` refuses once the level is **above** the cap, so a limit of two lets a crafter reach two and no further.
    assert_eq!(
        cdda_sim::skills_of::level_of(&world, crafter, "fabrication"),
        2,
        "**the craft stops at the recipe's limit**, where the difficulty's own cap would have let it climb"
    );
}

/// What one proficiency gets of the craft's time: an even share, times the recipe's multiplier, doubled by a helper who knows it.
///
/// Reference: `craft_proficiency_gain` (`crafting.cpp:1057-1078`):
///
/// ```text
/// const time_duration learn_time = time / subjects.size();
/// int helper_bonus = 1;
/// for( other : all_crafters ) if( p != other && other->has_proficiency( subject ) ) helper_bonus = 2;
/// p->practice_proficiency( subject, subject.time_multiplier * learn_time * helper_bonus, ... );
/// ```
///
/// **The time is divided before the multiplier, not after**, so four subjects on a hundred seconds each practise from a twenty-five-second share - which a port that multiplied first and divided last would
/// get wrong only when the division does not come out even. The helper bonus is a **flat doubling** rather than a per-helper count, so a second knowledgeable assistant adds nothing.
#[test]
fn a_proficiency_gets_an_even_share_doubled_by_a_knowledgeable_helper() {
    use cdda_sim::crafting::proficiency_share;

    assert_eq!(
        proficiency_share(100, 4, 1.0, false),
        25,
        "an even share of the time"
    );
    assert_eq!(
        proficiency_share(100, 4, 2.0, false),
        50,
        "the recipe's multiplier scales it"
    );
    assert_eq!(
        proficiency_share(100, 4, 1.0, true),
        50,
        "**a helper who already knows it doubles the share**"
    );
    assert_eq!(
        proficiency_share(100, 4, 2.0, true),
        100,
        "and the two compose"
    );
    assert_eq!(
        proficiency_share(100, 0, 1.0, false),
        0,
        "no subject, no share - the reference skips before dividing"
    );
    assert_eq!(
        proficiency_share(10, 4, 1.0, false),
        2,
        "and an uneven division truncates: a quarter of ten is two"
    );
}

/// **A repair's chances are the reference's own numbers, and its roll has three answers.**
///
/// Reference: `repair_item_actor::repair_chance` (`iuse_actor.cpp:3406-3407`) and `repair` (`:3514-3520`). The expected values are **transcribed from the reference's own worked
/// examples** in the comment above its formula (`:3386-3404`), which is the red gate for arithmetic with no dump: a hoodie at damage level one, a skillless tailor with eight
/// dexterity and a plain tool should succeed four times in a hundred and hurt the hoodie fourteen times in a thousand.
#[test]
fn a_repair_s_chances_are_the_reference_s_own_numbers() {
    // Hoodie | Damage 1 | Skill 0 | Dex 8 | Success 4.0% | Failure 1.4%
    let hoodie = cdda_sim::repair::chances(0, 3, 0, 8);
    assert!(
        (hoodie.success - 0.04).abs() < 1e-9,
        "**four in a hundred**: {}",
        hoodie.success
    );
    assert!(
        (hoodie.damage - 0.014).abs() < 1e-9,
        "**and fourteen in a thousand**: {}",
        hoodie.damage
    );
    // Hoodie | Refit | Skill 0 | Dex 8 | Success 2.0% | Failure 2.4%
    let refit = cdda_sim::repair::chances(0, 4, 0, 8);
    assert!((refit.success - 0.02).abs() < 1e-9, "**two in a hundred**");
    assert!(
        (refit.damage - 0.024).abs() < 1e-9,
        "**and twenty-four in a thousand**"
    );
    // Hoodie | Refit | Skill 2 | Dex 8 | Success 6.0% | Failure 0.4%
    let skilled = cdda_sim::repair::chances(2, 4, 0, 8);
    assert!(
        (skilled.success - 0.06).abs() < 1e-9,
        "**two levels of skill triple the odds**"
    );
    assert!(
        (skilled.damage - 0.004).abs() < 1e-9,
        "**and cut the damage chance**"
    );
    // **The clamps are the part reading the two lines loses**: damage is clamped to `[0, 1]` first, and success to `[0, 1 - damage]`, so the two cannot both be certain.
    let hopeless = cdda_sim::repair::chances(0, 200, 0, 8);
    assert!(
        (hopeless.success - 0.0).abs() < 1e-9,
        "**a hopeless attempt has no success chance**"
    );
    assert!(
        hopeless.damage <= 1.0,
        "**and its damage chance stops at certainty**: {}",
        hopeless.damage
    );
    let masterful = cdda_sim::repair::chances(50, 0, 40, 20);
    assert!(
        (masterful.damage - 0.0).abs() < 1e-9,
        "**a master with a good tool cannot break what it repairs**: {}",
        masterful.damage
    );
    assert!(
        (masterful.success - 1.0).abs() < 1e-9,
        "**and never fails**: {}",
        masterful.success
    );
    // **The roll's answer**, in the reference's order. Failure is tested first; the clamp makes the arms disjoint, so the order cannot change an answer - see `repair::roll`.
    let pair = cdda_sim::repair::chances(0, 3, 0, 8);
    assert_eq!(
        cdda_sim::repair::roll(pair, 0.01),
        cdda_sim::repair::Roll::Success,
        "**low rolls succeed**"
    );
    assert_eq!(
        cdda_sim::repair::roll(pair, 0.5),
        cdda_sim::repair::Roll::Neutral,
        "**the middle teaches nothing**"
    );
    assert_eq!(
        cdda_sim::repair::roll(pair, 0.995),
        cdda_sim::repair::Roll::Failure,
        "**high rolls hurt the item**"
    );
}

/// **A container that leaks does not receive a liquid result**, and the craft still makes the container.
///
/// Reference: `recipe::create_result` wraps the result with `item::in_container` (`recipe.cpp:768-771`), which goes through `item::put_in` and therefore
/// `item_pocket::can_contain` (`item_pocket.cpp:1398-1406`): a liquid needs a **watertight** pocket. So a recipe of water into a leaky jar produces the jar and the water, side by
/// side, rather than water inside a jar that would have poured it out.
#[test]
fn a_leaky_container_is_not_given_a_liquid_result() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // **The world's own registry**, because the pocket table is keyed by the codes the registry gives: a name only a local table knows cannot be joined to it.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["water", "jar"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: 250,
            weight_g: 10,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let names = cdda_sim::item_registry::snapshot(&mut world);
    let water = cdda_sim::item_registry::id_of(&mut world, "water").expect("the water");
    cdda_sim::item_registry::set_phases(
        &mut world,
        &[(water, cdda_sim::item_registry::Phase::Liquid)],
    );
    let spec = |watertight: bool| cdda_content::pockets::PocketSpec {
        kind: "CONTAINER".to_owned(),
        watertight,
        airtight: false,
        rigid: false,
        max_volume_ml: 1_000,
        max_weight_grams: 1_000,
        max_length_mm: 0,
        min_length_mm: 0,
        min_volume_ml: 0,
        max_item_volume_ml: None,
        holster: false,
        ablative: false,
        sealed: false,
        items: Vec::new(),
        flags: Vec::new(),
        materials: Vec::new(),
        ammo: Vec::new(),
    };
    let mut recipe = recipe(100, "water", 1);
    recipe.result = "water".to_owned();
    recipe.container = Some("jar".to_owned());
    recipe.components = Vec::new();
    let craft_once = |world: &mut World, pockets: Vec<cdda_content::pockets::PocketSpec>| {
        cdda_sim::item_registry::set_pockets(world, &[("jar".to_owned(), pockets)]);
        cdda_sim::recipes_known::learn(world, crafter, &recipe.id, false, false);
        assert_eq!(
            cdda_sim::crafting::begin_craft_from_carried(world, crafter, &recipe, 1, &names),
            Craft::Started
        );
        cdda_sim::crafting::finish_craft(world, crafter, &names);
        // The craft's **Doing** is cleared by the turn that completes it, and this test finishes the work without running turns; the second craft needs the creature free.
        world
            .entity_mut(crafter)
            .remove::<cdda_sim::creature::Doing>();
        // **Any** jar's contents: the earlier craft's jar is still on hand, and the question is whether *some* jar received the water.
        let jars: Vec<bevy_ecs::entity::Entity> = world
            .query::<(bevy_ecs::entity::Entity, &cdda_sim::GroundItem)>()
            .iter(world)
            .filter(|(_, stack)| names.name_of(stack.kind).as_deref() == Some("jar"))
            .map(|(entity, _)| entity)
            .collect();
        jars.into_iter().find_map(|jar| {
            cdda_sim::containment::contents_of(world, jar)
                .first()
                .copied()
        })
    };
    // **A leaky jar holds no water**, while the jar itself is still made.
    assert_eq!(
        craft_once(&mut world, vec![spec(false)]),
        None,
        "**a leaky jar is made and left dry**"
    );
    // **A watertight jar does**, which is the same recipe answering the other way.
    let inside = craft_once(&mut world, vec![spec(true)]);
    assert!(
        inside.is_some_and(|item| world
            .get::<cdda_sim::GroundItem>(item)
            .and_then(|stack| names.name_of(stack.kind))
            .as_deref()
            == Some("water")),
        "**a watertight jar holds it**"
    );
}

/// **A craft that runs to the end through its turns spends its tool charges exactly once.**
///
/// Reference: `craft_consume_tools` (`crafting.cpp:2362-2381`) spends one twentieth plus the remainder at the start, one twentieth per fifth-percent step
/// (`activity_actor.cpp:4255-4264`), and **nothing** on the turn that completes the craft (`:4250-4253`). So a craft of a hundred charges has spent a hundred when it finishes -
/// not two hundred, which is what spending the whole lot again at the finish would cost.
#[test]
fn a_craft_that_runs_its_turns_spends_its_charges_once() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let mut recipe = recipe(20_000, "rag", 1);
    recipe.result = "rag".to_owned();
    recipe.components = Vec::new();
    // **A tool that burns a hundred charges**, in a world that knows the tool by name so the turn hook can find it.
    recipe.tools = vec![vec![cdda_content::recipes::Tool {
        item: "soldering_iron".to_owned(),
        count: 100,
    }]];
    let rag = cdda_sim::item_registry::Kind {
        id: "rag",
        volume_ml: 250,
        weight_g: 5,
        pockets: &[],
        thrown_damage: 0.0,
        melee_bash: 1.0,
        melee_cut: 0.0,
        melee_stab: 0.0,
        to_hit: 0,
    };
    let iron = cdda_sim::item_registry::Kind {
        id: "soldering_iron",
        ..rag
    };
    cdda_sim::item_registry::set_item_types(&mut world, &[rag, iron]);
    let iron = cdda_sim::item_registry::id_of(&mut world, "soldering_iron").expect("the iron");
    // **Twice what the craft owes**, so a second charge at the finish is visible as a hundred missing charges rather than as a tool that happened to run dry.
    let tool = cdda_sim::drop_item(&mut world, (0, 0), iron, 200);
    world.entity_mut(tool).remove::<cdda_sim::Position>();
    world
        .entity_mut(tool)
        .insert(cdda_sim::creature::Carried(crafter));
    let names = cdda_sim::item_registry::snapshot(&mut world);
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    // **The carried path**, because that is the one that spends the start's share: `begin_craft` is the bare rule and leaves the paying to its caller.
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    // A hundred moves a turn until the craft ends, which is the reference's own `game::do_turn` grant.
    for _ in 0..4_000 {
        cdda_sim::creature::give_moves(&mut world, crafter, 100);
        if cdda_sim::creature::spend_a_turn_on(&mut world, crafter) {
            break;
        }
    }
    // **The activity's own finisher**, because that is what turns a completed activity into a made thing - and what a finished craft owes is what this test is about.
    cdda_sim::creature::finish_activity(&mut world, crafter, "craft", None);
    let left = world
        .get::<cdda_sim::GroundItem>(tool)
        .map_or(0, |stack| stack.charges);
    assert_eq!(
        left, 100,
        "**a hundred charges were owed of the two hundred on hand**, so half the tool is left and not none of it"
    );
    assert!(names.id_of("soldering_iron").is_some(), "the tool is known");
}

/// **A craft's skill ticks are the reference's own counter arithmetic**, not a count of hundred-move boundaries.
///
/// Reference: `craft_activity_actor::do_turn` (`activity_actor.cpp:4232-4238`):
///
/// ```text
/// const double total_practice_ticks = rec.time_to_craft_moves( crafter, recipe_time_flag::ignore_proficiencies ) / 100.0;
/// const int ticks_per_practice = 10000000.0 / total_practice_ticks;
/// int num_practice_ticks = craft.item_counter / ticks_per_practice - old_counter / ticks_per_practice;
/// ```
///
/// **Two integer divisions and a truncating cast**, and the subtraction is of the divided readings - so a partial tick is carried rather than rounded away.
///
/// **The port used to count hundred-move boundaries instead, and that is equivalent** - searched exhaustively over every craft of 101 to 2,000 moves cut into turns of 1, 3, 7, 40,
/// 60, 99 and 100 moves, with no disagreement. The hook now asks this function anyway, for a different reason: one rule with one home, and the reference's own arithmetic is the
/// one that survives the next change to how a turn is cut.
#[test]
fn skill_ticks_are_the_counter_s_own_arithmetic() {
    use cdda_sim::crafting::practice_ticks;
    // **A craft of a hundred and five moves a tick**: the last turn spends five, and the counter still crosses a tick there.
    let moves = 105;
    let counter = |done: i64| done * 10_000_000 / moves;
    assert_eq!(
        practice_ticks(moves, counter(0), counter(100)),
        1,
        "**the first hundred moves are one tick**"
    );
    assert_eq!(
        practice_ticks(moves, counter(100), counter(105)),
        0,
        "**and the short turn's five moves are not**, because the counter is carried rather than rounded"
    );
    // **A whole-hundred craft at the scale the game uses**: two hundred moves is two ticks, however the turn is cut.
    assert_eq!(
        practice_ticks(20_000, 0, 10_000_000),
        200,
        "**a craft of two hundred ticks pays two hundred**"
    );
    // **And a craft with no time pays nothing**, rather than dividing by zero.
    assert_eq!(practice_ticks(0, 0, 10_000_000), 0, "**no time, no ticks**");
}

/// **What you are wearing is yours.** A recipe that asks for two rags must be satisfied by rags a survivor is wearing, because the reference's `crafting_inventory` is built
/// from every `item_location` the character holds (`crafting.cpp:539-566` adds the worn items and the wielded item to the components), not from the carried stack alone.
///
/// The port keeps **three** relations - carried, worn, wielded - and its model is that **worn implies carried**: `put_on` adds `WornBy` and leaves `Carried` alone, so the counting
/// rules see a worn thing exactly once rather than twice or not at all. That is the invariant this test pins, because the other two designs (worn things are separate, or worn
/// things are counted twice) are both one edit away. It differs from the reference's own structure - which unions the worn list and the carried list when it builds
/// `crafting_inventory` - and agrees with its answer.
#[test]
fn what_you_are_wearing_is_yours_to_craft_with() {
    use cdda_sim::creature::{WornBy, wear};
    use cdda_sim::inventory::carried_by_id;
    let mut world = World::new();
    let survivor = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // **Enough moves to dress**, which a survivor standing still has: the wear costs its volume in moves and the spawn has none banked.
    cdda_sim::creature::give_moves(&mut world, survivor, 1_000);
    let registry = [cdda_sim::item_registry::Kind {
        id: "rag",
        volume_ml: 250,
        weight_g: 100,
        pockets: &[],
        thrown_damage: 0.0,
        melee_bash: 0.0,
        melee_cut: 0.0,
        melee_stab: 0.0,
        to_hit: 0,
    }];
    cdda_sim::item_registry::set_item_types(&mut world, &registry);
    let rag = cdda_sim::item_registry::id_of(&mut world, "rag").expect("the rag");
    let worn = cdda_sim::drop_item(&mut world, (0, 0), rag, 2);
    world
        .entity_mut(worn)
        .insert(cdda_sim::creature::Garment::default());
    // **In hand first**: the reference's `wear` takes an `item_location` the character already holds, and the port says the same by asking for `Carried`.
    world
        .entity_mut(worn)
        .insert(cdda_sim::creature::Carried(survivor));
    let dressed = wear(&mut world, survivor, worn);
    assert_eq!(
        dressed,
        cdda_sim::creature::Wore::Worn,
        "**the rags are on**"
    );
    assert!(
        world.get::<WornBy>(worn).is_some(),
        "**and the store says who wears them**"
    );
    let names = cdda_sim::item_registry::snapshot(&mut world);
    let counted = carried_by_id(&mut world, survivor, |kind| names.name_of(kind));
    assert_eq!(
        counted.get("rag").copied().unwrap_or(0),
        2,
        "**two rags are two rags, worn or carried, and counted once**: {counted:?}"
    );
    assert!(
        world.get::<cdda_sim::creature::Carried>(worn).is_some(),
        "**worn implies carried, which is how the count stays at one**"
    );
}

// ---------------------------------------------------------------------------
// A craft stops when its work item is no longer where the crafter can work it.
// ---------------------------------------------------------------------------

fn a_craft_on_a_work_item(
    world: &mut World,
) -> (bevy_ecs::entity::Entity, bevy_ecs::entity::Entity) {
    let crafter = spawn_creature(world, "the survivor", (0, 0, 0));
    let work = cdda_sim::drop_item(world, (0, 0), cdda_sim::ItemTypeId(1), 1);
    world.entity_mut(work).insert(cdda_sim::CraftInProgress {
        result_kind: cdda_sim::ItemTypeId(2),
        batch: 1,
        work: cdda_sim::CraftingWork {
            base_total_moves: 300.0,
            current_total_moves: 300.0,
            progress: 0.0,
        },
    });
    world.entity_mut(crafter).insert(Doing {
        activity: "craft".to_owned(),
        moves_left: 300,
        basis: Basis::Time,
        moves_total: 300,
        subject: Some(work),
    });
    (crafter, work)
}

#[test]
fn a_craft_whose_work_item_is_out_of_reach_stops() {
    let mut world = World::new();
    let (crafter, work) = a_craft_on_a_work_item(&mut world);
    assert!(!cdda_sim::creature::spend_a_turn_on(&mut world, crafter));
    assert_eq!(
        world.get::<Doing>(crafter).map(|doing| doing.moves_left),
        Some(200),
        "a turn of work"
    );
    // Two squares away: the reference's `square_dist > 1` stops the craft rather than spending its turn.
    world
        .entity_mut(work)
        .insert(cdda_sim::Position { x: 2, y: 0, z: 0 });
    assert!(!cdda_sim::creature::spend_a_turn_on(&mut world, crafter));
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "the craft stops when the work is out of reach"
    );
}

#[test]
fn a_craft_whose_work_item_is_gone_stops() {
    let mut world = World::new();
    let (crafter, work) = a_craft_on_a_work_item(&mut world);
    world.despawn(work);
    assert!(!cdda_sim::creature::spend_a_turn_on(&mut world, crafter));
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "a lost work item stops the craft"
    );
}

// ---------------------------------------------------------------------------
// A helper's knowledge gives a recipe the crafter is clever enough to follow.
// ---------------------------------------------------------------------------

#[test]
fn a_helper_hands_over_a_recipe_the_crafter_can_understand() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let teacher = spawn_creature(&mut world, "the teacher", (1, 1, 0));
    assert!(cdda_sim::recipes_known::learn(
        &mut world, teacher, "bandage", false, false
    ));
    let recipe = Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        id: "bandage".to_owned(),
        skill: "survival".to_owned(),
        difficulty: 4,
        ..recipe(10_000, "rag", 1)
    };
    cdda_sim::skills_of::set_level(&mut world, crafter, "survival", 2);
    assert!(
        !cdda_sim::recipes_known::borrowed_recipe(&world, crafter, &recipe, &[teacher]),
        "two levels of knowledge cannot follow int(4 * 0.8) = 3"
    );
    cdda_sim::skills_of::set_level(&mut world, crafter, "survival", 3);
    assert!(
        cdda_sim::recipes_known::borrowed_recipe(&world, crafter, &recipe, &[teacher]),
        "three can"
    );
    assert!(cdda_sim::recipes_known::learn(
        &mut world, crafter, "bandage", false, false
    ));
    assert!(
        cdda_sim::recipes_known::borrowed_recipe(&world, crafter, &recipe, &[]),
        "what a crafter knows itself needs no interpreter"
    );
}

#[test]
fn the_understanding_a_helper_s_recipe_asks_for_is_the_reference_s_truncation() {
    assert_eq!(cdda_sim::recipes_known::understanding_needed(0), 0);
    assert_eq!(cdda_sim::recipes_known::understanding_needed(1), 0);
    assert_eq!(cdda_sim::recipes_known::understanding_needed(4), 3);
    assert_eq!(cdda_sim::recipes_known::understanding_needed(5), 4);
    assert_eq!(cdda_sim::recipes_known::understanding_needed(10), 8);
}

#[test]
fn a_practice_recipe_is_measured_by_the_level_it_would_practise() {
    let mut world = World::new();
    let crafter = spawn_creature(&mut world, "the novice", (0, 0, 0));
    let teacher = spawn_creature(&mut world, "the teacher", (1, 1, 0));
    assert!(cdda_sim::recipes_known::learn(
        &mut world, teacher, "practice", false, false
    ));
    let practice = Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        id: "practice".to_owned(),
        skill: "survival".to_owned(),
        difficulty: 0,
        practice: Some(cdda_content::recipes::Practice {
            min_difficulty: 3,
            max_difficulty: 5,
            skill_limit: 6,
        }),
        ..recipe(10_000, "rag", 1)
    };
    assert!(
        !cdda_sim::recipes_known::borrowed_recipe(&world, crafter, &practice, &[teacher]),
        "a practice recipe sits at its minimum of 3, so int(3 * 0.8) = 2 levels of knowledge are needed and a novice has none"
    );
    cdda_sim::skills_of::set_level(&mut world, crafter, "survival", 2);
    assert!(
        cdda_sim::recipes_known::borrowed_recipe(&world, crafter, &practice, &[teacher]),
        "two levels of knowledge reach the threshold"
    );
}

#[test]
fn a_book_teaches_the_recipes_it_names_at_the_level_it_states() {
    let mut first = recipe(10_000, "rag", 1);
    first.id = "bandage".to_owned();
    first.skill = "survival".to_owned();
    first.book_learn = vec![("first_aid_book".to_owned(), 1)];
    let mut second = recipe(10_000, "rag", 1);
    second.id = "splint".to_owned();
    second.skill = "survival".to_owned();
    second.book_learn = vec![
        ("first_aid_book".to_owned(), 3),
        ("advanced_book".to_owned(), 1),
    ];
    let recipes = vec![first, second];
    let knowledge = |skill: &str| if skill == "survival" { 2 } else { 0 };
    assert_eq!(
        cdda_sim::recipes_known::from_a_book(&recipes, "first_aid_book", &knowledge),
        vec!["bandage".to_owned()],
        "the splint needs knowledge three, which a reader at two does not have"
    );
    assert_eq!(
        cdda_sim::recipes_known::from_a_book(&recipes, "advanced_book", &knowledge),
        vec!["splint".to_owned()],
        "the other book teaches the splint at one"
    );
    assert!(
        cdda_sim::recipes_known::from_a_book(&recipes, "a_book_nobody_has", &knowledge).is_empty(),
        "a book that names nothing teaches nothing"
    );
}

#[test]
fn the_available_set_is_own_knowledge_books_and_helpers() {
    let mut world = World::new();
    let crafter = cdda_sim::creature::spawn_creature(&mut world, "the crafter", (0, 0, 0));
    let helper = cdda_sim::creature::spawn_creature(&mut world, "the helper", (1, 0, 0));
    cdda_sim::skills_of::set_levels(&mut world, crafter, &[("survival", 2)]);
    cdda_sim::skills_of::set_levels(&mut world, helper, &[("survival", 2)]);
    assert!(cdda_sim::recipes_known::learn(
        &mut world, crafter, "rag", false, false
    ));
    // The helper's **learned** recipe: the reference's `include_if` shares what the helper knows, and the crafter's own knowledge must understand the difficulty.
    assert!(cdda_sim::recipes_known::learn(
        &mut world, helper, "splint", false, false
    ));
    let mut own = recipe(10_000, "rag", 1);
    own.id = "rag".to_owned();
    let mut book = recipe(10_000, "rag", 1);
    book.id = "bandage".to_owned();
    book.skill = "survival".to_owned();
    book.book_learn = vec![("first_aid_book".to_owned(), 1)];
    let mut from_helper = recipe(10_000, "rag", 1);
    from_helper.id = "splint".to_owned();
    from_helper.skill = "survival".to_owned();
    from_helper.difficulty = 2;
    let mut stranger = recipe(10_000, "rag", 1);
    stranger.id = "stranger".to_owned();
    stranger.skill = "survival".to_owned();
    stranger.difficulty = 5;
    let recipes = vec![own, book, from_helper, stranger];
    assert_eq!(
        cdda_sim::recipes_known::available_recipes(
            &world,
            crafter,
            &recipes,
            &["first_aid_book"],
            &[helper]
        ),
        vec!["bandage".to_owned(), "rag".to_owned(), "splint".to_owned()],
        "its own recipe, the book's, and the helper's - not the one nobody understands"
    );
}

/// **A nested folder is offered only when it holds something the crafter can make**, and a folder of folders is checked through.
///
/// Reference: `Character::get_available_nested` (`character_crafting.cpp:111-122`) with `check_nested_has_recipes` (`:95-109`): the recipe menu shows a folder when
/// one of the recipes it names is available, recursing through folders, so `nested_arms` is offered only once the bow at the bottom of `nested_longbows` is known.
#[test]
fn a_nested_folder_is_offered_when_it_holds_something_available() {
    let mut world = World::new();
    let crafter = cdda_sim::creature::spawn_creature(&mut world, "the crafter", (0, 0, 0));
    assert!(cdda_sim::recipes_known::learn(
        &mut world,
        crafter,
        "bow_short",
        false,
        false
    ));
    let mut short_bow = recipe(10_000, "rag", 1);
    short_bow.id = "bow_short".to_owned();
    let mut long_bow = recipe(10_000, "rag", 1);
    long_bow.id = "bow_long".to_owned();
    let mut bows = recipe(10_000, "rag", 1);
    bows.id = "nested_bows".to_owned();
    bows.nested = vec!["bow_short".to_owned(), "bow_long".to_owned()];
    let mut longbows = recipe(10_000, "rag", 1);
    longbows.id = "nested_longbows".to_owned();
    longbows.nested = vec!["bow_long".to_owned()];
    let mut arms = recipe(10_000, "rag", 1);
    arms.id = "nested_arms".to_owned();
    arms.nested = vec!["nested_longbows".to_owned()];
    let recipes = vec![short_bow, long_bow, bows, longbows, arms];
    let available = cdda_sim::recipes_known::available_recipes(&world, crafter, &recipes, &[], &[]);
    assert_eq!(
        available,
        vec!["bow_short".to_owned(), "nested_bows".to_owned()],
        "the folder whose member is known, and not the one that only holds an unknown recipe"
    );
    assert!(cdda_sim::recipes_known::learn(
        &mut world, crafter, "bow_long", false, false
    ));
    let available = cdda_sim::recipes_known::available_recipes(&world, crafter, &recipes, &[], &[]);
    assert_eq!(
        available,
        vec![
            "bow_long".to_owned(),
            "bow_short".to_owned(),
            "nested_arms".to_owned(),
            "nested_bows".to_owned(),
            "nested_longbows".to_owned()
        ],
        "the folder of folders is offered once the recipe at the bottom of it is known"
    );
}

/// **A required proficiency stops the craft before it starts.** Reference: `Character::can_make` (`crafting.cpp:606-611`), which refuses on
/// `character_has_required_proficiencies` before anything is spent; a proficiency the recipe only *uses* is not a gate.
#[test]
fn a_required_proficiency_must_be_known_before_the_craft_starts() {
    let mut world = World::new();
    let crafter = cdda_sim::creature::spawn_creature(&mut world, "the crafter", (0, 0, 0));
    let mut bandage = recipe(10_000, "rag", 1);
    bandage.id = "bandage".to_owned();
    bandage.proficiencies = vec![cdda_content::recipes::CraftProficiency {
        id: "prof_butcher".to_owned(),
        required: true,
        time_multiplier: 0.5,
        learning_time_mult: 1.0,
    }];
    let supplies = supplies_with(|_: &str| 1);
    assert_eq!(
        cdda_sim::crafting::begin_craft(&mut world, crafter, &bandage, 1, &supplies),
        cdda_sim::crafting::Craft::MissingProficiencies,
        "the recipe requires the proficiency and the crafter has none"
    );
    cdda_sim::proficiencies::learn(&mut world, crafter, "prof_butcher");
    assert_eq!(
        cdda_sim::crafting::begin_craft(&mut world, crafter, &bandage, 1, &supplies),
        cdda_sim::crafting::Craft::Started,
        "known, the craft begins"
    );
}

/// **A proficiency the crafter lacks makes the craft slower.** Reference: `recipe::time_to_craft_moves` (`recipe.cpp:100-106`) multiplies the recipe's time by
/// `proficiency_time_maluses` (`recipe.cpp:1069-1076`): a proficiency with `time_multiplier` two doubles a craft for someone who has not learnt it, and costs
/// nothing to someone who has.
#[test]
fn a_proficiency_the_crafter_lacks_makes_the_craft_slower() {
    let mut world = World::new();
    let without = spawn_creature(&mut world, "the apprentice", (0, 0, 0));
    let with = spawn_creature(&mut world, "the master", (1, 0, 0));
    cdda_sim::proficiencies::learn(&mut world, with, "prof_butcher");
    let mut bandage = recipe(10_000, "rag", 1);
    bandage.id = "bandage".to_owned();
    bandage.proficiencies = vec![cdda_content::recipes::CraftProficiency {
        id: "prof_butcher".to_owned(),
        required: false,
        time_multiplier: 2.0,
        learning_time_mult: 1.0,
    }];
    let supplies = supplies_with(|_: &str| 1);
    assert_eq!(
        begin_craft(&mut world, without, &bandage, 1, &supplies),
        Craft::Started
    );
    assert_eq!(
        world.get::<Doing>(without).map(|doing| doing.moves_left),
        Some(20_000),
        "double the time without the proficiency"
    );
    assert_eq!(
        begin_craft(&mut world, with, &bandage, 1, &supplies),
        Craft::Started
    );
    assert_eq!(
        world.get::<Doing>(with).map(|doing| doing.moves_left),
        Some(10_000),
        "the recipe's own time with it"
    );
}

/// **A recipe that minds the pain slows a pained crafter down.** Reference: `crafting_speed_multiplier` multiplies in
/// `pain_multi = rec.has_flag( flag_AFFECTED_BY_PAIN ) ? std::max( 0.0f, 1.0f - ( get_perceived_pain() / 100.0f ) ) : 1.0f` (`crafting.cpp:303-320`), and
/// `batch_time` divides the recipe's time by the product.
#[test]
fn a_recipe_that_minds_the_pain_takes_longer_for_a_pained_crafter() {
    // **The room is lit**, so the pain is the only factor in play: the light factor is the assembly's other half and has its own test.
    let mut world = room(true);
    let pained = spawn_creature(&mut world, "the pained", (5, 5, 0));
    let unmoved = spawn_creature(&mut world, "the unmoved", (5, 6, 0));
    world
        .entity_mut(pained)
        .insert(cdda_sim::creature::Pain(50));
    world
        .entity_mut(unmoved)
        .insert(cdda_sim::creature::Pain(50));
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let mut mindful = recipe(10_000, "rag", 2);
    mindful.flags.push("AFFECTED_BY_PAIN".to_owned());
    assert!(matches!(
        begin_craft(&mut world, pained, &mindful, 1, &supplies),
        Craft::Started
    ));
    assert_eq!(
        world
            .get::<Doing>(pained)
            .expect("the craft is under way")
            .moves_left,
        20_000,
        "fifty pain halves the speed, so ten thousand moves become twenty thousand"
    );
    let mut plain = recipe(10_000, "rag", 2);
    plain.id = "plain_recipe".to_owned();
    assert!(matches!(
        begin_craft(&mut world, unmoved, &plain, 1, &supplies),
        Craft::Started
    ));
    assert_eq!(
        world
            .get::<Doing>(unmoved)
            .expect("the craft is under way")
            .moves_left,
        10_000,
        "a recipe without the flag ignores the pain"
    );
}

/// **A room with open floor and the terrain table the lamp needs**, and a lamp on its middle square when asked.
fn room(lamp: bool) -> World {
    const FLOOR: u32 = 1;
    const LAMP: u32 = 2;
    let mut world = World::new();
    let mut level = cdda_core_types::level::Level::new();
    level.ensure(0, 0, FLOOR);
    for y in 0..12 {
        for x in 0..12 {
            level.set_terrain(x, y, FLOOR, FLOOR);
        }
    }
    if lamp {
        level.set_terrain(5, 5, LAMP, FLOOR);
    }
    cdda_sim::load_level(&mut world, &level);
    let mut terrain = cdda_sim::terrain_table::TerrainTable::new();
    terrain.insert(FLOOR, true);
    terrain.insert(LAMP, true);
    // The lamp terrain emits 120, which is what the data gives the lit carpet and the portal terrains (`terrain.json`).
    terrain.insert_light(LAMP, 120.0);
    cdda_sim::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::new(),
        },
    );
    cdda_sim::cast_lights_with(&mut world);
    world
}

/// **A recipe that can be worked in the dark takes seven quarters of the time there, and one that cannot still shows its full-speed time.**
///
/// Reference: `lighting_craft_speed_multiplier` (`crafting.cpp:170-207`), whose darkness ladder divides by `7 / 0.75`, and `batch_time`'s own guard
/// (`recipe.cpp:113-116`), which shows a dark-forbidden recipe's time as if it were craftable instead of dividing by zero.
#[test]
fn a_blind_easy_recipe_takes_longer_in_the_dark_and_a_plain_one_is_refused() {
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let mut blind_easy = recipe(10_000, "rag", 2);
    blind_easy.flags.push("BLIND_EASY".to_owned());
    blind_easy.skill = "fabrication".to_owned();
    let mut dark = room(false);
    let dim = spawn_creature(&mut dark, "in the dark", (0, 0, 0));
    assert!(matches!(
        begin_craft(&mut dark, dim, &blind_easy, 1, &supplies),
        Craft::Started
    ));
    let dark_moves = dark
        .get::<Doing>(dim)
        .expect("the craft is under way")
        .moves_left;
    assert!(
        (f64::from(dark_moves) / 10_000.0 - 7.0 / 4.0).abs() < 0.01,
        "blind-easy in the dark is the ladder's 3/7 penalty: seven quarters of the time, got {dark_moves}"
    );
    let mut plain = recipe(10_000, "rag", 2);
    plain.id = "plain_recipe".to_owned();
    let dark_plain = spawn_creature(&mut dark, "in the dark", (1, 1, 0));
    assert_eq!(
        begin_craft(&mut dark, dark_plain, &plain, 1, &supplies),
        Craft::CannotCraft,
        "a recipe with no blindness flag cannot be worked in the dark: the reference refuses, and a zero factor is not a slow craft"
    );
    assert!(
        dark.get::<Doing>(dark_plain).is_none(),
        "nothing was started"
    );
    let mut lit = room(true);
    let bright = spawn_creature(&mut lit, "by the lamp", (5, 5, 0));
    assert!(matches!(
        begin_craft(&mut lit, bright, &plain, 1, &supplies),
        Craft::Started
    ));
    assert_eq!(
        lit.get::<Doing>(bright)
            .expect("the craft is under way")
            .moves_left,
        10_000,
        "the lamp's light is no penalty at all"
    );
}

/// **An unhappy crafter works slower, and a happy one gets no bonus.** Reference: `morale_crafting_speed_multiplier` (`crafting.cpp:209-233`): halve the speed at -50
/// when the skill meets the difficulty, quarter it when the skill is half, and never speed anything up.
#[test]
fn an_unhappy_crafter_works_slower_and_a_happy_one_gets_no_bonus() {
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let mut recipe = recipe(10_000, "rag", 2);
    recipe.skill = "fabrication".to_owned();
    recipe.difficulty = 5;
    let mut world = room(true);
    let unhappy = spawn_creature(&mut world, "unhappy", (5, 5, 0));
    cdda_sim::skills_of::set_level(&mut world, unhappy, "fabrication", 5);
    cdda_sim::morale::add(
        &mut world,
        unhappy,
        cdda_sim::morale::MoralePoint {
            kind: "morale_focus".to_owned(),
            bonus: -50,
            max_bonus: 0,
            duration: 0,
            decay_start: 0,
            age: 0,
            capped: false,
        },
    );
    assert!(matches!(
        begin_craft(&mut world, unhappy, &recipe, 1, &supplies),
        Craft::Started
    ));
    // **The reference rounds down too**: the multiplier is a `float`, so thirds of ten thousand land one move short of thirty thousand when the division is cast
    // to an integer (`recipe::batch_time`, `recipe.cpp:118-121`).
    assert_eq!(
        world
            .get::<Doing>(unhappy)
            .expect("the craft is under way")
            .moves_left,
        29_999,
        "the skill meets the difficulty, so morale_mult is two and -50 thirds the speed"
    );
    let happy = spawn_creature(&mut world, "happy", (5, 6, 0));
    cdda_sim::skills_of::set_level(&mut world, happy, "fabrication", 5);
    cdda_sim::morale::add(
        &mut world,
        happy,
        cdda_sim::morale::MoralePoint {
            kind: "morale_focus".to_owned(),
            bonus: 50,
            max_bonus: 0,
            duration: 0,
            decay_start: 0,
            age: 0,
            capped: false,
        },
    );
    assert!(matches!(
        begin_craft(&mut world, happy, &recipe, 1, &supplies),
        Craft::Started
    ));
    assert_eq!(
        world
            .get::<Doing>(happy)
            .expect("the craft is under way")
            .moves_left,
        10_000,
        "a happy crafter is not faster, only less slow"
    );
}

/// **A recipe that requires a second skill is slower for a crafter who lacks it, at the same mood.**
///
/// Reference: `morale_crafting_speed_multiplier` (`crafting.cpp:209-233`) multiplies a ratio for every `rec.required_skills` entry, so the same misery costs more to the crafter
/// who is below the secondary requirement: with the main skill at the difficulty, -50 quarters the speed when the second skill is met and twenty-firsts it when it is absent.
#[test]
fn a_missing_required_skill_multiplies_the_misery() {
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let mut recipe = recipe(10_000, "rag", 2);
    recipe.skill = "fabrication".to_owned();
    recipe.difficulty = 5;
    recipe.required_skills = vec![("cooking".to_owned(), 5)];
    let mut world = room(true);
    let unhappy = |world: &mut World, name: &str, square: (i32, i32, i32), cooking: i32| {
        let survivor = spawn_creature(world, name, square);
        cdda_sim::skills_of::set_level(world, survivor, "fabrication", 5);
        cdda_sim::skills_of::set_level(world, survivor, "cooking", cooking);
        cdda_sim::morale::add(
            world,
            survivor,
            cdda_sim::morale::MoralePoint {
                kind: "morale_focus".to_owned(),
                bonus: -50,
                max_bonus: 0,
                duration: 0,
                decay_start: 0,
                age: 0,
                capped: false,
            },
        );
        survivor
    };
    let qualified = unhappy(&mut world, "qualified", (5, 5, 0), 5);
    let lacking = unhappy(&mut world, "lacking", (5, 6, 0), 0);
    for crafter in [qualified, lacking] {
        assert!(matches!(
            begin_craft(&mut world, crafter, &recipe, 1, &supplies),
            Craft::Started
        ));
    }
    let moves_of = |world: &World, crafter: Entity| {
        f64::from(world.get::<Doing>(crafter).expect("under way").moves_left)
    };
    assert!(
        (moves_of(&world, qualified) / 10_000.0 - 5.0).abs() < 0.01,
        "the second skill is met, so the mood quarters the speed: {}",
        moves_of(&world, qualified)
    );
    assert!(
        (moves_of(&world, lacking) / 10_000.0 - 21.0).abs() < 0.01,
        "the second skill is absent, so the same mood costs twenty-one times: {}",
        moves_of(&world, lacking)
    );
}

/// **A lost hand halves the work; a lost arm does not.** Reference: `Character::manipulator_score` (`character_modifier.cpp:162-221`) takes the best limb group's total,
/// and the data makes the hands (0.5 with a max of 1.0) the group that carries manipulation, so the arm group (0.1 with a max of 0.2) never decides the answer.
#[test]
fn a_lost_hand_halves_the_work_and_a_lost_arm_does_not() {
    let arm = |name: &str| cdda_sim::hit_location::BodyPart {
        name: name.to_owned(),
        limb_scores: vec![("manip".to_owned(), 0.1, 0.2)],
        limb_types: vec![("arm".to_owned(), 1.0)],
        primary_limb_type: Some("arm".to_owned()),
        base_hp: 60,
        ..Default::default()
    };
    let hand = |name: &str| cdda_sim::hit_location::BodyPart {
        name: name.to_owned(),
        limb_scores: vec![("manip".to_owned(), 0.5, 1.0)],
        limb_types: vec![("hand".to_owned(), 1.0)],
        primary_limb_type: Some("hand".to_owned()),
        base_hp: 60,
        ..Default::default()
    };
    let body = || cdda_sim::creature::Body {
        parts: vec![arm("arm_l"), arm("arm_r"), hand("hand_l"), hand("hand_r")],
    };
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let recipe = recipe(10_000, "rag", 2);
    let mut world = room(true);
    let whole = spawn_creature(&mut world, "whole", (5, 5, 0));
    world.entity_mut(whole).insert(body());
    let handless = spawn_creature(&mut world, "handless", (5, 6, 0));
    world.entity_mut(handless).insert(body());
    world
        .entity_mut(handless)
        .insert(cdda_sim::creature::Wounds(
            [("hand_l".to_owned(), 60)].into_iter().collect(),
        ));
    let armless = spawn_creature(&mut world, "armless", (4, 5, 0));
    world.entity_mut(armless).insert(body());
    world.entity_mut(armless).insert(cdda_sim::creature::Wounds(
        [("arm_l".to_owned(), 60)].into_iter().collect(),
    ));
    for crafter in [whole, handless, armless] {
        assert!(matches!(
            begin_craft(&mut world, crafter, &recipe, 1, &supplies),
            Craft::Started
        ));
    }
    let moves_of =
        |world: &World, crafter: Entity| world.get::<Doing>(crafter).expect("under way").moves_left;
    assert_eq!(
        moves_of(&world, whole),
        10_000,
        "a whole body works at full speed"
    );
    assert_eq!(
        moves_of(&world, handless),
        20_000,
        "a lost hand halves the manipulator score"
    );
    assert_eq!(
        moves_of(&world, armless),
        10_000,
        "a lost arm leaves the hands at full score"
    );
}

/// **Losing a proficiency stops the craft without finishing it.** Reference: `check_if_craft_okay` ends with `can_continue_craft`
/// (`activity_actor.cpp:4147`), whose first test is the recipe's own proficiencies (`crafting.cpp:1610-1613`); a craft whose supplies were all
/// consumed at the start has nothing else to check, so this is the rule that keeps a survivor from finishing work they can no longer do.
#[test]
fn a_craft_stops_when_the_crafter_loses_the_proficiency() {
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let mut recipe = recipe(10_000, "rag", 2);
    recipe.proficiencies = vec![cdda_content::recipes::CraftProficiency {
        id: "prof_tailor".to_owned(),
        required: true,
        time_multiplier: 1.0,
        learning_time_mult: 1.0,
    }];
    let mut world = room(true);
    let crafter = spawn_creature(&mut world, "the survivor", (5, 5, 0));
    world
        .entity_mut(crafter)
        .insert(cdda_sim::proficiencies::Proficiencies {
            known: ["prof_tailor".to_owned()].into_iter().collect(),
            learning: std::collections::BTreeMap::new(),
        });
    assert!(matches!(
        begin_craft(&mut world, crafter, &recipe, 1, &supplies),
        Craft::Started
    ));
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_some(),
        "the work goes on while the proficiency is known"
    );
    world
        .entity_mut(crafter)
        .insert(cdda_sim::proficiencies::Proficiencies::default());
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "the lost proficiency ends the activity"
    );
    assert!(
        world.get::<Making>(crafter).is_some(),
        "the craft is stopped, not finished"
    );
}

/// **A workbench stops helping once the workpiece outgrows it, and a lifting assist skips that.**
///
/// Reference: `Character::workbench_crafting_speed_multiplier` (`crafting.cpp:248-305`): under both allowances the bench own multiplier stands; past them each scaling lerps
/// toward a quarter, and a lifting assist heavier than the craft returns the multiplier untouched.
#[test]
fn a_workbench_slows_a_workpiece_it_cannot_hold() {
    let under = workbench_speed(1.25, 100.0, 100.0, 1_000.0, 1_000.0, 0.0);
    assert!(
        (under - 1.25).abs() < 1e-6,
        "under both allowances: {under}"
    );
    let lifted = workbench_speed(1.25, 100.0, 100.0, 10.0, 10.0, 500.0);
    assert!(
        (lifted - 1.25).abs() < 1e-6,
        "a lifting assist heavier than the craft: {lifted}"
    );
    let oversized = workbench_speed(1.25, 2_000_000.0, 2_000_000.0, 1_000.0, 1_000.0, 0.0);
    assert!(
        (oversized - 1.25 * 0.25 * 0.25).abs() < 1e-6,
        "past both far ends each scaling bottoms out at a quarter: {oversized}"
    );
    let halfway = workbench_speed(1.0, 500_000.0, 0.0, 0.0, 0.0, 0.0);
    assert!(
        (halfway - (1.0 + 500_000.0 * (0.25 - 1.0) / 1_000_000.0)).abs() < 1e-6,
        "halfway up the mass scaling: {halfway}"
    );
}

/// **A recipe that says `NO_MANIP` ignores the hands.** Reference: `crafting_speed_multiplier` (`crafting.cpp:344-345`) replaces the limb score with one when the recipe
/// carries the flag, so work that needs no hands goes at full speed for a crafter whose hand group is hurt.
#[test]
fn a_recipe_that_says_no_manip_ignores_the_hands() {
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let mut recipe = recipe(10_000, "rag", 2);
    recipe.flags = vec!["NO_MANIP".to_owned()];
    let mut world = room(true);
    let crafter = spawn_creature(&mut world, "the survivor", (5, 5, 0));
    let hand = |name: &str| cdda_sim::hit_location::BodyPart {
        name: name.to_owned(),
        limb_scores: vec![("manip".to_owned(), 0.5, 1.0)],
        limb_types: vec![("hand".to_owned(), 1.0)],
        primary_limb_type: Some("hand".to_owned()),
        base_hp: 60,
        ..Default::default()
    };
    world.entity_mut(crafter).insert(cdda_sim::creature::Body {
        parts: vec![hand("hand_l"), hand("hand_r")],
    });
    world.entity_mut(crafter).insert(cdda_sim::creature::Wounds(
        [("hand_l".to_owned(), 60)].into_iter().collect(),
    ));
    assert!(matches!(
        begin_craft(&mut world, crafter, &recipe, 1, &supplies),
        Craft::Started
    ));
    assert_eq!(
        world.get::<Doing>(crafter).expect("under way").moves_left,
        10_000,
        "the recipe needs no hands, so the hurt one costs nothing"
    );
}

/// **A bench speeds the work it can hold and slows the workpiece it cannot.** Reference: `crafting_speed_multiplier` (`crafting.cpp:338-339`) multiplies the bench
/// term in, and `workbench_crafting_speed_multiplier` (`:248-305`) is the bench own multiplier scaled by the crafted item mass and volume against its allowances.
#[test]
fn a_bench_speeds_the_work_it_can_hold() {
    let supplies = supplies_with(|id| if id == "rag" { 2 } else { 0 });
    let recipe = recipe(10_000, "rag", 2);
    let mut world = room(true);
    let kind = cdda_sim::item_registry::Kind {
        id: "thing",
        volume_ml: 400_000,
        weight_g: 600_000,
        pockets: &[],
        thrown_damage: 0.0,
        melee_bash: 0.0,
        melee_cut: 0.0,
        melee_stab: 0.0,
        to_hit: 0,
    };
    cdda_sim::item_registry::set_item_types(&mut world, &[kind]);
    let thing =
        cdda_sim::item_registry::id_of(&mut world, "thing").expect("the kind the recipe makes");
    cdda_sim::item_registry::set_item_bulk(&mut world, &[(thing, 600_000_000, 400_000)]);
    assert_eq!(
        cdda_sim::item_registry::bulk_of(&world, thing),
        (600_000_000, 400_000),
        "the bulk table"
    );
    cdda_sim::crafting::set_workbenches(
        &mut world,
        &[
            cdda_content::workbenches::Workbench {
                id: "f_fake_bench_hands".to_owned(),
                multiplier: 1.0,
                mass_grams: 1_000_000_000,
                volume_ml: 1_000_000_000,
            },
            cdda_content::workbenches::Workbench {
                id: "f_bench".to_owned(),
                multiplier: 2.0,
                mass_grams: 10,
                volume_ml: 10,
            },
        ],
    );
    cdda_sim::furniture_types::set_types(&mut world, [("f_bench".to_owned(), 7)]);
    cdda_sim::square::set_furniture(&mut world, (5, 5, 0), 7);
    let on_bench = spawn_creature(&mut world, "on the bench", (5, 5, 0));
    let on_floor = spawn_creature(&mut world, "on the floor", (6, 6, 0));
    for crafter in [on_bench, on_floor] {
        assert!(matches!(
            begin_craft(&mut world, crafter, &recipe, 1, &supplies),
            Craft::Started
        ));
    }
    let moves_of =
        |world: &World, crafter: Entity| world.get::<Doing>(crafter).expect("under way").moves_left;
    assert_eq!(
        moves_of(&world, on_floor),
        10_000,
        "the fake hands hold anything, so the floor costs nothing"
    );
    let bench = moves_of(&world, on_bench);
    assert!(
        (12_900..=13_100).contains(&bench),
        "a doubling bench that cannot hold the rag still helps a little: {bench}"
    );
}

/// **A LIFT quality lets a crafter handle a workpiece the bench cannot.** Reference: `best_nearby_lifting_assist` (`character.cpp:3262-3277`) takes the highest
/// LIFT quality on hand into `lifting_quality_to_mass` (`item.h:3449-3453`, half a tonne a level), and `workbench_crafting_speed_multiplier` (`crafting.cpp:293-296`)
/// skips both scalings when that mass is over the craft.
#[test]
fn a_lifting_tool_rescues_a_workpiece_the_bench_cannot_hold() {
    let recipe = recipe(10_000, "thing", 2);
    let mut world = room(true);
    let kind = cdda_sim::item_registry::Kind {
        id: "thing",
        volume_ml: 400_000,
        weight_g: 600_000,
        pockets: &[],
        thrown_damage: 0.0,
        melee_bash: 0.0,
        melee_cut: 0.0,
        melee_stab: 0.0,
        to_hit: 0,
    };
    cdda_sim::item_registry::set_item_types(&mut world, &[kind]);
    let thing =
        cdda_sim::item_registry::id_of(&mut world, "thing").expect("the kind the recipe makes");
    cdda_sim::item_registry::set_item_bulk(&mut world, &[(thing, 600_000_000, 400_000)]);
    cdda_sim::crafting::set_workbenches(
        &mut world,
        &[
            cdda_content::workbenches::Workbench {
                id: "f_fake_bench_hands".to_owned(),
                multiplier: 1.0,
                mass_grams: 1_000_000_000,
                volume_ml: 1_000_000_000,
            },
            cdda_content::workbenches::Workbench {
                id: "f_bench".to_owned(),
                multiplier: 2.0,
                mass_grams: 10,
                volume_ml: 10,
            },
        ],
    );
    cdda_sim::furniture_types::set_types(&mut world, [("f_bench".to_owned(), 7)]);
    cdda_sim::square::set_furniture(&mut world, (5, 5, 0), 7);
    // A jack at LIFT 3, which handles a tonne and a half - more than the six hundred kilograms being made.
    let supplies = supplies_tools(
        |id| if id == "thing" { 2 } else { 0 },
        |_| 0,
        |_| 0,
        |name, level| i32::from(name == "LIFT" && level <= 3),
    );
    let crafter = spawn_creature(&mut world, "the lifter", (5, 5, 0));
    assert!(matches!(
        begin_craft(&mut world, crafter, &recipe, 1, &supplies),
        Craft::Started
    ));
    assert_eq!(
        world.get::<Doing>(crafter).expect("under way").moves_left,
        5_000,
        "the lifting tool carries the workpiece, so the bench keeps its own multiplier"
    );
}

/// **A craft whose committed component is gone stops where it stands.** Reference: `activity_actor::can_continue_craft` (`crafting.cpp:1600-1620`) re-checks the craft own
/// component list every turn, so losing a stack mid-craft ends the activity rather than finishing something the crafter can no longer make.
#[test]
fn a_craft_stops_when_a_committed_component_is_gone() {
    let mut world = room(true);
    let crafter = spawn_creature(&mut world, "the survivor", (5, 5, 0));
    let names = names_for(&[(1, "rag")]);
    // The registry names the kind, because the continuation check counts the stacks the crafter carries.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "rag",
            volume_ml: 250,
            weight_g: 100,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let recipe = recipe(10_000, "rag", 2);
    let mut rags = Vec::new();
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
        rags.push(rag);
    }
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    assert_eq!(
        world.get::<Making>(crafter).expect("under way").chosen,
        vec!["rag".to_owned()],
        "the craft names the component it committed to"
    );
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_some(),
        "the work goes on while both are there"
    );
    world.despawn(rags[1]);
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "the lost component ends the activity"
    );
    assert!(
        world.get::<Making>(crafter).is_some(),
        "the craft is stopped, not finished"
    );
}

/// **A craft stops when the tool it needs is put down.** Reference: `can_continue_craft` (`crafting.cpp:1600-1620`) re-checks the recipe's continuation requirements every
/// turn - its tools and qualities - so a hammer that leaves the crafter hands ends the work even though no component was consumed.
#[test]
fn a_craft_stops_when_the_tool_it_needs_goes_missing() {
    let mut world = room(true);
    let crafter = spawn_creature(&mut world, "the survivor", (5, 5, 0));
    let names = names_for(&[(1, "rag"), (2, "hammer")]);
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "rag",
                volume_ml: 250,
                weight_g: 100,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "hammer",
                volume_ml: 500,
                weight_g: 400,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let mut recipe = recipe(10_000, "rag", 2);
    recipe.tools = vec![vec![cdda_content::recipes::Tool {
        item: "hammer".to_owned(),
        count: -1,
    }]];
    let mut rags = Vec::new();
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
        rags.push(rag);
    }
    let hammer = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(2), 1);
    world.entity_mut(hammer).remove::<cdda_sim::Position>();
    world
        .entity_mut(hammer)
        .insert(cdda_sim::creature::Carried(crafter));
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_some(),
        "the work goes on while the hammer is there"
    );
    world.despawn(hammer);
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "the lost tool ends the activity"
    );
}

/// **A craft stops when its tool charges run out, and the count is what is left, not the whole need.** Reference: `can_continue_craft` (`crafting.cpp:1600-1620`) asks the
/// craft own `get_continue_reqs()`, which has already deducted the start share, so a tool that has spent its first twentieth still satisfies a craft that needs the rest.
#[test]
fn a_craft_stops_when_its_tool_charges_run_out() {
    let mut world = room(true);
    let crafter = spawn_creature(&mut world, "the survivor", (5, 5, 0));
    let names = names_for(&[(1, "rag"), (2, "chainsaw")]);
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "rag",
                volume_ml: 250,
                weight_g: 100,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "chainsaw",
                volume_ml: 1_000,
                weight_g: 5_000,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let mut recipe = recipe(10_000, "rag", 2);
    recipe.tools = vec![vec![cdda_content::recipes::Tool {
        item: "chainsaw".to_owned(),
        count: 20,
    }]];
    for _ in 0..2 {
        let rag = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(1), 1);
        world.entity_mut(rag).remove::<cdda_sim::Position>();
        world
            .entity_mut(rag)
            .insert(cdda_sim::creature::Carried(crafter));
    }
    let saw = cdda_sim::drop_item(&mut world, (5, 5), cdda_sim::ItemTypeId(2), 20);
    world.entity_mut(saw).remove::<cdda_sim::Position>();
    world
        .entity_mut(saw)
        .insert(cdda_sim::creature::Carried(crafter));
    cdda_sim::recipes_known::learn(&mut world, crafter, &recipe.id, false, false);
    assert_eq!(
        cdda_sim::crafting::begin_craft_from_carried(&mut world, crafter, &recipe, 1, &names),
        Craft::Started
    );
    assert_eq!(
        world
            .get::<Making>(crafter)
            .expect("under way")
            .charges_left
            .get("chainsaw"),
        Some(&19),
        "the start share of a twenty-charge tool is one, so nineteen are still owed"
    );
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_some(),
        "nineteen charges in hand still satisfy the nineteen the craft owes"
    );
    world
        .get_mut::<cdda_sim::GroundItem>(saw)
        .expect("the saw")
        .charges = 8;
    cdda_sim::creature::spend_a_turn_on(&mut world, crafter);
    assert!(
        world.get::<Doing>(crafter).is_none(),
        "eight charges cannot pay the nineteen the craft still needs"
    );
}
