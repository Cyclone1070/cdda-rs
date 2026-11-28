//! Uncraft recipes: what an item comes apart into, and what taking it apart costs.
//!
//! Reference: `recipe_dictionary::load_uncraft` (`recipe_dictionary.cpp:110-130`) reads a `"type": "uncraft"` object with the same reader a crafting recipe uses, and
//! files it in a map **keyed by the item's own id** (`recipe_dictionary.cpp:94-98`). That key is the meaning: a disassembly asks `get_uncraft( typeId() )`
//! (`item.cpp:10519-10522`), so the port keeps the result as the entry's identity and the recipe id, which the data sets to the result, as its own field.
//!
//! Time is **moves**, read the way a construction's time is (`crate::constructions::duration_in_moves`), because the reference reads both with the same
//! `read_from_json_string<time_duration>` and one turn is a hundred moves.

use cdda_json::{Object, Value};

/// One uncraft recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncraft {
    /// The item that comes apart.
    pub result: String,
    /// How long the disassembly takes, in moves.
    pub time: i64,
    /// What it yields, as **groups of alternatives** in the reference's nesting: one item of one of each group.
    pub components: Vec<Vec<(String, i32)>>,
    /// The tools it wants and does not consume, in the same shape. A negative count is a charge requirement rather than a number of items.
    pub tools: Vec<Vec<(String, i32)>>,
    /// The qualities it wants, as `(quality, level, count)` groups of alternatives.
    pub qualities: Vec<Vec<(String, i32, i32)>>,
}

/// Why the uncraft recipes could not be loaded.
#[derive(Debug)]
pub struct LoadError {
    /// The problem.
    pub message: String,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LoadError {}

/// Loads every uncraft recipe the data directories define.
///
/// # Errors
///
/// When a recipe is defined twice, which the reference's dictionary also refuses.
pub fn load_paths(dirs: &[&std::path::Path]) -> Result<Vec<Uncraft>, LoadError> {
    let mut raw = Vec::new();
    for dir in dirs {
        let files = crate::json_files_in_load_order(dir).map_err(|error| LoadError {
            message: format!("{}: {error}", dir.display()),
        })?;
        for path in files {
            let Some(value) = crate::read_json(&path) else {
                continue;
            };
            collect(&value, &mut raw)?;
        }
    }
    // **By name, abstracts included**, because `copy-from` reaches into the same namespace (`generic_factory.h:295-313`): a concrete object names an abstract, and
    // the abstract has no `result` of its own.
    let mut objects: std::collections::BTreeMap<String, cdda_json::Object> =
        std::collections::BTreeMap::new();
    for object in &raw {
        let name = match object.get("abstract") {
            Some(Value::Str(name)) => Some(name.clone()),
            _ => string(object, "result"),
        };
        if let Some(name) = name {
            objects.insert(name, object.clone());
        }
    }
    // **Requirement groups are inlined, as the reference does at finalize time** (`requirements.cpp:722-748`): an entry whose tools name `pickaxe_list` is a list of
    // alternatives, and a rule that kept the group's name would ask the inventory for an item called `pickaxe_list`.
    let groups = crate::requirements::load_paths(dirs).map_err(|error| LoadError {
        message: format!("requirement groups: {error}"),
    })?;
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for object in &raw {
        let Some(result) = string(object, "result") else {
            continue;
        };
        if seen.iter().any(|entry| entry == &result) {
            return Err(LoadError {
                message: format!("uncraft {result} is defined twice"),
            });
        }
        seen.push(result.clone());
        // **`using` first, then the entry's own groups.** A bionic's uncraft entry names `soldering_standard` in `using` rather than listing a soldering iron, and the
        // reference merges that group - scaled by the count beside it - **before** the entry's own components (`recipe::load`'s `requirement_data::load_requirement`),
        // which is the order the reference's own list reports.
        let mut components = Vec::new();
        let mut tools = Vec::new();
        let mut qualities = Vec::new();
        for (name, count) in using_of(inherited(&result, &objects, "using", 0)) {
            let Some(group) = groups.get(&name) else {
                continue;
            };
            // `requirement_data::operator*` (`requirements.cpp:332-347`): every count scaled, with the reference's floor of minus one for a tool.
            let scaled = group.scaled(count);
            components.extend(scaled.components);
            tools.extend(scaled.tools);
            qualities.extend(scaled.qualities);
        }
        components.extend(crate::requirements::pair_groups(inherited(
            &result,
            &objects,
            "components",
            0,
        )));
        tools.extend(crate::requirements::pair_groups(inherited(
            &result, &objects, "tools", 0,
        )));
        qualities.extend(crate::requirements::quality_groups(inherited(
            &result,
            &objects,
            "qualities",
            0,
        )));
        let data = crate::requirements::RequirementData {
            components,
            tools,
            qualities,
        };
        let subtypes = std::collections::BTreeMap::new();
        let expanded = data.expand_nested(&groups, &subtypes);
        out.push(Uncraft {
            result: result.clone(),
            time: inherited(&result, &objects, "time", 0)
                .map_or(0, crate::constructions::duration_in_moves),
            components: expanded
                .components
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|(id, count, _)| (id.clone(), *count))
                        .collect()
                })
                .collect(),
            tools: expanded
                .tools
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|(id, count, _)| (id.clone(), *count))
                        .collect()
                })
                .collect(),
            qualities: expanded.qualities,
        });
    }
    Ok(out)
}

