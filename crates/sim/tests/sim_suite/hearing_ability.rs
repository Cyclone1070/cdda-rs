//! **How well a body hears, once its mutations and its deafness have had their say**: `HEARING_MULT`.
//!
//! Reference: `Character::hearing_ability` (`character.cpp:10873-10886`) starts from **one**, runs it through `modify_value( HEARING_MULT, 1.0 )`, and then multiplies by the deaf taper
//! `( 30_minutes - deaf_duration ) / 30_minutes` - a body that has been deaf for half an hour hears nothing at all. `can_hear` (`:10858-10871`) is `( volume - weather ) * ability >= dist`.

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

/// **Bat ears hear six times as far and bad ears half as far**, both from a plain body's one.
#[test]
fn a_mutation_moves_the_hearing() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert_eq!(
        cdda_sim::hearing::hearing_ability_of(&world, me),
        1.0,
        "**a plain body hears at one**"
    );
    let (world, me) = a_body_holding(&table, &["BADHEARING"]);
    assert_eq!(
        cdda_sim::hearing::hearing_ability_of(&world, me),
        0.5,
        "**minus a half**"
    );
    let (world, me) = a_body_holding(&table, &["BATEARS"]);
    let bat = cdda_sim::hearing::hearing_ability_of(&world, me);
    assert!(
        (bat - 6.3).abs() < 0.001,
        "**six point three times: {bat}**"
    );
    let (world, me) = a_body_holding(&table, &["DEAF"]);
    assert_eq!(
        cdda_sim::hearing::hearing_ability_of(&world, me),
        0.0,
        "**and the deaf trait multiplies by nothing at all**"
    );
}

/// **A body that has been deaf for half an hour hears nothing, and one that has just gone deaf hears everything**: the taper is linear between those two.
#[test]
fn the_deaf_taper_runs_thirty_minutes() {
    let table = the_pin();
    let (mut world, me) = a_body_holding(&table, &[]);
    cdda_sim::applied_effects::add(
        &mut world,
        me,
        cdda_sim::effects::ActiveEffect {
            id: "deaf".to_owned(),
            intensity: 1,
            duration: 15 * 60,
            permanent: false,
        },
    );
    let half = cdda_sim::hearing::hearing_ability_of(&world, me);
    assert!(
        (half - 0.5).abs() < 0.001,
        "**fifteen minutes into a thirty-minute deafness is half: {half}**"
    );
    cdda_sim::applied_effects::add(
        &mut world,
        me,
        cdda_sim::effects::ActiveEffect {
            id: "deaf".to_owned(),
            intensity: 1,
            duration: 30 * 60,
            permanent: false,
        },
    );
    assert_eq!(
        cdda_sim::hearing::hearing_ability_of(&world, me),
        0.0,
        "**and at thirty minutes it hears nothing**"
    );
}
