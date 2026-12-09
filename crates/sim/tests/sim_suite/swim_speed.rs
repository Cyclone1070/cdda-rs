//! **How fast a body swims**, which is the one movement figure the reference computes from everything at once.
//!
//! Reference: `Character::swim_speed` (`character.cpp:1493-1562`). The port keeps the reference's **order and its arithmetic**, because the order is what makes the answer: the
//! `MOVECOST_SWIM_MOD` multiplier scales the base and the burden together, every bonus afterwards is subtracted unscaled, and each float result is truncated back to an integer where the
//! reference's compound assignment does that.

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

/// A plain adult, empty-handed, on the surface, in the default mode: everything the reference subtracts is set to the figure a body with nothing to declare has.
fn plain() -> cdda_sim::swimming::Swimmer {
    cdda_sim::swimming::Swimmer {
        hands_usable: (true, true),
        carried_grams: 0,
        swimming_skill: 0,
        paws: false,
        paws_large: false,
        fins: (false, false),
        webbed_hands: false,
        webbed_feet: false,
        barefoot: true,
        swim_mod: 1.0,
        strength: 8,
        dexterity: 8,
        flotation: false,
        underwater: false,
        mode_swim_mod: 0,
    }
}

/// **An empty-handed body swims at four hundred and forty minus its strength and its dexterity, and never below thirty.**
#[test]
fn a_plain_body_swims() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    // 440 - ( 8 * 6 + 8 * 4 ) = 440 - 80 = 360.
    assert_eq!(
        cdda_sim::swimming::swim_speed_of(&world, me, &plain()),
        360,
        "**four hundred and forty less eighty**"
    );
}

/// **The floor is thirty**: a body so overloaded that the arithmetic goes negative still swims at thirty, which is the reference's own `if( ret < 30 ) ret = 30`.
#[test]
fn nothing_swims_slower_than_thirty() {
    let (world, me) = a_body_holding(&the_pin(), &[]);
    let loaded = cdda_sim::swimming::Swimmer {
        strength: 60,
        dexterity: 60,
        ..plain()
    };
    assert_eq!(
        cdda_sim::swimming::swim_speed_of(&world, me, &loaded),
        30,
        "**440 - ( 360 + 240 ) is minus one hundred and sixty, so the floor answers thirty**"
    );
}

/// **A mutation scales the base and the burden together**: `AMPHIBIAN` is minus fifty-five per cent, so the base is 198 and the burden term scales with it, while the strength and
/// dexterity subtraction does not: 198 - 80 = 118.
#[test]
fn the_multiplier_scales_the_base() {
    let (world, me) = a_body_holding(&the_pin(), &["AMPHIBIAN"]);
    assert_eq!(
        cdda_sim::swimming::swim_speed_of(&world, me, &plain()),
        117,
        "**440 * 0.45 is 197.999..., truncated to 197, less eighty**"
    );
}

/// **The burden term scales with the multiplier too** - that is the whole point of `60_gram / swim_speed_mult`: a heavier body gains more from the same mutation, and the same body gains
/// more from carrying nothing than the naive sum would suggest.
#[test]
fn the_multiplier_scales_the_burden() {
    let pin = the_pin();
    let loaded = cdda_sim::swimming::Swimmer {
        carried_grams: 6_000,
        ..plain()
    };
    let (world, me) = a_body_holding(&pin, &[]);
    // 6 000 g / 60 g = 100, so 440 + 100 - 80 = 460.
    assert_eq!(
        cdda_sim::swimming::swim_speed_of(&world, me, &loaded),
        460,
        "**a hundred grams of burden per sixty**"
    );
    let (world, me) = a_body_holding(&pin, &["AMPHIBIAN"]);
    // 60 g / 0.45 = 133 g, and 6 000 / 133 = 45; 197 + 45 - 80 = 162.
    assert_eq!(
        cdda_sim::swimming::swim_speed_of(&world, me, &loaded),
        162,
        "**197 + 45 - 80: the burden grows as the multiplier shrinks the divisor**"
    );
}
