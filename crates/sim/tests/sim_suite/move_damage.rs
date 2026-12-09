//! **What the move itself does to the blow it names**: a multiplier and a flat figure, per damage type.
//!
//! Reference: `Character::perform_technique` (`melee.cpp:1725-1760`) walks every damage type and, for the move that was chosen, multiplies by `technique.damage_multiplier`
//! (`:2063-2066`) and then adds `damage_bonus` with its penetration (`:2058-2061`) - the container accessors a buff uses, reached through `ma_technique::bonuses`.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;

fn styles_of(value: &cdda_json::Value) -> Vec<cdda_content::martial_arts::Style> {
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump is an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("styles") else {
        panic!("the dump holds styles");
    };
    rows.iter()
        .filter_map(|row| match row {
            cdda_json::Value::Object(object) => cdda_content::martial_arts::read_style(object),
            _ => None,
        })
        .collect()
}

fn a_world() -> (World, Entity) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let mut world = World::new();
    cdda_sim::martial_arts::install(
        &mut world,
        &cdda_content::martial_arts::Styles {
            all: styles_of(&value),
        },
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    (world, me)
}

/// **Bojutsu's front strike multiplies bash by 1.4 and adds nothing flat**; its thrust is 1.2, and neither touches cut or stab.
#[test]
fn a_move_states_what_it_does_to_the_blow() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_bojutsu"
    ));
    assert_eq!(
        cdda_sim::martial_arts::move_damage(&world, me, "tec_bojutsu_frontstrike", "bash"),
        (0.0, 1.4),
        "**a front strike is four tenths more bash and nothing else**"
    );
    assert_eq!(
        cdda_sim::martial_arts::move_damage(&world, me, "tec_bojutsu_thrust", "bash"),
        (0.0, 1.2),
        "**and a thrust is two**"
    );
    assert_eq!(
        cdda_sim::martial_arts::move_damage(&world, me, "tec_bojutsu_thrust", "cut"),
        (0.0, 1.0),
        "**a type the move does not name is left alone**"
    );
}

/// **A disarming move is worth less than nothing**: barbaran's disarm multiplies all three types by 0.66, which is the data saying a disarm is a weaker blow.
#[test]
fn a_weaker_move_says_so() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_barbaran"
    ));
    for kind in ["bash", "cut", "stab"] {
        assert_eq!(
            cdda_sim::martial_arts::move_damage(&world, me, "tec_barbaran_disarm", kind),
            (0.0, 0.66),
            "**a disarm is two thirds of a blow of {kind}**"
        );
    }
}
