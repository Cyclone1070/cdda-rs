#![allow(clippy::expect_used)]

//! **What an item encumbers**, from the armor data the dump carries.

use bevy_ecs::prelude::World;
use cdda_sim::armor::{Portion, encumbrance_on, set_armor};

fn world_with_a_hoodie() -> (World, cdda_sim::ItemTypeId) {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "hoodie",
            volume_ml: 2_500,
            weight_g: 600,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let hoodie = cdda_sim::item_registry::id_of(&mut world, "hoodie").expect("a hoodie");
    set_armor(
        &mut world,
        &[(
            hoodie,
            vec![
                Portion {
                    covers: vec!["torso".to_owned()],
                    encumber: 6,
                    max_encumber: 12,
                    coverage: 95,
                    volume_encumber_modifier: 1.0,
                },
                Portion {
                    covers: vec!["arm_l".to_owned()],
                    encumber: 6,
                    max_encumber: 6,
                    coverage: 95,
                    volume_encumber_modifier: 1.0,
                },
                Portion {
                    covers: vec!["arm_r".to_owned()],
                    encumber: 6,
                    max_encumber: 6,
                    coverage: 95,
                    volume_encumber_modifier: 1.0,
                },
            ],
        )],
    );
    (world, hoodie)
}

/// **A hoodie encumbers the torso by six**, and by six on each arm - the data's three portions, each answering for its own part.
#[test]
fn a_hoodie_encumbers_the_torso_and_the_arms() {
    let (world, hoodie) = world_with_a_hoodie();
    assert_eq!(encumbrance_on(&world, hoodie, "torso", 0.0, false), 6);
    assert_eq!(encumbrance_on(&world, hoodie, "arm_l", 0.0, false), 6);
    assert_eq!(
        encumbrance_on(&world, hoodie, "leg_l", 0.0, false),
        0,
        "**it does not cover the legs**"
    );
}

/// **Filling the pockets costs encumbrance only where the data says it does**: the torso goes six to twelve, the arms do not move.
#[test]
fn a_full_hoodie_encumbers_twelve_on_the_torso_only() {
    let (world, hoodie) = world_with_a_hoodie();
    assert_eq!(encumbrance_on(&world, hoodie, "torso", 1.0, false), 12);
    assert_eq!(encumbrance_on(&world, hoodie, "arm_l", 1.0, false), 6);
    // Half full is the ceiling of half the six the pockets can take: six plus three.
    assert_eq!(encumbrance_on(&world, hoodie, "torso", 0.5, false), 9);
}

/// **A fitted, variable-size garment is not simply halved**: the rule takes the larger of half and ten less.
#[test]
fn fitted_clothing_takes_the_larger_of_half_and_ten_less() {
    let (world, hoodie) = world_with_a_hoodie();
    assert_eq!(
        encumbrance_on(&world, hoodie, "torso", 0.0, true),
        3,
        "six halves to three, which beats ten less"
    );
    assert_eq!(
        encumbrance_on(&world, hoodie, "torso", 1.0, true),
        6,
        "twelve halves to six, which beats two"
    );
}

/// **A kind with no armor data encumbers nothing**, which is the reference's null branch and not an error.
#[test]
fn an_item_without_armor_data_encumbers_nothing() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "rock",
            volume_ml: 250,
            weight_g: 500,
            pockets: &[],
            thrown_damage: 8.0,
            melee_bash: 7.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("a rock");
    assert_eq!(encumbrance_on(&world, rock, "torso", 1.0, true), 0);
}
