//! Making something from a recipe.
//!
//! Reference: `player_activity` with `ACT_CRAFT`, whose duration is `recipe::batch_time` and whose finish is
//! `activity_handlers::craft_finish` - consume the components, produce the result. The port has the recipe data and the
//! availability rule (`recipe::components_available`); what it does not have is an inventory to draw components from,
//! so a caller hands in what is on hand and the finish produces nothing yet. Both absences are declared here rather
//! than papered over: a craft that consumed from nowhere would be a rule that cannot be caught being wrong.

use bevy_ecs::prelude::*;
use cdda_content::recipes::Recipe;

use crate::creature::{Basis, Doing};

/// What came of trying to start a craft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Craft {
    /// It has begun, and will take as many turns as the recipe needs.
    Started,
    /// Something on hand is missing: the recipe's components are not all there.
    MissingComponents,
    /// A tool the recipe needs is not on hand, or not with enough charges.
    MissingTools,
    /// An item with a quality the recipe needs is not on hand.
    MissingQualities,
    /// A proficiency the recipe **requires** is not known.
    MissingProficiencies,
    /// The crafter does not know the recipe.
    UnknownRecipe,
    /// The creature is already busy with something else.
    Busy,
    /// The recipe takes no time at all, which no recipe in the data does - a sign the time was never read.
    NoTimeToMakeIt,
    /// The crafter's own state forbids the craft: too dark to see the work, or a mood too low to attempt it.
    ///
    /// Reference: `crafting_allowed` (`crafting.cpp:130-151`), reached from `making_would_work` (`:444-448`): a zero mood or light multiplier is a **refusal**, not a
    /// craft that takes forever.
    CannotCraft,
}

/// Takes the components a recipe asks for out of a crafter's hands, and puts the result in them.
///
/// Reference: `activity_handlers::craft_finish` -> `Character::complete_craft` -> `recipe::create_results`, which
/// consumes one alternative of each component group and makes `batch` of the result. The port removes the entities it
/// consumes - a stack with more charges than the recipe needs loses them, a stack with exactly as many is despawned -
/// and spawns the result in the crafter's hands, because a carried thing is an entity with a `Carried` link and no
/// square.
///
/// Answers the item id that was made, or [`None`] when nothing could be made - in which case nothing is consumed
/// either, because a craft that ate its components and produced nothing is worse than one that refused.
pub fn finish_craft(
    world: &mut World,
    crafter: Entity,
    names: &crate::item_registry::ItemNames,
) -> Option<String> {
    let making = world.get::<Making>(crafter).cloned()?;
    world.entity_mut(crafter).remove::<Making>();
    let on_hand = crate::inventory::carried_by_id(world, crafter, |kind| names.name_of(kind));
    if !making
        .recipe
        .components_available(making.batch, |item| on_hand.get(item).copied().unwrap_or(0))
    {
        return None;
    }
    // Which entity satisfies which group, decided before anything is removed: consuming while searching would let an
    // earlier group eat what a later one needs.
    for alternatives in &making.recipe.components {
        let mut took_any = false;
        for component in alternatives {
            let mut remaining = component.count.saturating_mul(making.batch.max(1));
            if remaining <= 0 {
                continue;
            }
            let mut stacks: Vec<(Entity, i32)> = Vec::new();
            {
                let mut query =
                    world.query::<(Entity, &crate::creature::Carried, &crate::GroundItem)>();
                for (entity, carried, item) in query.iter(world) {
                    if carried.0 == crafter
                        && names.name_of(item.kind).as_deref() == Some(component.item.as_str())
                    {
                        stacks.push((entity, item.charges.max(1)));
                    }
                }
            }
            let available: i32 = stacks.iter().map(|(_, charges)| charges).sum();
            if available < remaining {
                continue;
            }
            for (entity, charges) in stacks {
                if remaining <= 0 {
                    break;
                }
                let used = charges.min(remaining);
                if used == charges {
                    world.despawn(entity);
                } else if let Some(mut item) = world.get_mut::<crate::GroundItem>(entity) {
                    item.charges -= used;
                }
                remaining -= used;
            }
            took_any = true;
            break;
        }
        if !took_any {
            return None;
        }
    }
    // **The finish owes nothing.** Reference: `craft_consume_tools` (`crafting.cpp:2362-2381`) is paid at the start (a twentieth plus the remainder that is
    // `( charges * batch ) % 20`) and on every fifth-percent step (`activity_actor.cpp:4255-4264`), and the step that **completes** the craft is skipped
    // (`:4250-4253`) - which is exactly what the start's remainder was holding. So by the time the work is done the twentieths have paid the whole, and spending
    // anything here pays it twice: with a hundred charges owed and two hundred on hand, the survivor was left with nothing instead of half a tool.
    // The craft's **practice** and its **proficiencies** are both laid on by the turn hook (`crate::creature::spend_a_turn_on`), which is the reference's own timing
    // (`activity_actor.cpp:4232-4245`): a craft that finishes without running its turns - a test that jumps straight to the end - teaches nothing, on purpose.
    // Reference: `create_result` (`recipe.cpp:768-771`) - a `contained` recipe makes **the container**, with the result inside it, so a canned good's product is the can
    // rather than what went into it. The contents are a link (`crate::containment`), which is why the result is spawned and then put inside.
    let result = making.recipe.result.clone();
    let Some(kind) = names.id_of(&result) else {
        // The result is not an item this world knows: the components have already been decided, so the honest answer
        // is to say what could not be made rather than pretend a thing appeared.
        return None;
    };
    // Reference: `recipe::create_results` (`recipe.cpp:790-825`): one batch makes `made_per_batch` things, which the reference's own dump reports as the product of
    // `result_mult` and `charges`. The port holds a count as a stack's charges, so the batch multiplies it.
    let charges = making
        .batch
        .max(1)
        .saturating_mul(making.recipe.made_per_batch.max(1));
    if let Some(container) = making
        .recipe
        .container
        .as_deref()
        .and_then(|id| names.id_of(id))
    {
        fill_container(world, crafter, container, kind, charges);
        return Some(result);
    }
    give_to_crafter(world, crafter, kind, charges, names);
    // Reference: `recipe::create_byproducts` (`recipe.cpp:872-900`) - the other things the craft leaves behind, `count * batch` of each. They land wherever the
    // result would have landed, which is the reference's own treatment of them.
    // Reference: `create_byproducts` (`recipe.cpp:872-900`) also draws from `byproduct_group`, an **inline item group** whose counts are ranges - so each entry is
    // rolled once per batch rather than multiplied. The roll leads the give, because a draw of zero makes nothing.
    for (byproduct, low, high) in &making.recipe.byproduct_group {
        let Some(kind) = names.id_of(byproduct) else {
            continue;
        };
        for _ in 0..making.batch.max(1) {
            let Some(made) = crate::crafting::draw_between(world, *low, *high) else {
                continue;
            };
            if made > 0 {
                give_to_crafter(world, crafter, kind, made, names);
            }
        }
    }
    for (byproduct, count) in &making.recipe.byproducts {
        let Some(kind) = names.id_of(byproduct) else {
            continue;
        };
        let made = count.saturating_mul(making.batch.max(1));
        if made > 0 {
            give_to_crafter(world, crafter, kind, made, names);
        }
    }
    Some(result)
}

/// Finishes a craft using the store's own knowledge of what items are.
///
/// The same rule as [`finish_craft`], with the two lookups taken from [`crate::item_registry`] instead of from a
/// caller. That is what lets the turn loop, a playtest or the headless binary finish a craft without being handed the
/// item table first.
pub fn finish_craft_in_store(world: &mut World, crafter: Entity) -> Option<String> {
    let names = crate::item_registry::snapshot(world);
    finish_craft(world, crafter, &names)
}

/// Spends what the recipe's charge-hungry tools need for a batch, taking the charges from the stacks that carry them.
///
/// Reference: `Character::consume_tools( map&, tool, batch, ... )` (`crafting.cpp:2458-2482`), which spends `tool.count * batch` charges of the chosen stack. A
/// held tool (`ToolNeed::Held`) is never spent, which is the whole difference between the two encodings.
/// The level a craft's roll is centred on.
///
/// Reference: `get_recipe_weighted_skill_average` (`crafting.cpp:1110-1116`): a recipe that names **no** skill counts as `MAX_SKILL`, not as zero - which is why a
/// recipe anybody can make is never at risk, and why reading an absent skill as level zero made every simple craft fail its check every turn.
#[must_use]
pub fn skill_for(world: &World, crafter: Entity, recipe: &Recipe) -> i32 {
    if recipe.skill.is_empty() {
        crate::skills::MAX_SKILL
    } else {
        crate::skills_of::level_of(world, crafter, &recipe.skill)
    }
}

