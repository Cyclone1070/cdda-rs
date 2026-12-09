//! A bite going into a stomach, which is the one step between the food rules and the digest stage.
//!
//! Reference: `Character::consume_effects` (`consumption.cpp:1689-1714`) computes the summary and hands it to `stomach.ingest`, which adds it unchanged. The summary
//! itself is [`crate::food_summary`]'s rule, proven against all 1,686 comestibles in the corpus; **this module is the wire**, because a rule the game cannot reach is not
//! ported (`docs/13-test-inventory.md`).
//!
//! The reference also runs the item's own effects (a drug's `poison`, a mutagen's mutation) at this point. The port refuses a bite whose summary it cannot build and
//! leaves the item where it is; the effects a bite can carry are named in `docs/parity.md` as waiting for the effect table's item side.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use cdda_content::vitamins::Vitamin;

use crate::body::Needs;
use crate::food_summary::{Diet, FoodSummary, ItemFacts, food_summary};
use crate::{EatError, ItemTypeId, consume_items, count_on_square};

/// Why a bite did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiteError {
    /// The creature has no body to put it in.
    NoBody,
    /// What is being eaten is not food or drink at all.
    NotFood,
}

/// Eats one bite: builds the summary the reference builds and puts it in the stomach.
///
/// Reference: `Character::consume_effects` (`consumption.cpp:1689-1714`) - the summary is **computed from the item's own facts**, and the item is taken by the caller
/// before this runs, so an item that cannot be eaten is still there afterwards.
///
/// # Errors
///
/// Returns [`BiteError`] when the creature has no body or the item is not food. Nothing is changed when it fails.
pub fn eat_a_bite(
    world: &mut World,
    creature: Entity,
    facts: &ItemFacts<'_>,
    flags: &std::collections::BTreeSet<String>,
    relative_rot: f32,
    diet: Diet,
    registry: &std::collections::BTreeMap<String, cdda_content::vitamins::Vitamin>,
) -> Result<FoodSummary, BiteError> {
    let summary = food_summary(facts, flags, relative_rot, diet, registry);
    if summary.water_ml == 0
        && summary.solids_ml == 0
        && summary.calories == 0
        && summary.vitamins.is_empty()
    {
        return Err(BiteError::NotFood);
    }
    let Some(mut body) = world.get::<Needs>(creature).cloned() else {
        return Err(BiteError::NoBody);
    };
    body.stomach.ingest(&summary);
    world.entity_mut(creature).insert(body);
    Ok(summary)
}
/// One serving of something on a square, about to be eaten.
///
/// Reference: the arguments `Character::consume( item_location )` has in hand when it reaches `eat` (`consumption.cpp:1075-1140`):
/// the item's numbers, its flags, how rotten it is, the eater's diet, and how many charges one serving spends.
pub struct Serving<'a> {
    /// Where it lies.
    pub square: (i32, i32),
    /// What it is.
    pub kind: ItemTypeId,
    /// The numbers the summary needs.
    pub facts: ItemFacts<'a>,
    /// The type's flags, which the summary reads.
    pub flags: &'a BTreeSet<String>,
    /// How rotten it is, relative to its shelf life.
    pub relative_rot: f32,
    /// The eater's diet.
    pub diet: Diet,
    /// How many charges one serving spends.
    pub charges_to_use: i32,
}

