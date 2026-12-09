#![allow(clippy::expect_used)]

//! **What an item encumbers**, from the armor data the dump carries.

use bevy_ecs::prelude::World;
use cdda_sim::encumbrance::{Portion, encumbrance_on, set_armor};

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
                    layers: vec!["normal".to_owned()],
                },
                Portion {
                    covers: vec!["arm_l".to_owned()],
                    encumber: 6,
                    max_encumber: 6,
                    coverage: 95,
                    volume_encumber_modifier: 1.0,
                    layers: vec!["normal".to_owned()],
                },
                Portion {
                    covers: vec!["arm_r".to_owned()],
                    encumber: 6,
                    max_encumber: 6,
                    coverage: 95,
                    volume_encumber_modifier: 1.0,
                    layers: vec!["normal".to_owned()],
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

#[allow(mismatched_lifetime_syntaxes)]
fn kind(id: &str) -> cdda_sim::item_registry::Kind<'_> {
    cdda_sim::item_registry::Kind {
        id,
        volume_ml: 2_500,
        weight_g: 600,
        pockets: &[],
        thrown_damage: 0.0,
        melee_bash: 1.0,
        melee_cut: 0.0,
        melee_stab: 0.0,
        to_hit: 0,
    }
}

fn portion(part: &str, encumber: i32, max_encumber: i32) -> Portion {
    Portion {
        covers: vec![part.to_owned()],
        encumber,
        max_encumber,
        coverage: 95,
        volume_encumber_modifier: 1.0,
        layers: vec!["normal".to_owned()],
    }
}

/// **Everything a creature wears on a part adds up**, which is the sum `outfit::item_encumb` makes.
#[test]
fn what_a_creature_wears_adds_up_on_the_part_they_share() {
    use cdda_sim::creature::{Wore, wear};
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(&mut world, &[kind("hoodie"), kind("jacket")]);
    let hoodie = cdda_sim::item_registry::id_of(&mut world, "hoodie").expect("a hoodie");
    let jacket = cdda_sim::item_registry::id_of(&mut world, "jacket").expect("a jacket");
    set_armor(
        &mut world,
        &[
            (hoodie, vec![portion("torso", 6, 12)]),
            (jacket, vec![portion("torso", 4, 8)]),
        ],
    );
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // Wearing costs moves, which a creature spawned for a test does not have yet.
    cdda_sim::creature::give_moves(&mut world, survivor, 1_000);
    let first = cdda_sim::drop_item(&mut world, (0, 0), hoodie, 1);
    world
        .entity_mut(first)
        .insert(cdda_sim::creature::Garment::default());
    world
        .entity_mut(first)
        .insert(cdda_sim::creature::Carried(survivor));
    let second = cdda_sim::drop_item(&mut world, (0, 0), jacket, 1);
    world
        .entity_mut(second)
        .insert(cdda_sim::creature::Garment::default());
    world
        .entity_mut(second)
        .insert(cdda_sim::creature::Carried(survivor));
    assert_eq!(wear(&mut world, survivor, first), Wore::Worn);
    assert_eq!(wear(&mut world, survivor, second), Wore::Worn);
    assert_eq!(
        cdda_sim::encumbrance::worn_encumbrance(&world, survivor, "torso"),
        10,
        "**six and four on the same torso**"
    );
    assert_eq!(
        cdda_sim::encumbrance::worn_encumbrance(&world, survivor, "arm_l"),
        0,
        "**and nothing on an arm**, which neither covers"
    );
}

