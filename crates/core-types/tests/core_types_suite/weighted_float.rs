//! **The float-weighted pick**: `weighted_list<double, T>::pick_ent` (`weighted_list.h:284-295`).

#![allow(clippy::panic)]

use cdda_core_types::weighted_float::weighted_float_pick;

/// **A ticket of zero takes the first entry that carries weight.**
#[test]
fn the_lowest_ticket_takes_the_first() {
    assert_eq!(weighted_float_pick(&[0.0, 5.0, 5.0], 0), Some(0));
}

/// **A ticket of `UINT_MAX` reaches the total and takes the last**, which is the difference between this walk and the integer one.
#[test]
fn the_highest_ticket_takes_the_last() {
    assert_eq!(weighted_float_pick(&[5.0, 5.0], u32::MAX), Some(1));
}

/// **The boundary is where the running total reaches the ticket, not where it passes it**: at exactly half the tickets the first entry still answers, because `accumulated >= picked` is true at equality.
#[test]
fn halfway_is_still_the_first_part() {
    let half = u32::MAX / 2;
    assert_eq!(
        weighted_float_pick(&[1.0, 1.0], half),
        Some(0),
        "**equality goes to the first**"
    );
    assert_eq!(
        weighted_float_pick(&[1.0, 1.0], half + 1),
        Some(1),
        "**and one ticket past it goes to the second**"
    );
}

/// **A zero-weight entry is never chosen**, and a list of nothing but zeroes answers nothing at all.
#[test]
fn a_weightless_list_is_nothing() {
    assert_eq!(weighted_float_pick(&[0.0, 0.0], 12345), None);
    assert_eq!(weighted_float_pick(&[], 12345), None);
}

/// **A weight of one in three takes a third of the tickets**, checked against the arithmetic rather than a run of dice.
#[test]
fn a_small_weight_takes_its_share() {
    let one_third = u32::MAX / 3;
    assert_eq!(
        weighted_float_pick(&[1.0, 2.0], one_third),
        Some(0),
        "**a third of the way is still the first**"
    );
    assert_eq!(
        weighted_float_pick(&[1.0, 2.0], one_third + 1),
        Some(1),
        "**and the ticket after it is the second**"
    );
}
