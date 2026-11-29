//! What a repair attempt is doing, and whether it is worth starting.

#![allow(clippy::expect_used, clippy::panic)]

use cdda_sim::repair::{Action, Target, default_action};

/// A plain piece of clothing nobody has damaged or resized.
fn plain() -> Target {
    Target {
        damaged: false,
        resizable: false,
        fits: true,
        undersized: false,
        oversized: false,
        sizing_matters: true,
        tailor_is_tiny: false,
    }
}

/// **The order of a repair's possible actions is the reference's, and every branch is reachable.**
///
/// Reference: `repair_item_actor::default_action` (`iuse_actor.cpp:3411-3445`). The order is the rule: damage is repaired before anything else, refitting comes before resizing, and
/// **practice is the last answer rather than the first** - an item that can still be repaired is repaired, even by a tailor who has everything left to learn.
#[test]
fn a_repair_does_the_first_thing_that_is_wrong() {
    // **Damage first**, whatever else is true of the item: a damaged, unfitted, resizable thing is repaired rather than refitted.
    let damaged = Target {
        damaged: true,
        resizable: true,
        fits: false,
        ..plain()
    };
    assert_eq!(
        default_action(damaged, 0, 10),
        Action::Repair,
        "**damage first**"
    );
    // **Then refitting**: an intact thing that does not fit is refitted.
    let unfitted = Target {
        resizable: true,
        fits: false,
        ..plain()
    };
    assert_eq!(
        default_action(unfitted, 0, 10),
        Action::Refit,
        "**then refitting**"
    );
    // **Then resizing, and only for a resizable thing whose size matters**: a tiny tailor takes in a normal garment.
    let small_tailor = Target {
        resizable: true,
        tailor_is_tiny: true,
        ..plain()
    };
    assert_eq!(
        default_action(small_tailor, 0, 10),
        Action::Downsize,
        "**a tiny tailor takes it in**"
    );
    // **And a large tailor lets out an undersized one.**
    let large_tailor = Target {
        resizable: true,
        undersized: true,
        ..plain()
    };
    assert_eq!(
        default_action(large_tailor, 0, 10),
        Action::Upsize,
        "**a large tailor lets it out**"
    );
    // **A garment that is both undersized and oversized is neither**: the reference refuses to resize it either way, which is how a thing that is the wrong size in both
    // directions ends up as practice.
    let both = Target {
        resizable: true,
        undersized: true,
        oversized: true,
        ..plain()
    };
    assert_eq!(
        default_action(both, 0, 10),
        Action::Practice,
        "**wrong in both directions is not a resize**"
    );
    // **A resizing action needs `VARSIZE` and a size that matters**: without either, there is nothing to do but practice.
    let fixed_shape = Target {
        tailor_is_tiny: true,
        ..plain()
    };
    assert_eq!(
        default_action(fixed_shape, 0, 10),
        Action::Practice,
        "**a rigid garment cannot be taken in**"
    );
    let size_ignored = Target {
        resizable: true,
        sizing_matters: false,
        tailor_is_tiny: true,
        ..plain()
    };
    assert_eq!(
        default_action(size_ignored, 0, 10),
        Action::Practice,
        "**and neither can one whose size nothing cares about**"
    );
    // **Practice while the skill can still rise, nothing once it cannot** - the reference's last two arms.
    assert_eq!(
        default_action(plain(), 3, 3),
        Action::Practice,
        "**at the training ceiling, still practice**"
    );
    assert_eq!(
        default_action(plain(), 4, 3),
        Action::Nothing,
        "**above it, nothing**"
    );
}

