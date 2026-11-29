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
