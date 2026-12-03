//! The variables a dialogue reads and writes.
//!
//! Reference: `dialogue::get_value` and `dialogue::set_value` (`dialogue.cpp`), which answer by variable **type**: the
//! player's (`u_val`), an NPC's (`npc_val`), a global one (`global_val`), one carried in the dialogue's own context
//! (`context_val`), or one addressed by name (`var_val`). The port had none of them, which is why 518 `math` conditions and
//! 238 `compare_string` ones were refused: they name variables the store could not answer for.
//!
//! A value is a number or a string, and "absent" is a third answer - not zero and not the empty string. The reference is the
//! same: `maybe_get_value` answers a pointer that may be null, and the conditions that read it treat a null as "no".

use bevy_ecs::prelude::*;
use std::collections::BTreeMap;

use crate::singletons;

/// One dialogue value: what a variable holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A number, which is what arithmetic and comparisons read.
    Number(f64),
    /// A string, which is what `compare_string` reads.
    Text(String),
    /// A condition, which is what `set_condition` stores and `u_has_condition` evaluates.
    ///
    /// Reference: the dialogue's variable map holds a `condition` for these (`f_set_condition`, `npctalk.cpp:5868-5880`), so a stored condition is a value like
    /// any other rather than a second kind of variable.
    Condition(Box<cdda_content::dialogue::Condition>),
    /// A square, which is what a location variable holds.
    ///
    /// Reference: the dialogue's variable map holds a `tripoint` for these (`d.set_value( var, tripoint_abs_ms )`), so a location is a value
    /// like any other rather than a second kind of variable.
    Position {
        /// The square's column.
        x: i32,
        /// The square's row.
        y: i32,
        /// The level.
        z: i32,
    },
}

/// A set of dialogue variables, by name.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct DialogueValues {
    values: BTreeMap<String, Value>,
}

/// How many variables exist in the world, across every holder.
///
/// A census that only asks "did the program answer" cannot tell a program that did something from one that answered after doing nothing. The count of
/// variables, with the entity count and the lines said, is the cheapest fingerprint that separates the two.
#[must_use]
pub fn how_many(world: &World) -> usize {
    let Some(mut query) = world.try_query::<&DialogueValues>() else {
        return 0;
    };
    query.iter(world).map(|held| held.values.len()).sum()
}

/// Marks the entity holding the **global** variables, which every dialoguer shares.
///
/// Reference: `global_variables`, one map for the whole game. The port keeps it as a singleton so a value written by one
/// conversation is the value the next one reads, which is what "global" means.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheGlobalValues;

/// Every value this set holds, which is what a save has to write and a test can count.
#[must_use]
pub fn all(world: &World, holder: Entity) -> BTreeMap<String, Value> {
    world
        .get::<DialogueValues>(holder)
        .map_or_else(BTreeMap::new, |values| values.values.clone())
}

/// The square a variable holds, in the scope a target names.
///
/// Reference: `read_var_value` (`npctalk.cpp`) answering a `tripoint`, which is what a `target_var` is.
#[must_use]
pub fn position_of(
    world: &mut bevy_ecs::prelude::World,
    speaker: bevy_ecs::prelude::Entity,
    listener: Option<bevy_ecs::prelude::Entity>,
    target: &cdda_content::dialogue::AssignmentTarget,
) -> Option<(i32, i32, i32)> {
    let (holder, name) = match target {
        cdda_content::dialogue::AssignmentTarget::Variable { scope, name } => (
            crate::conditions::holder_for_scope(world, speaker, listener, scope)?,
            name,
        ),
        cdda_content::dialogue::AssignmentTarget::Bare(name) => (speaker, name),
        // A destination naming a store has no holder: its value lives in the creature's own components, which is why the write path answers it before
        // asking for a variable at all.
        cdda_content::dialogue::AssignmentTarget::Call { .. } => return None,
    };
    match value_of(world, holder, name) {
        Some(Value::Position { x, y, z }) => Some((x, y, z)),
        _ => None,
    }
}

