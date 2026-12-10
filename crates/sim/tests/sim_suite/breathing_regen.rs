//! **What slows the breath back**: the breathing modifier of stamina regeneration.
//!
//! Reference: `Character::update_stamina` (`character.cpp:7040-7044`) multiplies the recovery rate by `stamina_recovery_breathing_mod`, which the data defines
//! as the **breathing limb score** (`corpus/character-modifiers.json`: `mod_type x` over `limb_score breathing`). Breathing is a score `affected_by_encumb`
//! (`limb_scores.json:33-38`), so what a character wears over their mouth is what decides how fast they get their wind back.
//!
//! The upstream case is `stamina_regen_with_mouth_encumbrance` (`char_stamina_test.cpp:487-530`): a fur scarf at encumbrance ten is a modifier of 0.85, and two
//! thousand stamina over a hundred turns becomes seventeen hundred.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// The dump the game's modifiers come from.
fn modifiers() -> Vec<cdda_content::character_modifiers::CharacterModifier> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/character-modifiers.json");
    let text = std::fs::read(&path).expect("the character modifier dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::character_modifiers::load_dump(&value).expect("a modifiers array")
}

/// A character with a mouth that breathes, wearing a scarf over it.
fn a_scarfed_mouth() -> (World, Entity) {
    let mut world = World::new();
    cdda_sim::character_modifiers::set_character_modifiers(&mut world, &modifiers());
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "scarf",
            volume_ml: 500,
            weight_g: 200,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![cdda_sim::hit_location::BodyPart {
            id: "mouth".to_owned(),
            name: "mouth".to_owned(),
            limb_scores: vec![("breathing".to_owned(), 1.0, 1.0)],
            encumbrance_threshold: 0,
            encumbrance_limit: 100,
            base_hp: 60,
            hp_cur: 60,
            hp_max: 60,
            ..cdda_sim::hit_location::BodyPart::default()
        }],
    });
    world.entity_mut(me).insert(cdda_sim::creature::Stamina {
        cur: 1_000.0,
        max: 1_000.0,
    });
    let scarf = cdda_sim::item_registry::id_of(&mut world, "scarf").expect("the scarf");
    cdda_sim::encumbrance::set_armor(
        &mut world,
        &[(
            scarf,
            vec![cdda_sim::encumbrance::Portion {
                covers: vec!["mouth".to_owned()],
                encumber: 10,
                max_encumber: 10,
                coverage: 95,
                volume_encumber_modifier: 1.0,
                layers: vec!["normal".to_owned()],
            }],
        )],
    );
    cdda_sim::creature::give_moves(&mut world, me, 1_000);
    let garment = cdda_sim::drop_item(&mut world, (0, 0), scarf, 1);
    world
        .entity_mut(garment)
        .insert(cdda_sim::creature::Garment::default());
    world
        .entity_mut(garment)
        .insert(cdda_sim::creature::Carried(me));
    let wore = cdda_sim::creature::wear(&mut world, me, garment);
    assert_eq!(
        wore,
        cdda_sim::creature::Wore::Worn,
        "**the scarf goes on**"
    );
    // **The turn writes what is worn onto the parts**, which is the number the breathing score reads.
    cdda_sim::turn::run_turn(&mut world);
    (world, me)
}

/// **Ten points of mouth encumbrance is a breath at 0.85**, which is the case's own figure, and the rate follows it.
#[test]
fn ten_points_of_mouth_encumbrance_is_a_breath_at_eighty_five_percent() {
    let (world, me) = a_scarfed_mouth();
    assert_eq!(
        cdda_sim::encumbrance::part_encumbrance(&world, me, "mouth"),
        10,
        "**the scarf covers the mouth**"
    );
    let breathing = cdda_sim::character_modifiers::character_modifier(
        &world,
        me,
        "stamina_recovery_breathing_mod",
    )
    .expect("the data states the breathing modifier");
    assert!(
        (breathing - 0.85).abs() < 0.01,
        "**nineteen over nineteen plus a third**: {breathing}"
    );
    // Two thousand stamina over a hundred turns is seventeen hundred at a breath of 0.85, which is the upstream case's number.
    let back = cdda_sim::regeneration::wind_back_for(&world, me, 20.0, false, 100);
    assert!(
        (back - 1_700.0).abs() < 5.0,
        "**a hundred turns at the reduced rate**: {back}"
    );
}

/// **An open mouth breathes at the full rate**, so the modifier is read rather than assumed.
#[test]
fn a_mouth_with_nothing_over_it_breathes_at_one() {
    let mut world = World::new();
    cdda_sim::character_modifiers::set_character_modifiers(&mut world, &modifiers());
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![cdda_sim::hit_location::BodyPart {
            id: "mouth".to_owned(),
            name: "mouth".to_owned(),
            limb_scores: vec![("breathing".to_owned(), 1.0, 1.0)],
            encumbrance_threshold: 0,
            encumbrance_limit: 100,
            base_hp: 60,
            hp_cur: 60,
            hp_max: 60,
            ..cdda_sim::hit_location::BodyPart::default()
        }],
    });
    let back = cdda_sim::regeneration::wind_back_for(&world, me, 20.0, false, 100);
    assert!(
        (back - 2_000.0).abs() < 5.0,
        "**twenty a turn for a hundred turns**: {back}"
    );
}