/// Eats one serving off a square and puts it in the eater's stomach.
///
/// Reference: `Character::consume( item_location )` (`consumption.cpp:1951-1974`) reaches `eat` (`:1075-1140`), which runs
/// `consume_effects` -> `stomach.ingest` (`:1689-1714`) and only then spends a charge (`:1134-1136`); the location removes the
/// item when the last charge goes. The port's `eat` spends the charges and [`eat_a_bite`] ingests a summary - this is the wire
/// between them, and the order is the reference's: **nothing is spent unless the bite can be built and swallowed**.
///
/// # Errors
///
/// [`EatError::NotFood`] when the summary is empty, [`EatError::NotThere`] when the square has none of it,
/// [`EatError::NotEnoughCharges`] when it has less than a serving, and [`EatError::NoBody`] when the eater has no body.
pub fn eat_a_serving(
    world: &mut World,
    creature: Entity,
    serving: &Serving<'_>,
    registry: &BTreeMap<String, Vitamin>,
) -> Result<FoodSummary, EatError> {
    let summary = food_summary(
        &serving.facts,
        serving.flags,
        serving.relative_rot,
        serving.diet,
        registry,
    );
    if summary.water_ml == 0
        && summary.solids_ml == 0
        && summary.calories == 0
        && summary.vitamins.is_empty()
    {
        return Err(EatError::NotFood);
    }
    let charges = serving.charges_to_use.max(1);
    // **The serving may be inside a container on the square.** The reference's consume takes an `item_location`, and the list the player picks
    // from includes a container's contents (`consumption.cpp:1951`); the port's serving names a square and a kind, so the item is resolved here:
    // the square's own items first, then what the items on it hold.
    let held = if count_on_square(world, serving.square, serving.kind) > 0 {
        None
    } else {
        held_serving(world, serving.square, serving.kind)
    };
    let available = held.map_or_else(
        || count_on_square(world, serving.square, serving.kind),
        |(_, charges)| charges,
    );
    if available == 0 {
        return Err(EatError::NotThere);
    }
    if available < charges {
        return Err(EatError::NotEnoughCharges {
            available,
            needed: charges,
        });
    }
    let Some(mut body) = world.get::<Needs>(creature).cloned() else {
        return Err(EatError::NoBody);
    };
    // Reference: `Character::eat` spills a food that is a container **before** consuming it (`consumption.cpp:1106-1108`), so what it held is on
    // the floor rather than going with it. The food is the **resolved** item: the square's own, or the one found inside a container.
    let eaten = held.map(|(content, _)| content).or_else(|| {
        crate::items_at(world, serving.square)
            .into_iter()
            .find(|entity| {
                world
                    .get::<crate::GroundItem>(*entity)
                    .is_some_and(|item| item.kind == serving.kind)
            })
    });
    if let Some(container) = eaten {
        let z = world.get::<crate::Position>(container).map_or(0, |at| at.z);
        let _ = crate::containment::spill_contents(
            world,
            container,
            (serving.square.0, serving.square.1, z),
        );
    }
    body.stomach.ingest(&summary);
    world.entity_mut(creature).insert(body);
    if let Some((content, _)) = held {
        // Reference: `item_location::remove_item` takes the serving out of its container; a stack that still has charges stays where it is.
        let left = world
            .get::<crate::GroundItem>(content)
            .map_or(0, |item| item.charges)
            - charges;
        if left > 0 {
            if let Some(mut item) = world.get_mut::<crate::GroundItem>(content) {
                item.charges = left;
            }
        } else {
            world.despawn(content);
        }
    } else {
        consume_items(world, serving.square, serving.kind, charges);
    }
    Ok(summary)
}

/// Whether a comestible is eaten or drunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComestibleType {
    /// `comesttype_FOOD`: five millilitres a second.
    Food,
    /// `comesttype_DRINK`: fifteen millilitres a second.
    Drink,
    /// Anything else: the default five millilitres a second, with a one-second floor.
    Other,
}

