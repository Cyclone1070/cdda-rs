//! **The martial techniques each item type carries**, which is how a shield is worth anything.
//!
//! Reference: `itype::techniques` (`itype.h:1434`) and `melee::blocking_ability` (`melee.cpp:1950-1965`), which answers the best of `WBLOCK_3`, `WBLOCK_2` and `WBLOCK_1`. A port that
//! guessed a shield's worth from its id would invent a number the data already states.

use cdda_json::{Object, Value};

/// One item type's techniques.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemType {
    /// Its id.
    pub id: String,
    /// The techniques it carries, in the order the dump wrote them.
    pub techniques: Vec<String>,
}

/// Every item type with at least one technique.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemTechniques {
    /// The types, in the dump's order.
    pub items: Vec<ItemType>,
}

/// Reads one row.
#[must_use]
pub fn read_item(row: &Object) -> Option<ItemType> {
    let Some(Value::Str(id)) = row.get("id") else {
        return None;
    };
    let Some(Value::Array(rows)) = row.get("techniques") else {
        return None;
    };
    let mut techniques = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Str(name) = row else {
            return None;
        };
        if techniques.is_empty() {
            techniques.push(name.clone());
        }
    }
    Some(ItemType {
        id: id.clone(),
        techniques,
    })
}

/// Reads the dump.
///
/// # Errors
/// When the dump is not the shape this reads, with the reason.
pub fn load_dump(value: &Value) -> Result<ItemTechniques, String> {
    let Value::Object(root) = value else {
        return Err("the item technique dump is an object".to_owned());
    };
    let Some(Value::Array(rows)) = root.get("items") else {
        return Err("the item technique dump holds an items array".to_owned());
    };
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Object(object) = row else {
            return Err("every item technique row is an object".to_owned());
        };
        match read_item(object) {
            Some(item) => items.push(item),
            None => return Err(format!("an item technique row is incomplete: {row:?}")),
        }
    }
    Ok(ItemTechniques { items })
}
