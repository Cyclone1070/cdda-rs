//! **The movement modes**, which are the four ways a survivor can enter a square and what each costs them.
//!
//! Reference: `move_mode` (`src/move_mode.h:35-110`), loaded from `data/json/move_modes.json`: walking, running, crouching and prone. The numbers are what
//! `run_cost_effects` multiplies a step by (`1.0 / move_speed_mult`, `character.cpp:10530-10534`) and what a turn of it burns (`move_mode->stamina_mult()`,
//! `character.cpp:7006-7010`) - so they are balance, and the port reads them from the oracle's dump rather than transcribing four rows.

use cdda_json::{Object, Value};

/// One movement mode and the numbers it spends.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MoveMode {
    /// Its id: `walk`, `run`, `crouch`, `prone`.
    pub id: String,
    /// What kind of movement it is (`move_type`): walking, running, crouching, prone.
    pub move_type: String,
    /// How fast it moves, as a multiple: running is two, prone a fifth.
    pub move_speed_multiplier: f64,
    /// How loud it is, as a multiple: crouching is half, prone a fifth.
    pub sound_multiplier: f64,
    /// How much stamina a turn of it burns, as a multiple: running is seven.
    pub stamina_multiplier: f64,
    /// How it changes swimming speed, in points (`swim_speed_mod`).
    pub swim_speed_mod: i32,
}

/// Reads the movement mode dump.
///
/// # Errors
///
/// When the dump is not an object with a `modes` array.
pub fn load_dump(value: &Value) -> Result<Vec<MoveMode>, String> {
    let Value::Object(root) = value else {
        return Err("the move mode dump is not an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("modes") else {
        return Err("the move mode dump has no `modes` array".to_owned());
    };
    let mut modes = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Object(object) = row else {
            continue;
        };
        let Some(Value::Str(id)) = object.get("id") else {
            continue;
        };
        modes.push(read_one(id, object));
    }
    Ok(modes)
}

/// Reads one mode from a dump row.
#[must_use]
pub fn read_one(id: &str, object: &Object) -> MoveMode {
    let mut mode = MoveMode {
        id: id.to_owned(),
        stamina_multiplier: 1.0,
        sound_multiplier: 1.0,
        move_speed_multiplier: 1.0,
        ..MoveMode::default()
    };
    if let Some(Value::Str(kind)) = object.get("move_type") {
        mode.move_type.clone_from(kind);
    }
    mode.move_speed_multiplier = number(object, "move_speed_multiplier", 1.0);
    mode.sound_multiplier = number(object, "sound_multiplier", 1.0);
    mode.stamina_multiplier = number(object, "stamina_multiplier", 1.0);
    if let Some(Value::Int(swim)) = object.get("swim_speed_mod") {
        mode.swim_speed_mod = i32::try_from(*swim).unwrap_or(0);
    }
    mode
}

/// A number from a dump row, or the fallback when it says nothing.
fn number(object: &Object, key: &str, fallback: f64) -> f64 {
    match object.get(key) {
        Some(Value::Int(whole)) => {
            #[allow(clippy::cast_precision_loss)]
            let as_float = *whole as f64;
            as_float
        }
        Some(Value::Float(real)) => *real,
        _ => fallback,
    }
}
