//! **What being overburdened costs in wind**: the percentage the burn ratio gains.
//!
//! Reference: `Character::burn_move_stamina` (`character.cpp:6972-6992`). A character carrying more than their capacity carries
//! an `overburden_percentage` of the excess, and the burn ratio - the base rate plus that percentage - is what a step spends.
//! The upstream case is `char_stamina_test.cpp:341-365`, which checks the burn rate rises by one for each percent over when walking,
//! by fourteen when running (the mode's 7 times its 2), and by a half when crouching.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// **The percentage is the excess over capacity, in whole percent**, and nothing when the load is under it.
///
/// The upstream case states the edges: 101 % of capacity is one percent over, 199 % is ninety-nine, and exactly 200 % is a hundred -
/// so the arithmetic truncates rather than rounds, and a character at their capacity is not over it.
#[test]
fn the_overburden_percentage_is_the_excess_in_whole_percent() {
    let capacity = 13_000;
    for (carried, expected) in [
        (0, 0),
        (capacity, 0),
        (capacity + 130, 1),
        (capacity + 260, 2),
        (capacity * 3 / 2, 50),
        (capacity * 199 / 100, 99),
        (capacity * 2, 100),
    ] {
        assert_eq!(
            cdda_sim::regeneration::overburden_of(carried, capacity),
            expected,
            "**{carried} grams against a capacity of {capacity}**"
        );
    }
}

/// **A step taken while overburdened burns the percentage more**, which is the upstream case stated end to end: the same step, the same tank, one
/// rock over the line.
///
/// `burn_move_stamina` is asked of a character with no move mode set, which is a walk: `stamina_mult` 1 and `speed_mult` 1, so a hundred movement
/// points burns exactly the ratio.
#[test]
fn a_step_taken_overburdened_burns_the_percentage_more() {
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "anvil",
            volume_ml: 1_000,
            weight_g: 9_000,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Stamina {
        cur: 1_000.0,
        max: 1_000.0,
    });
    let anvil = cdda_sim::item_registry::id_of(&mut world, "anvil").expect("the anvil");
    // **Nothing carried is the base rate**, which is what makes the next figure a difference rather than a number.
    assert_eq!(
        cdda_sim::regeneration::burn(&mut world, me, 100),
        15,
        "**an unburdened walk burns the base rate**"
    );
    // One anvil is under the thirteen kilograms a medium creature carries.
    let one = cdda_sim::drop_item(&mut world, (0, 0), anvil, 1);
    world
        .entity_mut(one)
        .insert(cdda_sim::creature::Carried(me));
    assert_eq!(
        cdda_sim::regeneration::overburden_percentage(&mut world, me),
        0,
        "**nine kilograms is under the capacity**"
    );
    let two = cdda_sim::drop_item(&mut world, (0, 0), anvil, 1);
    world
        .entity_mut(two)
        .insert(cdda_sim::creature::Carried(me));
    // Eighteen kilograms against thirteen: five thousand grams over, which is 38 percent of the capacity.
    assert_eq!(
        cdda_sim::regeneration::overburden_percentage(&mut world, me),
        38,
        "**eighteen kilograms against thirteen**"
    );
    // **A full tank, so the figure is the ratio and not the stamina modifier**: the reference's case resets it for the same reason.
    world.entity_mut(me).insert(cdda_sim::creature::Stamina {
        cur: 1_000.0,
        max: 1_000.0,
    });
    assert_eq!(
        cdda_sim::regeneration::burn(&mut world, me, 100),
        53,
        "**and the step burns the base rate plus the percentage**"
    );
}
