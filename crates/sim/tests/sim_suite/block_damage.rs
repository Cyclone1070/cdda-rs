//! **What a block leaves**: the reference's per-damage-type loop, against the numbers its own comments give.
//!
//! Reference: `Character::block_hit` (`melee.cpp:2106-2140`). Three rules in order:
//!
//! 1. the score becomes `physical_block_multiplier = logarithmic_range( 0, 40, block_score )`, which is the fraction of physical damage that **survives**;
//! 2. a physical, melee-only unit is first eaten by the stance's **flat** block bonus, then multiplied by that fraction;
//! 3. a non-physical unit that armour applies to is **divided by five** - but only when the block is made with an item, and electric damage only when the item is not
//!    conductive. `no_resist` damage is untouched by any of it.
//!
//! The reference's own comment states the feel, and the port asserts it: a beginner around 10 blocks about 15%, a proficient character at 20 about 45%, an expert in the
//! high twenties about 80%.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

fn kinds() -> Vec<cdda_content::damage_types::DamageType> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/damage-types.json");
    let text = std::fs::read(&path).expect("the damage type dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::damage_types::load_dump(&value)
        .expect("the dump reads")
        .all
}

fn close(seen: f64, wanted: f64) -> bool {
    (seen - wanted).abs() < 0.01
}

/// **A hundred points of blunt damage against a score of twenty halves**, which is the reference's own "about 45%".
#[test]
fn a_proficient_block_stops_half_the_blunt() {
    let block = cdda_sim::block::damage_blocked(
        20,
        0.0,
        false,
        false,
        &[("bash".to_owned(), 100.0)],
        &kinds(),
    );
    assert!(
        close(block.stopped, 50.0),
        "**half of a hundred is fifty, and this stopped {}**",
        block.stopped
    );
    assert!(
        close(block.surviving[0].1, 50.0),
        "**and fifty got through**"
    );
}

/// **The flat stance bonus is spent before the multiplier**, so ten points of stance and ten of physical damage leave nothing at all to multiply.
#[test]
fn the_flat_bonus_is_eaten_first() {
    let block = cdda_sim::block::damage_blocked(
        10,
        10.0,
        false,
        false,
        &[("bash".to_owned(), 10.0)],
        &kinds(),
    );
    assert!(
        close(block.stopped, 10.0),
        "**the flat ten covers the ten and no multiplier applies**"
    );
    assert!(
        close(block.surviving[0].1, 0.0),
        "**nothing reaches the body**"
    );
}

/// **An item block divides elemental damage by five, and has no such mercy bare-handed.**
#[test]
fn an_item_block_softens_what_the_body_cannot() {
    let kinds = kinds();
    let held = cdda_sim::block::damage_blocked(
        20,
        0.0,
        true,
        false,
        &[("heat".to_owned(), 100.0)],
        &kinds,
    );
    assert!(
        close(held.stopped, 80.0),
        "**a hundred degrees through an item is twenty**"
    );
    let bare = cdda_sim::block::damage_blocked(
        20,
        0.0,
        false,
        false,
        &[("heat".to_owned(), 100.0)],
        &kinds,
    );
    assert!(close(bare.stopped, 0.0), "**a bare arm stops none of it**");
}

/// **A conductive item does not block a shock**, which is the reference's one exception inside the elemental branch.
#[test]
fn a_conductive_shield_lets_the_shock_through() {
    let block = cdda_sim::block::damage_blocked(
        20,
        0.0,
        true,
        true,
        &[("electric".to_owned(), 100.0)],
        &kinds(),
    );
    assert!(
        close(block.stopped, 0.0),
        "**a shock runs through a conductive block**"
    );
}

/// **`pure` damage ignores the block entirely**, which is what its `no_resist` flag says.
#[test]
fn pure_damage_ignores_the_block() {
    let block = cdda_sim::block::damage_blocked(
        40,
        1000.0,
        true,
        false,
        &[("pure".to_owned(), 50.0)],
        &kinds(),
    );
    assert!(
        close(block.stopped, 0.0) && close(block.surviving[0].1, 50.0),
        "**nothing touches what ignores armour**"
    );
}
