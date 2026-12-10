//! **How many hit points a body part has, and what happens to a body that should have died.**
//!
//! Reference: `bodypart`'s `hp_cur` and `hp_max` (`bodypart.h`), and `Character::prevent_death` (`character.cpp:3745-3754`), which walks the **main** parts and raises every **vital** one at or
//! below zero back to one.
//!
//! The port keeps a part's hit points with the part rather than on the creature's body: the rule is a loop over parts, so a list of parts is all it needs, and the caller keeps the list wherever
//! its body model puts it.

/// One body part's hit points, and enough of its place in the body for the rules that ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartHealth {
    /// Whether losing this part loses the body (`is_vital`).
    pub vital: bool,
    /// Whether this is a main part (`get_all_body_parts( only_main )`) rather than a sub-part.
    pub is_main: bool,
    /// Current hit points. **It can be negative**: the reference clamps nothing on the way down, and a blow that overkills a part leaves it below zero.
    pub hp_cur: i32,
}

/// **Pulls a dying body back**: every vital main part at or below zero is set to one, and the answer is how many parts that was.
///
/// Reference: `Character::prevent_death` (`character.cpp:3745-3754`). Three filters and all three matter - only main parts are visited, only vital ones are raised, and the test is `<= 0` rather
/// than `== 0`. The reference's other half, `cached_dead_state.reset()`, drops a cache the port does not keep: it asks whether a body is dead when it needs to know.
pub fn prevent_death(parts: &mut [PartHealth]) -> usize {
    let mut raised = 0;
    for part in parts.iter_mut() {
        if part.is_main && part.vital && part.hp_cur <= 0 {
            part.hp_cur = 1;
            raised += 1;
        }
    }
    raised
}
