//! The furniture a craft can lean on: its speed multiplier and what it can hold.
//!
//! Reference: `furn_workbench_info` (`mapdata.h:141-150`), read by `Character::workbench_crafting_speed_multiplier` (`crafting.cpp:248-305`). The dump writes
//! `{"harness":"workbenches","version":1,"benches":[{"id","multiplier","mass","volume"}]}`, the same three members the furniture JSON names (`mapdata.cpp:633-635`).

use cdda_json::Value;

/// One furniture workbench, as the data states it.
#[derive(Debug, Clone, PartialEq)]
pub struct Workbench {
    /// The furniture's id, which is what a square names.
    pub id: String,
    /// How fast work goes on it, against a floor's one.
    pub multiplier: f32,
    /// The mass it charges nothing for, in grams.
    pub mass_grams: i64,
    /// The volume it charges nothing for, in millilitres.
    pub volume_ml: i64,
}

/// Reads the workbench dump.
///
/// # Errors
/// Returns the reason when the file is not an object with a `benches` array, or when a bench states no id.
pub fn read_workbenches(text: &str) -> Result<Vec<Workbench>, crate::generated::LoadError> {
    let parsed =
        cdda_json::parse(text.as_bytes()).map_err(|error| crate::generated::LoadError {
            message: format!("the workbench dump: {error}"),
        })?;
    let Value::Object(root) = parsed else {
        return Err(crate::generated::LoadError {
            message: "the workbench dump is not an object".to_owned(),
        });
    };
    let entries = match root.get("benches") {
        Some(Value::Array(entries)) => entries.as_slice(),
        _ => {
            return Err(crate::generated::LoadError {
                message: "the workbench dump has no benches".to_owned(),
            });
        }
    };
    let mut out = Vec::with_capacity(entries.len());
    for value in entries {
        let Value::Object(bench) = value else {
            continue;
        };
        let Some(Value::Str(id)) = bench.get("id") else {
            return Err(crate::generated::LoadError {
                message: "a workbench with no id".to_owned(),
            });
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let multiplier = match bench.get("multiplier") {
            Some(Value::Float(value)) => *value as f32,
            Some(Value::Int(value)) => *value as f32,
            _ => 1.0,
        };
        let figure = |key: &str| match bench.get(key) {
            Some(Value::Int(value)) => *value,
            _ => 0,
        };
        out.push(Workbench {
            id: id.clone(),
            multiplier,
            mass_grams: figure("mass"),
            volume_ml: figure("volume"),
        });
    }
    Ok(out)
}
