//! **The sub-parts and their parents**: the one table the reference cannot dump, read from the corpus its own data file generates.
//!
//! Reference: `sub_body_part_type` (`subbodypart.h:33-70`). A sub-part has **no hit points of its own** - `Character::deal_damage` takes `hurt->main_part` (`character.cpp:8299`) - so the link this
//! table carries is the whole reason it exists.

#![allow(clippy::expect_used, clippy::panic)]

use cdda_content::sub_body_parts::SubBodyPart;
use cdda_json::{Value, parse};
use std::path::Path;

fn loaded() -> Vec<SubBodyPart> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/sub-body-parts.json");
    let text = std::fs::read(path).expect("the sub-part corpus exists");
    let value = parse(&text).expect("the corpus is valid JSON");
    let Value::Object(root) = value else {
        panic!("the corpus root is not an object");
    };
    let Some(Value::Array(parts)) = root.get("parts") else {
        panic!("the corpus has parts");
    };
    let parts = cdda_content::sub_body_parts::load_objects(parts).expect("the corpus loads");
    assert_eq!(parts.len(), 56, "**every sub-part in the pin**");
    parts
}

fn part<'a>(parts: &'a [SubBodyPart], id: &str) -> &'a SubBodyPart {
    parts
        .iter()
        .find(|part| part.id == id)
        .unwrap_or_else(|| panic!("**the pin has {id}**"))
}

/// **A sub-part points at the main part whose health it shares**, which is the link a blow follows.
#[test]
fn a_sub_part_belongs_to_its_parent() {
    let parts = loaded();
    assert_eq!(
        part(&parts, "arm_upper_r").parent,
        "arm_r",
        "**the upper arm's health is the arm's**"
    );
    assert_eq!(part(&parts, "arm_upper_l").parent, "arm_l");
    assert_eq!(part(&parts, "torso_hanging_front").parent, "torso");
}

/// **The torso has secondary locations and a limb does not**: `secondary` marks a part that is in addition to the normal limb parts rather than one of them.
#[test]
fn the_torso_has_places_for_things_to_hang() {
    let parts = loaded();
    assert!(
        part(&parts, "torso_hanging_front").secondary,
        "**a hanging location**"
    );
    assert!(
        !part(&parts, "arm_upper_r").secondary,
        "**and an upper arm is not**"
    );
}

/// **`side` is what the data spells**, and the two arms answer differently - which is how a left-hand cut and a right-hand cut reach the same parent from different ids.
#[test]
fn a_sub_part_knows_its_side() {
    let parts = loaded();
    assert_eq!(part(&parts, "arm_upper_r").side, "RIGHT");
    assert_eq!(part(&parts, "arm_upper_l").side, "LEFT");
    assert_eq!(part(&parts, "torso_hanging_front").side, "BOTH");
    assert_eq!(
        part(&parts, "arm_upper_r").max_coverage,
        40,
        "**and how much of it a covering can reach**"
    );
}
