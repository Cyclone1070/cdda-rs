//! **What each body part is and what it can take**, which is the data a limb's score is adjusted by and the port had none of.
//!
//! Reference: `body_part_type` (`src/bodypart.h:172-347`). Read from the oracle's own dump (`--dump-bodyparts`) rather than the game's JSON, because the dump is what the
//! reference resolved after inheritance and mods - and `encumbrance_threshold` and `encumbrance_limit` are the two numbers `bodypart::get_limb_score` (`src/bodypart.cpp:584-640`)
//! asks for: a limb starts losing its score past the threshold and contributes **nothing** at the limit.

use cdda_json::{Object, Value};

/// One body part type: what it is called, what it belongs to, and how much encumbrance it takes before its score starts to fall.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyPartType {
    /// The part's id: `torso`, `head`, `arm_l`.
    pub id: String,
    /// The part it is a piece of, which for a main part is itself.
    pub main_part: String,
    /// The next part towards the head, which is what "connected" means to the reference.
    pub connected_to: String,
    /// The part on the other side, which is itself when it has no other side.
    pub opposite_part: String,
    /// How much health it has: `base_hp`.
    pub base_hp: i32,
    /// **Encumbrance it takes before its score starts to fall**: `encumbrance_threshold`, six for a torso and ten for a head.
    pub encumbrance_threshold: i32,
    /// **Encumbrance at which it contributes nothing at all**: `encumbrance_limit`.
    pub encumbrance_limit: i32,
    /// Health below which it stops contributing its conditional flags and techniques: `health_limit`.
    pub health_limit: i32,
    /// How big a target it is for a melee attack: `hit_size`.
    pub hit_size: f32,
    /// How much a better attack roll favours it: `hit_difficulty`.
    pub hit_difficulty: f32,
    /// What kinds of limb it is, with how much of each: `limbtypes`, already reduced to `( kind, weight )`.
    pub limb_types: Vec<(String, f32)>,
    /// Its flags: `LIMB_UPPER`, `LIMB_LOWER` and the rest.
    pub flags: Vec<String>,
}

/// Reads the body parts dump.
///
/// # Errors
///
/// When the dump is not an object with a `types` array, or a row is malformed.
pub fn load_dump(value: &Value) -> Result<Vec<BodyPartType>, String> {
    let Value::Object(root) = value else {
        return Err("the body parts dump is not an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("types") else {
        return Err("the body parts dump has no `types` array".to_owned());
    };
    let mut types = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Object(object) = row else {
            continue;
        };
        let Some(Value::Str(id)) = object.get("id") else {
            continue;
        };
        types.push(read_one(id, object)?);
    }
    Ok(types)
}

/// Reads one part from a dump row.
///
/// # Errors
///
/// When a number is the wrong shape.
pub fn read_one(id: &str, object: &Object) -> Result<BodyPartType, String> {
    let mut limb_types = Vec::new();
    if let Some(Value::Array(kinds)) = object.get("limb_types") {
        for kind in kinds {
            let Value::Array(pair) = kind else {
                continue;
            };
            let (Some(Value::Str(name)), Some(weight)) = (pair.first(), pair.get(1)) else {
                continue;
            };
            if let Some(weight) = as_f64(weight) {
                limb_types.push((name.clone(), as_f32(weight)));
            }
        }
    }
    let mut flags = Vec::new();
    if let Some(Value::Array(named)) = object.get("flags") {
        for flag in named {
            if let Value::Str(flag) = flag {
                flags.push(flag.clone());
            }
        }
    }
    Ok(BodyPartType {
        id: id.to_owned(),
        main_part: string(object, "main_part"),
        connected_to: string(object, "connected_to"),
        opposite_part: string(object, "opposite_part"),
        base_hp: number(object, "base_hp", id)?,
        encumbrance_threshold: number(object, "encumbrance_threshold", id)?,
        encumbrance_limit: number(object, "encumbrance_limit", id)?,
        health_limit: number(object, "health_limit", id)?,
        hit_size: float(object, "hit_size", id)?,
        hit_difficulty: float(object, "hit_difficulty", id)?,
        limb_types,
        flags,
    })
}

/// A string member, empty when the dump does not say.
fn string(object: &Object, name: &str) -> String {
    match object.get(name) {
        Some(Value::Str(text)) => text.clone(),
        _ => String::new(),
    }
}

/// An integer member, which the dump always writes.
///
/// # Errors
///
/// When it is missing or not a number.
#[allow(clippy::cast_possible_truncation)]
fn number(object: &Object, name: &str, id: &str) -> Result<i32, String> {
    match object.get(name) {
        Some(Value::Int(value)) => {
            i32::try_from(*value).map_err(|_| format!("`{name}` of `{id}` is too large"))
        }
        Some(Value::Float(value)) => Ok((*value).round() as i32),
        _ => Err(format!("`{name}` of `{id}` is missing")),
    }
}

/// A floating member.
///
/// # Errors
///
/// When it is missing or not a number.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn float(object: &Object, name: &str, id: &str) -> Result<f32, String> {
    match object.get(name) {
        Some(Value::Float(value)) => Ok(*value as f32),
        Some(Value::Int(value)) => Ok(*value as f32),
        _ => Err(format!("`{name}` of `{id}` is missing")),
    }
}

/// A number as an `f32`, which is the width the reference stores these in.
#[allow(clippy::cast_possible_truncation)]
fn as_f32(value: f64) -> f32 {
    value as f32
}

/// A number as an `f64`, whichever way the dump wrote it.
#[allow(clippy::cast_precision_loss)]
fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Float(value) => Some(*value),
        Value::Int(value) => Some(*value as f64),
        _ => None,
    }
}