/// **A fitted, variable-size garment is halved in the worn sum too**, because the flags the rule reads are the item's own.
#[test]
fn a_fitted_garment_is_halved_in_the_worn_sum() {
    use cdda_sim::creature::{Garment, Wore, WornFlags, wear};
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(&mut world, &[kind("hoodie")]);
    let hoodie = cdda_sim::item_registry::id_of(&mut world, "hoodie").expect("a hoodie");
    set_armor(&mut world, &[(hoodie, vec![portion("torso", 6, 12)])]);
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // Wearing costs moves, which a creature spawned for a test does not have yet.
    cdda_sim::creature::give_moves(&mut world, survivor, 1_000);
    let garment = cdda_sim::drop_item(&mut world, (0, 0), hoodie, 1);
    world.entity_mut(garment).insert(Garment::default());
    world
        .entity_mut(garment)
        .insert(WornFlags(vec!["FIT".to_owned(), "VARSIZE".to_owned()]));
    world
        .entity_mut(garment)
        .insert(cdda_sim::creature::Carried(survivor));
    assert_eq!(wear(&mut world, survivor, garment), Wore::Worn);
    assert_eq!(
        cdda_sim::encumbrance::worn_encumbrance(&world, survivor, "torso"),
        3,
        "**six halves to three**"
    );
}

/// **The turn recomputes what a creature is wearing**, so a rule that asks a limb what it costs reads a number the schedule wrote, not one a caller guessed.
#[test]
fn a_turn_writes_the_encumbrance_of_what_is_worn() {
    use cdda_sim::creature::{Wore, take_off, wear};
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(&mut world, &[kind("hoodie"), kind("jacket")]);
    let hoodie = cdda_sim::item_registry::id_of(&mut world, "hoodie").expect("a hoodie");
    let jacket = cdda_sim::item_registry::id_of(&mut world, "jacket").expect("a jacket");
    // **A hoodie is a normal layer and a jacket an outer one**, so wearing both costs no stacking penalty: two garments
    // in one layer would, and the reference says street clothes do not (`character_attire.cpp:908-927`).
    let mut over = portion("torso", 4, 8);
    over.layers = vec!["outer".to_owned()];
    set_armor(
        &mut world,
        &[
            (hoodie, vec![portion("torso", 6, 12)]),
            (jacket, vec![over]),
        ],
    );
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    cdda_sim::creature::give_moves(&mut world, survivor, 1_000);
    let first = cdda_sim::drop_item(&mut world, (0, 0), hoodie, 1);
    world
        .entity_mut(first)
        .insert(cdda_sim::creature::Garment::default());
    world
        .entity_mut(first)
        .insert(cdda_sim::creature::Carried(survivor));
    let second = cdda_sim::drop_item(&mut world, (0, 0), jacket, 1);
    world
        .entity_mut(second)
        .insert(cdda_sim::creature::Garment::default());
    world
        .entity_mut(second)
        .insert(cdda_sim::creature::Carried(survivor));
    assert_eq!(wear(&mut world, survivor, first), Wore::Worn);
    assert_eq!(wear(&mut world, survivor, second), Wore::Worn);
    cdda_sim::turn::run_turn(&mut world);
    assert_eq!(
        cdda_sim::encumbrance::part_encumbrance(&world, survivor, "torso"),
        10,
        "**six and four, written by the turn**"
    );
    // Taking the jacket off is felt by the next turn, and the part it covered drops to what is left.
    assert!(take_off(&mut world, second), "**the jacket comes off**");
    cdda_sim::turn::run_turn(&mut world);
    assert_eq!(
        cdda_sim::encumbrance::part_encumbrance(&world, survivor, "torso"),
        6,
        "**the hoodie alone**"
    );
}

/// **A layer costs the sum of its pieces minus the largest**, which is the reference's "doubling every item except the highest".
///
/// Reference: `layer_details::layer` (`src/character.cpp:4157-4180`). Four, six and two give six - the four and the two count, the six is free - and the **order worn does not matter**
/// because the largest is always the free one.
#[test]
fn a_layer_costs_the_sum_of_its_pieces_minus_the_largest() {
    use cdda_sim::encumbrance::LayerStack;
    let mut stack = LayerStack::default();
    assert_eq!(stack.layer(4, false), 0, "**the first piece is free**");
    assert_eq!(
        stack.layer(6, false),
        4,
        "the smaller one is counted when a larger arrives"
    );
    assert_eq!(
        stack.layer(2, false),
        2,
        "and a smaller still is counted straight away"
    );
    assert_eq!(stack.total, 6, "**twelve minus the six that is free**");
    assert_eq!(stack.max, 6, "six is the free one");
}

