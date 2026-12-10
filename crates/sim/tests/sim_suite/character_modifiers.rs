//! **The character modifiers**, which are the data's own arithmetic over limb scores.
//!
//! Source: `corpus/character-modifiers.json` (`--dump-character-modifiers`), the oracle's copy of `data/json/character_modifiers.json`. The numbers are the game's: a survivor's aim
//! speed is `grip * 0.2 + lift * 0.6 + manip * 0.2`, floored at 0.1, and their dodge is `balance ^ 1.5 * move_speed * footing`.

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cdda_sim::character_modifiers::{character_modifier, set_character_modifiers};
use cdda_sim::creature::{Body, spawn_creature};
use cdda_sim::hit_location::BodyPart;
use std::path::Path;

fn modifiers() -> Vec<cdda_content::character_modifiers::CharacterModifier> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/character-modifiers.json");
    let text = std::fs::read(&path).expect("the character modifier dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::character_modifiers::load_dump(&value).expect("a modifiers array")
}

/// A survivor whose parts carry the given limb scores.
fn survivor_with(
    world: &mut bevy_ecs::world::World,
    scores: &[(&str, f32)],
) -> bevy_ecs::entity::Entity {
    let survivor = spawn_creature(world, "the survivor", (0, 0, 0));
    world.entity_mut(survivor).insert(Body {
        parts: vec![BodyPart {
            id: "torso".to_owned(),
            name: "torso".to_owned(),
            limb_scores: scores
                .iter()
                .map(|(name, value)| ((*name).to_owned(), *value, *value))
                .collect(),
            // **A limb type, because manipulation is summed per group**: `manipulator_score` answers zero for a part
            // that belongs to no group (`character_modifier.cpp:169-180`), which is the reference's own behaviour.
            limb_types: vec![("arm".to_owned(), 1.0)],
            primary_limb_type: Some("arm".to_owned()),
            base_hp: 60,
            hp_cur: 60,
            hp_max: 60,
            encumbrance_threshold: 6,
            encumbrance_limit: 100,
            ..BodyPart::default()
        }],
    });
    survivor
}

/// **The data is read, and its sum is the game's**: `aim_speed_mod` is a weighted sum, not an average.
#[test]
fn a_weighted_sum_is_the_figures_the_data_states() {
    let mut world = bevy_ecs::world::World::new();
    let all = modifiers();
    assert!(
        all.len() > 20,
        "the dump holds the game's modifiers: {}",
        all.len()
    );
    set_character_modifiers(&mut world, &all);
    let survivor = survivor_with(&mut world, &[("grip", 1.0), ("lift", 1.0), ("manip", 1.0)]);
    let aim = character_modifier(&world, survivor, "aim_speed_mod").expect("a rule, not a builtin");
    assert!(
        (aim - 1.0).abs() < 1e-6,
        "**one and one and one is one**: {aim}"
    );
}

/// **A weaker limb is worth exactly its weight**: `lift` is 0.6 of the aim figure and `grip` 0.2, which is why a broken arm costs less than a broken hand.
#[test]
fn a_score_that_is_missing_is_worth_its_own_weight() {
    let mut world = bevy_ecs::world::World::new();
    let all = modifiers();
    set_character_modifiers(&mut world, &all);
    let survivor = survivor_with(&mut world, &[("grip", 0.0), ("lift", 1.0), ("manip", 1.0)]);
    let aim = character_modifier(&world, survivor, "aim_speed_mod").expect("a rule");
    assert!(
        (aim - 0.8).abs() < 1e-6,
        "**no grip costs the fifth, not the whole**: {aim}"
    );
}

/// **A product of powers is the product of powers**: a dodge is `balance ^ 1.5 * move_speed * footing`, so half the balance is about a third of the dodge.
#[test]
fn a_product_of_powers_is_what_the_data_states() {
    let mut world = bevy_ecs::world::World::new();
    let all = modifiers();
    set_character_modifiers(&mut world, &all);
    let survivor = survivor_with(
        &mut world,
        &[("balance", 0.5), ("move_speed", 1.0), ("footing", 1.0)],
    );
    let dodge = character_modifier(&world, survivor, "limb_dodge_mod").expect("a rule");
    let wanted = 0.5_f64.powf(1.5);
    assert!(
        (dodge - wanted).abs() < 1e-6,
        "**half the balance is {wanted} of the dodge**: {dodge}"
    );
}

/// **A builtin is declared rather than guessed**: the five entries whose arithmetic lives in the reference's code answer nothing, and the port says which they are.
#[test]
fn a_builtin_is_declared() {
    let mut world = bevy_ecs::world::World::new();
    let all = modifiers();
    set_character_modifiers(&mut world, &all);
    let survivor = survivor_with(&mut world, &[("balance", 1.0)]);
    assert!(
        character_modifier(&world, survivor, "aim_speed_dex_mod").is_none(),
        "**a builtin the port has not ported answers nothing rather than a guess**"
    );
    let builtins = cdda_sim::character_modifiers::builtins(&world);
    assert!(
        builtins.contains(&"aim_speed_dex_modifier".to_owned()),
        "**the list names it**: {builtins:?}"
    );
}

