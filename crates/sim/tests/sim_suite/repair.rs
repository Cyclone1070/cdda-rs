//! What a repair attempt is doing, and whether it is worth starting.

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