/// Which part of a craft's tool charges a spend covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeShare {
    /// The twentieth taken when the craft starts, plus the remainder that would otherwise be lost.
    Start,
    /// One twentieth for each fifth-percent step the turn crossed.
    Steps(i32),
}

/// Spends the charges for the fifth-percent steps a turn crossed.
pub fn spend_craft_charges(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
    names: &crate::item_registry::ItemNames,
    steps: i32,
) {
    spend_tool_charges(
        world,
        crafter,
        recipe,
        batch,
        names,
        ChargeShare::Steps(steps),
    );
    // **The continuation requirement comes down as the steps spend** (`crafting.cpp:1600-1620`: `get_continue_reqs()` deducts what is gone), or the next turn would ask for
    // charges this one has already taken.
    let needs = charge_needs(recipe, batch);
    if let Some(mut making) = world.get_mut::<Making>(crafter) {
        for (item, left) in &mut making.charges_left {
            if let Some(whole) = needs.get(item) {
                *left = (*left - whole.saturating_mul(steps.max(0)) / 20).max(0);
            }
        }
    }
}

/// Spends a share of the tool charges a craft needs.
///
/// Reference: `craft_consume_tools` (`crafting.cpp:2362-2381`): `calc_charges` is `charges * batch * multiplier / 20`, and when the craft **starts** the remainder
/// `( charges * batch ) % 20` is added so nothing is lost. The start's share is one twentieth, every fifth-percent step is one twentieth, and the step that
/// **completes** the craft is skipped (`activity_actor.cpp:4250-4253`) - so a finished craft has spent exactly `charges * batch`, which the round before this one
/// spent in one go at the end.
fn spend_tool_charges(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
    names: &crate::item_registry::ItemNames,
    share: ChargeShare,
) {
    let batch = batch.max(1);
    for alternatives in recipe.tool_needs() {
        // One alternative per group satisfies it, and the first that can pay does: that is the selection the reference caches on the craft.
        for (item, need) in alternatives {
            let cdda_content::recipes::ToolNeed::Charges(count) = need else {
                continue;
            };
            let whole = count.saturating_mul(batch);
            let mut remaining = match share {
                ChargeShare::Start => whole / 20 + whole % 20,
                ChargeShare::Steps(steps) => whole.saturating_mul(steps.max(0)) / 20,
            };
            if remaining <= 0 {
                continue;
            }
            let mut stacks: Vec<(Entity, i32)> = Vec::new();
            {
                let mut query =
                    world.query::<(Entity, &crate::creature::Carried, &crate::GroundItem)>();
                for (entity, carried, stack) in query.iter(world) {
                    if carried.0 == crafter
                        && names.name_of(stack.kind).as_deref() == Some(item.as_str())
                    {
                        stacks.push((entity, stack.charges.max(1)));
                    }
                }
            }
            let available: i32 = stacks.iter().map(|(_, charges)| charges).sum();
            if available < remaining {
                continue;
            }
            for (entity, charges) in stacks {
                if remaining <= 0 {
                    break;
                }
                let used = charges.min(remaining);
                if used == charges {
                    world.despawn(entity);
                } else if let Some(mut stack) = world.get_mut::<crate::GroundItem>(entity) {
                    stack.charges -= used;
                }
                remaining -= used;
            }
            break;
        }
    }
}

/// Practises what a recipe teaches, for the whole craft at once.
///
/// Reference: `craft_proficiency_gain` (`crafting.cpp:1036-1090`), which the craft activity calls on **every fifth-percent step** (`activity_actor.cpp:4245`). The port
/// divides the span the caller hands over - the fifth-percent slice the reference gives it (`base_total_moves / 2000` seconds per step).
pub fn teach_proficiencies(world: &mut World, crafter: Entity, recipe: &Recipe, seconds: i64) {
    let taught: Vec<crate::proficiencies::Taught<'_>> = recipe
        .proficiencies
        .iter()
        .filter_map(|subject| {
            let time_to_learn = crate::proficiencies::time_to_learn(world, &subject.id)?;
            Some(crate::proficiencies::Taught {
                id: &subject.id,
                time_multiplier: subject.time_multiplier,
                learning_time_mult: subject.learning_time_mult,
                time_to_learn,
            })
        })
        .collect();
    if taught.is_empty() {
        return;
    }
    // The data's own guard, asked **before** the rule borrows the world: a craft cannot teach an expert trade to someone who has not learned the basic one.
    let learnable: Vec<String> = taught
        .iter()
        .filter(|subject| crate::proficiencies::can_learn(world, crafter, subject.id))
        .map(|subject| subject.id.to_owned())
        .collect();
    let _ = crate::proficiencies::gain_from_craft(world, crafter, &taught, seconds, &|id| {
        learnable.iter().any(|learnable| learnable == id)
    });
}

/// Makes `charges` of a thing inside a new container, which is what a `contained` recipe produces.
///
/// Reference: `create_result` (`recipe.cpp:768-771`): `newit.in_container( container, amount, sealed )` - the container is one item holding the result, and the
/// recipe's product is the container. The contents are a **link** (`crate::containment`), so each of them is its own entity pointing at the container.
fn fill_container(
    world: &mut World,
    crafter: Entity,
    container: crate::ItemTypeId,
    kind: crate::ItemTypeId,
    charges: i32,
) {
    let names = crate::item_registry::snapshot(world);
    // The container is given first, because the contents need something to point at.
    let jar = give_to_crafter(world, crafter, container, 1, &names);
    // **A container that cannot hold the result gets none of it.** Reference: `item::put_in` refuses through `item_pocket::can_contain` (`item_pocket.cpp:1435-1610`), and a recipe
    // whose result is a liquid or a gas needs a pocket that is watertight or airtight respectively (`:1398-1406`) - a jar that leaks is still made, and the water lands beside it
    // rather than in it. Asking here is the same question the pocket asks, of the liquid's phase and the container's own data.
    let holds_it = {
        let phase = crate::item_registry::phase_of(world, kind);
        let pockets = crate::item_registry::pocket_specs_of(world, container);
        // **One fit rule, asked with the item's own numbers** - the same `check` the store's insertion runs, so a jar that refuses a bottle on the way in cannot accept it
        // on the way out of a craft. The old path asked a second, narrower rule (`pockets::fits`) and the two could disagree about lengths.
        // The length is not in the registry yet, so it stays **unmeasured** - which is what `ItemFacts::length_mm == 0` means, and the reason the length rule is skipped
        // here rather than guessed at.
        let facts = crate::ItemFacts {
            volume_ml: i64::from(crate::item_registry::volume_of(world, kind)),
            weight_grams: crate::item_registry::weight_of(world, kind),
            phase,
            ..crate::ItemFacts::solid(0)
        };
        pockets.is_empty()
            || pockets.iter().any(|spec| {
                // **The length limits are zeroed because the registry has no lengths yet**: asking them against a zero would refuse every craft into a pocket with a minimum,
                // which is the same "unknown is not zero" distinction the store's own adapter keeps.
                let data = crate::PocketData {
                    max_item_length_mm: 0,
                    min_item_length_mm: 0,
                    ..crate::PocketData::from_spec(spec)
                };
                let left = data.capacity_ml;
                crate::check(&data, &facts, left).is_ok()
            })
    };
    for _ in 0..charges.max(1) {
        let made = world
            .spawn((
                crate::creature::Carried(crafter),
                crate::GroundItem {
                    kind,
                    charges: 1,
                    age: 0,
                    burnt: 0,
                    damage: 0,
                    burn: None,
                },
            ))
            .id();
        if holds_it {
            crate::containment::put_inside(world, made, jar);
        }
    }
}

/// Draws a whole number between two ends, both included, from the world's dice.
/// Draws a whole number between two bounds, or answers [`None`] in a world with no dice.
///
/// Reference: the `rng( low, high )` every ranged roll in the data is drawn with. A world with no dice is a test that has not installed them, and the honest answer there is "no
/// draw" rather than a zero that would look like one.
pub fn draw_between(world: &mut World, low: i32, high: i32) -> Option<i32> {
    if low == high {
        return Some(low);
    }
    let (low, high) = (low.min(high), low.max(high));
    let mut held = crate::singletons::take_rolls(world);
    let drawn = held.as_mut().map(|rolls| rolls.rng(low, high));
    if let Some(dice) = held.take() {
        crate::singletons::put_rolls(world, dice);
    }
    drawn
}

