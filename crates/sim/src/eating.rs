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
    let available = count_on_square(world, serving.square, serving.kind);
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
    body.stomach.ingest(&summary);
    world.entity_mut(creature).insert(body);
    consume_items(world, serving.square, serving.kind, charges);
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
/// Reference: `Character::get_consume_time` (`consumption.cpp:1773-1832`): the item's volume is divided by its charges, a
/// zero volume falls back to the type's volume, food is eaten at 5 mL/s and drunk at 15 mL/s, and the result never goes
/// below one second. The enchantment and character modifiers, and the drug and chem branches, are not ported.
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
