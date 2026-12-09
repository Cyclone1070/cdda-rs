#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

//! The limb score types load, with the two flags that decide which adjustments apply.

use cdda_content::limb_scores::load_dump;
use cdda_json::{Value, parse};

fn the_dump() -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text =
        std::fs::read_to_string(root.join("limb_score_types.json")).expect("the limb score dump");
    parse(text.as_bytes()).expect("the dump is JSON")
}

/// **Every limb score the reference knows loads**, and the flags are not uniform: lifting is moved by wounds and **not** by encumbrance, balance the other way round.
///
/// That asymmetry is the whole point of this data. A port that applied both adjustments to every score - the obvious simplification - would make a survivor weaker at carrying
/// the moment they put a coat on, and would make a wounded survivor better balanced.
#[test]
fn the_limb_scores_carry_the_two_flags_that_differ() {
    let scores = load_dump(&the_dump()).expect("the dump loads");
    assert_eq!(scores.len(), 15, "**every score the reference knows**");
    let score = |id: &str| {
        scores
            .iter()
            .find(|score| score.id == id)
            .unwrap_or_else(|| panic!("a {id} score"))
    };
    assert!(score("manip").affected_by_wounds);
    assert!(score("manip").affected_by_encumb);
    assert_eq!(score("manip").name, "Manipulation");
    assert!(score("lift").affected_by_wounds, "a wound weakens a lift");
    assert!(
        !score("lift").affected_by_encumb,
        "**a coat does not make you worse at carrying**"
    );
    assert!(
        !score("balance").affected_by_wounds,
        "**a wound does not move balance**"
    );
    assert!(score("balance").affected_by_encumb);
    assert_eq!(
        scores
            .iter()
            .filter(|score| !score.affected_by_encumb)
            .map(|score| score.id.as_str())
            .collect::<Vec<_>>(),
        vec!["lift", "consume_solid", "consume_liquid"],
        "**exactly three scores ignore encumbrance**"
    );
}

/// **A dump with no scores array is refused**, not read as nothing.
#[test]
fn a_wrong_dump_is_refused() {
    let some_other_dump =
        parse(br#"{"harness": "limb_scores", "version": 1, "scores": 3}"#).expect("this is JSON");
    assert!(load_dump(&some_other_dump).is_err());
}