fn collect(value: &Value, raw: &mut Vec<cdda_json::Object>) -> Result<(), LoadError> {
    match value {
        Value::Array(items) => {
            for item in items {
                collect(item, raw)?;
            }
        }
        Value::Object(object) => {
            if matches!(object.get("type"), Some(Value::Str(text)) if text == "uncraft") {
                raw.push(object.clone());
            }
        }
        _ => {}
    }
    Ok(())
}

/// **A member read through the `copy-from` chain**, which is how thirteen of the 1,338 uncraft objects inherit: the bionic disassemblies take
/// `"copy-from": "uncraft_bionic"`, which is where their soldering requirement comes from, and a loader that read the object as written would drop it. The reference gets
/// this from `generic_factory` (`generic_factory.h:295-313`), member by member: the first object in the chain that states a member is the answer.
///
/// `extend` and `delete` are not handled because **no uncraft object in the data uses them** - nothing is being silently dropped.
fn inherited<'a>(
    name: &str,
    objects: &'a std::collections::BTreeMap<String, cdda_json::Object>,
    key: &str,
    depth: usize,
) -> Option<&'a Value> {
    // A chain longer than the object count is a loop, and the reference refuses those at load time rather than looping forever.
    if depth > objects.len() {
        return None;
    }
    let object = objects.get(name)?;
    if let Some(value) = object.get(key) {
        return Some(value);
    }
    match object.get("copy-from") {
        Some(Value::Str(base)) => inherited(base, objects, key, depth + 1),
        _ => None,
    }
}

/// **`using` is a list of `[ group, multiplier ]` pairs**, not a list of groups of alternatives: `recipe::load` hands it to
/// `requirement_data::load_requirement`, which reads each entry as one requirement group and a multiplier. Read with the component reader, the group's name becomes an
/// alternative with a count of minus one - which is exactly what it did before this reader existed.
fn using_of(value: Option<&Value>) -> Vec<(String, i32)> {
    let Some(Value::Array(entries)) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let Value::Array(pair) = entry else {
            continue;
        };
        let Some(Value::Str(name)) = pair.first() else {
            continue;
        };
        let count = match pair.get(1) {
            Some(Value::Int(count)) => i32::try_from(*count).unwrap_or(1),
            _ => 1,
        };
        out.push((name.clone(), count));
    }
    out
}

fn string(object: &Object, key: &str) -> Option<String> {
    match object.get(key) {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    }
}
