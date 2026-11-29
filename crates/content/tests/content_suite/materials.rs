//! Materials against the reference's own resolve.
//!
//! The oracle is `corpus/prototypes/materials.json`: every material after the
//! reference loaded its files, with the numeric fields a port can get wrong
//! silently - density, chip resistance, the breathability rating, and the three
//! heat constants.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cdda_content::materials;
use cdda_json::{Value, parse};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn a_material_takes_its_numbers_and_its_breathability_rating() {
    let dir = std::env::temp_dir().join("cdda-material-fixture");
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(
        dir.join("materials.json"),
        r#"[
        {
          "type": "material",
          "id": "test_cloth",
          "name": "cloth",
          "density": 3,
          "chip_resist": 4,
          "breathability": "good",
          "specific_heat_liquid": 1.5,
          "specific_heat_solid": 1.25,
          "latent_heat": 200
        }
        ]"#,
    )
    .expect("fixture");
    let loaded = materials::load_paths(&[&dir]).expect("fixture loads");
    let cloth = loaded
        .iter()
        .find(|entry| entry.id == "test_cloth")
        .expect("prototype");
    assert_eq!(cloth.name, "cloth");
    assert!((cloth.density - 3.0).abs() < f64::EPSILON);
    assert_eq!(cloth.chip_resist, 4);
    // "good" is rated 80, not the enum ordinal 3.
    assert_eq!(cloth.breathability, 80);
    assert!((cloth.specific_heat_liquid - 1.5).abs() < f64::EPSILON);
    assert!((cloth.latent_heat - 200.0).abs() < f64::EPSILON);
}

#[test]
fn every_material_matches_the_reference() {
    let text =
        std::fs::read_to_string(root().join("corpus/prototypes/materials.json")).expect("artifact");
    let value = parse(text.as_bytes()).expect("parses");
    let Value::Object(root_object) = value else {
        panic!("root")
    };
    let Some(Value::Array(entries)) = root_object.get("prototypes") else {
        panic!("prototypes")
    };
    let loaded = crate::corpus::materials_loaded();
    println!(
        "loaded {} materials, reference has {}",
        loaded.len(),
        entries.len()
    );
    let mut mismatches = Vec::new();
    for entry in entries {
        let Value::Object(object) = entry else {
            continue;
        };
        let text_of = |member: &str| match object.get(member) {
            Some(Value::Str(value)) => value.clone(),
            _ => String::new(),
        };
        let number_of = |member: &str| match object.get(member) {
            Some(Value::Float(value)) => *value,
            #[allow(clippy::cast_precision_loss)]
            Some(Value::Int(value)) => *value as f64,
            _ => 0.0,
        };
        let id = text_of("id");
        let Some(ours) = loaded.iter().find(|material| material.id == id) else {
            mismatches.push(format!("{id}: missing"));
            continue;
        };
        if ours.name != text_of("name") {
            mismatches.push(format!(
                "{id}: name {:?} != {:?}",
                ours.name,
                text_of("name")
            ));
        }
        for (field, value) in [
            ("density", ours.density),
            ("specific_heat_liquid", ours.specific_heat_liquid),
            ("specific_heat_solid", ours.specific_heat_solid),
            ("latent_heat", ours.latent_heat),
        ] {
            if (value - number_of(field)).abs() > 1e-4 {
                mismatches.push(format!("{id}: {field} {value} != {}", number_of(field)));
            }
        }
        let integer_of = |member: &str| match object.get(member) {
            Some(Value::Int(value)) => i32::try_from(*value).unwrap_or(i32::MAX),
            _ => 0,
        };
        if ours.chip_resist != integer_of("chip_resist") {
            mismatches.push(format!(
                "{id}: chip_resist {} != {}",
                ours.chip_resist,
                integer_of("chip_resist")
            ));
        }
        if ours.breathability != integer_of("breathability") {
            mismatches.push(format!(
                "{id}: breathability {} != {}",
                ours.breathability,
                integer_of("breathability")
            ));
        }
    }
    println!("{} mismatches", mismatches.len());
    for line in mismatches.iter().take(15) {
        println!("  {line}");
    }
    assert!(mismatches.is_empty(), "{} mismatches", mismatches.len());
}

fn load() -> Vec<materials::Material> {
    crate::corpus::materials_loaded()
}

#[test]
fn materials_carry_what_a_fire_needs_at_each_intensity() {
    // Every material describes three intensities of burning, and the numbers climb with intensity
    // for anything that actually burns - which is the shape the fire processor relies on.
    let all = load();
    assert_eq!(all.len(), 193, "materials");
    // 109 of 193 materials carry `burn_data` in the data; the rest are filled with defaults by the
    // reference at load time, which the port does not reproduce yet - recorded in the ledger.
    let with_burn = all
        .iter()
        .filter(|material| !material.burn.is_empty())
        .count();
    assert_eq!(with_burn, 109, "materials that describe burning");
    for material in all.iter().filter(|material| !material.burn.is_empty()) {
        assert_eq!(
            material.burn.len(),
            3,
            "{} must describe three intensities",
            material.id
        );
        assert!(
            material
                .burn
                .iter()
                .all(|burn| (1..=3).contains(&burn.intensity)),
            "{}: intensities are 1, 2, 3",
            material.id
        );
    }
    let wood = all.iter().find(|m| m.id == "wood").expect("wood exists");
    let fuel: Vec<f64> = wood.burn.iter().map(|burn| burn.fuel).collect();
    assert_eq!(fuel, vec![1.0, 2.0, 3.0], "wood fuels harder fires");
    assert!(
        wood.burn.iter().all(|burn| !burn.immune),
        "and always burns"
    );
}