/// Puts something the crafter just made where a found thing would go: a pocket if it fits, the floor if not.
///
/// Reference: `Character::i_add` -> `add_item` for the pocket, and `i_add_or_drop` for the fallback that puts what fits nowhere on the ground where the crafter
/// stands. The port has no wield slot, so a thing that fits no pocket is dropped rather than held; that difference is the reference's own fallback, not a shortcut.
fn give_to_crafter(
    world: &mut World,
    crafter: Entity,
    kind: crate::ItemTypeId,
    charges: i32,
    names: &crate::item_registry::ItemNames,
) -> Entity {
    let size = names.volume_of(kind).saturating_mul(charges);
    let weight = names.weight_of(kind) * i64::from(charges);
    if let Some((worn, index)) = crate::creature::can_stash(world, crafter, names, size, weight) {
        let made = world
            .spawn((
                crate::creature::Carried(crafter),
                crate::GroundItem {
                    kind,
                    charges,
                    age: 0,
                    burnt: 0,
                    damage: 0,
                    burn: None,
                },
            ))
            .insert(crate::creature::InPocket { worn, index })
            .id();
        return made;
    }
    // A creature with no square at all is not standing anywhere, so the thing stays in hand rather than vanishing.
    if let Some(placed) = world.get::<crate::Position>(crafter).copied() {
        return crate::drop_item(world, (placed.x, placed.y), kind, charges);
    }
    world
        .spawn((
            crate::creature::Carried(crafter),
            crate::GroundItem {
                kind,
                charges,
                age: 0,
                burnt: 0,
                damage: 0,
                burn: None,
            },
        ))
        .id()
}

/// **Whether a craft from the crafter's own hands would start**, without starting it.
///
/// The same four questions [`begin_craft`] asks - components, tools, charges and qualities - over what the creature really carries, which is what
/// [`begin_craft_from_carried`] builds. Split out because a worker choosing where to work must ask the question **without** the side effect of answering it: the reference's
/// `ACT_MULTIPLE_CRAFT` asks `can_make_with_inventory` over the same inventory the start would spend (`activity_item_handling.cpp:1401-1410`).
#[must_use]
pub fn would_start_from_carried(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
) -> bool {
    let names = crate::item_registry::snapshot(world);
    would_start_from_carried_named(world, crafter, recipe, batch, &names)
}

/// The same question with the name table already in hand, which is what a caller walking many squares wants.
#[must_use]
pub fn would_start_from_carried_named(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
    names: &crate::item_registry::ItemNames,
) -> bool {
    let on_hand = crate::inventory::carried_by_id(world, crafter, |kind| names.name_of(kind));
    let kinds = crate::inventory::carried_kinds(world, crafter);
    let levels: Vec<std::collections::BTreeMap<String, i32>> = kinds
        .iter()
        .map(|kind| crate::item_registry::qualities_of(world, *kind))
        .collect();
    let qualities = |quality: &str, level: i32| -> i32 {
        let held = levels
            .iter()
            .filter(|held| held.get(quality).is_some_and(|own| *own >= level));
        held.count().try_into().unwrap_or(0)
    };
    let learns = crate::recipes_known::knows(world, crafter, &recipe.id);
    let known = move |_asked: &str| learns;
    let supplies = Supplies {
        components: &|item| on_hand.get(item).copied().unwrap_or(0),
        held: &|item| i32::from(on_hand.contains_key(item)),
        charges: &|item| on_hand.get(item).copied().unwrap_or(0),
        qualities: &qualities,
        known: &known,
    };
    let batch = batch.max(1);
    recipe.components_available(batch, supplies.components)
        && recipe.tools_available(batch, supplies.held, supplies.charges)
        && recipe.qualities_available(batch, supplies.qualities)
        && (supplies.known)(&recipe.id)
}

/// Whether the in-progress craft is still where the crafter can work it.
///
/// Reference: `craft_activity_actor::check_if_craft_okay` (`activity_actor.cpp:4124-4146`): the work item must exist, be a craft, and be within one square of the
/// crafter - `square_dist( craft_item.pos_abs(), crafter.pos_abs() ) > 1` stops the activity. The reference's third clause, the continuation requirements, is not
/// ported: the port's components are inside the work item and the tools are spent as the work goes, so there is no separate "can still continue" store to ask.
#[must_use]
pub fn work_item_in_reach(world: &World, crafter: Entity, item: Entity) -> bool {
    if world.get::<crate::CraftInProgress>(item).is_none() {
        return false;
    }
    if world
        .get::<crate::creature::Carried>(item)
        .is_some_and(|carried| carried.0 == crafter)
    {
        return true;
    }
    let (Some(at), Some(me)) = (
        world.get::<crate::Position>(item),
        world.get::<crate::Position>(crafter),
    ) else {
        return false;
    };
    (at.x - me.x).abs().max((at.y - me.y).abs()) <= 1
}

/// Starts a craft using what is actually in the crafter's hands.
///
/// The join the port was missing: [`crate::inventory::carried_by_id`] counts the carried items by their data ids, and
/// this hands that count to [`begin_craft`]'s availability rule - so a recipe is satisfied by things the creature is
/// really holding, not by a number a test made up.
pub fn begin_craft_from_carried(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
    names: &crate::item_registry::ItemNames,
) -> Craft {
    let on_hand = crate::inventory::carried_by_id(world, crafter, |kind| names.name_of(kind));
    // The same carried stacks answer the tool questions: a held tool is a stack that is there, and its charges are the stack's own. The quality question needs
    // the **kinds** rather than the counts, because a quality belongs to the item type.
    let kinds = crate::inventory::carried_kinds(world, crafter);
    // The qualities are read **before** the craft starts, because asking the store while the world is borrowed for the start is a second borrow of it.
    let levels: Vec<std::collections::BTreeMap<String, i32>> = kinds
        .iter()
        .map(|kind| crate::item_registry::qualities_of(world, *kind))
        .collect();
    let qualities = |quality: &str, level: i32| -> i32 {
        let held = levels
            .iter()
            .filter(|held| held.get(quality).is_some_and(|own| *own >= level));
        held.count().try_into().unwrap_or(0)
    };
    // Knowledge is answered **before** the craft starts, for the same reason the qualities are: the start borrows the world mutably.
    let learns = crate::recipes_known::knows(world, crafter, &recipe.id);
    let known = move |_asked: &str| learns;
    let supplies = Supplies {
        components: &|item| on_hand.get(item).copied().unwrap_or(0),
        held: &|item| i32::from(on_hand.contains_key(item)),
        charges: &|item| on_hand.get(item).copied().unwrap_or(0),
        qualities: &qualities,
        known: &known,
    };
    let started = begin_craft(world, crafter, recipe, batch, &supplies);
    if started == Craft::Started {
        // Reference: `craft_command.cpp:491` spends the start's share **before** any work is done - a twentieth plus the remainder that would otherwise be lost.
        spend_tool_charges(world, crafter, recipe, batch, names, ChargeShare::Start);
        // The craft now names the component it committed to, from the stacks the crafter carries (`crafting.cpp:1600-1620`), and the tool charges it still needs after the
        // start share.
        commit_components(world, crafter, recipe);
        let charges_left = charges_after_start(recipe, batch);
        if let Some(mut making) = world.get_mut::<Making>(crafter) {
            making.charges_left = charges_left;
        }
    }
    started
}

/// A craft in progress.
///
/// Reference: the `ACT_CRAFT` activity carries the recipe it is making and how many of it. The port keeps that on the
/// creature instead of inside the activity, because the activity component is the same one a pickup uses and the two
/// have nothing else in common.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Making {
    /// What is being made.
    pub recipe: Recipe,
    /// How many at once.
    pub batch: i32,
    /// When the work will next be checked for failure, in ten-millionths of the craft.
    ///
    /// Reference: `item::set_next_failure_point` (`crafting.cpp:1328-1344`), which the craft sets when it starts and again after every failure. `i64::MAX` means
    /// "never", which is what a craft whose roll leaves nothing to check gets.
    pub next_failure_point: i64,
    /// The component the crafter committed to, **one id per group**, which the continuation rule re-checks every turn.
    ///
    /// Reference: `activity_actor::can_continue_craft` (`crafting.cpp:1600-1620`) is handed the craft's own `comp` list - the components chosen when it started - and refuses
    /// when one is no longer on hand. The port has no separate craft inventory, so the committed ids are recorded here and counted in the carrier's stacks.
    pub chosen: Vec<String>,
    /// The tool charges the craft **still needs**, by tool id, after the shares already spent.
    ///
    /// Reference: `craft_activity_actor::get_continue_reqs()` (`crafting.cpp:1600-1620`), which deducts what the craft has already consumed so the continuation check does not
    /// ask for the same charges twice. Empty means the craft never recorded its charges - a start from a caller's answers rather than from the store - and the continuation
    /// check then asks its tools by presence alone.
    pub charges_left: std::collections::BTreeMap<String, i32>,
}

