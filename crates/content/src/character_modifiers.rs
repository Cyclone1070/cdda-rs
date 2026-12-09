//! **The character modifiers**, which are data: a limb score or a product of them, divided into a numerator, minus a figure, clamped.
//!
//! Reference: `character_modifier` (`src/character_modifier.cpp:103-150`) loads a `character_mod`'s terms from JSON and `modifier` (`:331-390`) applies them. The port reads the
//! oracle's dump (`--dump-character-modifiers`) rather than transcribing the file, because these numbers are balance, not logic, and a mod may change them.

use cdda_json::{Object, Value};

/// One `character_mod`, with the terms its formula reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CharacterModifier {
    /// Its id, which is what a rule names when it wants the figure.
    pub id: String,
    /// How the figure combines with others (`mod_type`): `+`, `x`, or empty.
    pub mod_type: String,
    /// The reference function that computes it, when the data hands the work to code (`builtin`).
    pub builtin: String,
    /// The limb scores it reads, each with the power it is raised to (`limb_score`).
    pub limb_scores: Vec<(String, f64)>,
    /// How those scores combine with each other (`limb_score_op`): `+`, `x`, or empty.
    pub limb_score_op: String,
    /// The floor of the answer (`min`), zero when the data states none.
    pub min: f64,
    /// The ceiling of the answer (`max`), zero when the data states none.
    pub max: f64,
    /// The figure the score is divided into (`nominator`), zero for a plain product.
    pub nominator: f64,
    /// What the product is divided by before the numerator is used (`denominator`), one when the data states none.
    pub denominator: f64,
    /// What is taken off the answer (`subtract`).
    pub subtract: f64,
    /// Whether encumbrance is forced on (`override_encumb`): 1 forces it, 0 forces it off, -1 leaves it to the score's own flag.
    pub override_encumb: i32,
    /// Whether wounds are forced on (`override_wounds`), with the same meaning.
    pub override_wounds: i32,
}

/// Reads the character modifier dump.
///
/// # Errors
///
/// When the dump is not an object with a `modifiers` array.
pub fn load_dump(value: &Value) -> Result<Vec<CharacterModifier>, String> {
    let Value::Object(root) = value else {
        return Err("the character modifier dump is not an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("modifiers") else {
        return Err("the character modifier dump has no `modifiers` array".to_owned());
    };
    let mut modifiers = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Object(object) = row else {
            continue;
        };
        let Some(Value::Str(id)) = object.get("id") else {
            continue;
        };
        modifiers.push(read_one(id, object));
    }
    Ok(modifiers)
}

/// Reads one modifier from a dump row.
#[must_use]
pub fn read_one(id: &str, object: &Object) -> CharacterModifier {
    let mut modifier = CharacterModifier {
        id: id.to_owned(),
        denominator: 1.0,
        override_encumb: -1,
        override_wounds: -1,
        ..CharacterModifier::default()
    };
    if let Some(Value::Str(name)) = object.get("mod_type") {
        modifier.mod_type.clone_from(name);
    }
    if let Some(Value::Str(name)) = object.get("builtin") {
        modifier.builtin.clone_from(name);
    }
    if let Some(Value::Str(name)) = object.get("limb_score_op") {
        modifier.limb_score_op.clone_from(name);
    }
    if let Some(Value::Array(scores)) = object.get("limb_scores") {
        for score in scores {
            if let Value::Array(pair) = score {
                let (Some(Value::Str(name)), Some(power)) = (pair.first(), pair.get(1)) else {
                    continue;
                };
                modifier.limb_scores.push((name.clone(), number(power)));
            }
        }
    }
    modifier.min = field(object, "min", 0.0);
    modifier.max = field(object, "max", 0.0);
    modifier.nominator = field(object, "nominator", 0.0);
    modifier.denominator = field(object, "denominator", 1.0);
    modifier.subtract = field(object, "subtract", 0.0);
    modifier.override_encumb = whole(object, "override_encumb", -1);
    modifier.override_wounds = whole(object, "override_wounds", -1);
    modifier
}

/// A number from a dump row, or the fallback when it is absent.
fn field(object: &Object, key: &str, fallback: f64) -> f64 {
    object.get(key).map_or(fallback, number)
}

/// A whole number from a dump row, or the fallback when it is absent.
fn whole(object: &Object, key: &str, fallback: i32) -> i32 {
    match object.get(key) {
        Some(Value::Int(value)) => i32::try_from(*value).unwrap_or(fallback),
        Some(Value::Float(value)) => {
            #[allow(clippy::cast_possible_truncation)]
            let rounded = *value as i32;
            rounded
        }
        _ => fallback,
    }
}

/// The number a dump row holds.
#[allow(clippy::cast_precision_loss)]
fn number(value: &Value) -> f64 {
    match value {
        Value::Int(whole) => *whole as f64,
        Value::Float(real) => *real,
        _ => 0.0,
    }
}