/// How long one serving takes, in seconds.
///
/// **How long a creature takes over one bite, in moves**, with its `CONSUME_TIME_MOD` mutations on it.
///
/// Reference: `Character::get_consume_time` (`consumption.cpp:1773-1841`). The reference computes the base duration in seconds, applies the **one-second floor**, and only then multiplies by
/// the modifier (`time = std::max( 1_seconds, time ); return time * consume_time_modifier;`). Because a `time_duration` counts moves, the multiplication truncates at **move** granularity -
/// 21 seconds times three quarters is 1575 moves and not 1500 - which is why this answers moves rather than seconds.
///
/// The solid and liquid consume modifiers the reference multiplies in (`character_modifier_solid_consume_mod` and its liquid twin) are not ported, and the drug, chem and heal branches keep
/// their own timings; both are named in parity rather than guessed at here.
#[must_use]
pub fn consume_moves_of(
    world: &World,
    creature: Entity,
    volume_ml: i64,
    type_volume_ml: i64,
    charges: i32,
    kind: ComestibleType,
    eat_verb: bool,
) -> i32 {
    let charges = i64::from(charges.max(1));
    let mut volume = volume_ml / charges;
    if volume == 0 {
        volume = type_volume_ml;
    }
    // The base rate, and whether the modifier is asked at all: the reference asks it on food, drink and chems, and nowhere else.
    let (seconds, scaled) = if eat_verb || kind == ComestibleType::Food {
        (volume / 5, true)
    } else if kind == ComestibleType::Drink {
        (volume / 15, true)
    } else {
        ((volume / 5).max(1), false)
    };
    // `std::max( 1_seconds, time )` before the scale, not after.
    let moves = seconds.max(1) * 100;
    if !scaled {
        return i32::try_from(moves).unwrap_or(i32::MAX);
    }
    let (add, multiply) =
        crate::mutations::enchantment_values_in(world, creature, "CONSUME_TIME_MOD")
            .unwrap_or((0.0, 0.0));
    let modifier = crate::mutations::apply_enchantments(1.0, add, multiply);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a time_duration counts moves as integers, so the reference's multiplication by a float truncates"
    )]
    {
        i32::try_from(moves).map_or(i32::MAX, |moves| (f64::from(moves) * modifier) as i32)
    }
}
/// Reference: `Character::get_consume_time` (`consumption.cpp:1773-1832`): the item's volume is divided by its charges, a
/// zero volume falls back to the type's volume, food is eaten at 5 mL/s and drunk at 15 mL/s, and the result never goes
/// below one second. **This is the unmodified figure**: the creature's own `CONSUME_TIME_MOD` is [`consume_moves_of`],
/// which works in moves because that is the unit the reference multiplies in.
#[must_use]
pub fn consume_seconds(
    volume_ml: i64,
    type_volume_ml: i64,
    charges: i32,
    kind: ComestibleType,
    eat_verb: bool,
) -> i32 {
    let charges = i64::from(charges.max(1));
    let mut volume = volume_ml / charges;
    if volume == 0 {
        volume = type_volume_ml;
    }
    let seconds = if eat_verb || kind == ComestibleType::Food {
        volume / 5
    } else if kind == ComestibleType::Drink {
        volume / 15
    } else {
        (volume / 5).max(1)
    };
    i32::try_from(seconds.max(1)).unwrap_or(i32::MAX)
}

impl ComestibleType {
    /// What the item's comestible slot says, as the rule's kind: the reference's `comesttype_FOOD` and
    /// `comesttype_DRINK`, and everything else (`MED`, `INVALID`, ...) on the default path.
    #[must_use]
    pub fn from_slot(kind: &str) -> Self {
        match kind {
            "FOOD" => Self::Food,
            "DRINK" => Self::Drink,
            _ => Self::Other,
        }
    }
}

/// One bite in progress: the serving the eater is part-way through, kept as a component rather than in the activity.
///
/// Reference: the state `consume_activity_actor` carries while it runs (`activity_actor.cpp:3600-3670`), which is the item's location and the serving it will consume at the finish.
/// The port stores the *facts* rather than the item pointer, because the item is an entity and the facts are what the summary is built from.
#[derive(Component, Debug, Clone)]
pub struct Consuming {
    /// Where the food lies.
    pub square: (i32, i32),
    /// What it is.
    pub kind: ItemTypeId,
    /// Its weight, in grams.
    pub weight_g: i64,
    /// Its volume, in millilitres.
    pub volume_ml: i64,
    /// How many of it make one bite.
    pub count: i64,
    /// Its quench, in five-millilitre units.
    pub quench: i32,
    /// Its stated nutrition, in kilocalories.
    pub stated_kcal: i64,
    /// Its stated vitamins, as RDA percentages.
    pub vitamins: BTreeMap<String, i32>,
    /// Its flags, which the summary reads.
    pub flags: BTreeSet<String>,
    /// How rotten it is, relative to its shelf life.
    pub relative_rot: f32,
    /// The eater's diet.
    pub diet: Diet,
    /// How many charges one serving spends.
    pub charges_to_use: i32,
}

