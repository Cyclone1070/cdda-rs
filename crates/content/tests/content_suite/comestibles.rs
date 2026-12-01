//! The comestible slot, against the reference's own resolved copy.
//!
//! `corpus/items/comestibles.json` is `--dump-comestibles`: every item type with a comestible slot, with the slot read out of the reference after finalisation. Two
//! things in it cannot be recovered from the JSON, which is why the recording exists:
//!
//! * `calories` is stored **multiplied by 1,000** (`src/item_factory.cpp:460`), so the data's `"calories": 26` is 26,000 here;
//! * `nutr` is **derived**, `kcal / ( 2500 / 288 )` in `float` (`src/itype.h:231-239`), so a port that divided in `f64` would disagree on some values.
//!
//! And one rule about inheritance the recording pins: the slot **merges** on `copy-from` rather than replacing, because `load_slot` reuses the parent's object
//! (`src/item_factory.cpp:2859-2868`).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]

use cdda_content::items::load_paths;
use cdda_json::Value;
use std::collections::BTreeMap;

fn recorded() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/items/comestibles.json");
    let bytes =
        std::fs::read(&path).unwrap_or_else(|_| panic!("the recording at {}", path.display()));
    cdda_json::parse(&bytes).expect("valid json")
}

/// A `{ name: float }` member, at the **`float`** precision the reference stores: `%.6g` in the recording turns `0.1f` back into `0.1`, so comparing in `f64` would
/// report a difference on every value that is not exact in binary.
fn float_map<'a>(entry: &'a cdda_json::Object, key: &str) -> BTreeMap<&'a str, f32> {
    match entry.get(key) {
        Some(Value::Object(map)) => map
            .members()
            .iter()
            .map(|(name, value)| match value {
                Value::Int(number) => (name.as_str(), *number as f32),
                Value::Float(number) => (name.as_str(), *number as f32),
                other => panic!("{name}: {other:?}"),
            })
            .collect(),
        other => panic!("{key}: {other:?}"),
    }
}

/// A list joined in sorted order: the reference keeps these in a `std::set`, so the order is not part of the value.
fn sorted(names: &[String]) -> String {
    let mut names = names.to_vec();
    names.sort();
    names.join(" ")
}

fn int_map<'a>(entry: &'a cdda_json::Object, key: &str) -> BTreeMap<&'a str, i32> {
    match entry.get(key) {
        Some(Value::Object(map)) => map
            .members()
            .iter()
            .map(|(name, value)| match value {
                Value::Int(number) => (name.as_str(), i32::try_from(*number).unwrap_or(0)),
                other => panic!("{name}: {other:?}"),
            })
            .collect(),
        other => panic!("{key}: {other:?}"),
    }
}

