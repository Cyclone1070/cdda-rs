//! **Whether a body hears a sound at all**, which is a volume against a distance.
//!
//! Reference: `Character::can_hear` (`character.cpp:10858-10871`) - `( volume - weather_attn ) * hearing_ability() >= rl_dist( source )`, answered `true` outright for a sound of volume zero
//! at the body's own square, and `false` for a deaf body. `is_deaf` (`:4768-4775`) is the `deaf` effect above an intensity of two, or a `DEAF` flag, or narcosis, or a fungal body asleep.
//!
//! **This is the character's path and not the monster's**: `monster::hear_sound` (`monster.cpp:3925-3937`) uses `volume - dist` with the `GOODHEARING` flag and **no enchantment at all**, which
//! is why the multiplier does not belong there. The port had the multiplier and no consumer; this is the consumer, and it is the right one.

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

/// **A hundred-decibel shout reaches ten squares for a plain body, and not eleven** - `10 * 1.0 >= 10` and `10 * 1.0 < 11`.
#[test]
fn a_plain_body_hears_ten_squares() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &[]);
    assert!(
        cdda_sim::creature::can_hear_of(&world, me, 10, 10, 0),
        "**ten squares and ten volume**"
    );
    assert!(
        !cdda_sim::creature::can_hear_of(&world, me, 11, 10, 0),
        "**and one square further is out of earshot**"
    );
}

/// **Bat ears reach six times as far, and a deaf body not at all**: the same ten-volume shout carries to sixty-three squares for one and to none for the other.
#[test]
fn the_ears_change_the_range() {
    let table = the_pin();
    let (world, me) = a_body_holding(&table, &["BATEARS"]);
    assert!(
        cdda_sim::creature::can_hear_of(&world, me, 63, 10, 0),
        "**six point three times ten is sixty-three**"
    );
    assert!(
        !cdda_sim::creature::can_hear_of(&world, me, 64, 10, 0),
        "**and no further**"
    );
    let (world, me) = a_body_holding(&table, &["BADHEARING"]);
    assert!(
        cdda_sim::creature::can_hear_of(&world, me, 5, 10, 0),
        "**half the range is five**"
    );
    assert!(
        !cdda_sim::creature::can_hear_of(&world, me, 6, 10, 0),
        "**and six is out of it**"
    );
}

/// **A deaf body hears nothing**, whatever its ears are worth: the `deaf` effect above an intensity of two short-circuits the whole rule.
#[test]
fn a_deaf_body_hears_nothing() {
    let table = the_pin();
    let (mut world, me) = a_body_holding(&table, &["BATEARS"]);
    assert!(
        cdda_sim::creature::can_hear_of(&world, me, 1, 100, 0),
        "**a loud sound at no distance, before the effect**"
    );
    cdda_sim::applied_effects::add(
        &mut world,
        me,
        cdda_sim::effects::ActiveEffect {
            id: "deaf".to_owned(),
            intensity: 3,
            duration: 600,
            permanent: false,
        },
    );
    assert!(
        !cdda_sim::creature::can_hear_of(&world, me, 1, 100, 0),
        "**and nothing at all once it is deaf**"
    );
}

/// **A mild deafness is not deafness**: `is_deaf` asks for the effect **above an intensity of two**, so an intensity-two `deaf` tapers the hearing rather than silencing it - ten minutes into
/// a thirty-minute deafness is two thirds of the ability, and a ten-volume shout reaches six squares rather than ten.
#[test]
fn a_mild_deafness_is_not_deafness() {
    let table = the_pin();
    let (mut world, me) = a_body_holding(&table, &[]);
    cdda_sim::applied_effects::add(
        &mut world,
        me,
        cdda_sim::effects::ActiveEffect {
            id: "deaf".to_owned(),
            intensity: 2,
            duration: 600,
            permanent: false,
        },
    );
    assert!(
        cdda_sim::creature::can_hear_of(&world, me, 6, 10, 0),
        "**two thirds of ten is six and a bit, so six squares are in earshot**"
    );
    assert!(
        !cdda_sim::creature::can_hear_of(&world, me, 7, 10, 0),
        "**and seven are not**"
    );
}