/// Starts eating one serving, spending the consume time before anything is swallowed.
///
/// Reference: `consume_activity_actor::start` (`activity_actor.cpp:3671-3700`): `will_eat` decides whether it can start at all, and the moves are
/// `to_moves<int>( get_consume_time( item ) )` - a hundred moves a second.
///
/// # Errors
///
/// [`EatError::NotThere`] when the item is not on the square or has no charges, [`EatError::NotFood`] when its summary is empty, and
/// [`EatError::NoBody`] when the eater has no body.
pub fn begin_eating(
    world: &mut World,
    eater: Entity,
    item: Entity,
    serving: &Serving<'_>,
    comest: ComestibleType,
    type_volume_ml: i64,
    registry: &BTreeMap<String, Vitamin>,
) -> Result<(), EatError> {
    let Some(stack) = world.get::<crate::GroundItem>(item).cloned() else {
        return Err(EatError::NotThere);
    };
    if stack.kind != serving.kind || stack.charges <= 0 {
        return Err(EatError::NotThere);
    }
    if world.get::<Needs>(eater).is_none() {
        return Err(EatError::NoBody);
    }
    let summary = food_summary(
        &serving.facts,
        serving.flags,
        serving.relative_rot,
        serving.diet,
        registry,
    );
    if summary.water_ml == 0
        && summary.solids_ml == 0
        && summary.calories == 0
        && summary.vitamins.is_empty()
    {
        return Err(EatError::NotFood);
    }
    let eat_verb = serving.flags.contains("USE_EAT_VERB");
    let seconds = consume_seconds(
        serving.facts.volume_ml,
        type_volume_ml,
        stack.charges,
        comest,
        eat_verb,
    );
    let moves = seconds.saturating_mul(100);
    world.entity_mut(eater).insert(crate::creature::Doing {
        activity: "consume".to_owned(),
        moves_left: moves,
        basis: crate::creature::Basis::Time,
        moves_total: moves,
        subject: Some(item),
    });
    world.entity_mut(eater).insert(Consuming {
        square: serving.square,
        kind: serving.kind,
        weight_g: serving.facts.weight_g,
        volume_ml: serving.facts.volume_ml,
        count: serving.facts.count,
        quench: serving.facts.quench,
        stated_kcal: serving.facts.stated_kcal,
        vitamins: serving.facts.stated_vitamins.clone(),
        flags: serving.flags.clone(),
        relative_rot: serving.relative_rot,
        diet: serving.diet,
        charges_to_use: serving.charges_to_use,
    });
    Ok(())
}

/// Finishes a bite: the serving is swallowed and its charge spent. Reference: `consume_activity_actor::finish` (`activity_actor.cpp:3704-3730`).
pub(crate) fn finish_consuming(world: &mut World, eater: Entity, _subject: Option<Entity>) {
    let Some(consuming) = world.get::<Consuming>(eater).cloned() else {
        return;
    };
    world.entity_mut(eater).remove::<Consuming>();
    let facts = ItemFacts {
        weight_g: consuming.weight_g,
        volume_ml: consuming.volume_ml,
        count: consuming.count,
        quench: consuming.quench,
        stated_kcal: consuming.stated_kcal,
        stated_vitamins: &consuming.vitamins,
    };
    let serving = Serving {
        square: consuming.square,
        kind: consuming.kind,
        facts,
        flags: &consuming.flags,
        relative_rot: consuming.relative_rot,
        diet: consuming.diet,
        charges_to_use: consuming.charges_to_use,
    };
    let registry = crate::vitamin_registry::vitamins_of(world);
    let _ = eat_a_serving(world, eater, &serving, &registry);
}

/// Gives up on a bite: nothing was swallowed and nothing was spent. Reference: `consume_activity_actor`'s cancellation, which is the item staying where it is.
pub(crate) fn cancel_consuming(world: &mut World, eater: Entity, _subject: Option<Entity>) {
    world.entity_mut(eater).remove::<Consuming>();
}

/// The first serving of `kind` inside something on the square, with its charges.
///
/// The reference's consume takes an `item_location`, which may point inside a container, and the list the player picks from includes those contents.
/// The port's serving names a kind and a square, so this is the resolution the caller would have made, one level deep: the contents of the items on the square.
fn held_serving(
    world: &mut World,
    square: (i32, i32),
    kind: crate::ItemTypeId,
) -> Option<(Entity, i32)> {
    fn search(
        world: &World,
        containers: impl Iterator<Item = Entity>,
        kind: crate::ItemTypeId,
        depth: u8,
    ) -> Option<(Entity, i32)> {
        if depth > 8 {
            return None;
        }
        for container in containers {
            for content in crate::containment::contents_of(world, container) {
                let Some(item) = world.get::<crate::GroundItem>(content) else {
                    continue;
                };
                if item.kind == kind && item.charges > 0 {
                    return Some((content, item.charges));
                }
                if let Some(found) = search(world, std::iter::once(content), kind, depth + 1) {
                    return Some(found);
                }
            }
        }
        None
    }
    let top = crate::items_at(world, square);
    search(world, top.into_iter(), kind, 0)
}
