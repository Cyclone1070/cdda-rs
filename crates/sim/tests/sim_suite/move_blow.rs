//! **A move that doubles the blow, in a real swing**: the chosen technique's numbers reach the damage a body takes.
//!
//! Reference: `Character::perform_technique` (`melee.cpp:1736-1748`) scales the blow by the move it chose, and `melee_attack` picks that move before the blow lands. The port picks in
//! `swing_what_the_character_holds` and settles the blow afterwards, so the two meet between them.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;

/// A style whose only move doubles bash and adds one, so the pick cannot land anywhere else.
fn a_doubling_style() -> cdda_sim::martial_arts::Style {
    cdda_sim::martial_arts::Style {
        id: "style_double".to_owned(),
        arm_block: 0,
        leg_block: 99,
        buffs: Vec::new(),
        temporary: Vec::new(),
        techniques: vec![cdda_sim::martial_arts::Technique {
            repeat_min: 1,
            repeat_max: 1,
            id: "tec_double".to_owned(),
            requirement: cdda_sim::martial_arts::Requirement {
                unarmed_allowed: true,
                melee_allowed: true,
                strictly_unarmed: false,
                wall_adjacent: false,
                weapon_categories: Vec::new(),
            },
            flags: cdda_sim::martial_arts::TechniqueFlags {
                weighting: 1,
                dummy: false,
                defensive: false,
                crit_tec: false,
                crit_ok: false,
                reach_tec: false,
                reach_ok: false,
                dodge_counter: false,
                block_counter: false,
                needs_ammo: false,
                disarms: false,
                take_weapon: false,
            },
            movement: cdda_sim::martial_arts::AppliedMove::default(),
            bonuses: cdda_content::martial_arts::Bonuses {
                flat: vec![cdda_content::martial_arts::Bonus {
                    stat: "damage".to_owned(),
                    damage_type: "bash".to_owned(),
                    scaling: String::new(),
                    scale: 1.0,
                }],
                mult: vec![cdda_content::martial_arts::Bonus {
                    stat: "damage".to_owned(),
                    damage_type: "bash".to_owned(),
                    scaling: String::new(),
                    scale: 2.0,
                }],
            },
            vectors: vec![cdda_sim::martial_arts::Vector {
                armor_bonus: true,
                contact: vec!["head_forehead".to_owned()],
                encumbrance_limit: 100,
                id: "vector_headbutt".to_owned(),
                limbs: vec!["head".to_owned()],
                needs: Vec::new(),
                health_limit: 0,
            }],
        }],
    }
}

fn a_world(styled: bool) -> (World, Entity, Entity) {
    let mut world = World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(7));
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "club",
                volume_ml: 400,
                weight_g: 700,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 10.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 5,
            },
            cdda_sim::item_registry::Kind {
                id: "helmet",
                volume_ml: 1_000,
                weight_g: 900,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 6.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let club = cdda_sim::item_registry::id_of(&mut world, "club").expect("a club");
    let striker = cdda_sim::creature::spawn_creature(&mut world, "striker", (0, 0, 0));
    world
        .entity_mut(striker)
        .insert(cdda_sim::creature::Dexterity { base: 12 })
        .insert(cdda_sim::creature::Wielding(club));
    if styled {
        world
            .entity_mut(striker)
            .insert(cdda_sim::martial_arts::Practising {
                style: a_doubling_style(),
            });
    }
    let victim = cdda_sim::creature::spawn_creature(&mut world, "victim", (1, 0, 0));
    world
        .entity_mut(victim)
        .insert(cdda_sim::creature::Dexterity { base: 1 })
        .insert(cdda_sim::creature::Armour {
            bash: 0,
            cut: 0,
            stab: 0,
        });
    cdda_sim::creature::set_health(&mut world, victim, 200);
    (world, striker, victim)
}

/// **The doubled blow is twenty-one where the plain one is ten**, and the same swing without the style is the weapon's own ten.
///
/// Reference: `Character::perform_technique` (`melee.cpp:1739-1747`) multiplies the unit **first** - `di.mult_type_damage( 2 )` on a club of ten is twenty - and then adds the move's flat figure
/// **once per repeat** (`di.add_damage( ..., 1.0f, rep )`). So `10 * 2 + 1` is twenty-one. This test pinned `( 10 + 1 ) * 2` before round 296: the flat figure was being multiplied by the move's own
/// multiplier, which is a different number whenever either figure is not one.
#[test]
fn the_move_doubles_the_blow() {
    let mut plain = 0;
    let mut doubled = 0;
    for _ in 0..12 {
        let (mut world, striker, victim) = a_world(false);
        plain = plain.max(
            cdda_sim::creature::swing_what_the_character_holds(&mut world, striker, victim)
                .expect("**a swing answers**"),
        );
        let (mut world, striker, victim) = a_world(true);
        doubled = doubled.max(
            cdda_sim::creature::swing_what_the_character_holds(&mut world, striker, victim)
                .expect("**a swing answers**"),
        );
    }
    assert_eq!(plain, 10, "**a club of ten is ten**");
    assert_eq!(
        doubled, 21,
        "**and the doubling move makes ten twenty-one: doubled first, the move's one added after**"
    );
}

/// **The helmet is part of the blow the move doubles, not a figure added after it.**
///
/// Reference: `melee_attack` puts the covering worn piece in `cur_weapon` before `roll_all_damage` builds `d` (`melee.cpp:767-772`), and `perform_technique` multiplies `d` afterwards. So a club of ten in a helmet
/// of six, doubled and then given the move's one, is `( 10 + 6 ) * 2 + 1` = thirty-three. Thirty-seven would mean the helmet was added after the multiplier; twenty-one would mean the helmet never arrived.
///
/// The striker needs three things for the aim to exist at all: a `head` the aim can name, a vector that names the contact area, and something worn that covers it.
#[test]
fn the_helmet_is_multiplied_with_the_blow() {
    use cdda_sim::encumbrance::{Portion, set_armor};
    use cdda_sim::hit_location::BodyPart;

    let mut best = 0;
    for _ in 0..12 {
        let (mut world, striker, victim) = a_world(true);
        world.entity_mut(striker).insert(cdda_sim::creature::Body {
            parts: vec![BodyPart {
                id: "head".to_owned(),
                name: "head".to_owned(),
                base_hp: 100,
                hp_cur: 100,
                hp_max: 100,
                ..BodyPart::default()
            }],
        });
        let helmet = cdda_sim::item_registry::id_of(&mut world, "helmet").expect("a helmet");
        set_armor(
            &mut world,
            &[(
                helmet,
                vec![Portion {
                    covers: vec!["head_forehead".to_owned()],
                    layers: vec!["OUTER".to_owned()],
                    ..Portion::default()
                }],
            )],
        );
        let worn = cdda_sim::drop_item(&mut world, (0, 0), helmet, 1);
        world
            .entity_mut(worn)
            .insert(cdda_sim::creature::WornBy(striker));
        best = best.max(
            cdda_sim::creature::swing_what_the_character_holds(&mut world, striker, victim)
                .expect("**a swing answers**"),
        );
    }
    assert_eq!(
        best, 33,
        "**( 10 + 6 ) * 2 + 1: the helmet goes in before the multiplier, and inside it**"
    );
}