/// **A repair takes a thousandth of an item's health off, and a failed one adds a thousandth that may break it.**
///
/// Reference: `item::mod_damage` (`item.cpp:9441-9465`) and `item::set_damage` (`:964-967`): the destroy test is `( damage + qty ) > max_damage`, and the write clamps to
/// `[degradation, max_damage]`. **The floor is the degradation**, so a worn item can be repaired only back to the wear it has taken - the reason `repairable_levels` exists, and the
/// half a port loses by clamping to zero.
#[test]
fn a_repair_takes_a_step_off_and_a_failure_may_break_the_item() {
    // **A clean item at three thousand of four thousand**: repair brings it to two thousand.
    let repaired = cdda_sim::repair::repair_succeeded(3_000, 0, 4_000);
    assert_eq!(
        repaired,
        cdda_sim::repair::Damaged {
            damage: 2_000,
            destroyed: false
        },
        "**one step off**"
    );
    // **But no further than its degradation**: an item worn to twenty-five hundred can only be brought back to twenty-five hundred.
    let worn = cdda_sim::repair::repair_succeeded(3_000, 2_500, 4_000);
    assert_eq!(
        worn.damage, 2_500,
        "**a repair cannot undo wear the item has taken**"
    );
    // **A failure adds a step and does not break an item that can take it.**
    let failed = cdda_sim::repair::repair_failed(3_000, 0, 4_000);
    assert_eq!(
        failed,
        cdda_sim::repair::Damaged {
            damage: 4_000,
            destroyed: false
        },
        "**four thousand is not past four thousand**"
    );
    // **And it breaks one that cannot**: the destroy test is `>`, so the item is clamped to its maximum and gone at once.
    let broken = cdda_sim::repair::repair_failed(3_500, 0, 4_000);
    assert_eq!(
        broken,
        cdda_sim::repair::Damaged {
            damage: 4_000,
            destroyed: true
        },
        "**past the maximum is destroyed**"
    );
    // **An unbreakable thing is untouched by either**, which is the reference's first line.
    assert_eq!(
        cdda_sim::repair::mod_damage(1_000, 0, 4_000, cdda_sim::repair::DAMAGE_STEP, true),
        cdda_sim::repair::Damaged {
            damage: 1_000,
            destroyed: false
        },
        "**an unbreakable thing takes no damage**"
    );
    // **And a repair at zero damage stays at zero**: the change is clamped from below by the degradation, and zero is not negative.
    assert_eq!(
        cdda_sim::repair::repair_succeeded(0, 0, 4_000).damage,
        0,
        "**nothing to repair, nothing below zero**"
    );
}

/// A damaged garment, a competent tailor, and a plain tool - the facts an attempt starts from.
fn damaged_garment() -> cdda_sim::repair::Facts {
    cdda_sim::repair::Facts {
        target: Target {
            damaged: true,
            ..plain()
        },
        skill: 4,
        trains_to: 8,
        tool_quality: 2,
        dex: 8,
        material_difficulty: 1,
        damage: 3_000,
        degradation: 0,
        damage_max: 4_000,
    }
}

/// **One attempt, from the action to the item's fate, in the reference's order.**
///
/// Reference: `repair_item_actor::repair` (`iuse_actor.cpp:3480-3560`): the action is chosen, the chances follow from that action's difficulty, the roll is taken, and **a failure
/// comes before the action's own arm** - so a failure hurts the item whatever the tailor was trying to do, which is the case that makes an unskilled outfitter ruin a garment they were
/// only practising on.
#[test]
fn an_attempt_ends_in_the_item_being_repaired_hurt_or_untouched() {
    // **A plain tool in unpractised hands**, whose two chances are both small but above zero: with a competent tailor the same garment is impossible to break, which is the
    // reference's own arithmetic and the reason these cases are written with skill one.
    let unskilled = cdda_sim::repair::Facts {
        skill: 1,
        tool_quality: 0,
        ..damaged_garment()
    };
    // **A good roll repairs it**: a damaged item is `RT_REPAIR`, and a success takes a step off.
    let repaired = cdda_sim::repair::attempt(unskilled, 0.0);
    assert_eq!(
        repaired,
        cdda_sim::repair::Outcome::Repaired(cdda_sim::repair::Damaged {
            damage: 2_000,
            destroyed: false
        }),
        "**a success takes a step off**"
    );
    // **The roll's middle changes nothing**: time spent, no damage either way.
    assert_eq!(
        cdda_sim::repair::attempt(unskilled, 0.5),
        cdda_sim::repair::Outcome::Unchanged,
        "**a neutral roll leaves the item alone**"
    );
    // **A bad roll hurts it** - and here it is the failure arm that decides, not the repair.
    let hurt = cdda_sim::repair::attempt(unskilled, 0.999);
    assert!(
        matches!(hurt, cdda_sim::repair::Outcome::Damaged(_)),
        "**a bad roll must hurt the item, got {hurt:?}**"
    );
    if let cdda_sim::repair::Outcome::Damaged(after) = hurt {
        assert_eq!(after.damage, 4_000, "**a failure adds a step**");
    }
    // **An item with nothing wrong and a skill past the training point is not worth starting**: `AS_CANT`, before any roll.
    let finished = cdda_sim::repair::Facts {
        target: plain(),
        skill: 9,
        trains_to: 8,
        ..unskilled
    };
    assert_eq!(
        cdda_sim::repair::attempt(finished, 0.0),
        cdda_sim::repair::Outcome::Cant,
        "**nothing to do is not an attempt**"
    );
    // **But the same item still teaches a tailor who can learn**, and a good roll there is a retry rather than a repair.
    let learning = cdda_sim::repair::Facts {
        skill: 3,
        trains_to: 8,
        ..finished
    };
    assert_eq!(
        cdda_sim::repair::attempt(learning, 0.0),
        cdda_sim::repair::Outcome::Retry,
        "**practice teaches and leaves the item alone**"
    );
    // **And a failure on that practice still hurts the item**, which is the reference's failure-first order.
    let practising = cdda_sim::repair::Facts {
        skill: 0,
        ..learning
    };
    assert!(
        matches!(
            cdda_sim::repair::attempt(practising, 0.999),
            cdda_sim::repair::Outcome::Damaged(_)
        ),
        "**a failed practice attempt can still ruin the garment**"
    );
}

