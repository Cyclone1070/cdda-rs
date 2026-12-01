//! Whether the crafter is skilled enough.
//!
//! Transcribed from `Character::has_recipe_requirements` and the difficulty check in
//! `Character::can_craft` (`src/crafting.cpp`).

#![allow(clippy::expect_used, clippy::panic)]

use cdda_content::recipes::{self, Recipe};

fn recipe(skill: &str, difficulty: i32) -> Recipe {
    Recipe {
        nested: Vec::new(),
        required_skills: Vec::new(),
        flags: Vec::new(),
        id: "test".to_owned(),
        result: "thing".to_owned(),
        blacklisted: false,
        reversible: false,
        uncraft_time: 0,
        never_learn: false,
        practice: None,
        book_learn: Vec::new(),
        components: Vec::new(),
        tools: Vec::new(),
        qualities: Vec::new(),
        skill: skill.to_owned(),
        difficulty,
        time_moves: 0,
        batch_rscale: 0.0,
        batch_rsize: 0,
        made_per_batch: 1,
        byproduct_group: Vec::new(),
        proficiencies: Vec::new(),
        container: None,
        byproducts: Vec::new(),
    }
}

fn dump() -> Vec<Recipe> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/recipes.json");
    let text = std::fs::read_to_string(path).expect("the recipe dump");
    let value = cdda_json::parse(text.as_bytes()).expect("valid json");
    recipes::from_dump(&value).expect("the dump loads").0
}

#[test]
fn a_crafter_at_the_difficulty_can_make_it() {
    let r = recipe("fabrication", 3);
    assert!(
        r.skilled_enough(true, 3),
        "exactly the difficulty is enough"
    );
    assert!(r.skilled_enough(true, 9));
}

#[test]
fn one_level_short_is_short() {
    let r = recipe("fabrication", 3);
    assert!(!r.skilled_enough(true, 2));
}

#[test]
fn being_skilled_does_not_mean_knowing_the_recipe() {
    let r = recipe("fabrication", 0);
    assert!(
        !r.skilled_enough(false, 10),
        "an unlearned recipe is not craftable however good you are"
    );
}

#[test]
fn a_difficulty_of_zero_still_needs_the_recipe() {
    let r = recipe("cooking", 0);
    assert!(r.skilled_enough(true, 0));
    assert!(
        !r.skilled_enough(true, -1),
        "a negative level cannot reach zero"
    );
}

#[test]
fn every_real_recipe_names_a_skill_and_the_levels_are_in_range() {
    let all = dump();
    assert_eq!(all.len(), 6_291);
    let without: Vec<&str> = all
        .iter()
        .filter(|recipe| recipe.skill.is_empty())
        .map(|recipe| recipe.id.as_str())
        .collect();
    assert!(without.is_empty(), "recipes with no skill: {without:?}");
    let fabrication = all
        .iter()
        .filter(|recipe| recipe.skill == "fabrication")
        .count();
    assert_eq!(fabrication, 2_960, "the reference's own count");
    let out_of_range: Vec<&str> = all
        .iter()
        .filter(|recipe| !(0..=10).contains(&recipe.difficulty))
        .map(|recipe| recipe.id.as_str())
        .collect();
    assert!(
        out_of_range.is_empty(),
        "difficulties outside 0..=10: {out_of_range:?}"
    );
}

#[test]
fn a_fresh_crafter_can_make_the_recipes_that_ask_nothing_of_them() {
    // 1,396 recipes are difficulty zero, and a character with the skill at level zero and the recipes
    // known can make exactly those.
    let all = dump();
    let can = all
        .iter()
        .filter(|recipe| recipe.skilled_enough(true, 0))
        .count();
    assert_eq!(can, 1_396, "zero-difficulty recipes");
}

#[test]
fn a_practice_recipe_follows_the_crafter_s_level_between_its_bounds() {
    let mut practice = recipe("survival", 0);
    practice.practice = Some(recipes::Practice {
        min_difficulty: 1,
        max_difficulty: 3,
        skill_limit: 5,
    });
    assert_eq!(practice.difficulty_for(0), 1, "never below the minimum");
    assert_eq!(practice.difficulty_for(2), 2, "the crafter's own level");
    assert_eq!(
        practice.difficulty_for(3),
        3,
        "the maximum is still reachable"
    );
    assert_eq!(practice.difficulty_for(9), 3, "and never above it");
    assert_eq!(
        recipe("fabrication", 4).difficulty_for(9),
        4,
        "an ordinary recipe answers its data difficulty"
    );
}
