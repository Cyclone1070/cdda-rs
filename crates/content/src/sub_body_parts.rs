//! **The sub-parts, and which main part each one's health belongs to.**
//!
//! Reference: `sub_body_part_type` (`subbodypart.h:33-70`) and its `parent`, which is the link `Character::deal_damage` follows (`character.cpp:8299`): a blow on `arm_upper_r` costs `arm_r` its
//! hit points, because a sub-part has none of its own.
//!
//! **This is the one table that cannot come from a dump.** The reference loads sub-parts through `sub_body_part_factory` (`subbodypart.cpp:11`), a file-local `generic_factory` with no `get_all()`
//! and no accessor, so a harness cannot enumerate them - which is why [`corpus/sub-body-parts.json`] is generated from the game's own `data/json/body_parts.json` by
//! `tools/gen_sub_body_parts.py`, the same file the reference reads.

/// One sub-part: where it is, and which main part holds its health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubBodyPart {
    /// Its id, which is what an armour's `covers` names.
    pub id: String,
    /// **The main part whose hit points it shares** (`parent`, `subbodypart.h:49`).
    pub parent: String,
    /// Which side it is on (`part_side`, `:46`), as the data spells it.
    pub side: String,
    /// Whether it is an addition to the normal limb parts rather than one of them (`secondary`, `:55`).
    pub secondary: bool,
    /// The coverage it would have if something entirely covered it (`max_coverage`, `:60`).
    pub max_coverage: i32,
}

/// Reads one prototype from the generated corpus.
///
/// # Errors
/// Returns the reason when an entry states no `id` or no `parent` - both are `mandatory` in the reference (`subbodypart.cpp:65-67`), so an entry missing either is a corpus that drifted, not a
/// part with a default.
pub fn read_prototype(
    object: &cdda_json::Object,
) -> Result<SubBodyPart, crate::generated::LoadError> {
    let text = |member: &str| -> Option<String> {
        match object.get(member) {
            Some(cdda_json::Value::Str(found)) => Some(found.clone()),
            _ => None,
        }
    };
    let Some(id) = text("id") else {
        return Err(crate::generated::LoadError {
            message: "a sub body part with no id".to_owned(),
        });
    };
    let Some(parent) = text("parent") else {
        return Err(crate::generated::LoadError {
            message: format!("sub body part {id} with no parent"),
        });
    };
    let whole = |member: &str| -> i32 {
        match object.get(member) {
            Some(cdda_json::Value::Int(found)) => i32::try_from(*found).unwrap_or(0),
            _ => 0,
        }
    };
    Ok(SubBodyPart {
        parent,
        side: text("side").unwrap_or_else(|| "BOTH".to_owned()),
        secondary: matches!(object.get("secondary"), Some(cdda_json::Value::Bool(true))),
        max_coverage: whole("max_coverage"),
        id,
    })
}

/// Reads a list of prototypes, in the order the file states them.
///
/// # Errors
/// Returns the first prototype that could not be read.
pub fn load_objects(
    prototypes: &[cdda_json::Value],
) -> Result<Vec<SubBodyPart>, crate::generated::LoadError> {
    let mut out = Vec::new();
    for value in prototypes {
        if let cdda_json::Value::Object(object) = value {
            out.push(read_prototype(object)?);
        }
    }
    Ok(out)
}
