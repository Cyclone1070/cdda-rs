//! Uncraft recipes, against the reference's own list of them.
//!
//! `corpus/uncraft/all.json` is `--dump-uncraft`: every uncraft recipe the reference holds after loading the same two directories, asked the way the game asks it -
//! `recipe_dictionary::get_uncraft( typeId )` once per item type. The gate is an equality over all of them, because a loader that read one member from the wrong
//! place would still produce plausible recipes.

#![allow(clippy::expect_used, clippy::panic)]

use cdda_content::uncraft;
use cdda_json::Value;
use std::collections::BTreeMap;

/// What the dump says about one recipe: how long it takes, and what it needs.
type Recorded = (
    i64,
    Vec<Vec<(String, i32)>>,
    Vec<Vec<(String, i32)>>,
    Vec<Vec<(String, i32, i32)>>,
);

/// The dump, keyed by the item the recipe takes apart.
fn recorded() -> BTreeMap<String, Recorded> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(root.join("corpus/uncraft/all.json")).expect("the dump");
    let value: Value = cdda_json::parse(&bytes).expect("the dump parses");
    let Value::Object(root) = value else {
        panic!("the dump is an object")
    };
    let Some(Value::Array(recipes)) = root.get("recipes") else {
        panic!("the dump has a recipe list")
    };
    let mut out = BTreeMap::new();
    for entry in recipes {
        let Value::Object(record) = entry else {
            panic!("a recipe is an object")
        };
        let time = int_of(record, "time_moves");
        out.insert(
            text_of(record, "result"),
            (
                time,
                pairs(record.get("components").unwrap_or(&Value::Null)),
                pairs(record.get("tools").unwrap_or(&Value::Null)),
                triples(record.get("qualities").unwrap_or(&Value::Null)),
            ),
        );
    }
    out
}

fn text_of(object: &cdda_json::Object, key: &str) -> String {
    match object.get(key) {
        Some(Value::Str(text)) => text.clone(),
        other => panic!("{key} is a string, got {other:?}"),
    }
}

fn int_of(object: &cdda_json::Object, key: &str) -> i64 {
    match object.get(key) {
        Some(Value::Int(number)) => *number,
        other => panic!("{key} is a number, got {other:?}"),
    }
}

/// The dump's `[{"item": id, "count": n}]` groups.
fn pairs(value: &Value) -> Vec<Vec<(String, i32)>> {
    let Value::Array(groups) = value else {
        return Vec::new();
    };
    groups
        .iter()
        .map(|group| {
            let Value::Array(entries) = group else {
                panic!("a group")
            };
            entries
                .iter()
                .map(|entry| {
                    let Value::Object(alternative) = entry else {
                        panic!("an alternative")
                    };
                    (
                        text_of(alternative, "item"),
                        i32::try_from(int_of(alternative, "count")).expect("a count"),
                    )
                })
                .collect()
        })
        .collect()
}

/// The dump's `[{"quality": id, "level": n, "count": n}]` groups.
fn triples(value: &Value) -> Vec<Vec<(String, i32, i32)>> {
    let Value::Array(groups) = value else {
        return Vec::new();
    };
    groups
        .iter()
        .map(|group| {
            let Value::Array(entries) = group else {
                panic!("a group")
            };
            entries
                .iter()
                .map(|entry| {
                    let Value::Object(alternative) = entry else {
                        panic!("an alternative")
                    };
                    (
                        text_of(alternative, "quality"),
                        i32::try_from(int_of(alternative, "level")).expect("a level"),
                        i32::try_from(int_of(alternative, "count")).expect("a count"),
                    )
                })
                .collect()
        })
        .collect()
}