/// What the crafter has, answered one question at a time.
///
/// The four questions are the four a recipe asks: how many of a component, how many copies of a tool, how many of its charges, and how many items with a quality at
/// a level. They are closures rather than a lookup because the port's inventory is the carrier's own stacks, and a caller - eventually the inventory, today a test or a
/// playtest - is the only thing that knows what is in them.
pub struct Supplies<'a> {
    /// How many of an item id the crafter has.
    pub components: &'a dyn Fn(&str) -> i32,
    /// How many copies of a tool the crafter has.
    pub held: &'a dyn Fn(&str) -> i32,
    /// How many charges of a tool the crafter has.
    pub charges: &'a dyn Fn(&str) -> i32,
    /// How many carried items have a quality at **at least** this level.
    pub qualities: &'a dyn Fn(&str, i32) -> i32,
    /// Whether the crafter knows the recipe, asked by the recipe's id.
    pub known: &'a dyn Fn(&str) -> bool,
}

/// Records which component the craft committed to, one id per group, from the stacks the crafter is carrying.
///
/// Reference: `crafting.cpp:1600-1620`, where the craft activity holds the components it picked from the crafting inventory and `can_continue_craft` re-checks them every turn. The
/// choice is made from the **store** rather than from a caller answers, because the check on the next turn can only ask the store.
pub fn commit_components(world: &mut World, crafter: Entity, recipe: &Recipe) {
    let names = crate::item_registry::snapshot(world);
    let carried = crate::inventory::carried_by_id(world, crafter, |kind| names.name_of(kind));
    let chosen: Vec<String> = recipe
        .components
        .iter()
        .filter_map(|group| {
            group
                .iter()
                .find(|component| carried.get(&component.item).is_some_and(|count| *count > 0))
                .map(|component| component.item.clone())
        })
        .collect();
    if let Some(mut making) = world.get_mut::<Making>(crafter) {
        making.chosen = chosen;
    }
}
/// The tool charges a craft needs in total, by tool id: `charges * batch` for the first charge tool in each group.
///
/// Reference: `craft_consume_tools` (`crafting.cpp:2362-2381`), whose `charges * batch` is the whole a craft must spend across its start and its fifth-percent steps.
#[must_use]
pub fn charge_needs(recipe: &Recipe, batch: i32) -> std::collections::BTreeMap<String, i32> {
    let batch = batch.max(1);
    let mut needs = std::collections::BTreeMap::new();
    for alternatives in recipe.tool_needs() {
        for (item, need) in alternatives {
            if let cdda_content::recipes::ToolNeed::Charges(count) = need {
                needs
                    .entry(item)
                    .or_insert_with(|| count.saturating_mul(batch));
            }
        }
    }
    needs
}

/// The charges a craft still needs once its start share is spent.
///
/// Reference: `craft_activity_actor::get_continue_reqs()` (`crafting.cpp:1600-1620`) with `craft_command.cpp:491` spending `charges / 20 + charges % 20` at the start.
#[must_use]
pub fn charges_after_start(recipe: &Recipe, batch: i32) -> std::collections::BTreeMap<String, i32> {
    charge_needs(recipe, batch)
        .into_iter()
        .map(|(item, whole)| {
            let spent = whole / 20 + whole % 20;
            (item, whole - spent)
        })
        .collect()
}
/// Whether the recipe's tools and qualities are still on hand, asked the way the start asks them.
///
/// Reference: `activity_actor::can_continue_craft` (`crafting.cpp:1600-1620`) re-checks the craft's **continuation requirements** - `get_continue_reqs()`, the recipe's
/// tools and qualities rather than the components it consumes - every turn, so a hammer put down mid-craft ends the work just as a lost component does.
#[must_use]
pub fn tools_and_qualities_still_on_hand(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
    charges_left: &std::collections::BTreeMap<String, i32>,
) -> bool {
    let names = crate::item_registry::snapshot(world);
    let carried = crate::inventory::carried_by_id(world, crafter, |kind| names.name_of(kind));
    let held = |item: &str| i32::from(carried.contains_key(item));
    // **The charges left, not the whole need**: `get_continue_reqs()` deducts what the start and the steps have already spent (`crafting.cpp:1600-1620`), and the craft records
    // that in `Making::charges_left`. A craft with no record asked for through the store (a start from a caller's answers) keeps the presence-only question, because a zero here
    // would stop every charge tool after its first turn.
    let presence_only = charges_left.is_empty();
    // The requirement is the **whole** a craft needs; what is left to pay is the whole minus what the shares have already spent. Adding the spent share back here is what makes
    // `available >= whole` mean `available >= whole - spent`, which is the reference's deduction done on the answer side rather than the requirement side.
    let needs = charge_needs(recipe, batch);
    let charges = |item: &str| {
        if presence_only {
            return i32::MAX;
        }
        let available = carried.get(item).copied().unwrap_or(0);
        let spent =
            needs.get(item).copied().unwrap_or(0) - charges_left.get(item).copied().unwrap_or(0);
        available + spent.max(0)
    };
    if !recipe.tools_available(batch, held, charges) {
        return false;
    }
    let kinds = crate::inventory::carried_kinds(world, crafter);
    let levels: Vec<std::collections::BTreeMap<String, i32>> = kinds
        .iter()
        .map(|kind| crate::item_registry::qualities_of(world, *kind))
        .collect();
    let qualities = |quality: &str, level: i32| -> i32 {
        levels
            .iter()
            .filter(|held| held.get(quality).is_some_and(|own| *own >= level))
            .count()
            .try_into()
            .unwrap_or(0)
    };
    recipe.qualities_available(batch, qualities)
}
/// Whether the components a craft committed to are all still in the crafter hands.
///
/// Reference: `activity_actor::can_continue_craft` (`crafting.cpp:1600-1620`), reached every turn from `check_if_craft_okay` (`activity_actor.cpp:4147`): the craft carries the
/// components it selected when it started and asks whether they are still there - one that is gone ends the craft where it stands, rather than finishing something it cannot make.
#[must_use]
pub fn chosen_still_carried(world: &mut World, crafter: Entity, making: &Making) -> bool {
    if making.chosen.is_empty() {
        return true;
    }
    let names = crate::item_registry::snapshot(world);
    let carried = crate::inventory::carried_by_id(world, crafter, |kind| names.name_of(kind));
    // **The count matters, not just the presence**: the craft needs the component as many times as the group states, times the batch, which is what `has_components`
    // asks of the next batch (`crafting.cpp:1600-1620`). One of two rags left is a craft that cannot finish.
    making.chosen.iter().all(|item| {
        let needed = making
            .recipe
            .components
            .iter()
            .flat_map(|group| group.iter())
            .find(|component| &component.item == item)
            .map_or(1, |component| component.count * making.batch);
        carried.get(item).is_some_and(|count| *count >= needed)
    })
}
/// Whether a crafter knows every proficiency the recipe **requires**.
///
/// Reference: `recipe::character_has_required_proficiencies` (`recipe.cpp:1022-1030`): every proficiency the recipe marks `required` must be known - a helper who knows
/// it counts, which the port declares because it has no party. A proficiency the recipe merely uses (`required: false`) is not a gate: it speeds the craft, it does not
/// allow it.
#[must_use]
pub fn has_required_proficiencies(world: &World, crafter: Entity, recipe: &Recipe) -> bool {
    recipe
        .proficiencies
        .iter()
        .filter(|proficiency| proficiency.required)
        .all(|proficiency| crate::proficiencies::knows(world, crafter, &proficiency.id))
}

