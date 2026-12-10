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

/// **A blow takes what the part has and no more.**
///
/// Reference: `const int dam_to_bodypart = std::min( dam, get_part_hp_cur( part_to_damage ) )` (`character.cpp:8301`). The answer is `( hit points left, damage taken )`, and the clamp is what makes
/// [`is_limb_broken`]'s `== 0` correct: a blow can leave a part at exactly zero and never below it.
#[must_use]
pub fn damage_part(hp_cur: i32, damage: i32) -> (i32, i32) {
    let taken = damage.min(hp_cur).max(0);
    (hp_cur - taken, taken)
}

/// **A broken limb is one at exactly zero.**
///
/// Reference: `Character::is_limb_broken` (`character.cpp:2258-2261`) is `get_part_hp_cur( limb ) == 0`, which is **not** the `<= 0` its neighbours in `set_part_hp_cur` and `prevent_death` use. The
/// asymmetry is the reference's own and the port keeps it: a part driven below zero by something other than a blow reads as unbroken here and as dying there.
#[must_use]
pub fn is_limb_broken(hp_cur: i32) -> bool {
    hp_cur == 0
}