#[test]
fn every_explicit_uncraft_recipe_loads_with_the_time_and_requirements_the_reference_gives_it() {
    let dirs = crate::corpus::dirs();
    let args: Vec<&std::path::Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
    let loaded = uncraft::load_paths(&args).expect("uncraft loads");
    let recorded = recorded();
    // **The reference's dictionary is bigger than its `uncraft` objects**, and this test is about the objects: `finalize` copies every reversible craft recipe into it
    // (`recipe_dictionary.cpp:738-752`) and makes a pulp recipe for every book with volume (`:754-770`), which together add 1,596 entries. Those two rules are the next
    // slice; what is pinned here is the explicit half, entry for entry.
    assert_eq!(
        recorded.len(),
        2_925,
        "the reference's dictionary holds 2,925 uncraft entries"
    );
    assert_eq!(
        loaded.len(),
        1_337,
        "the data defines 1,337 uncraft objects with a result"
    );
    let mut compared = 0;
    let mut unreachable = Vec::new();
    let mut mismatched = Vec::new();
    for entry in &loaded {
        let Some(expected) = recorded.get(&entry.result) else {
            unreachable.push(entry.result.clone());
            continue;
        };
        compared += 1;
        let actual = (
            entry.time,
            entry.components.clone(),
            entry.tools.clone(),
            entry.qualities.clone(),
        );
        if &actual != expected {
            mismatched.push((entry.result.clone(), actual, expected.clone()));
        }
    }
    // **One entry is known to differ, and it is named rather than tolerated**: `rake` asks for `wire`, which the reference **migrates** to `lc_wire`
    // (`data/json/obsoletion_and_migration_0.I/migration_items.json:1956-1958`). Item migrations are a data type the port has not loaded yet - 631 of them - and this is the
    // one place in the uncraft data where one shows. The assertion is the exact set, so the day migrations land this line fails and the note comes out.
    let names: Vec<&str> = mismatched
        .iter()
        .map(|(result, _, _)| result.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["rake"],
        "the only entries that differ are the ones a migration rewrites"
    );
    for (result, actual, expected) in &mismatched {
        let _ = (actual, expected, result);
    }
    // **Eight objects name items the loaded data does not define**, because they live in a mod's uncraft file while the item lives in the same mod - the reference
    // holds the recipe but can never reach it, since a disassembly asks `get_uncraft` of an item type it has. The port keeps the recipes and says so.
    assert_eq!(
        unreachable.len(),
        8,
        "eight entries are mod-only: {unreachable:?}"
    );
    assert_eq!(compared, 1_329, "the rest are compared, entry for entry");
    assert_eq!(
        recorded.len() - compared,
        1_596,
        "and the dictionary's remaining entries are the two derivation rules the port has not built"
    );
}

/// **The dictionary, not just its objects.**
///
/// Reference: `recipe_dictionary::finalize` (`recipe_dictionary.cpp:715-770`) adds two kinds of entry the data does not state - a reversible craft recipe copied in under what
/// it makes, and a pulp recipe for every book with volume. The dump is asked the way the game asks it (`get_uncraft` per item type), so this is the dictionary a disassembly
/// would actually look in.
#[test]
fn the_dictionary_holds_the_derived_entries_the_reference_derives() {
    let dirs = crate::corpus::dirs();
    let args: Vec<&std::path::Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
    let explicit = uncraft::load_paths(&args).expect("uncraft loads");
    let items = crate::corpus::items_loaded();
    let groups = cdda_content::requirements::load_paths(&args).expect("requirement groups load");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(root.join("corpus/recipes.json")).expect("the recipes dump");
    let value = cdda_json::parse(&bytes).expect("valid JSON");
    let (recipes, _) = cdda_content::recipes::from_dump(&value).expect("the dump is a recipe dump");
    let dictionary = uncraft::build(&explicit, &recipes, &items, &groups);
    let recorded = recorded();
    assert_eq!(
        recorded.len(),
        2_925,
        "the reference's dictionary holds 2,925 entries"
    );
    // **The port's dictionary is eight entries larger**, and they are the same eight the explicit test names: objects whose item lives in a mod.
    assert_eq!(
        dictionary.len(),
        recorded.len() + 8,
        "the port keeps the eight unreachable objects"
    );
    let mut missing = Vec::new();
    let mut mismatched = Vec::new();
    for (result, expected) in &recorded {
        let Some(entry) = dictionary.get(result) else {
            missing.push(result.clone());
            continue;
        };
        let actual = (
            entry.time,
            entry.components.clone(),
            entry.tools.clone(),
            entry.qualities.clone(),
        );
        if &actual != expected {
            mismatched.push(result.clone());
        }
    }
    assert!(missing.is_empty(), "{} missing: {missing:?}", missing.len());
    // **The one entry a migration rewrites**, exactly as in the explicit half.
    assert_eq!(
        mismatched,
        vec!["rake".to_owned()],
        "the only entries that differ are the ones a migration rewrites"
    );
}