/// **A repair spends one repair item per two hundred and fifty millilitres, and never less than one.**
///
/// Reference: `repair_item_actor::handle_components` (`iuse_actor.cpp:3191-3193`): `max( 1, ceil( base_volume * cost_scaling / 250_ml ) )` when checking, the same with
/// `roll_remainder` when spending. The floor of one is what makes a torn sock cost a whole patch, and the ceiling is what a caller who is only asking must assume.
#[test]
fn a_repair_spends_a_patch_per_two_hundred_and_fifty_millilitres() {
    // **One for anything up to a quarter of a litre**, which is the floor of one.
    assert_eq!(
        cdda_sim::repair::repair_items_needed(100, 1.0, true),
        1,
        "**a small garment needs one patch**"
    );
    assert_eq!(
        cdda_sim::repair::repair_items_needed(250, 1.0, true),
        1,
        "**and exactly a quarter of a litre still needs one**"
    );
    // **Four for a litre.**
    assert_eq!(
        cdda_sim::repair::repair_items_needed(1_000, 1.0, true),
        4,
        "**a litre needs four**"
    );
    // **And the tool's scaling multiplies the bill**, which is what a tool with `cost_scaling` above one is for.
    assert_eq!(
        cdda_sim::repair::repair_items_needed(1_000, 2.0, true),
        8,
        "**a wasteful tool doubles the bill**"
    );
    // **Checking asks for the ceiling; spending rolls the fraction**, so a thing of 375 ml is two patches when asked about and one when done.
    assert_eq!(
        cdda_sim::repair::repair_items_needed(375, 1.0, true),
        2,
        "**checking assumes the worst**"
    );
    assert_eq!(
        cdda_sim::repair::repair_items_needed(375, 1.0, false),
        1,
        "**spending rolls the fraction and sometimes pays less**"
    );
    // **A thing with no volume still needs one**: the floor comes before the arithmetic's answer.
    assert_eq!(
        cdda_sim::repair::repair_items_needed(0, 1.0, true),
        1,
        "**nothing to patch still needs a patch**"
    );
}

