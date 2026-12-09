//! **The character modifiers**, which are the data's own arithmetic over limb scores.
//!
//! Source: `corpus/character-modifiers.json` (`--dump-character-modifiers`), the oracle's copy of `data/json/character_modifiers.json`. The numbers are the game's: a survivor's aim
//! speed is `grip * 0.2 + lift * 0.6 + manip * 0.2`, floored at 0.1, and their dodge is `balance ^ 1.5 * move_speed * footing`.

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cdda_json::Value;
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
        character_modifier(&world, survivor, "limb_run_cost_mod").is_none(),
        "**run cost is a builtin and is not guessed**"
    );
    let builtins = cdda_sim::character_modifiers::builtins(&world);
    assert!(
        builtins.contains(&"limb_run_cost_modifier".to_owned()),
        "**the list names it**: {builtins:?}"
    );
}