/// **The transcribed dodge modifier and the data's are the same function**, over the real dump.
///
/// Reference: `character_modifier_limb_dodge_mod` is `{ "limb_score": [["balance", 1.5], "move_speed", "footing"], "limb_score_op": "x", "min": 0.0 }`
/// (`data/json/character_modifiers.json`), and `limbs::limb_dodge_modifier` is the same arithmetic as code - the fallback a hand-built world
/// uses when the table is not installed. **A fallback that answers differently is a second rule**, so this pins them together for a grid of bodies.
#[test]
fn the_transcribed_dodge_modifier_is_the_data_one() {
    let mut world = bevy_ecs::world::World::new();
    let all = modifiers();
    set_character_modifiers(&mut world, &all);
    for balance in [1.0_f32, 0.75, 0.5, 0.25] {
        for speed in [1.0_f32, 0.5] {
            let survivor = survivor_with(
                &mut world,
                &[
                    ("balance", balance),
                    ("move_speed", speed),
                    ("footing", 1.0),
                ],
            );
            let from_data = character_modifier(&world, survivor, "limb_dodge_mod")
                .expect("a rule, not a builtin");
            let from_code =
                cdda_sim::limbs::limb_dodge_modifier(f64::from(balance), f64::from(speed), 1.0);
            assert!(
                (from_data - from_code).abs() < 1e-6,
                "**balance {balance} at speed {speed}: data {from_data}, code {from_code}**"
            );
        }
    }
}

/// **A survivor off balance dodges worse, through the data's own modifier** - and the number it produces is the table's, not the code's.
///
/// Reference: `Character::get_dodge` multiplies by `get_modifier( character_modifier_limb_dodge_mod )` (`melee.cpp:1233-1235`). The dump says `balance` carries an
/// exponent of **1.5**; this test installs the same entry with **2.0** and requires the dodge to follow the table, which is the only way to know the data path is
/// the one running rather than the transcribed fallback that answers the same numbers when the data is missing.
#[test]
fn a_survivor_off_balance_dodges_worse_through_the_data() {
    use cdda_sim::creature::defence_of;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/character-modifiers.json");
    let Ok(text) = std::fs::read(&path) else {
        return;
    };
    let value = cdda_json::parse(&text).expect("valid json");
    let mut all = cdda_content::character_modifiers::load_dump(&value).expect("a modifiers array");
    // **The table, doctored**: the same entry with the balance exponent at two, so a dodge that follows the data answers a quarter rather than
    // the 0.354 the game's own 1.5 gives. A dodge that follows the transcribed fallback answers four either way and fails here.
    for modifier in &mut all {
        if modifier.id == "limb_dodge_mod" {
            modifier.limb_scores[0].1 = 2.0;
        }
    }
    let mut world = bevy_ecs::world::World::new();
    set_character_modifiers(&mut world, &all);
    let survivor = survivor_with(
        &mut world,
        &[
            ("balance", 0.5),
            ("move_speed", 1.0),
            ("footing", 1.0),
            ("reaction", 1.0),
        ],
    );
    world
        .entity_mut(survivor)
        .insert(cdda_sim::creature::Dodge { points: 10 });
    assert_eq!(
        defence_of(&world, survivor).dodge,
        3,
        "**half squared is a quarter, so ten points of dodge is three**"
    );
}

/// **The transcribed run-cost blend and the data's are the same function**, over the real dump.
///
/// Reference: `limb_run_cost_modifier` (`character_modifier.cpp:302-306`) is `( footing + speed * 2 ) / 3`, where each term is the reciprocal of a limb score
/// clamped by its data entry. `run_cost::limb_run_cost_modifier` is the same arithmetic as code, the fallback a hand-built world uses.
#[test]
fn the_transcribed_run_cost_modifier_is_the_data_one() {
    let mut world = bevy_ecs::world::World::new();
    let all = modifiers();
    set_character_modifiers(&mut world, &all);
    for speed in [1.0_f32, 0.75, 0.5] {
        for footing in [1.0_f32, 0.5] {
            let survivor =
                survivor_with(&mut world, &[("move_speed", speed), ("footing", footing)]);
            let from_data = character_modifier(&world, survivor, "limb_run_cost_mod")
                .expect("a builtin the port answers");
            let from_code = f64::from(cdda_sim::run_cost::limb_run_cost_modifier(
                cdda_sim::run_cost::limb_cost_modifier(footing),
                cdda_sim::run_cost::limb_cost_modifier(speed),
            ));
            assert!(
                (from_data - from_code).abs() < 1e-6,
                "**speed {speed} at footing {footing}: data {from_data}, code {from_code}**"
            );
        }
    }
}

/// **A doctored table changes the price of a step**, which is how a test knows the data is what runs and not the transcribed formula.
///
/// The entry `limb_footing_movecost_mod` is `1 / footing`, clamped by its own `max`. Doubling its `nominator` doubles the footing term, so a
/// whole body pays `( 2 + 2 ) / 3` of a hundred rather than one hundred.
#[test]
fn a_doctored_run_cost_table_changes_the_price_of_a_step() {
    use cdda_sim::limbs::{ScoreRule, set_limb_score_rules};
    let mut all = modifiers();
    for modifier in &mut all {
        if modifier.id == "limb_footing_movecost_mod" {
            modifier.nominator = 2.0;
        }
    }
    let mut world = bevy_ecs::world::World::new();
    set_character_modifiers(&mut world, &all);
    set_limb_score_rules(
        &mut world,
        &[
            (
                "move_speed".to_owned(),
                ScoreRule {
                    affected_by_wounds: true,
                    affected_by_encumb: true,
                },
            ),
            (
                "footing".to_owned(),
                ScoreRule {
                    affected_by_wounds: true,
                    affected_by_encumb: true,
                },
            ),
        ],
    );
    let survivor = survivor_with(&mut world, &[("move_speed", 1.0), ("footing", 1.0)]);
    cdda_sim::turn::run_turn(&mut world);
    assert_eq!(
        cdda_sim::walk::price_of_step(&world, survivor, 100),
        133,
        "**two and two over three is a third again**"
    );
}