/// The moves one batch takes for this crafter **before batching**, with the proficiency malus.
///
/// Reference: `recipe::time_to_craft_moves` (`recipe.cpp:100-106`): the recipe's `time` multiplied by `proficiency_time_maluses` (`recipe.cpp:1069-1076`), which is the
/// product of the per-proficiency maluses for the ones the crafter lacks (`proficiency_time_malus`, `:1052-1067`) - the reference's answer is a whole number of moves and
/// the product truncates.
#[must_use]
pub fn time_to_craft_moves(world: &World, crafter: Entity, recipe: &Recipe) -> i64 {
    let mut malus = 1.0_f64;
    for proficiency in &recipe.proficiencies {
        if proficiency.time_multiplier <= 1.0
            || crate::proficiencies::knows(world, crafter, &proficiency.id)
        {
            continue;
        }
        malus *= crate::proficiencies::time_malus(
            proficiency.time_multiplier,
            crate::proficiencies::progress_of(world, crafter, &proficiency.id),
        );
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let time = recipe.time_moves as f64 * malus;
    #[allow(clippy::cast_possible_truncation)]
    let rounded = time as i64;
    rounded
}

/// Starts making a recipe, if the things it needs are on hand.
///
/// Reference: `Character::making_would_work` for the refusal and `Character::start_craft` for the activity, whose
/// length is `recipe::batch_time( guy, batch, 1.0, 0 )`.
///
/// `on_hand` says how many of an item id the crafter has. It is a closure rather than a lookup because the port has no
/// inventory yet: the caller - eventually the inventory, today a test or a playtest - is the only thing that knows.
pub fn begin_craft(
    world: &mut World,
    crafter: Entity,
    recipe: &Recipe,
    batch: i32,
    supplies: &Supplies<'_>,
) -> Craft {
    // Reference: `Character::can_make` refuses when `!has_recipe( r )` (`crafting.cpp:602-616`), and `has_recipe` is `knows_recipe || group_available`
    // (`character_crafting.cpp:23-27`) - a recipe the crafter never learned is not makeable, whatever is on hand.
    if !(supplies.known)(&recipe.id) {
        return Craft::UnknownRecipe;
    }
    // Reference: `crafting_allowed` (`crafting.cpp:130-151`), which `making_would_work` (`:444-448`) runs **before** the materials: a crafter whose light or mood factor is
    // zero cannot start at all. Without this the zero went into `batch_time_moves`'s guard (`recipe.cpp:113-116`, which turns a zero multiplier into one) and the craft started at
    // full speed - the opposite of what the reference does.
    if lighting_speed_of(world, crafter, recipe) <= 0.0
        || morale_speed_of(world, crafter, recipe) <= 0.0
    {
        return Craft::CannotCraft;
    }
    // Reference: `Character::can_make` refuses when `!r->character_has_required_proficiencies( *this )` (`crafting.cpp:606-611`): a required proficiency stops the craft
    // before it spends anything, rather than surfacing half way through as a slower craft.
    if !has_required_proficiencies(world, crafter, recipe) {
        return Craft::MissingProficiencies;
    }
    if world.get::<Doing>(crafter).is_some() {
        return Craft::Busy;
    }
    if !recipe.components_available(batch, supplies.components) {
        return Craft::MissingComponents;
    }
    // Reference: `character::making_would_work` -> `requirement_data::can_make_with_inventory` (`requirements.cpp:952-990`): **tools are part of the
    // requirement**, a held tool is needed in that many copies and a tool that spends charges needs them per batch. A craft that skipped this started
    // with bare hands and finished a recipe that needed a hammer.
    if !recipe.tools_available(batch, supplies.held, supplies.charges) {
        return Craft::MissingTools;
    }
    // Reference: `quality_requirement::has` (`requirements.cpp:932-940`): an item whose quality is **at least** the required level counts, and there must be that many.
    if !recipe.qualities_available(batch, supplies.qualities) {
        return Craft::MissingQualities;
    }
    let batch = batch.max(1);
    // Reference: `recipe::batch_time` at full speed with no assistants - a recipe that benefits from batching takes less than `time * batch`, and the port
    // multiplied and never asked, which over-charged every one of the data's 1,148 batching recipes.
    // **The pain term**, gated by the recipe's own flag: `pain_multi` is `rec.has_flag( flag_AFFECTED_BY_PAIN ) ? max( 0, 1 - perceived_pain / 100 ) : 1`
    // (`crafting.cpp:303-320`). The port reads the creature's `Pain`; the painkiller subtraction is declared.
    let pain_factor = if recipe.flags.iter().any(|flag| flag == "AFFECTED_BY_PAIN") {
        let pain = world
            .get::<crate::creature::Pain>(crafter)
            .map_or(0, |pain| pain.0);
        f64::from(crate::crafting::pain_speed_multiplier(pain))
    } else {
        1.0
    };
    // **The product of the factors the port reads** - the reference multiplies four (`crafting.cpp:303-320`); moral and limb are declared.
    // Reference: `crafting_speed_multiplier` (`crafting.cpp:344-345`) - `NO_MANIP` replaces the limb score with one, for work that needs no hands.
    let limb = if recipe.flags.iter().any(|flag| flag == "NO_MANIP") {
        1.0f64
    } else {
        f64::from(limb_speed_of(world, crafter))
    };
    // Reference: `crafting_speed_multiplier` (`crafting.cpp:338-339`) - `NO_BENCH` replaces the bench with one.
    // Reference: `best_nearby_lifting_assist` (`character.cpp:3262-3277`) takes the highest LIFT quality on hand; the map and vehicle searches beside it are declared.
    let lift_quality = (0..=10)
        .rev()
        .find(|level| (supplies.qualities)("LIFT", *level) > 0)
        .unwrap_or(0);
    #[allow(clippy::cast_precision_loss)]
    let lifting_mass = lifting_quality_to_mass(lift_quality) as f32;
    let bench = if recipe.flags.iter().any(|flag| flag == "NO_BENCH") {
        1.0f64
    } else {
        f64::from(bench_speed_of(world, crafter, recipe, lifting_mass))
    };
    let multiplier = pain_factor
        * f64::from(lighting_speed_of(world, crafter, recipe))
        * f64::from(morale_speed_of(world, crafter, recipe))
        * limb
        * bench;
    let moves = crate::batch_time_moves(
        time_to_craft_moves(world, crafter, recipe),
        batch,
        recipe.batch_rscale,
        f64::from(recipe.batch_rsize),
        multiplier,
        0,
    );
    let Ok(moves_left) = i32::try_from(moves) else {
        return Craft::NoTimeToMakeIt;
    };
    if moves_left <= 0 {
        return Craft::NoTimeToMakeIt;
    }
    world.entity_mut(crafter).insert(Doing {
        activity: "craft".to_owned(),
        moves_left,
        basis: Basis::Speed,
        // The whole craft's moves, which is what places the reference's fifth-percent steps.
        moves_total: moves_left,
        subject: None,
    });
    // Reference: `item::set_next_failure_point` (`crafting.cpp:1328-1344`) - the first check is placed from the crafter's **own** success roll, so someone who
    // outclasses the recipe is rarely checked at all and someone who does not is checked almost at once.
    let data =
        crate::craft_roll::success_data(recipe.difficulty, skill_for(world, crafter, recipe));
    let first_roll = crate::craft_roll::success_roll(world, data);
    // **No component is committed to yet.** The supplies here are the caller's answers, not the store, so a commitment made from them could not be re-checked on the next turn;
    // `begin_craft_from_carried` commits once the craft has started, from the stacks the crafter actually carries.
    world.entity_mut(crafter).insert(Making {
        recipe: recipe.clone(),
        batch,
        next_failure_point: crate::craft_roll::next_failure_point(0, first_roll),
        chosen: Vec::new(),
        charges_left: std::collections::BTreeMap::new(),
    });
    Craft::Started
}

/// How much a crafter's mood slows their work.
///
/// Reference: `Character::morale_crafting_speed_multiplier` (`crafting.cpp:209-233`):
///
/// ```text
/// if( morale >= 0 ) return 1.0f;                                   // no bonus for being happy yet
/// float morale_mult = max( 1.0f, 2.0f * rec.difficulty / max( 1.0f, get_skill_level( rec.skill_used ) ) );
/// for( const auto &pr : rec.required_skills )
///     morale_mult *= max( 1.0f, 2.0f * pr.second / max( 1.0f, get_skill_level( pr.first ) ) );
/// float morale_effect = 1.0f + ( morale_mult * morale ) / -50.0f;
/// return 1.0f / morale_effect;
/// ```
///
/// **The reference's comment states the ladder** - *"Halve speed at -50 effective morale, quarter at -150"* - and the arithmetic reaches it from two sides: a crafter whose skill **meets** the
/// difficulty has `morale_mult` of one and the same −50 halves their speed, while a crafter whose skill is **below** it has a multiplier above one, so **the same misery costs them more**. That is
/// why being bad at a job while unhappy is worse than either alone, and it is the half a port would lose by only reading the comment.
///
/// `required_skills` is the recipe's other skills as **(difficulty, the crafter's level)** pairs, in the data's order - the products do not care which is which, but the caller does.
#[must_use]
pub fn morale_speed_multiplier(
    morale: i32,
    difficulty: i32,
    skill_level: i32,
    required_skills: &[(i32, i32)],
) -> f32 {
    /// The reference's `-50.0f`: the drop that halves the speed at a multiplier of one.
    const HALVING_MORALE: f32 = -50.0;
    if morale >= 0 {
        return 1.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let as_float = |value: i32| value as f32;
    let mut morale_mult = (2.0 * as_float(difficulty) / as_float(skill_level.max(1))).max(1.0);
    for &(required_difficulty, level) in required_skills {
        morale_mult *= (2.0 * as_float(required_difficulty) / as_float(level.max(1))).max(1.0);
    }
    let morale_effect = 1.0 + (morale_mult * as_float(morale)) / HALVING_MORALE;
    1.0 / morale_effect
}

/// How a recipe tolerates being worked without light.
///
/// The two flags are mutually exclusive in practice, and where a record carried both the reference would take the `BLIND_EASY` branch first - so the port models them as one choice rather than two flags,
/// which also keeps `Checker::No` distinct from "could not be crafted in the dark at all".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blindness {
    /// Neither flag: the recipe cannot be worked in the dark.
    No,
    /// `BLIND_EASY`: possible in the dark, at a skill cost that two levels above the requirement erase.
    Easy,
    /// `BLIND_HARD`: possible in the dark once the crafter is two levels past the requirement, and free six levels past it.
    Hard,
}

/// The facts about a recipe that decide whether it can be worked in the dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DarkRecipe {
    /// The crafter carries `CRAFT_IN_DARKNESS`, so no recipe is a problem in the dark.
    pub craft_in_darkness: bool,
    /// Which of the two blindness flags the recipe carries, if either.
    pub blindness: Blindness,
    /// The recipe trains and gates on a skill at all.
    pub skill_used: bool,
}

