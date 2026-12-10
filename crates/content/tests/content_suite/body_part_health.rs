//! **The body-part table carries the links and figures the health rules ask for**: `vital`, `mend_rate` and `mend_limb`.
//!
//! Rounds 254 to 257 each took one of these from the caller because the anatomy dump did not carry it. It does now - the writer in `oracle/src/src/harness.cpp` states all three per part -
//! and the pin answers more than the game's JSON alone would suggest:
//!
//! - **three parts are vital**: `torso`, `big_head`, `head`;
//! - **`debug_tail` is the only part with `MEND_LIMB`**, and the only one that mends at a hundred;
//! - **five parts do not mend at all**: the two prosthetics and the two pegs (`mend_rate` 0.0) and `debug_tail`'s opposite number is not among them - a prosthetic leg is a limb that will never heal
//!   because a machine does not mend.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use cdda_content::body_parts::BodyPartType;
use cdda_json::{Value, parse};
use std::path::Path;

fn loaded() -> Vec<BodyPartType> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/anatomy.json");
    let text = std::fs::read(path).expect("the anatomy dump exists");
    let value = parse(&text).expect("the dump is valid JSON");
    let Value::Object(root) = value else {
        panic!("the dump's root is not an object");
    };
    let Some(Value::Array(parts)) = root.get("parts") else {
        panic!("the dump has no parts");
    };
    let parts = cdda_content::body_parts::load_objects(parts).expect("the dump loads");
    assert_eq!(parts.len(), 35, "**the pin's body parts**");
    parts
}

fn part<'a>(parts: &'a [BodyPartType], id: &str) -> &'a BodyPartType {
    parts
        .iter()
        .find(|part| part.id == id)
        .unwrap_or_else(|| panic!("**the pin has {id}**"))
}

/// **Three parts in the pin are vital**, and losing any of them loses the body.
#[test]
fn only_three_parts_are_vital() {
    let parts = loaded();
    let vital: Vec<&str> = parts
        .iter()
        .filter(|part| part.vital)
        .map(|part| part.id.as_str())
        .collect();
    assert_eq!(
        vital,
        vec!["torso", "big_head", "head"],
        "**the torso and the two heads**"
    );
}

/// **A part that states no `mend_rate` mends at one**, and the pin states another for six parts: `debug_tail` at a hundred, and the prosthetics and pegs at **zero** - a machine limb does not mend.
#[test]
fn a_prosthetic_never_mends() {
    let parts = loaded();
    assert_eq!(part(&parts, "arm_r").mend_rate, 1.0, "**the default**");
    assert_eq!(
        part(&parts, "debug_tail").mend_rate,
        100.0,
        "**the debug limb**"
    );
    for id in [
        "leg_prosthetic_r",
        "leg_prosthetic_l",
        "leg_peg_r",
        "leg_peg_l",
    ] {
        assert_eq!(part(&parts, id).mend_rate, 0.0, "**{id} never mends**");
    }
}

/// **`MEND_LIMB` belongs to `debug_tail` alone**: the flag waives the splint for one part, and it does not leak to its neighbours.
#[test]
fn only_the_debug_limb_waives_the_splint() {
    let parts = loaded();
    let exempt: Vec<&str> = parts
        .iter()
        .filter(|part| part.mend_limb)
        .map(|part| part.id.as_str())
        .collect();
    assert_eq!(
        exempt,
        vec!["debug_tail"],
        "**one part, and it is the debug one**"
    );
}

/// **A part that states none of the three reads as the reference's defaults**: mends at one, not vital, no `MEND_LIMB` waiver. The corpus cannot show this - the dump states every field on
/// every part, because the writer asks the reference rather than copying the JSON - so this is hand-built, and it is the case that keeps the defaults from being dead code.
#[test]
fn a_part_that_states_nothing_takes_the_defaults() {
    let text = r#"{"id":"made_up","name":"made up","hit_size":1.0,"hit_difficulty":1.0}"#;
    let Value::Object(object) = parse(text.as_bytes()).expect("the hand-built prototype") else {
        panic!("a prototype is an object");
    };
    let part = cdda_content::body_parts::read_prototype(&object).expect("it reads");
    assert_eq!(
        part.mend_rate, 1.0,
        "**one, which is `bodypart.cpp:315`'s default**"
    );
    assert!(!part.vital, "**not vital**");
    assert!(!part.mend_limb, "**and no waiver**");
}