#[test]
fn exactly_one_material_refuses_to_burn_at_all() {
    let all = load();
    let immune: Vec<&str> = all
        .iter()
        .filter(|m| !m.burn.is_empty() && m.burn.iter().all(|burn| burn.immune))
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(immune, vec!["nomex"], "only nomex is fireproof throughout");
}

#[test]
fn burn_products_are_read_for_the_materials_that_have_them() {
    let all = load();
    let with_products: Vec<&str> = all
        .iter()
        .filter(|material| !material.burn_products.is_empty())
        .map(|material| material.id.as_str())
        .collect();
    assert_eq!(with_products.len(), 64, "the reference dumps 64 of 193");
    let wood = all
        .iter()
        .find(|material| material.id == "wood")
        .expect("wood");
    assert_eq!(wood.burn_products.first(), Some(&("ash".to_owned(), 0.018)));
}

/// **The fuel's energy comes as a string with a unit.** Reference: `fuel_data::energy` is a `units::energy` loaded by `assign`, and the data writes `"1000 kJ"`.
#[test]
fn a_fuel_s_energy_is_a_number_and_a_unit() {
    let energy = cdda_content::materials::fuel_energy_j;
    assert_eq!(
        energy("1000 kJ"),
        Some(1_000_000.0),
        "**1,000 kJ is a megajoule**"
    );
    assert_eq!(energy("2 MJ"), Some(2_000_000.0), "and MJ is a million");
    assert_eq!(
        energy(" 500 J "),
        Some(500.0),
        "and J is a joule, spaces trimmed"
    );
    assert_eq!(
        energy("1000 furlongs"),
        None,
        "an unknown unit is not guessed"
    );
    assert_eq!(energy("1000"), None, "and neither is a bare number");
}

/// **A charge of diesel carries 28,640 joules.** Reference: `item::fuel_energy` - the material's energy per millilitre times one charge's share of the item's volume,
/// divided by 1,000 last. Diesel's item is `200ml` over `count: 250`, so a charge is 0.8 ml and 35,800,000 J/ml × 0.8 / 1,000 is 28,640.
#[test]
fn a_charge_of_diesel_carries_the_energy_of_eight_tenths_of_a_ml() {
    let per_charge = cdda_content::materials::fuel_energy_per_charge;
    let energy = per_charge(35_800_000.0, 200, 250).expect("diesel is a fuel");
    assert!(
        (energy - 28_640.0).abs() < 1e-6,
        "**35,800,000 J/ml times 0.8 ml is 28,640 J a charge: {energy}**"
    );
    assert_eq!(
        per_charge(35_800_000.0, 0, 250),
        None,
        "no volume, no charge"
    );
    assert_eq!(
        per_charge(35_800_000.0, 200, 0),
        None,
        "no count, no charge"
    );
}

/// **The data says what patches each material, and how hard it is to patch.**
///
/// Reference: `material_type::repaired_with` and `repair_difficulty` (`material.h:135,143`), read by `repair_item_actor::handle_components` (`iuse_actor.cpp:3165-3203`) and
/// `find_repair_difficulty` (`:3247-3260`). **Counts prove non-vacuity**: 61 of the dump's 193 materials name a patch, and 60 of those differ from the default difficulty of ten -
/// a reader that dropped the fields would read as zero patches and every difficulty at ten.
#[test]
fn the_data_s_says_what_patches_a_material() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/materials.json");
    let text = std::fs::read_to_string(path).expect("the materials dump exists");
    let value = cdda_json::parse(text.as_bytes()).expect("the dump is valid JSON");
    let materials = cdda_content::materials::from_dump(&value).expect("the dump loads");
    let patched = materials
        .iter()
        .filter(|material| material.repaired_with != "null")
        .count();
    assert_eq!(
        patched,
        61,
        "**61 of the {} materials name a patch**",
        materials.len()
    );
    let defined = materials
        .iter()
        .filter(|material| material.repaired_with != "null" && material.repair_difficulty != 10)
        .count();
    assert_eq!(
        defined, 60,
        "**and 60 of the 61 state a difficulty of their own**"
    );
    // **Cotton is patched with the patchwork a tailor makes of it**, which is the pair a survivor's first repair uses - not with a raw rag, and the data says which.
    let cotton = materials
        .iter()
        .find(|material| material.id == "cotton")
        .expect("cotton");
    assert_eq!(
        cotton.repaired_with, "cotton_patchwork",
        "**cotton is patched with cotton patchwork**"
    );
    assert!(
        cotton.repair_difficulty > 0,
        "**and states how hard that is**: {}",
        cotton.repair_difficulty
    );
}
