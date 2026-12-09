//! **The character modifiers**, and the figure each one answers.
//!
//! Reference: `character_modifier::modifier` (`src/character_modifier.cpp:331-390`). The formula is data: a limb score, or a product (or sum) of them raised to powers, divided into a
//! numerator, minus a figure, clamped between a minimum and a maximum. Five of the twenty-eight entries hand the arithmetic to a C++ function (`call_builtin`, `:308-326`); those are
//! declared here by name and ported one at a time, because a rule that lives in code is a rule and a rule that lives in JSON is data.

use crate::creature::limb_score_with;
use bevy_ecs::prelude::{Component, Entity, World};

/// Every `character_mod` the data declares, by id.
#[derive(Debug, Clone, Default, PartialEq, Component)]
pub struct CharacterModifiers(
    pub std::collections::BTreeMap<String, cdda_content::character_modifiers::CharacterModifier>,
);

/// Marks the one entity holding [`CharacterModifiers`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Component)]
pub struct TheCharacterModifiers;

/// Installs the character modifiers.
pub fn set_character_modifiers(
    world: &mut World,
    modifiers: &[cdda_content::character_modifiers::CharacterModifier],
) {
    let holder = crate::singletons::singleton::<CharacterModifiers, TheCharacterModifiers>(world);
    let by_id = modifiers
        .iter()
        .map(|modifier| (modifier.id.clone(), modifier.clone()))
        .collect();
    world.entity_mut(holder).insert(CharacterModifiers(by_id));
}

/// The rule for one modifier, when the data has been installed.
#[must_use]
pub fn modifier_of(
    world: &World,
    id: &str,
) -> Option<cdda_content::character_modifiers::CharacterModifier> {
    let holder = crate::singletons::holder::<TheCharacterModifiers>(world)?;
    world.get::<CharacterModifiers>(holder)?.0.get(id).cloned()
}

/// **What a modifier answers for a creature**, or `None` when it hands the work to a builtin the port has not ported.
///
/// Reference: `character_modifier::modifier` (`character_modifier.cpp:331-390`). The steps are the reference's, in its order: combine the scores, answer a floor or a ceiling when the
/// combination is zero, divide the numerator by it (or just divide by the denominator), subtract, then clamp. **The comparisons are against epsilon rather than zero** because the
/// reference uses `std::numeric_limits<float>::epsilon()`, and a data field of `0` and a field of `1e-9` mean the same thing to it.
#[must_use]
pub fn character_modifier(world: &World, creature: Entity, id: &str) -> Option<f64> {
    let modifier = modifier_of(world, id)?;
    if !modifier.builtin.is_empty() {
        return None;
    }
    let epsilon = f64::from(f32::EPSILON);
    let wounds = match modifier.override_wounds {
        1 => Some(true),
        0 => Some(false),
        _ => None,
    };
    let encumbrance = match modifier.override_encumb {
        1 => Some(true),
        0 => Some(false),
        _ => None,
    };
    let mut score = 0.0_f64;
    let mut assigned = false;
    for (name, power) in &modifier.limb_scores {
        let figure = limb_score_with(world, creature, name, wounds, encumbrance);
        let term = if modifier.limb_score_op == "x" {
            figure.powf(*power)
        } else {
            figure * power
        };
        if !assigned {
            score = term;
            assigned = true;
            continue;
        }
        match modifier.limb_score_op.as_str() {
            "+" => score += term,
            "" => score = term,
            _ => score *= term,
        }
    }
    if score < epsilon {
        return Some(if modifier.min > epsilon {
            modifier.min
        } else if modifier.max > epsilon {
            modifier.max
        } else {
            0.0
        });
    }
    if modifier.nominator > epsilon {
        score = (modifier.nominator / modifier.denominator) / score;
    } else {
        score /= modifier.denominator;
    }
    if modifier.subtract > epsilon {
        score -= modifier.subtract;
    }
    if modifier.max > epsilon {
        score = score.min(modifier.max);
    }
    if modifier.min > epsilon {
        score = score.max(modifier.min);
    }
    Some(score)
}

/// The builtins the data names, which are code and are ported one at a time.
#[must_use]
pub fn builtins(world: &World) -> Vec<String> {
    let Some(holder) = crate::singletons::holder::<TheCharacterModifiers>(world) else {
        return Vec::new();
    };
    let Some(table) = world.get::<CharacterModifiers>(holder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = table
        .0
        .values()
        .filter(|modifier| !modifier.builtin.is_empty())
        .map(|modifier| modifier.builtin.clone())
        .collect();
    names.sort();
    names.dedup();
    names
}
