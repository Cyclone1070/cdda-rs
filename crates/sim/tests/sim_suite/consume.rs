#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

//! **Spending charges**, the rule that makes a tool a tool.

use bevy_ecs::prelude::World;
use cdda_sim::consume::{Spent, consume_charges};
use cdda_sim::item_registry::{
    Kind, KindFacts, install_kind_facts, set_item_types, set_predicates,
};

/// A world with three kinds: a tool that spends two charges a use, a food, and a rock.
fn world_with_a_tool() -> (
    World,
    cdda_sim::ItemTypeId,
    cdda_sim::ItemTypeId,
    cdda_sim::ItemTypeId,
) {
    let kind = |id: &str| {
        let id: &'static str = Box::leak(id.to_owned().into_boxed_str());
        Kind {
            id,
            volume_ml: 250,
            weight_g: 300,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }
    };
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[kind("flashlight"), kind("sandwich"), kind("rock")],
    );
    let ids: Vec<cdda_sim::ItemTypeId> = ["flashlight", "sandwich", "rock"]
        .map(|name| cdda_sim::item_registry::id_of(&mut world, name).expect("a kind"))
        .to_vec();
    set_predicates(&mut world, &[], &[], &["flashlight".to_owned()]);
    install_kind_facts(
        &mut world,
        &[
            (
                ids[0],
                KindFacts {
                    charges_to_use: 2,
                    ..KindFacts::default()
                },
            ),
            (
                ids[1],
                KindFacts {
                    is_comestible: true,
                    charges_to_use: 1,
                    ..KindFacts::default()
                },
            ),
            (ids[2], KindFacts::default()),
        ],
    );
    (world, ids[0], ids[1], ids[2])
}

/// **Using a tool spends its charges and leaves it there.** The cost is the data's `charges_per_use`, which the store answers by kind.
#[test]
fn a_tool_spends_its_charges_and_lives() {
    let (mut world, tool, _, _) = world_with_a_tool();
    let thing = cdda_sim::drop_item(&mut world, (0, 0), tool, 5);
    assert_eq!(
        cdda_sim::item_registry::charges_to_use(&world, tool),
        2,
        "**two charges a use**, which is the tool slot's own number"
    );
    assert_eq!(consume_charges(&mut world, thing, 2), Spent::Charges);
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(thing)
            .map(|item| item.charges),
        Some(3),
        "**five less two**"
    );
}

/// **A food that is eaten up is gone**, while a food with charges left is not.
#[test]
fn a_comestible_is_destroyed_when_it_runs_out() {
    let (mut world, _, food, _) = world_with_a_tool();
    let thing = cdda_sim::drop_item(&mut world, (0, 0), food, 2);
    assert_eq!(consume_charges(&mut world, thing, 1), Spent::Charges);
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(thing)
            .map(|item| item.charges),
        Some(1)
    );
    assert_eq!(consume_charges(&mut world, thing, 1), Spent::Destroyed);
    assert!(
        world.get_entity(thing).is_err(),
        "**the last bite takes it away**"
    );
}

