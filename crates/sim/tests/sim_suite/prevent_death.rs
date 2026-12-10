//! **A body that should have died is pulled back to one hit point**: `Character::prevent_death` (`character.cpp:3745-3754`).
//!
//! Reference: the loop walks `get_all_body_parts( only_main )`, and for each **vital** part whose current hit points are at or below zero, sets them to one. Three filters, and all three matter:
//! only main parts are visited, only vital ones are raised, and the test is `<= 0` rather than `== 0` - a part driven well past zero comes back to one exactly as a part sitting at zero does.
//!
//! `cached_dead_state.reset()` is the reference's other half and is not a rule about a part: it drops a cache that the port does not keep, because the port asks whether a body is dead when it
//! needs to know rather than remembering the answer.

#![allow(clippy::expect_used, clippy::panic)]

use cdda_sim::body::part_health::{PartHealth, prevent_death};

fn a_part(vital: bool, is_main: bool, hp_cur: i32) -> PartHealth {
    PartHealth {
        vital,
        is_main,
        hp_cur,
    }
}

/// **A vital main part at zero is raised to one**, and one that is still above zero is left alone.
#[test]
fn a_dying_body_is_pulled_back() {
    let mut parts = [a_part(true, true, 0), a_part(true, true, 5)];
    assert_eq!(prevent_death(&mut parts), 1, "**one part was dying**");
    assert_eq!(parts[0].hp_cur, 1, "**and it is at one**");
    assert_eq!(parts[1].hp_cur, 5, "**while the healthy one is untouched**");
}

/// **A part driven past zero comes back to one, not to zero**: the reference tests `<= 0`, so a limb at minus ten is as dying as one at zero and lands in the same place.
#[test]
fn past_zero_is_the_same_as_zero() {
    let mut parts = [a_part(true, true, -10)];
    assert_eq!(prevent_death(&mut parts), 1);
    assert_eq!(parts[0].hp_cur, 1, "**one, not minus nine**");
}

/// **Only a main part is visited**: a sub-part at zero is not where the body's life is counted, so the search never sees it.
#[test]
fn a_sub_part_is_not_the_body() {
    let mut parts = [a_part(true, false, 0)];
    assert_eq!(prevent_death(&mut parts), 0, "**nothing was raised**");
    assert_eq!(parts[0].hp_cur, 0, "**and it stays where it was**");
}

/// **Only a vital part is raised**: a main part that is not vital can sit at zero without the body being lost.
#[test]
fn an_unimportant_part_can_be_lost() {
    let mut parts = [a_part(false, true, 0)];
    assert_eq!(prevent_death(&mut parts), 0);
    assert_eq!(parts[0].hp_cur, 0);
}