impl DarkRecipe {
    /// The flags a recipe carries, as the lighting ladder reads them.
    ///
    /// Reference: `Character::lighting_craft_speed_multiplier` (`crafting.cpp:170-207`) asks `CRAFT_IN_DARKNESS`, `BLIND_EASY` and `BLIND_HARD`; where a
    /// record carries both blindness flags the reference takes the `BLIND_EASY` branch first, so the port models them as one choice in that order.
    #[must_use]
    pub fn of(recipe: &Recipe) -> Self {
        let carries = |name: &str| recipe.flags.iter().any(|flag| flag == name);
        Self {
            craft_in_darkness: carries("CRAFT_IN_DARKNESS"),
            blindness: if carries("BLIND_EASY") {
                Blindness::Easy
            } else if carries("BLIND_HARD") {
                Blindness::Hard
            } else {
                Blindness::No
            },
            skill_used: !recipe.skill.is_empty(),
        }
    }
}

/// What the crafter's hands can do, from the body's manipulator score.
///
/// Reference: `Character::crafting_speed_multiplier`'s `limb_score` term (`crafting.cpp:303-320`), which is `get_limb_score( limb_score_manip )` and is capped at one
/// because a body cannot be better than whole; [`crate::creature::manipulator_score`] is the rule behind it.
#[must_use]
pub fn limb_speed_of(world: &World, crafter: Entity) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let score = crate::creature::manipulator_score(world, crafter) as f32;
    score.clamp(0.0, 1.0)
}

/// The recipe's secondary skills as `(required level, the crafter's level)` pairs, in the data's order.
///
/// Reference: `morale_crafting_speed_multiplier`'s loop over `rec.required_skills` (`crafting.cpp:209-233`) and `exceeds_recipe_requirements`'s
/// `std::map<skill_id, int>` (`skill.cpp:606-613`): the products do not care which is which, but the callers name them.
#[must_use]
pub fn required_skill_levels(world: &World, crafter: Entity, recipe: &Recipe) -> Vec<(i32, i32)> {
    recipe
        .required_skills
        .iter()
        .map(|(skill, required)| (*required, crate::skills_of::level_of(world, crafter, skill)))
        .collect()
}

/// What the crafter's mood does to their work.
///
/// Reference: `Character::morale_crafting_speed_multiplier` (`crafting.cpp:209-233`), one of the four terms of `crafting_speed_multiplier`: a happy crafter gets no bonus, an
/// unhappy one is slowed by `1 + (morale_mult * morale) / -50`, and a crafter below the recipe's difficulty pays **more** for the same misery. The recipe's `required_skills`
/// are not in the dump yet, so only the main skill's ratio enters - declared.
#[must_use]
pub fn morale_speed_of(world: &World, crafter: Entity, recipe: &Recipe) -> f32 {
    let morale = crate::morale::net_bonus_of(world, crafter);
    let skill_level = if recipe.skill.is_empty() {
        0
    } else {
        crate::skills_of::level_of(world, crafter, &recipe.skill)
    };
    let required = required_skill_levels(world, crafter, recipe);
    morale_speed_multiplier(morale, recipe.difficulty, skill_level, &required)
}

/// What the light on the crafter's square does to the craft, from the map's own light answer.
///
/// Reference: `Character::crafting_speed_multiplier`'s lighting term (`crafting.cpp:303-320`), which is `lighting_craft_speed_multiplier( rec )` built from
/// `fine_detail_vision_mod()` and the recipe's flags. **Two inputs are declared:** the port reads the map's ambient light and not the light a character carries
/// (`active_light()`), and it has no blindness state for `is_blind()`, so both are passed as zero/false; the darkness and the flag ladder are the reference's own.
#[must_use]
pub fn lighting_speed_of(world: &World, crafter: Entity, recipe: &Recipe) -> f32 {
    let Some(position) = world.get::<crate::Position>(crafter) else {
        // A creature with no square is a world that was never loaded - a test world, not a rule - and it has no darkness to read.
        return 1.0;
    };
    // **A craft with no map under it answers the neutral factor.** The reference always has a map; a test world that never loaded a level has no darkness to read, and a
    // turn loop that casts an empty light map must not turn every later craft into a refusal. The square's terrain is the map's own witness, and a loaded level always has it.
    if crate::square::terrain_at(world, (position.x, position.y, position.z)).is_none() {
        return 1.0;
    }
    // Read, never created: a read must not give a bare world a light map.
    let ambient = crate::singletons::holder::<crate::TheLight>(world)
        .and_then(|holder| world.get::<crate::Light>(holder))
        .map_or(0.0, |light| light.max_at(position.x, position.y));
    let vision = crate::sight::fine_detail_vision_mod(false, 0.0, ambient);
    let skill_level = if recipe.skill.is_empty() {
        None
    } else {
        Some(crate::skills_of::level_of(world, crafter, &recipe.skill))
    };
    let exceeds = exceeds_recipe_requirements(
        skill_level,
        recipe.difficulty,
        &required_skill_levels(world, crafter, recipe),
    );
    lighting_speed_multiplier(vision, &DarkRecipe::of(recipe), exceeds)
}

/// How much the light slows a craft down - and whether it forbids it.
///
/// Reference: `Character::lighting_craft_speed_multiplier` (`crafting.cpp:170-207`):
///
/// ```text
/// float darkness = fine_detail_vision_mod( p ) - 4.0f;   // negative is bright, +7.0f is pitch black
/// if( darkness <= 0 ) return 1.0f;
/// if( has_flag( CRAFT_IN_DARKNESS ) ) return 1.0f;
/// if( darkness > 0 && !( BLIND_HARD || BLIND_EASY ) ) return 0.0f;
/// if( BLIND_EASY ) return skill ? 1 - ( darkness / ( 7.0 / 0.75 ) ) * max( 0, 2 - exceeds ) / 2 : 1.0f;
/// if( BLIND_HARD && ( !skill || exceeds >= 2 ) )
///                  return skill ? 1 - ( darkness / ( 7.0 / 0.75 ) ) * max( 0, 8 - exceeds ) / 6 : 0.5f;
/// return 0.0f;
/// ```
///
/// **The last `return 0.0f` is a refusal, not a slow craft**: a `BLIND_HARD` recipe whose crafter is below requirement-plus-two gives **zero**, the same answer as never carrying the flag. The flag
/// only helps a crafter skilled enough for it to help, and that is precisely the case a port would get wrong by treating "blind hard" as "possible in the dark".
///
/// `vision_modifier` is [`crate::sight::fine_detail_vision_mod`]'s answer for the square; `exceeds` is how far the crafter's skill is past the recipe's requirement
/// ([`exceeds_recipe_requirements`]). The recipe's four facts travel together because they **are** one recipe's flags - taking them apart into four arguments invited a caller to pass them in the wrong
/// order and say nothing.
#[must_use]
pub fn lighting_speed_multiplier(vision_modifier: f32, recipe: &DarkRecipe, exceeds: i32) -> f32 {
    /// `fine_detail_vision_mod` treats 4 as "bright enough"; above it the reference counts darkness.
    const BRIGHT_ENOUGH: f32 = 4.0;
    /// The reference's own scale: pitch black is `+7`, and the ladders divide by `7 / 0.75`.
    const PITCH_DARK_DIVISOR: f32 = 7.0 / 0.75;
    let DarkRecipe {
        craft_in_darkness,
        blindness,
        skill_used,
    } = *recipe;
    #[allow(clippy::cast_precision_loss)]
    let as_float = |value: i32| value as f32;
    let darkness = vision_modifier - BRIGHT_ENOUGH;
    if darkness <= 0.0 {
        return 1.0;
    }
    if craft_in_darkness {
        return 1.0;
    }
    let shortfall = |allowed: i32| (as_float(allowed) - as_float(exceeds)).max(0.0);
    match blindness {
        Blindness::No => 0.0,
        Blindness::Easy if !skill_used => {
            // No skill is involved, so there is nothing to be bad at.
            1.0
        }
        Blindness::Easy => 1.0 - (darkness / PITCH_DARK_DIVISOR) * shortfall(2) / 2.0,
        Blindness::Hard if !skill_used => {
            // The reference's own comment: "No skill involved, so apply arbitrary penalty."
            0.5
        }
        Blindness::Hard if exceeds < 2 => 0.0,
        Blindness::Hard => 1.0 - (darkness / PITCH_DARK_DIVISOR) * shortfall(8) / 6.0,
    }
}

