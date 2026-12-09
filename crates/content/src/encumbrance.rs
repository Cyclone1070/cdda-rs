//! **What an item covers and what it encumbers**, which is the data `item::get_encumber` reads and the port had none of.
//!
//! Reference: `armor_portion_data` (`src/itype.h:337-400`), reached through `itype::armor`. Read from the oracle's own dump (`--dump-armor`) rather than the game's JSON,
//! because the dump is what the reference resolved after inheritance, mods and finalize - and finalize is where the data's `max_encumber` of `-1` becomes a real figure
//! (`src/item_factory.cpp:1013-1025`). Dumping the raw value would have carried a `-1` into the port that **reduces** encumbrance.

use cdda_json::{Object, Value};

/// One portion of an item's armor: the parts it covers and what it costs to wear.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArmorPortion {
    /// The body parts it covers, by id, in the data's own order.
    pub covers: Vec<String>,
    /// What it encumbers: `armor_portion_data::encumber`.
    pub encumber: i32,
    /// What it encumbers when its pockets are full: `armor_portion_data::max_encumber`, after finalize.
    pub max_encumber: i32,
    /// How much of the covered part it protects: `armor_portion_data::coverage`, in percent.
    pub coverage: i32,
    /// How carried volume turns into encumbrance: `armor_portion_data::volume_encumber_modifier`.
    pub volume_encumber_modifier: f32,
    /// **Which layers the portion sits in**: `normal` for a hoodie, `outer` for a raincoat, `skintight` for underwear (`armor_portion_data::layers`, `src/enums.h:303-320`).
    ///
    /// The layer is what decides whether two garments conflict: a hoodie under a raincoat is free, a raincoat under a hoodie is not.
    pub layers: Vec<String>,
}

/// One item type's armor, as a set of portions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArmorType {
    /// The item's id.
    pub id: String,
    /// Its portions, in the data's own order: a hoodie has one for the torso and one for each arm.
    pub portions: Vec<ArmorPortion>,
}

/// Reads the armor dump.
///
/// # Errors
///
/// When the dump is not an object with a `types` array, or a portion is malformed.
pub fn load_dump(value: &Value) -> Result<Vec<ArmorType>, String> {
    let Value::Object(root) = value else {
        return Err("the armor dump is not an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("types") else {
        return Err("the armor dump has no `types` array".to_owned());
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

/// Reads one type from a dump row.
///
/// # Errors
///
/// When a portion is not an object or a number is the wrong shape.
pub fn read_one(id: &str, object: &Object) -> Result<ArmorType, String> {
    let mut armor = ArmorType {
        id: id.to_owned(),
        portions: Vec::new(),
    };
    let Some(Value::Array(portions)) = object.get("portions") else {
        return Ok(armor);
    };
    for portion in portions {
        let Value::Object(entry) = portion else {
            return Err(format!("a portion of `{id}` is not an object"));
        };
        let mut covers = Vec::new();
        if let Some(Value::Array(parts)) = entry.get("covers") {
            for part in parts {
                if let Value::Str(part) = part {
                    covers.push(part.clone());
                }
            }
        }
        let mut layers = Vec::new();
        if let Some(Value::Array(named)) = entry.get("layers") {
            for layer in named {
                if let Value::Str(layer) = layer {
                    layers.push(layer.clone());
                }
            }
        }
        armor.portions.push(ArmorPortion {
            covers,
            encumber: number(entry, "encumber", id)?,
            max_encumber: number(entry, "max_encumber", id)?,
            coverage: number(entry, "coverage", id)?,
            volume_encumber_modifier: float(entry, "volume_encumber_modifier", id)?,
            layers,
        });
    }
    Ok(armor)
}

/// An integer member, which the dump always writes.
///
/// # Errors
///
/// When it is missing or not a number.
#[allow(clippy::cast_possible_truncation)]
fn number(object: &Object, key: &str, id: &str) -> Result<i32, String> {
    match object.get(key) {
        Some(Value::Int(value)) => {
            i32::try_from(*value).map_err(|_| format!("`{key}` of `{id}` is too large"))
        }
        Some(Value::Float(value)) => Ok((*value).round() as i32),
        _ => Err(format!("`{key}` of `{id}` is missing")),
    }
}

/// A floating member, which the dump always writes for the volume modifier.
///
/// # Errors
///
/// When it is missing or not a number.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn float(object: &Object, key: &str, id: &str) -> Result<f32, String> {
    match object.get(key) {
        Some(Value::Float(value)) => Ok(*value as f32),
        Some(Value::Int(value)) => Ok(*value as f32),
        _ => Err(format!("`{key}` of `{id}` is missing")),
    }
}
