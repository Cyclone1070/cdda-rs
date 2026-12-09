//! **What a damage type is.** The flags decide how damage is answered: a block multiplies `physical` and `melee_only` damage, divides non-physical damage by five, and armour
//! ignores a type whose data says `no_resist`.
//!
//! Reference: `damage_type` (`damage.h:27-59`) and the rules that read it - `Character::block_hit` (`melee.cpp:2113-2140`), `Creature::deal_damage`'s armour, and the vehicle's
//! `no_resist` exception (`vehicle.cpp:7925-7945`). The flags come across **as data** rather than being guessed from an id, so a name and its flags cannot drift apart.

use cdda_json::{Object, Value};

/// One damage type, as the data states it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "**the data is a set of flags** and the reference keeps them as one too"
)]
pub struct DamageType {
    /// Its id, which is what a damage instance names.
    pub id: String,
    /// Whether armour and resistances apply to it; `pure` is the type that says no.
    pub physical: bool,
    /// Whether a block's logistic multiplier applies to it.
    pub melee_only: bool,
    /// Whether it ignores armour and thresholds entirely.
    pub no_resist: bool,
    /// Whether it cuts, which some rules ask about (a cut may spill blood).
    pub edged: bool,
    /// Whether it comes from the environment rather than a blow.
    pub env: bool,
    /// Whether it needs the target to be made of something (a shock needs a conductive body).
    pub material_required: bool,
    /// The skill that trains it, empty when none does.
    pub skill: String,
}

/// Every damage type the data ships.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DamageTypes {
    /// The types, in the order the data gave them.
    pub all: Vec<DamageType>,
}

/// Reads one damage type from a dump row.
#[must_use]
pub fn read_type(row: &Object) -> Option<DamageType> {
    let text = |name: &str| match row.get(name) {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    };
    let flag = |name: &str| matches!(row.get(name), Some(Value::Bool(true)));
    Some(DamageType {
        id: text("id")?,
        physical: flag("physical"),
        melee_only: flag("melee_only"),
        no_resist: flag("no_resist"),
        edged: flag("edged"),
        env: flag("env"),
        material_required: flag("material_required"),
        skill: text("skill")?,
    })
}

/// Reads the dump.
///
/// # Errors
/// When the dump is not the shape this reads, with the reason.
pub fn load_dump(value: &Value) -> Result<DamageTypes, String> {
    let Value::Object(root) = value else {
        return Err("the damage type dump is an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("types") else {
        return Err("the damage type dump holds a types array".to_owned());
    };
    let mut all = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Object(object) = row else {
            return Err("every damage type is an object".to_owned());
        };
        match read_type(object) {
            Some(kind) => all.push(kind),
            None => return Err(format!("a damage type is incomplete: {row:?}")),
        }
    }
    Ok(DamageTypes { all })
}