/// **A tool that needs no charges is destroyed by its first use**, which is the reference's `is_tool() && !ammo_required()` branch, and not a tool that lives forever.
#[test]
fn a_tool_that_needs_no_charges_is_destroyed_by_its_use() {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[Kind {
            id: "shovel",
            volume_ml: 2_000,
            weight_g: 1_500,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 5.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let shovel = cdda_sim::item_registry::id_of(&mut world, "shovel").expect("a shovel");
    set_predicates(&mut world, &[], &[], &["shovel".to_owned()]);
    install_kind_facts(&mut world, &[(shovel, KindFacts::default())]);
    let thing = cdda_sim::drop_item(&mut world, (0, 0), shovel, 1);
    assert_eq!(consume_charges(&mut world, thing, 1), Spent::Destroyed);
}

/// **A rock is refused, and a zero amount is refused**, because the reference debug-messages both rather than pretending they succeeded.
#[test]
fn nothing_and_no_amount_are_both_refused() {
    let (mut world, _, _, rock) = world_with_a_tool();
    let thing = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    assert_eq!(consume_charges(&mut world, thing, 1), Spent::Refused);
    let (mut world, tool, _, _) = world_with_a_tool();
    let thing = cdda_sim::drop_item(&mut world, (0, 0), tool, 5);
    assert_eq!(consume_charges(&mut world, thing, 0), Spent::Refused);
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(thing)
            .map(|item| item.charges),
        Some(5),
        "**a refused spend changes nothing**"
    );
}

/// **How many uses are left**, which is charges divided by what one use costs - and a thousand for anything that costs nothing, the reference's own sentinel.
#[test]
fn uses_are_charges_divided_by_the_cost() {
    let (mut world, tool, _, _) = world_with_a_tool();
    let thing = cdda_sim::drop_item(&mut world, (0, 0), tool, 5);
    assert_eq!(
        cdda_sim::consume::uses_remaining(&world, thing),
        2,
        "**five charges at two a use is two whole uses**, and the odd charge is not a third"
    );
    assert!(cdda_sim::consume::has_enough_for(&world, thing, 2));
    assert!(!cdda_sim::consume::has_enough_for(&world, thing, 3));
}

/// **A tool needs nothing says it can always be used**, because `ammo_required` is zero and `shots_remaining` answers a thousand.
#[test]
fn a_tool_that_costs_nothing_has_a_thousand_uses() {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[Kind {
            id: "shovel",
            volume_ml: 2_000,
            weight_g: 1_500,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 5.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let shovel = cdda_sim::item_registry::id_of(&mut world, "shovel").expect("a shovel");
    set_predicates(&mut world, &[], &[], &["shovel".to_owned()]);
    install_kind_facts(&mut world, &[(shovel, KindFacts::default())]);
    let thing = cdda_sim::drop_item(&mut world, (0, 0), shovel, 1);
    assert_eq!(cdda_sim::consume::uses_remaining(&world, thing), 1_000);
    assert!(cdda_sim::consume::has_enough_for(&world, thing, 999));
}

/// **A food is eaten as a whole**, so it always answers yes - unless it is counted in charges, which takes the first branch and answers from its charges.
#[test]
fn a_comestible_always_has_enough_unless_it_is_counted_in_charges() {
    let mut world = World::new();
    set_item_types(
        &mut world,
        &[
            Kind {
                id: "sandwich",
                volume_ml: 250,
                weight_g: 200,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
            Kind {
                id: "water_clean",
                volume_ml: 250,
                weight_g: 250,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            },
        ],
    );
    let sandwich = cdda_sim::item_registry::id_of(&mut world, "sandwich").expect("a sandwich");
    let water = cdda_sim::item_registry::id_of(&mut world, "water_clean").expect("water");
    install_kind_facts(
        &mut world,
        &[
            (
                sandwich,
                KindFacts {
                    is_comestible: true,
                    charges_to_use: 1,
                    ..KindFacts::default()
                },
            ),
            (
                water,
                KindFacts {
                    is_comestible: true,
                    count_by_charges: true,
                    charges_to_use: 1,
                    ..KindFacts::default()
                },
            ),
        ],
    );
    let whole = cdda_sim::drop_item(&mut world, (0, 0), sandwich, 1);
    assert!(
        cdda_sim::consume::has_enough_for(&world, whole, 5),
        "**one sandwich answers yes for five**, which is the reference's branch"
    );
    let counted = cdda_sim::drop_item(&mut world, (1, 0), water, 3);
    assert!(cdda_sim::consume::has_enough_for(&world, counted, 3));
    assert!(!cdda_sim::consume::has_enough_for(&world, counted, 4));
}

/// **A use that cannot be paid for changes nothing**, which is the point of asking before spending: a tool one charge short does not go to zero.
#[test]
fn a_use_that_cannot_be_paid_for_is_refused_without_spending() {
    let (mut world, tool, _, _) = world_with_a_tool();
    let thing = cdda_sim::drop_item(&mut world, (0, 0), tool, 1);
    assert_eq!(
        cdda_sim::consume::use_once(&mut world, thing),
        Spent::Refused
    );
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(thing)
            .map(|item| item.charges),
        Some(1),
        "**the charge is still there**"
    );
    let rich = cdda_sim::drop_item(&mut world, (1, 0), tool, 4);
    assert_eq!(
        cdda_sim::consume::use_once(&mut world, rich),
        Spent::Charges
    );
    assert_eq!(
        world
            .get::<cdda_sim::GroundItem>(rich)
            .map(|item| item.charges),
        Some(2)
    );
}