/// A variable's value, or nothing when the holder does not know it.
#[must_use]
pub fn value_of(world: &World, holder: Entity, name: &str) -> Option<Value> {
    world
        .get::<DialogueValues>(holder)
        .and_then(|values| values.values.get(name).cloned())
}

/// The number a name holds, or nothing - which is also what a name holding text answers.
#[must_use]
pub fn number_of(world: &World, holder: Entity, name: &str) -> Option<f64> {
    match value_of(world, holder, name) {
        Some(Value::Number(number)) => Some(number),
        // Reference: `diag_value::dbl()` (`math_parser_diag_value.cpp:168`) parses a **string** value as a number, which is how `{"math": ["u_x"]}` reads a variable
        // the data set with `u_add_var` and a text like `"2"`. Answering nothing for a text made every such switch read zero and pick no case.
        Some(Value::Text(text)) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// The text a name holds, or nothing - which is also what a name holding a number answers.
///
/// Reference: `str_or_var::evaluate( d, false )` (`dialogue_helpers.cpp:60-80`) returns `diag_value::str()`, and `str()` (`math_parser_diag_value.cpp:198-201`) hands back
/// the **string** variant only. A number is therefore not text, and asking for the wrong kind answers nothing rather than a conversion.
#[must_use]
pub fn text_of(world: &World, holder: Entity, name: &str) -> Option<String> {
    match value_of(world, holder, name) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}

/// The same question where the reference **converts**: a number prints as its own text.
///
/// Reference: `str_or_var::evaluate( d, true )` returns `diag_value::to_string()` (`math_parser_diag_value.cpp:101-116`), which prints a double through an `ostringstream` in
/// the classic locale - `7` prints as `7`, `7.5` as `7.5`. `f_trigger_event` (`npctalk.cpp:7904-7911`) asks this way, and answering nothing for a number made every argument
/// written as `{"u_val": ..}` refuse instead of sending its value.
#[must_use]
pub fn converted_text_of(world: &World, holder: Entity, name: &str) -> Option<String> {
    match value_of(world, holder, name) {
        Some(Value::Text(text)) => Some(text),
        Some(Value::Number(number)) => Some(printed(number)),
        _ => None,
    }
}

/// A number as the reference's `ostringstream` prints it: up to six significant digits, no trailing zeros.
#[must_use]
pub fn printed(number: f64) -> String {
    if number.is_finite() && number.fract() == 0.0 && number.abs() < 1e15 {
        // An integer prints without a decimal point, which is what the stream's default formatting does.
        #[allow(clippy::cast_possible_truncation, clippy::as_conversions)]
        let whole = number as i64;
        return whole.to_string();
    }
    let text = format!("{number:.6}");
    // The stream keeps six **significant** digits, not six decimals: trim the padding its default formatting would not print.
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_owned()
}

/// Sets a value on a holder.
pub fn set(world: &mut World, holder: Entity, name: &str, value: Value) {
    if let Some(mut values) = world.get_mut::<DialogueValues>(holder) {
        values.values.insert(name.to_owned(), value);
        return;
    }
    let mut fresh = DialogueValues::default();
    fresh.values.insert(name.to_owned(), value);
    world.entity_mut(holder).insert(fresh);
}

/// Takes a variable away, answering whether it was there.
///
/// Reference: `dialogue::actor::remove_value` (`condition.cpp`), which `u_lose_var` (`npctalk.cpp:3656`) calls. Removing a variable that was never set is
/// **not** an error in the reference, so it is not one here either.
pub fn remove(world: &mut World, holder: Entity, name: &str) -> bool {
    let Some(mut values) = world.get_mut::<DialogueValues>(holder) else {
        return false;
    };
    values.values.remove(name).is_some()
}

/// The many-valued door: `u_val`, `npc_val` and `global_val` all resolve to a holder, and this is what they share.
///
/// Reference: `read_var_info` (`condition.cpp:408-437`) classes a variable by which member names it, and `get_value` then
/// reads it from the player, an NPC or the global map. The port has one creature and one global map, so the two cases the
/// data uses most - `u_val` and `global_val` - both arrive here.
/// The entity holding the global variables, without needing a creature to ask through.
#[must_use]
pub fn global_holder(world: &World) -> Option<Entity> {
    let mut query = world.try_query_filtered::<Entity, With<TheGlobalValues>>()?;
    query.iter(world).next()
}

/// The global holder, created if the world does not have one yet.
///
/// A reader can answer nothing when there is no store (`global_holder`), but a **writer** has to have somewhere to write: the reference creates `global_variables` when the
/// game starts, and a mapgen's `set` variables are the first thing that may touch it in a fresh world.
pub fn ensure_global(world: &mut World) -> Entity {
    singletons::singleton::<DialogueValues, TheGlobalValues>(world)
}

/// Where a **write** goes, creating the global store when the world has none yet.
///
/// A reader can answer nothing when there is no store ([`holder_for_scope`](crate::conditions::holder_for_scope)); a writer cannot, because the reference's global variables are a
/// static map that exists from the start of the game - so a program storing into `global_val` builds the store rather than refusing. The three scopes follow the reference's
/// `var_info`: `global_val` is the world's, `n_val`/`npc_val` is the listener's, and everything else is the speaker's.
pub fn holder_to_write(
    world: &mut World,
    speaker: Entity,
    listener: Option<Entity>,
    scope: &str,
) -> Option<Entity> {
    match scope {
        "global_val" => Some(ensure_global(world)),
        "n_val" | "npc_val" => listener,
        _ => Some(speaker),
    }
}

/// The holder a variable's scope names, with a creature in hand rather than a scope name.
///
/// `holder_to_write` is the same question for a write and answers from a scope; this one answers for a creature the caller already resolved, which is what a rule that has
/// chosen who it works on needs.
pub fn holder_for(world: &mut World, creature: Entity, global: bool) -> Entity {
    if global {
        singletons::singleton::<DialogueValues, TheGlobalValues>(world)
    } else {
        creature
    }
}

/// Substitutes the reference's `<scope:name>` tags into a line of text.
///
/// Reference: `parse_tags` (`string_utils.cpp`, reached from `f_set_string_var`'s `parse_tags` flag and from a message): every `<scope:name>` in the text is
/// replaced by what the dialogue holds under it, where the scope is one of the four a `var_info` accepts. A tag naming something the dialogue does not hold is left
/// **as it was written** - the reference's tag parser leaves an unknown tag alone rather than emptying it, and a silently blank name would be worse than a visible one.
#[must_use]
pub fn expand_tags(
    world: &World,
    speaker: bevy_ecs::prelude::Entity,
    listener: Option<bevy_ecs::prelude::Entity>,
    text: &str,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(end) = rest[start..].find('>').map(|at| start + at) else {
            break;
        };
        out.push_str(&rest[..start]);
        let tag = &rest[start + 1..end];
        match rendered_tag(world, speaker, listener, tag) {
            Some(replaced) => out.push_str(&replaced),
            None => out.push_str(&rest[start..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// What one `<scope:name>` tag stands for, or nothing when it is not a variable tag the dialogue can answer.
fn rendered_tag(
    world: &World,
    speaker: bevy_ecs::prelude::Entity,
    listener: Option<bevy_ecs::prelude::Entity>,
    tag: &str,
) -> Option<String> {
    let (scope, name) = tag.split_once(':')?;
    if !matches!(scope, "u_val" | "npc_val" | "global_val" | "context_val") {
        return None;
    }
    let holder = crate::conditions::holder_for_scope(world, speaker, listener, scope)?;
    match value_of(world, holder, name)? {
        Value::Text(text) => Some(text),
        Value::Number(number) => Some(if number.fract() == 0.0 {
            format!("{}", number.trunc())
        } else {
            format!("{number}")
        }),
        Value::Condition(_) => None,
        Value::Position { x, y, z } => Some(format!("{x},{y},{z}")),
    }
}
