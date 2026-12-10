//! **How fast a body gets its breath back**: `STAMINA_REGEN_MOD`, which is asked of **zero** and added to the baseline.
//!
//! Reference: `Character::update_stamina` (`character.cpp:7022-7050`): `mod_regen = modify_value( STAMINA_REGEN_MOD, 0 )` - **asked of zero, so only an add counts** - and then
//! `base_multiplier = mod_regen + ( winded ? 0.1 : 1.0 )`, floored at `0.1`. A body with no mutation therefore has a multiplier of one awake and a tenth winded, and a mutation *adds* to that
//! rather than scaling it. Mutated stamina works even when winded, which is why the winded figure is a floor and not a zero.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;

fn the_pin() -> cdda_content::mutations::Mutations {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/mutations.json");
    let text = std::fs::read(&path).expect("the mutation dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let Some((table, _)) = cdda_content::mutations::from_dump(&value) else {
        panic!("the mutation dump reads");
    };
    table
}

fn a_body_holding(
    table: &cdda_content::mutations::Mutations,
    mutations: &[&str],
) -> (World, Entity) {
    let mut world = World::new();
    cdda_sim::mutation_data::install(
        &mut world,
        table.clone(),
        cdda_content::mutations::Categories::default(),
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    if !mutations.is_empty() {
        world.entity_mut(me).insert(cdda_sim::mutations::Mutations(
            mutations.iter().map(|id| (*id).to_owned()).collect(),
        ));
    }
    (world, me)
}

/// **A plain body recovers at one while rested and a tenth while winded**, because the winded figure is the reference's floor, not a zero.
#[test]
fn a_plain_body_gets_its_breath_back() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    assert_eq!(
        cdda_sim::creature::stamina_regen_multiplier(&world, me, false),
        1.0,
        "**rested**"
    );
    assert_eq!(
        cdda_sim::creature::stamina_regen_multiplier(&world, me, true),
        0.1,
        "**and a tenth of it winded**"
    );
}

/// **A mutation adds to both figures**: `PERSISTENCE_HUNTER` is a tenth, so an awake body recovers at 1.1 and a winded one at 0.2 - mutated stamina works even when winded.
#[test]
fn a_mutation_adds_to_both_figures() {
    let (world, me) = a_body_holding(&the_pin(), &["PERSISTENCE_HUNTER"]);
    assert!(
        (cdda_sim::creature::stamina_regen_multiplier(&world, me, false) - 1.1).abs() < 0.001,
        "**rested: one and a tenth**"
    );
    assert!(
        (cdda_sim::creature::stamina_regen_multiplier(&world, me, true) - 0.2).abs() < 0.001,
        "**and winded: a fifth**"
    );
}

/// **The adds sum, and the enchantment is asked of zero rather than of one**: `HUNGER3` alone is a half, so an awake body recovers at 1.5 - and a port that asked the enchantment of one
/// would answer 2.5.
#[test]
fn the_figure_is_added_to_zero() {
    let (world, me) = a_body_holding(&the_pin(), &["HUNGER3"]);
    assert_eq!(
        cdda_sim::creature::stamina_regen_multiplier(&world, me, false),
        1.5,
        "**0.5 + 1**"
    );
    let (world, me) = a_body_holding(&the_pin(), &["HUNGER3", "PERSISTENCE_HUNTER2"]);
    assert!(
        (cdda_sim::creature::stamina_regen_multiplier(&world, me, false) - 1.7).abs() < 0.001,
        "**a half and a fifth and one**"
    );
}