/// **A layer charges nothing unless a garment arrived out of order**, which is the reference's `is_conflicting` gate: wearing two shirts in the right order is free, and putting the outer one
/// on first is not.
#[test]
fn a_layer_charges_nothing_unless_a_garment_arrived_out_of_order() {
    use cdda_sim::encumbrance::LayerStack;
    let mut in_order = LayerStack::default();
    in_order.layer(4, false);
    in_order.layer(6, false);
    assert_eq!(in_order.penalty(), 0, "**in order costs nothing**");
    let mut out_of_order = LayerStack::default();
    out_of_order.layer(4, false);
    out_of_order.layer(6, true);
    assert_eq!(
        out_of_order.penalty(),
        4,
        "**out of order charges the smaller ones**"
    );
}

/// **A piece of no encumbrance does not join the layer**, which the reference says before anything else: a semitangible thing sits in the layer without counting.
#[test]
fn a_piece_that_encumbers_nothing_does_not_join_the_layer() {
    use cdda_sim::encumbrance::LayerStack;
    let mut stack = LayerStack::default();
    assert_eq!(stack.layer(0, true), 0);
    assert!(stack.pieces.is_empty(), "**nothing was added**");
    assert!(
        !stack.conflicting,
        "and it did not make the layer conflicting"
    );
}

/// **Street clothes cost nothing**, which is the reference's own worked example: a t-shirt, a shirt and a jacket are on three layers, so no layer ever holds two garments.
///
/// Reference: the comment above `outfit::item_encumb` (`character_attire.cpp:908-927`) says exactly this - *"A T-shirt, shirt, jacket on torso/arms ... being on a different layer ... therefore
/// accumulating no encumbrance"*.
#[test]
fn street_clothes_do_not_stack() {
    use cdda_sim::encumbrance::part_layer_penalty;
    // skintight 5, normal 6, outer 8, worn in the order a survivor dresses.
    assert_eq!(part_layer_penalty(&[(1, 5), (2, 6), (4, 8)]), 0);
}

/// **Two shirts in one layer cost the second**, which is the rule the layer penalty exists for: the first is the layer's free piece and the second is charged.
#[test]
fn two_shirts_in_one_layer_cost_the_second() {
    use cdda_sim::encumbrance::part_layer_penalty;
    assert_eq!(
        part_layer_penalty(&[(2, 5), (2, 5)]),
        5,
        "**the second shirt is what the layer costs**"
    );
    assert_eq!(
        part_layer_penalty(&[(2, 5)]),
        0,
        "**one shirt costs nothing**"
    );
}

/// **A jacket over a shirt is free; a shirt put on over a jacket is not.** The second is the reference's `item_layer < highest_layer_so_far` case: a garment worn inside something that is
/// already outside it makes the inside layer conflict, and a conflicting layer charges its pieces.
#[test]
fn the_order_garments_are_worn_in_decides_the_penalty() {
    use cdda_sim::encumbrance::part_layer_penalty;
    assert_eq!(
        part_layer_penalty(&[(2, 5), (4, 8)]),
        0,
        "**shirt then jacket**"
    );
    assert_eq!(
        part_layer_penalty(&[(4, 8), (2, 5)]),
        5,
        "**jacket then shirt**"
    );
}

/// **A garment costs the layer between two and ten**, which is the reference's clamp and the reason a heavy coat cannot burden a survivor without limit.
#[test]
fn a_garment_costs_every_layer_between_two_and_ten() {
    use cdda_sim::encumbrance::layering_encumbrance;
    assert_eq!(layering_encumbrance(0), 2, "**nothing still costs two**");
    assert_eq!(layering_encumbrance(1), 2);
    assert_eq!(layering_encumbrance(7), 7);
    assert_eq!(
        layering_encumbrance(40),
        10,
        "**a heavy coat costs at most ten**"
    );
}

