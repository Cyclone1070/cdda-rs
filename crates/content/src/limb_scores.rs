//! **Which limb scores wounds and encumbrance move**, which is the flag `bodypart::get_limb_score` reads before it adjusts anything.
//!
//! Reference: `limb_score` (`src/bodypart.h:102-130`), whose `affected_by_wounds` and `affected_by_encumb` default to yes and are overridden by the data. Read from the oracle's own dump
//! (`--dump-limb-score-types`), because the flags are a data decision: a limb's **lifting** is not moved by encumbrance (a heavy coat does not make you weaker at carrying) and its
//! **balance** is not moved by wounds, and neither fact is derivable from the score's name.

use cdda_json::{Object, Value};

/// One limb score and the two flags that say which adjustments apply to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LimbScoreType {
    /// Its id, which is what a body part's `limb_scores` names.
    pub id: String,
    /// What a message would call it.
    pub name: String,
    /// Whether a wound moves it (`affected_by_wounds`).
    pub affected_by_wounds: bool,
    /// Whether encumbrance moves it (`affected_by_encumb`).
    pub affected_by_encumb: bool,
}

/// Reads the limb score types dump.
///
/// # Errors
///
/// When the dump is not an object with a `scores` array.
pub fn load_dump(value: &Value) -> Result<Vec<LimbScoreType>, String> {
    let Value::Object(root) = value else {
        return Err("the limb score dump is not an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("scores") else {
        return Err("the limb score dump has no `scores` array".to_owned());
    };
    let mut scores = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Object(object) = row else {
            continue;
        };
        let Some(Value::Str(id)) = object.get("id") else {
            continue;
        };
        scores.push(read_one(id, object));
    }
    Ok(scores)
}

/// Reads one score from a dump row.
#[must_use]
pub fn read_one(id: &str, object: &Object) -> LimbScoreType {
    LimbScoreType {
        id: id.to_owned(),
        name: match object.get("name") {
            Some(Value::Str(name)) => name.clone(),
            _ => String::new(),
        },
        affected_by_wounds: matches!(object.get("affected_by_wounds"), Some(Value::Bool(true))),
        affected_by_encumb: matches!(object.get("affected_by_encumb"), Some(Value::Bool(true))),
    }
}
