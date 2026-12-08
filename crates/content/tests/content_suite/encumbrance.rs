#![allow(clippy::expect_used, clippy::indexing_slicing)]

//! **The armor data reaches the port**, and a hoodie proves it: three portions, the torso one going from six to twelve when its pockets fill.

/// **A hoodie covers the torso and both arms**, and its torso portion carries the two encumbrance numbers that are not the same.
///
/// Reference: `armor_portion_data` (`src/itype.h:337-400`), and the `max_encumber` finalize (`src/item_factory.cpp:1013-1025`) that turns the data's `-1` into the
/// figure `item::get_encumber` reads. **Counts prove non-vacuity**: the dump carries 2,932 armored types in 7,029 portions, so a loader that read nothing would fail
/// the hoodie and one that read the wrong file would fail the totals.
#[test]
fn a_hoodie_encumbers_six_and_twelve_when_full() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/items/armor.json");
    let Ok(text) = std::fs::read(path) else {
        eprintln!("skipped: the armor dump is not in this checkout");
        return;
    };
    let value = cdda_json::parse(&text).expect("the armor dump parses as JSON");
    let types = cdda_content::encumbrance::load_dump(&value).expect("the armor dump loads");
    assert_eq!(
        types.len(),
        2_932,
        "**every armored type**, as the dump counts them"
    );
    let portions: usize = types.iter().map(|armor| armor.portions.len()).sum();
    assert_eq!(portions, 7_029, "and every portion");
    let hoodie = types
        .iter()
        .find(|armor| armor.id == "hoodie")
        .expect("a hoodie");
    assert_eq!(hoodie.portions.len(), 3, "torso, arm_l, arm_r");
    let torso = hoodie
        .portions
        .iter()
        .find(|portion| portion.covers == ["torso"])
        .expect("the torso portion");
    assert_eq!(
        (torso.encumber, torso.max_encumber),
        (6, 12),
        "**six, and twelve when full**"
    );
    assert_eq!(torso.coverage, 95);
    assert!((torso.volume_encumber_modifier - 1.0).abs() < f32::EPSILON);
}

/// **A dump that is not an armor dump is refused**, so a wrong path cannot read as an empty table.
#[test]
fn a_wrong_dump_is_refused() {
    let value = cdda_json::parse(b"{\"harness\":\"guns\",\"guns\":[]}").expect("some JSON");
    let error = cdda_content::encumbrance::load_dump(&value).expect_err("not an armor dump");
    assert!(error.contains("types"), "{error}");
}