/// **Two of the same garment cost the second**, through the store: a hoodie put on twice pays its encumbrance once as armour and once as the layer it breaks.
///
/// Reference: `outfit::item_encumb` (`character_attire.cpp:930-970`) - the armour figure is `armor_encumbrance` and the stacking penalty is `layer_penalty`, and both end up in the
/// number a limb score reads.
#[test]
fn two_hoodies_cost_the_second_through_the_store() {
    use cdda_sim::creature::{Garment, Wore, wear};
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(&mut world, &[kind("hoodie")]);
    let hoodie = cdda_sim::item_registry::id_of(&mut world, "hoodie").expect("a hoodie");
    set_armor(&mut world, &[(hoodie, vec![portion("torso", 6, 12)])]);
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    cdda_sim::creature::give_moves(&mut world, survivor, 10_000);
    let put_on = |world: &mut World| {
        let garment = cdda_sim::drop_item(world, (0, 0), hoodie, 1);
        world.entity_mut(garment).insert(Garment::default());
        world
            .entity_mut(garment)
            .insert(cdda_sim::creature::Carried(survivor));
        assert_eq!(wear(world, survivor, garment), Wore::Worn);
    };
    put_on(&mut world);
    assert_eq!(
        cdda_sim::encumbrance::worn_layer_penalty(&world, survivor, "torso"),
        0,
        "**one hoodie breaks no layer**"
    );
    put_on(&mut world);
    assert_eq!(
        cdda_sim::encumbrance::worn_layer_penalty(&world, survivor, "torso"),
        6,
        "**the second hoodie is what the layer costs**"
    );
}

/// **A full pocket costs more than an empty one**, which is the reference's `relative_encumbrance` term.
///
/// Reference: `item::get_encumber` (`item.cpp:8374-8379`) adds `ceil(relative_encumbrance * (max_encumber - encumber))`, so a pack's own figure is its floor and its
/// contents walk it up to `max_encumber`. The port could not answer this while nothing carried capacity; it carries it now.
#[test]
fn a_full_pocket_costs_more_than_an_empty_one() {
    let mut world = World::new();
    let pocket = cdda_sim::pockets::Pocket {
        capacity_ml: 1_500,
        max_weight_g: 0,
        max_item_ml: None,
        watertight: false,
        airtight: false,
        max_item_length_mm: 0,
        min_item_length_mm: 0,
        holster: false,
        ablative: false,
    };
    let pack = cdda_sim::item_registry::Kind {
        pockets: std::slice::from_ref(&pocket),
        ..kind("backpack")
    };
    cdda_sim::item_registry::set_item_types(&mut world, &[pack, kind("rock")]);
    let pack = cdda_sim::item_registry::id_of(&mut world, "backpack").expect("a pack");
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("a rock");
    cdda_sim::item_registry::set_item_volumes(&mut world, &[(rock, 750)]);
    set_armor(&mut world, &[(pack, vec![portion("torso", 6, 12)])]);
    let worn = cdda_sim::drop_item(&mut world, (0, 0), pack, 1);
    assert!(
        cdda_sim::encumbrance::fullness_of(&world, worn) < f32::EPSILON,
        "**nothing inside, nothing to pay**"
    );
    assert_eq!(
        cdda_sim::encumbrance::encumbrance_on(&world, pack, "torso", 0.0, false),
        6
    );
    let inside = cdda_sim::drop_item(&mut world, (0, 0), rock, 1);
    assert!(
        cdda_sim::containment::put_inside(&mut world, inside, worn),
        "**the rock goes in the pack**"
    );
    assert!(
        (cdda_sim::encumbrance::fullness_of(&world, worn) - 0.5).abs() < 1e-6,
        "**half a pack**"
    );
    assert_eq!(
        cdda_sim::encumbrance::encumbrance_on(&world, pack, "torso", 0.5, false),
        9,
        "**six plus half of the growth to twelve**"
    );
}
