//! **Blocking with something in the hand**, which is the other half of `Character::block_hit`'s score.
//!
//! Reference: `Character::best_shield` (`melee.cpp:1967-1976`), `melee::blocking_ability` (`melee.cpp:1950-1965`) and the shield branch of the score (`melee.cpp:2036`):
//! `block_score = get_arm_str() + block_bonus + melee_skill`. A weapon worth six (`WBLOCK_2`), an arm of eight and five points of melee make nineteen, and a stance adds its
//! effectiveness on top. **A weapon that merely carries `BLOCK_WHILE_WORN` is worth nothing in the hand** - the reference throws that two away - and a worn shield that ties the
//! weapon wins the tie.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

fn a_world() -> (World, Entity) {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[
            cdda_sim::item_registry::Kind {
                id: "wblock2",
                volume_ml: 400,
                weight_g: 700,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 10.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            cdda_sim::item_registry::Kind {
                id: "plain",
                volume_ml: 400,
                weight_g: 700,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 10.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let wblock2 = cdda_sim::item_registry::id_of(&mut world, "wblock2").expect("a shield");
    let plain = cdda_sim::item_registry::id_of(&mut world, "plain").expect("a club");
    cdda_sim::item_registry::set_item_techniques(&mut world, &[(wblock2, &["WBLOCK_2"])]);
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Strength { base: 8 });
    cdda_sim::skills_of::set_level(&mut world, me, "melee", 5);
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Wielding(wblock2));
    let _ = plain;
    (world, me)
}

/// **A `WBLOCK_2` weapon is six, and the score is the arm, the six and the melee skill.**
#[test]
fn a_shield_is_worth_its_technique_and_the_score_follows() {
    let (world, me) = a_world();
    let (shield, value) =
        cdda_sim::martial_arts::shield_of(&world, me).expect("**a WBLOCK_2 weapon**");
    assert_eq!(
        shield,
        cdda_sim::melee::Shield::Weapon,
        "**it is in the hand**"
    );
    assert_eq!(value, 6, "**WBLOCK_2 is six**");
    assert_eq!(
        cdda_sim::martial_arts::shield_block_score(&world, me, value),
        19,
        "**eight of arm, six of shield and five of melee**"
    );
}

/// **A weapon with no technique is no shield at all**, however heavy it is.
#[test]
fn a_plain_club_is_no_shield() {
    let (mut world, me) = a_world();
    let plain = cdda_sim::item_registry::id_of(&mut world, "plain").expect("a club");
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Wielding(plain));
    assert!(
        cdda_sim::martial_arts::shield_of(&world, me).is_none(),
        "**a club blocks nothing**"
    );
}