/// **A repair takes the first patch the survivor really has, carried before dropped, and spends it.**
///
/// Reference: `handle_components` (`iuse_actor.cpp:3204-3245`) builds the candidates in the tool's material order and `select_item_component` (`crafting.cpp:1893-1912`) takes the
/// **first** for an NPC - no menu, no roll. The order of `patches` is therefore the answer, and what is missing is skipped rather than substituted.
#[test]
fn a_repair_takes_the_first_patch_it_has() {
    use bevy_ecs::prelude::World;
    let mut world = World::new();
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &["rag", "cotton_patchwork", "leather_patch"].map(|id| cdda_sim::item_registry::Kind {
            id,
            volume_ml: 100,
            weight_g: 20,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 1.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }),
    );
    let vlad = cdda_sim::creature::spawn_creature(&mut world, "Vlad", (0, 0, 0));
    cdda_sim::npcs::make_npc(&mut world, vlad, "vlad");
    let rag = cdda_sim::item_registry::id_of(&mut world, "rag").expect("the rag");
    let patchwork =
        cdda_sim::item_registry::id_of(&mut world, "cotton_patchwork").expect("the patchwork");
    let leather = cdda_sim::item_registry::id_of(&mut world, "leather_patch").expect("the leather");
    let carry = |world: &mut World, kind: cdda_sim::ItemTypeId, how_many: i32| {
        for _ in 0..how_many {
            world.spawn((
                cdda_sim::GroundItem {
                    kind,
                    charges: 1,
                    age: 0,
                    burnt: 0,
                    damage: 0,
                    burn: None,
                },
                cdda_sim::creature::Carried(vlad),
            ));
        }
    };
    let patches = ["rag".to_owned(), "cotton_patchwork".to_owned()];
    // **Nothing to patch with, nothing taken.**
    assert_eq!(
        cdda_sim::repair::take_patch(&mut world, vlad, &patches, 2),
        None,
        "**no patch, no repair**"
    );
    // **One rag is not the two needed, and the second candidate is used instead when it has enough.**
    carry(&mut world, rag, 1);
    carry(&mut world, patchwork, 2);
    assert_eq!(
        cdda_sim::repair::take_patch(&mut world, vlad, &patches, 2),
        Some("cotton_patchwork".to_owned()),
        "**the first patch with enough, which skips the rag that has not**"
    );
    // **And the two patchworks are gone**: what was taken was really spent.
    assert_eq!(
        cdda_sim::inventory::count_of(&world, vlad, "cotton_patchwork"),
        (0, 0),
        "**the patchwerk is spent, not borrowed**"
    );
    assert_eq!(
        cdda_sim::inventory::count_of(&world, vlad, "rag").0,
        1,
        "**and the rag it could not use is still there**"
    );
    // **Both candidates available**: the data's order decides, and the first wins.
    carry(&mut world, rag, 2);
    carry(&mut world, patchwork, 2);
    assert_eq!(
        cdda_sim::repair::take_patch(&mut world, vlad, &patches, 2),
        Some("rag".to_owned()),
        "**with both in hand, the data's first patch is spent**"
    );
    assert_eq!(
        cdda_sim::inventory::count_of(&world, vlad, "cotton_patchwork"),
        (2, 2),
        "**and the second is untouched**"
    );
    // **A patch on the ground is used when none is carried**, and a candidate the survivor lacks is skipped.
    cdda_sim::drop_item(&mut world, (0, 0), leather, 1);
    // **A patch in hand is preferred to the same patch on the ground**, which is the reference's `player_has` before `map_has`.
    carry(&mut world, leather, 1);
    assert_eq!(
        cdda_sim::repair::take_patch(&mut world, vlad, &["leather_patch".to_owned()], 1),
        Some("leather_patch".to_owned()),
        "**the one in hand goes first**"
    );
    assert_eq!(
        cdda_sim::inventory::count_of(&world, vlad, "leather_patch").0,
        0,
        "**and the one in hand is the one spent**"
    );
    let mut ground = world.query::<(&cdda_sim::GroundItem, &cdda_sim::Position)>();
    let on_the_floor = ground
        .iter(&world)
        .filter(|(item, at)| item.kind == leather && (at.x, at.y) == (0, 0))
        .count();
    assert_eq!(on_the_floor, 1, "**leaving the one on the ground**");
    cdda_sim::PositionIndex::rebuild(&mut world);
    assert_eq!(
        cdda_sim::repair::take_patch(&mut world, vlad, &["leather_patch".to_owned()], 1),
        Some("leather_patch".to_owned()),
        "**a patch lying at the survivor's feet is still a patch**"
    );
}
