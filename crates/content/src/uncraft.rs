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

/// **The dictionary a disassembly looks a type up in**: the explicit entries, plus the two rules the reference's `finalize` runs to add more
/// (`recipe_dictionary.cpp:715-770`).
///
/// 1. **A reversible craft recipe is its own uncraft recipe** (`:738-752`): when the recipe says `"reversible": true` and no explicit entry exists for what it makes, the
///    recipe itself is copied in, with the recipe's requirements and either the recipe's time or the time the `reversible` object states.
/// 2. **A book with volume can be pulped** (`:754-770`): every book type with no entry gets one whose requirements are the `uncraft_book` group **scaled by its page
///    count**, `pages = volume / 12.5 ml`, and whose time is `pages * 10` moves.
///
/// The pieces are passed in rather than loaded here, because the port's recipes come from the reference's own dump (`recipes::from_dump`) while its items and
/// requirement groups come from the data: a loader that picked one source for both would be a second source of truth about what a recipe is.
/// The dictionary's two derivation rules, over an already-loaded world.
#[must_use]
pub fn build(
    explicit: &[Uncraft],
    recipes: &[crate::recipes::Recipe],
    items: &[crate::items::ItemType],
    groups: &std::collections::BTreeMap<String, crate::requirements::RequirementData>,
) -> std::collections::BTreeMap<String, Uncraft> {
    let mut out: std::collections::BTreeMap<String, Uncraft> = std::collections::BTreeMap::new();
    for entry in explicit {
        out.insert(entry.result.clone(), entry.clone());
    }
    let subtypes = std::collections::BTreeMap::new();
    // **Rule one: reversible recipes.** The order matters - an explicit entry always wins, which is the reference's `!recipe_dict.uncraft.count( uncraft_id )`.
    for recipe in recipes {
        if !recipe.reversible || out.contains_key(&recipe.result) {
            continue;
        }
        let data = crate::requirements::RequirementData {
            components: recipe
                .components
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|component| (component.item.clone(), component.count, false))
                        .collect()
                })
                .collect(),
            tools: recipe
                .tools
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|tool| (tool.item.clone(), tool.count, false))
                        .collect()
                })
                .collect(),
            qualities: recipe
                .qualities
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|quality| (quality.quality.clone(), quality.level, quality.count))
                        .collect()
                })
                .collect(),
        };
        let expanded = data.expand_nested(groups, &subtypes);
        out.insert(
            recipe.result.clone(),
            Uncraft {
                result: recipe.result.clone(),
                // The reference keeps the recipe's own time unless the `reversible` object stated one.
                time: if recipe.uncraft_time > 0 {
                    recipe.uncraft_time
                } else {
                    recipe.time_moves
                },
                components: plain(&expanded.components),
                tools: plain(&expanded.tools),
                qualities: expanded.qualities,
            },
        );
    }
    // **Rule two: a book can be pulped.** `pages = volume / 12.5 ml`, truncated, and the `uncraft_book` group supplies the paper.
    if let Some(pulp) = groups.get("uncraft_book") {
        for item in items {
            if item.book.is_none() || item.volume <= 0 || out.contains_key(&item.id) {
                continue;
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a page count, and the volume is already known positive"
            )]
            let pages = (f64::from(i32::try_from(item.volume).unwrap_or(i32::MAX)) / 12.5) as i32;
            let scaled = pulp.scaled(pages);
            out.insert(
                item.id.clone(),
                Uncraft {
                    result: item.id.clone(),
                    time: i64::from(pages) * 10,
                    components: plain(&scaled.components),
                    tools: plain(&scaled.tools),
                    qualities: scaled.qualities,
                },
            );
        }
    }
    out
}

/// Requirement groups in the dictionary's `(item, count)` shape.
fn plain(groups: &[Vec<(String, i32, bool)>]) -> Vec<Vec<(String, i32)>> {
    groups
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|(id, count, _nested)| (id.clone(), *count))
                .collect()
        })
        .collect()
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