/// What pain costs a craft, one percent of speed per point.
///
/// Reference: `crafting_speed_multiplier`'s pain term (`crafting.cpp:303-306`):
///
/// ```text
/// const float pain_multi = rec.has_flag( flag_AFFECTED_BY_PAIN ) ? std::max( 0.0f, 1.0f - ( get_perceived_pain() / 100.0f ) ) : 1.0f;
/// ```
///
/// **The clamp is a floor, not a slope that continues:** a hundred pain costs everything and two hundred cannot cost more than everything. A recipe without `AFFECTED_BY_PAIN` ignores the number
/// entirely, which is why the flag is the caller's argument rather than a branch buried here.
#[must_use]
pub fn pain_speed_multiplier(perceived_pain: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let pain = perceived_pain as f32;
    (1.0 - pain / 100.0).max(0.0)
}

/// The whole craft speed: morale, light, limb and pain multiplied together, floored at zero.
///
/// Reference: `Character::crafting_speed_multiplier` (`crafting.cpp:303-320`):
///
/// ```text
/// float crafting_speed = morale_crafting_speed_multiplier( rec ) * lighting_craft_speed_multiplier( rec ) * limb_score * pain_multi;
/// const float result = enchantment_cache->modify_value( CRAFTING_SPEED_MULTIPLIER, crafting_speed );
/// return std::max( result, 0.0f );
/// ```
///
/// **Any zero term stops the work**, and the floor at the end means the enchantment cannot push the answer negative either. Each factor is ported and gated on its own -
/// [`morale_speed_multiplier`], [`lighting_speed_multiplier`], [`pain_speed_multiplier`] - so this function is only the product the reference does, not a second copy of the rules.
#[must_use]
pub fn crafting_speed_multiplier(morale: f32, lighting: f32, limb_score: f32, pain: f32) -> f32 {
    (morale * lighting * limb_score * pain).max(0.0)
}

/// A workbench's help, from full speed at its allowed mass or volume down to a quarter at the limit.
///
/// Reference: `lerped_multiplier` (`crafting.cpp:235-246`):
///
/// ```text
/// if( value <= low ) return 1.0f;     // no effect if less than allowed
/// if( value >= high ) return 0.25f;   // bottom out at 25% speed
/// return 1.0f + ( value - low ) * ( 0.25f - 1.0f ) / ( high - low );
/// ```
///
/// **The two ends behave differently:** at or under the allowed value there is **no bonus** - one is the ceiling - and at the far end it **bottoms out at a quarter rather than reaching zero**, so an
/// oversized workpiece is slow rather than impossible. The reference calls it twice, once on mass against the workbench's allowance and once on volume against a tile.
#[must_use]
pub fn lerped_multiplier(value: f32, low: f32, high: f32) -> f32 {
    /// The reference's floor: a workpiece past the bench's allowance still gets a quarter of the speed.
    const BOTTOM: f32 = 0.25;
    if value <= low {
        return 1.0;
    }
    if value >= high {
        return BOTTOM;
    }
    1.0 + (value - low) * (BOTTOM - 1.0) / (high - low)
}

/// The furniture workbenches the data states, by furniture id.
#[derive(Component, Debug, Clone, Default)]
pub struct Workbenches(
    pub std::collections::BTreeMap<String, cdda_content::workbenches::Workbench>,
);

/// Marks the entity carrying the workbench table.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheWorkbenches;

/// Installs the workbench table from the data.
pub fn set_workbenches(world: &mut World, benches: &[cdda_content::workbenches::Workbench]) {
    let holder = crate::singletons::singleton::<Workbenches, TheWorkbenches>(world);
    world.entity_mut(holder).insert(Workbenches(
        benches
            .iter()
            .map(|bench| (bench.id.clone(), bench.clone()))
            .collect(),
    ));
}

/// The bench a craft leans on: the furniture under the crafter or, failing that, the reference fake hands.
///
/// Reference: `Character::workbench_crafting_speed_multiplier` (`crafting.cpp:255-290`): the furniture at the craft location when there is one, the ground spot when
/// there is not, and `f_fake_bench_hands` for a craft made from the inventory (`crafting.cpp:258-262`) - which is where a craft started from carried supplies sits.
#[must_use]
pub fn bench_of(world: &World, crafter: Entity) -> Option<cdda_content::workbenches::Workbench> {
    /// The reference bench for a craft made from the inventory (`crafting.cpp:259`).
    const FAKE_HANDS: &str = "f_fake_bench_hands";
    let under = world.get::<crate::Position>(crafter).and_then(|position| {
        crate::square::furniture_at(world, (position.x, position.y, position.z))
            .and_then(|code| crate::furniture_types::name_of(world, code))
    });
    let table = crate::singletons::holder::<TheWorkbenches>(world)
        .and_then(|holder| world.get::<Workbenches>(holder))?;
    under
        .and_then(|name| table.0.get(&name).cloned())
        .or_else(|| table.0.get(FAKE_HANDS).cloned())
}

/// What the bench under the crafter does to the craft, from the crafted item mass and volume.
///
/// Reference: `workbench_crafting_speed_multiplier` (`crafting.cpp:248-305`) reached from `crafting_speed_multiplier` (`:338-339`), which gates it on `NO_BENCH`:
/// the bench own multiplier scaled by [`workbench_speed`] on the result mass and volume. The lifting assist the reference checks first is not read - declared on the
/// Crafting row - and a bench the table does not know is no help at all.
#[must_use]
pub fn bench_speed_of(
    world: &World,
    crafter: Entity,
    recipe: &Recipe,
    lifting_mass_grams: f32,
) -> f32 {
    let Some(bench) = bench_of(world, crafter) else {
        return 1.0;
    };
    let kind = crate::singletons::holder::<crate::item_registry::TheItemTypes>(world)
        .and_then(|holder| world.get::<crate::item_registry::ItemTypes>(holder))
        .and_then(|registry| registry.id_of(&recipe.result));
    let Some(kind) = kind else {
        return bench.multiplier;
    };
    let (milligrams, millilitres) = crate::item_registry::bulk_of(world, kind);
    #[allow(clippy::cast_precision_loss)]
    let mass = milligrams as f32 / 1_000.0;
    #[allow(clippy::cast_precision_loss)]
    let (volume, allowed_mass, allowed_volume) = (
        millilitres as f32,
        bench.mass_grams as f32,
        bench.volume_ml as f32,
    );
    workbench_speed(
        bench.multiplier,
        mass,
        volume,
        allowed_mass,
        allowed_volume,
        lifting_mass_grams,
    )
}

/// The mass a LIFT quality lets its holder handle: **half a tonne per level**.
///
/// Reference: `lifting_quality_to_mass` (`item.h:3449-3453`), whose factor is `TOOL_LIFT_FACTOR = 500_kilogram` (`item.h:3448`).
#[must_use]
pub fn lifting_quality_to_mass(quality: i32) -> i64 {
    i64::from(quality.max(0)) * 500_000
}
/// What a workbench does to a craft speed: its own multiplier, scaled down as the workpiece outgrows the bench mass and volume.
///
/// Reference: `Character::workbench_crafting_speed_multiplier` (`crafting.cpp:248-305`): a lifting assist heavier than the craft skips both scalings and the bench own
/// multiplier stands; otherwise it is scaled once on mass, from the allowed mass to a tonne, and once on volume, from the allowed volume to `DEFAULT_TILE_VOLUME`
/// (a thousand litres, `game_constants.h:35`). Each scaling is [`lerped_multiplier`], whose floor is a quarter - an oversized workpiece is slow rather than impossible.
#[must_use]
pub fn workbench_speed(
    multiplier: f32,
    craft_mass_grams: f32,
    craft_volume_ml: f32,
    allowed_mass_grams: f32,
    allowed_volume_ml: f32,
    lifting_mass_grams: f32,
) -> f32 {
    /// `1000_kilogram`, the far end of the mass scaling (`crafting.cpp:297`).
    const ONE_TONNE_GRAMS: f32 = 1_000_000.0;
    /// `DEFAULT_TILE_VOLUME`, the far end of the volume scaling (`game_constants.h:35`): a thousand litres.
    const ONE_TILE_ML: f32 = 1_000_000.0;
    if lifting_mass_grams > craft_mass_grams {
        return multiplier;
    }
    multiplier
        * lerped_multiplier(craft_mass_grams, allowed_mass_grams, ONE_TONNE_GRAMS)
        * lerped_multiplier(craft_volume_ml, allowed_volume_ml, ONE_TILE_ML)
}