#[test]
fn every_comestible_has_the_slot_the_reference_has() {
    let Value::Object(root) = recorded() else {
        panic!("the dump is an object")
    };
    let Some(Value::Array(types)) = root.get("types") else {
        panic!("the dump holds types")
    };
    assert_eq!(types.len(), 1_686, "every comestible prototype");
    let reference = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data");
    let dirs = [reference.join("core"), reference.join("json")];
    let paths: Vec<&std::path::Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
    let loaded: BTreeMap<String, _> = load_paths(&paths)
        .expect("the items load")
        .into_iter()
        .map(|item| (item.id.clone(), item))
        .collect();

    let number = |entry: &cdda_json::Object, key: &str| match entry.get(key) {
        Some(Value::Int(value)) => *value,
        Some(Value::Float(value)) => value.trunc() as i64,
        other => panic!("{key}: {other:?}"),
    };
    let text = |entry: &cdda_json::Object, key: &str| match entry.get(key) {
        Some(Value::Str(value)) => value.clone(),
        other => panic!("{key}: {other:?}"),
    };
    // `"outer": { "inner": "text" }`, which `rot_spawn` is.
    let inner_text = |entry: &cdda_json::Object, outer: &str, inner: &str| match entry.get(outer) {
        Some(Value::Object(object)) => text(object, inner),
        other => panic!("{outer}: {other:?}"),
    };

    let mut differing: Vec<String> = Vec::new();
    let mut per_field: BTreeMap<String, usize> = BTreeMap::new();
    let mut with_calories = 0;
    let mut with_spoilage = 0;
    let mut with_contamination = 0;
    let mut with_petfood = 0;
    let mut with_rot_spawn = 0;
    for entry in types {
        let Value::Object(entry) = entry else {
            panic!("a type")
        };
        let id = text(entry, "id");
        let Some(item) = loaded.get(&id) else {
            differing.push(format!("{id}: not loaded"));
            continue;
        };
        let Some(slot) = &item.comestible else {
            differing.push(format!("{id}: the port has no comestible slot"));
            continue;
        };
        if slot.calories() > 0 {
            with_calories += 1;
        }
        if slot.spoils_in > 0 {
            with_spoilage += 1;
        }
        let checks: [(&str, String, String); 17] = [
            (
                "comestible_type",
                slot.comestible_type.clone(),
                text(entry, "comestible_type"),
            ),
            ("tool", slot.tool.clone(), text(entry, "tool")),
            (
                "cooks_like",
                slot.cooks_like.clone(),
                text(entry, "cooks_like"),
            ),
            (
                "smoking_result",
                slot.smoking_result.clone(),
                text(entry, "smoking_result"),
            ),
            (
                "charges",
                slot.charges.to_string(),
                number(entry, "charges").to_string(),
            ),
            (
                "stack_size",
                slot.stack_size.to_string(),
                number(entry, "stack_size").to_string(),
            ),
            (
                "quench",
                slot.quench.to_string(),
                number(entry, "quench").to_string(),
            ),
            (
                "fun",
                slot.fun.to_string(),
                number(entry, "fun").to_string(),
            ),
            (
                "stim",
                slot.stim.to_string(),
                number(entry, "stim").to_string(),
            ),
            (
                "sleepiness_mod",
                slot.sleepiness_mod.to_string(),
                number(entry, "sleepiness_mod").to_string(),
            ),
            (
                "healthy",
                slot.healthy.to_string(),
                number(entry, "healthy").to_string(),
            ),
            (
                "parasites",
                slot.parasites.to_string(),
                number(entry, "parasites").to_string(),
            ),
            (
                "spoils_in",
                slot.spoils_in.to_string(),
                number(entry, "spoils_in").to_string(),
            ),
            (
                "calories",
                slot.calories().to_string(),
                number(entry, "calories").to_string(),
            ),
            (
                "monotony_penalty",
                slot.monotony_penalty.to_string(),
                number(entry, "monotony_penalty").to_string(),
            ),
            (
                "addiction_potential",
                slot.addiction_potential.to_string(),
                number(entry, "addiction_potential").to_string(),
            ),
            (
                "petfood",
                sorted(&slot.petfood),
                match entry.get("petfood") {
                    Some(Value::Array(names)) => sorted(
                        &names
                            .iter()
                            .map(|name| match name {
                                Value::Str(name) => name.clone(),
                                other => panic!("petfood: {other:?}"),
                            })
                            .collect::<Vec<String>>(),
                    ),
                    other => panic!("petfood: {other:?}"),
                },
            ),
        ];
        for (name, ours, theirs) in checks {
            if ours != theirs {
                *per_field.entry(name.to_owned()).or_default() += 1;
                differing.push(format!(
                    "{id}.{name}: the port says {ours}, the reference says {theirs}"
                ));
            }
        }
        // The three **maps**: vitamins after every mass was converted, addictions with their potentials, and the diseases it may carry.
        let ours_vitamins: BTreeMap<&str, i32> = slot
            .vitamins
            .iter()
            .map(|(id, units)| (id.as_str(), *units))
            .collect();
        let theirs_vitamins = int_map(entry, "vitamins");
        if ours_vitamins != theirs_vitamins {
            *per_field.entry("vitamins".to_owned()).or_default() += 1;
            differing.push(format!("{id}.vitamins: the port says {ours_vitamins:?}, the reference says {theirs_vitamins:?}"));
        }
        let ours_addictions: BTreeMap<&str, i32> = slot
            .addictions
            .iter()
            .map(|(id, weight)| (id.as_str(), *weight))
            .collect();
        let theirs_addictions = int_map(entry, "addictions");
        if ours_addictions != theirs_addictions {
            *per_field.entry("addictions".to_owned()).or_default() += 1;
            differing.push(format!("{id}.addictions: the port says {ours_addictions:?}, the reference says {theirs_addictions:?}"));
        }
        // The rest of the slot the recording gained: contamination, the freezing point, the primary material, and the materials the item resolved to.
        // Compared as numbers, not as text: the recording writes `0` for a whole number and `-5` for a negative one, and both parse to the same `f32`.
        let ours = f64::from(slot.freezing_point);
        let theirs = match entry.get("freezing_point") {
            Some(Value::Float(value)) => *value,
            Some(Value::Int(value)) => *value as f64,
            other => panic!("freezing_point: {other:?}"),
        };
        if (ours - theirs).abs() > f64::EPSILON {
            *per_field.entry("freezing_point".to_owned()).or_default() += 1;
            differing.push(format!(
                "{id}.freezing_point: the port says {ours}, the reference says {theirs}"
            ));
        }
        if slot.primary_material != text(entry, "primary_material") {
            *per_field.entry("primary_material".to_owned()).or_default() += 1;
            differing.push(format!(
                "{id}.primary_material: the port says {:?}, the reference says {:?}",
                slot.primary_material,
                text(entry, "primary_material")
            ));
        }
        let ours_materials: BTreeMap<&str, i32> = item
            .materials
            .iter()
            .map(|(name, portion)| (name.as_str(), *portion))
            .collect();
        let theirs_materials = int_map(entry, "materials");
        if ours_materials != theirs_materials {
            *per_field.entry("materials".to_owned()).or_default() += 1;
            differing.push(format!(
                "{id}.materials: the port says {ours_materials:?}, the reference says {theirs_materials:?}"
            ));
        }
        // `contamination`: the reference's weighted reader with a **1.0 default** (`src/item_factory.cpp:3427-3428`), so the weight is a probability, not a count.
        let ours_contamination: BTreeMap<&str, f32> = slot
            .contamination
            .iter()
            .map(|(disease, probability)| (disease.as_str(), *probability))
            .collect();
        let theirs_contamination = float_map(entry, "contamination");
        if ours_contamination != theirs_contamination {
            *per_field.entry("contamination".to_owned()).or_default() += 1;
            differing.push(format!(
                "{id}.contamination: the port says {ours_contamination:?}, the reference says {theirs_contamination:?}"
            ));
        }
        // `rot_spawn`: what crawls out of the item when it rots away (`src/itype.h:135-143`, loader `src/item.cpp:16200-16206`).
        if !slot.petfood.is_empty() {
            with_petfood += 1;
        }
        if !slot.contamination.is_empty() {
            with_contamination += 1;
        }
        let ours = (&slot.rot_spawn.monster, &slot.rot_spawn.group);
        if !slot.rot_spawn.monster.is_empty()
            && (slot.rot_spawn.monster != "mon_null" || slot.rot_spawn.group != "GROUP_NULL")
        {
            with_rot_spawn += 1;
        }
        let theirs = (
            inner_text(entry, "rot_spawn", "monster"),
            inner_text(entry, "rot_spawn", "group"),
        );
        if ours.0 != &theirs.0 || ours.1 != &theirs.1 {
            *per_field.entry("rot_spawn".to_owned()).or_default() += 1;
            differing.push(format!(
                "{id}.rot_spawn: the port says {ours:?}, the reference says {theirs:?}"
            ));
        }
        let ours = slot.nutr().to_string();
        let theirs = number(entry, "nutr").to_string();
        if ours != theirs {
            *per_field.entry("nutr".to_owned()).or_default() += 1;
            differing.push(format!(
                "{id}.nutr: the port says {ours}, the reference says {theirs}"
            ));
        }
    }
    // **Non-vacuity**: a loader that left every field at its default would still have 1,686 slots and would pass an empty corpus check. The counts are what the
    // recording holds, so a corpus that quietly shrank fails here rather than passing on fewer comparisons.
    assert!(
        with_calories > 700,
        "the corpus carries real nutrition: {with_calories}"
    );
    assert!(
        with_spoilage > 500,
        "and real spoilage times: {with_spoilage}"
    );
    assert_eq!(with_contamination, 9, "nine prototypes carry a disease");
    assert!(
        with_petfood > 50,
        "and more than fifty feed a pet: {with_petfood}"
    );
    assert_eq!(
        with_rot_spawn, 133,
        "a hundred and thirty-three spawn something when they rot"
    );
    for (field, count) in &per_field {
        let examples: Vec<&String> = differing
            .iter()
            .filter(|line| {
                line.split('.')
                    .nth(1)
                    .is_some_and(|rest| rest.starts_with(&format!("{field}:")))
            })
            .take(4)
            .collect();
        eprintln!("{field}: {count} differ, e.g. {examples:#?}");
    }
    assert!(
        differing.is_empty(),
        "{} of {} comestibles disagree, by field {per_field:?}; the first twelve are {:#?}",
        differing.len(),
        types.len(),
        differing.get(..12).unwrap_or(&differing)
    );
}

