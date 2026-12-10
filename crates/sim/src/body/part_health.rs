//! **What a blow costs and what mending restores**, as arithmetic on one part's hit points - the rules the body applies, kept pure so they can be read without a world.
//!
//! Reference: `bodypart`'s `hp_cur`/`hp_max` (`bodypart.h:502-503`) and `Character::deal_damage`'s clamp (`character.cpp:8299-8303`). The record a part's hit points live on is [`crate::hit_location::BodyPart`],
//! and the list of them is the creature's [`crate::creature::Body`] - there is no second record.

/// **A blow costs what the part can pay and no more**: the answer is the hit points left and what was actually taken.
///
/// Reference: `Character::deal_damage`'s `- std::min( dam, get_part_hp_cur( bp ) )` (`character.cpp:8302`): a cut of twenty on ten takes ten.
#[must_use]
pub fn damage_part(hp_cur: i32, damage: i32) -> (i32, i32) {
    let taken = damage.min(hp_cur).max(0);
    (hp_cur - taken, taken)
}

/// **A limb is broken when it is at exactly zero** - the reference's `get_part_hp_cur( bp ) == 0` (`character.cpp:2258-2261`), not `<= 0`, so a part driven below zero is not "broken" by this test
/// even though a death check treats it as lost. The asymmetry is the reference's.
#[must_use]
pub fn is_limb_broken(hp_cur: i32) -> bool {
    hp_cur == 0
}