/// How many levels past a recipe's requirements a crafter is - the number both darkness ladders read.
///
/// Reference: `SkillLevelMap::exceeds_recipe_requirements` (`skill.cpp:606-613`):
///
/// ```text
/// int over = rec.skill_used ? get_skill_level( rec.skill_used ) - rec.difficulty : 0;
/// for( const auto &elem : compare_skill_requirements( rec.required_skills ) ) over = std::min( over, elem.second );
/// ```
///
/// **The subtlety is in `compare_skill_requirements`, not in the `min`** (`skill.cpp:591-604`): it drops every entry whose difference is **zero** (`if( diff != 0 )`). A required skill met **exactly**
/// therefore contributes **nothing** instead of a zero, so it cannot cap a crafter who is well past the main skill. A port that compared against zero would answer 0 where the reference answers 2 - and
/// both callers in [`lighting_speed_multiplier`] would then refuse a craft the reference allows.
///
/// `main_skill` is `None` when the recipe uses no skill; `required` is `(the crafter's level, the required level)` per extra skill.
#[must_use]
pub fn exceeds_recipe_requirements(
    main_skill: Option<i32>,
    difficulty: i32,
    required: &[(i32, i32)],
) -> i32 {
    let mut over = main_skill.map_or(0, |level| level - difficulty);
    for &(level, needed) in required {
        let difference = level - needed;
        if difference != 0 {
            over = over.min(difference);
        }
    }
    over
}

/// Whether a crafter knows the **theory** of a recipe, regardless of how rusty their hands are.
///
/// Reference: `SkillLevelMap::theoretical_recipe_requirements` (`skill.cpp:615-626`): every skill - the main one **and** each required one - is asked about its **knowledge level**, not its practical
/// level. A recipe with no main skill only asks about the required ones.
#[must_use]
pub fn theoretical_recipe_requirements(
    main_knowledge: Option<i32>,
    difficulty: i32,
    required: &[(i32, i32)],
) -> bool {
    if main_knowledge.is_some_and(|level| level < difficulty) {
        return false;
    }
    required.iter().all(|&(level, needed)| level >= needed)
}

/// Whether a recipe can be attempted at all: the hands know it **or** the head does.
///
/// Reference: `SkillLevelMap::has_recipe_requirements` (`skill.cpp:630-632`):
///
/// ```text
/// return exceeds_recipe_requirements( rec ) >= 0 || theoretical_recipe_requirements( rec );
/// ```
///
/// **The `||` is the whole rule.** A character whose practical skill has fallen below the requirement - rusted, injured, or simply never practised - can still craft it if their **knowledge** is intact.
/// That is what a survivor who read the book but has not practised lately relies on, and a port that asked only the practical question would lock them out of work they legitimately know.
///
/// The two answers are taken as arguments because they are computed from different skill numbers; [`exceeds_recipe_requirements`] and [`theoretical_recipe_requirements`] produce them.
#[must_use]
pub fn has_recipe_requirements(practical_excess: i32, theory_known: bool) -> bool {
    practical_excess >= 0 || theory_known
}

/// A practice recipe's difficulty and teaching cap, which live beside the recipe they describe.
///
/// Reference: `recipe::get_difficulty` and `recipe::get_skill_cap` (`recipe.cpp:61-77`). They are re-exported here because the crafting rules are read from this module, and because a second copy of the
/// clamp and the `1.25` truncation would be a second place to disagree with the reference.
pub use cdda_content::recipes::{practice_difficulty, skill_cap};

/// How much practice an assistant or a watcher earns from someone else's craft.
///
/// Reference: `Character::craft_skill_gain` (`crafting.cpp:993-1033`):
///
/// ```text
/// if( helper->get_skill_level( making.skill_used ) >= making.difficulty )
///     helper->practice( skill, roll_remainder( num_practice_ticks / 2.0 ), skill_cap );
/// else
///     helper->practice( skill, roll_remainder( num_practice_ticks / 10.0 ), skill_cap );
/// ```
///
/// **The factor of five between the two is the whole reward for understanding the work**, and `roll_remainder` (`rng.cpp:222-233`) keeps the fraction as a **chance** rather than rounding it away - which is
/// why the answer is a draw and not a division. The crafter's own share is the full `num_practice_ticks` and is applied without this function.
#[must_use]
pub fn helper_practice_ticks(
    ticks: i32,
    understands: bool,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> i32 {
    let share = if understands {
        f64::from(ticks) / 2.0
    } else {
        f64::from(ticks) / 10.0
    };
    crate::roll_remainder(share, rolls)
}

/// How many practice ticks a stretch of crafting progress is worth.
///
/// Reference: `craft_activity_actor::do_turn` (`activity_actor.cpp:4229-4240`):
///
/// ```text
/// const double total_practice_ticks = rec.time_to_craft_moves( crafter, recipe_time_flag::ignore_proficiencies ) / 100.0;
/// const int ticks_per_practice = 10000000.0 / total_practice_ticks;
/// int num_practice_ticks = craft.item_counter / ticks_per_practice - old_counter / ticks_per_practice;
/// ```
///
/// **Three integer divisions stacked on a double**, and each one is load-bearing:
///
/// * moves are hundredths of a turn, so a recipe's moves over 100 are how many ticks it is worth;
/// * the progress counter runs to ten million, so `ticks_per_practice` is the counter steps between ticks - **truncated to an integer**, which is what makes an hour's craft answer 3,601 rather than
///   3,600;
/// * and the two counter readings are divided **as integers** before subtracting, so the answer is a count of whole ticks and a partial tick is carried to the next turn rather than lost.
///
/// A recipe with no time would divide by zero; the reference never meets one (the loader rejects a recipe without a time), and the port answers zero rather than a panic.
#[must_use]
pub fn practice_ticks(time_moves: i64, old_counter: i64, new_counter: i64) -> i32 {
    /// The progress counter's full scale (`item::item_counter` reaching 10,000,000 at one craft).
    const COUNTER_SCALE: f64 = 10_000_000.0;
    /// Moves in a turn: practice is counted in turns.
    const MOVES_PER_TURN: f64 = 100.0;
    #[allow(clippy::cast_precision_loss)]
    let total_ticks = time_moves as f64 / MOVES_PER_TURN;
    if total_ticks <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let ticks_per_practice = (COUNTER_SCALE / total_ticks) as i64;
    if ticks_per_practice <= 0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let ticks = (new_counter / ticks_per_practice - old_counter / ticks_per_practice) as i32;
    ticks
}

/// What one proficiency learns from a stretch of crafting time.
///
/// Reference: `Character::craft_proficiency_gain` (`crafting.cpp:1057-1078`):
///
/// ```text
/// const time_duration learn_time = time / subjects.size();
/// int helper_bonus = 1;
/// for( other : all_crafters ) if( p != other && other->has_proficiency( subject ) ) helper_bonus = 2;
/// p->practice_proficiency( subject, subject.time_multiplier * learn_time * helper_bonus, subject.max_experience );
/// ```
///
/// **The time is divided before the multiplier, not after**, so four subjects on a hundred seconds each practise from a **twenty-five-second** share. A port that multiplied first and divided last would
/// agree on the even cases and disagree on every uneven one.
///
/// **The helper bonus is a flat doubling, not a count**: the loop only ever assigns 2, so two knowledgeable assistants are worth exactly as much as one. That is the sort of "obviously additive" rule a port
/// would improve on - and improving it is inventing behaviour.
#[must_use]
pub fn proficiency_share(
    seconds: i64,
    subject_count: usize,
    time_multiplier: f32,
    helper_knows_it: bool,
) -> i64 {
    if subject_count == 0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let share = seconds / subject_count as i64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let scaled = (share as f32 * time_multiplier * if helper_knows_it { 2.0 } else { 1.0 }) as i64;
    scaled
}