/// **A rotten egg names the chick it hatches.** Reference: `rot_spawn_data::deserialize` (`src/item.cpp:16200-16206`): `monster` and `group` default to their
/// null ids and `chance` to zero, and the data's chicken egg states `{"monster": "mon_chicken_chick", "chance": 70}`.
#[test]
fn a_rotten_egg_names_the_chick_it_hatches() {
    let value = cdda_json::parse(
        br#"{"type":"ITEM","subtypes":["COMESTIBLE"],"id":"egg_chicken","comestible_type":"FOOD","rot_spawn":{"monster":"mon_chicken_chick","chance":70}}"#,
    )
    .expect("valid json");
    let Value::Object(object) = value else {
        panic!("an object");
    };
    let comestible = cdda_content::comestible::read(&object, None, &BTreeMap::new())
        .expect("the slot reads")
        .expect("it is a comestible");
    assert_eq!(comestible.rot_spawn_monster, "mon_chicken_chick");
    assert!(
        (comestible.rot_spawn_chance - 70.0).abs() < 1e-9,
        "seventy percent"
    );
    assert_eq!(comestible.rot_spawn_group, "GROUP_NULL", "no group named");
}

/// **A food that names no spawn says so with the nulls**, the reference's own defaults (`src/item.cpp:16202-16204`).
#[test]
fn a_plain_apple_names_no_spawn() {
    let value = cdda_json::parse(
        br#"{"type":"ITEM","subtypes":["COMESTIBLE"],"id":"apple","comestible_type":"FOOD"}"#,
    )
    .expect("valid json");
    let Value::Object(object) = value else {
        panic!("an object");
    };
    let comestible = cdda_content::comestible::read(&object, None, &BTreeMap::new())
        .expect("the slot reads")
        .expect("it is a comestible");
    assert_eq!(comestible.rot_spawn_monster, "mon_null");
    assert_eq!(comestible.rot_spawn_group, "GROUP_NULL");
    assert!(comestible.rot_spawn_chance.abs() < 1e-9);
}
