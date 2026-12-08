#![allow(clippy::expect_used, clippy::indexing_slicing)]

//! The body parts dump loads, and a wrong dump is refused.

use cdda_content::bodyparts::load_dump;
use cdda_json::{Value, parse};

fn the_dump() -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = std::fs::read_to_string(root.join("bodyparts.json")).expect("the body parts dump");
    parse(&text).expect("the dump is JSON")
}

/// **Every body part the reference knows loads**, and the two numbers a limb score is adjusted by come through: the torso takes six of encumbrance before its score falls, the
/// head ten, and the limit is where the limb stops contributing.
#[test]
fn the_body_parts_load_with_the_encumbrance_they_take() {
    let parts = load_dump(&the_dump()).expect("the dump loads");
    assert_eq!(parts.len(), 35, "**every part the reference knows**");
    let torso = parts
        .iter()
        .find(|part| part.id == "torso")
        .expect("a torso");
    assert_eq!(torso.encumbrance_threshold, 6);
    assert_eq!(torso.encumbrance_limit, 100);
    assert_eq!(torso.base_hp, 60);
    assert_eq!(torso.main_part, "torso");
    assert_eq!(torso.connected_to, "head");
    let head = parts.iter().find(|part| part.id == "head").expect("a head");
    assert_eq!(head.encumbrance_threshold, 10);
    assert!(head.flags.iter().any(|flag| flag == "LIMB_UPPER"));
    assert_eq!(head.hit_size, 4.0);
    assert_eq!(head.hit_difficulty, 1.2);
    assert_eq!(head.limb_types, vec![("head".to_owned(), 1.0)]);
}

/// **A dump with no types array is refused**, not read as an empty body: a loader that answered "no parts" would make every limb score zero and every rule that reads one
/// quietly wrong.
#[test]
fn a_wrong_dump_is_refused() {
    let some_other_dump =
        parse(r#"{"harness": "armor", "version": 1, "types": 7}"#).expect("this is JSON");
    assert!(load_dump(&some_other_dump).is_err());
}
