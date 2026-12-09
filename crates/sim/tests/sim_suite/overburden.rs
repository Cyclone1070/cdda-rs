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
    // **A character feels pain**: `mod_pain` changes a present component rather than inventing one, and the port models a thing with no pain as one that cannot feel it.
    world.entity_mut(me).insert(cdda_sim::creature::Pain(0));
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

/// **A body that strains under the weight complains**: the pain chance that follows the burn.
///
/// Reference: `Character::burn_move_stamina` (`character.cpp:7010-7021`), and the upstream case `burning_stamina_when_overburdened_may_cause_pain`
/// (`char_stamina_test.cpp:378-420`). The chance is `one_in( 35 - 5 * carried / ( capacity / 2 ) )` - one in twenty-five at exactly capacity, one in
/// one at three and a half times it, because `one_in` is certain when its chance is one or less. It is asked only of a character over their capacity
/// **and** either out of breath or with a bad back, and the pain it adds is one, capped at a hundred, and only while the excess in eight-hundred-gram
/// steps is more than the pain already felt.
fn a_body_under_load() -> (World, Entity, cdda_sim::ItemTypeId) {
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
    // **A character feels pain**: `mod_pain` changes a present component rather than inventing one, and a thing with no pain is one the port models as unable to feel it.
    world.entity_mut(me).insert(cdda_sim::creature::Pain(0));
    let anvil = cdda_sim::item_registry::id_of(&mut world, "anvil").expect("the anvil");
    (world, me, anvil)
}

/// Loads the creature with `count` anvils of nine kilograms and answers what it carries.
fn load(world: &mut World, me: Entity, anvil: cdda_sim::ItemTypeId, count: usize) {
    for _ in 0..count {
        let carried = cdda_sim::drop_item(world, (0, 0), anvil, 1);
        world
            .entity_mut(carried)
            .insert(cdda_sim::creature::Carried(me));
    }
}

#[test]
fn a_load_within_capacity_never_hurts() {
    let (mut world, me, anvil) = a_body_under_load();
    load(&mut world, me, anvil, 1);
    let _ = cdda_sim::regeneration::burn(&mut world, me, 100);
    assert_eq!(
        world.get::<cdda_sim::creature::Pain>(me).map(|pain| pain.0),
        Some(0),
        "**nine kilograms is not a strain**"
    );
}

#[test]
fn three_and_a_half_times_the_capacity_hurts_a_body_out_of_breath() {
    let (mut world, me, anvil) = a_body_under_load();
    // Thirteen kilograms of capacity, so five anvils (forty-five) is three and a half times it: the chance is certain there.
    load(&mut world, me, anvil, 5);
    world.entity_mut(me).insert(cdda_sim::creature::Stamina {
        cur: 0.0,
        max: 1_000.0,
    });
    let _ = cdda_sim::regeneration::burn(&mut world, me, 100);
    assert_eq!(
        world.get::<cdda_sim::creature::Pain>(me).map(|pain| pain.0),
        Some(1),
        "**the body strains under the weight**"
    );
}

#[test]
fn a_bad_back_hurts_at_the_same_load_even_with_breath_to_spare() {
    let (mut world, me, anvil) = a_body_under_load();
    load(&mut world, me, anvil, 5);
    cdda_sim::traits::add_trait(&mut world, me, "BADBACK");
    let _ = cdda_sim::regeneration::burn(&mut world, me, 100);
    assert_eq!(
        world.get::<cdda_sim::creature::Pain>(me).map(|pain| pain.0),
        Some(1),
        "**a bad back is the other way to be allowed to feel it**"
    );
}

#[test]
fn the_pain_a_load_can_add_is_capped_and_earned() {
    let (mut world, me, anvil) = a_body_under_load();
    load(&mut world, me, anvil, 5);
    world.entity_mut(me).insert(cdda_sim::creature::Stamina {
        cur: 0.0,
        max: 1_000.0,
    });
    // Forty-five kilograms against thirteen: thirty-two over, which is forty steps of eight hundred grams - more than the pain already felt.
    assert_eq!(cdda_sim::regeneration::strain_pain(&mut world, me), Some(1));
    // **With the pain already past the excess** the strain adds nothing, which is the reference's own guard.
    world.entity_mut(me).insert(cdda_sim::creature::Pain(50));
    assert_eq!(
        cdda_sim::regeneration::strain_pain(&mut world, me),
        None,
        "**fifty beats forty**"
    );
}
