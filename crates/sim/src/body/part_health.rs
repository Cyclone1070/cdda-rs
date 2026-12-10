//! **How many hit points a body part has, and what happens to a body that should have died.**
//!
//! Reference: `bodypart`'s `hp_cur` and `hp_max` (`bodypart.h`), and `Character::prevent_death` (`character.cpp:3745-3754`), which walks the **main** parts and raises every **vital** one at or
//! below zero back to one.
//!
//! The port keeps a part's hit points with the part rather than on the creature's body: the rule is a loop over parts, so a list of parts is all it needs, and the caller keeps the list wherever
//! its body model puts it.

use bevy_ecs::prelude::Component;

/// One body part's hit points, and the id the body-part table is asked by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartHealth {
    /// The part's id, which is what the table answers for.
    pub id: String,
    /// Current hit points. **It can be negative**: the reference clamps nothing on the way down, and a blow that overkills a part leaves it below zero.
    pub hp_cur: i32,
    /// The most it can have, which is the type's `base_hp` at the moment the body was made.
    pub hp_max: i32,
}

/// **Pulls a dying body back**: every vital main part at or below zero is set to one, and the answer is how many parts that was.
///
/// Reference: `Character::prevent_death` (`character.cpp:3745-3754`). Of its three filters, **two collapse into one lookup**: `body_part_data::vital_of` answers `false` for a part the table does
/// not hold, and the table holds `body_part` prototypes while a sub-part is a different prototype type - so "is a main part and is vital" is exactly "is in the table and is vital". What is left is
/// the `<= 0` test, which is not `== 0` and must not become it. The reference's other half, `cached_dead_state.reset()`, drops a cache the port does not keep.
pub fn prevent_death(world: &bevy_ecs::prelude::World, parts: &mut [PartHealth]) -> usize {
    let mut raised = 0;
    for part in parts.iter_mut() {
        if part.hp_cur > 0 || !crate::body_part_data::vital_of(world, &part.id) {
            continue;
        }
        part.hp_cur = 1;
        raised += 1;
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

/// **A blow on a part, applied where it lands**: the answer is the main part that was actually cost, the hit points it has left, and what was taken - or nothing when neither table holds the id.
///
/// Reference: `Character::deal_damage` (`character.cpp:8299-8303`). The damage goes to `hurt->main_part` and is clamped to what that part has (`std::min( dam, get_part_hp_cur( ... ) )`), so a blow
/// on `arm_upper_r` costs `arm_r`. This is the pair `damage_part` and `main_part_of` composed, and it is the shape a hit will call.
#[must_use]
pub fn damage_on(
    world: &bevy_ecs::prelude::World,
    hurt: &str,
    hp_cur: i32,
    damage: i32,
) -> Option<(String, i32, i32)> {
    let main = crate::body_part_data::main_part_of(world, hurt)?;
    let (left, taken) = damage_part(hp_cur, damage);
    Some((main, left, taken))
}

/// **A creature's body**: one entry per main part, with the hit points it has and the most it can have.
///
/// Reference: `Character::get_body()` (`character.h`), a map of `bodypart` objects each holding `hp_cur` and `hp_max` (`bodypart.h:502-503`). The port keeps the same thing **on the creature**: a
/// component, so a wound is a change to the store and not to an array beside it.
#[derive(Debug, Clone, Default, Component)]
pub struct BodyHealth {
    /// The parts, in the order the anatomy named them.
    pub parts: Vec<PartHealth>,
    /// **The limbs that are mending, and how far along each is** (`Character::get_part( ... )->healing_effect`, kept on the body because a limb's mending is the limb's).
    pub mending: Vec<crate::regeneration::MendingLimb>,
}

impl BodyHealth {
    /// **A body of these parts, each at full health.**
    ///
    /// Reference: `Character::init_body_parts`, which fills every part from its type's `base_hp`. A part the table does not hold is **left off the body**: an anatomy naming an id with no prototype
    /// is a corpus that drifted, and a limb with zero health would be a body that could never be wounded in that place rather than a loud disagreement.
    #[must_use]
    pub fn of(world: &bevy_ecs::prelude::World, ids: &[&str]) -> Self {
        let parts = ids
            .iter()
            .filter_map(|id| crate::body_part_data::part(world, id))
            .map(|part| PartHealth {
                id: part.id,
                hp_cur: part.base_hp,
                hp_max: part.base_hp,
            })
            .collect();
        Self {
            parts,
            mending: Vec::new(),
        }
    }

    /// **A body of the parts an anatomy names**, each at the figure the table states.
    ///
    /// Reference: `Character::init_body_parts`, which walks `get_body()` - and the anatomy is where that list comes from (`anatomy.h:20-64`). The anatomy is passed rather than looked up because the port
    /// has not loaded an anatomy table yet; when it has, this becomes `world` plus an id and the signature does not change shape.
    #[must_use]
    pub fn of_anatomy(
        world: &bevy_ecs::prelude::World,
        anatomy: &cdda_content::anatomies::Anatomy,
    ) -> Self {
        let ids: Vec<&str> = anatomy.parts.iter().map(String::as_str).collect();
        Self::of(world, &ids)
    }

    /// One part's entry, when the body has it.
    #[must_use]
    pub fn part(&self, id: &str) -> Option<&PartHealth> {
        self.parts.iter().find(|part| part.id == id)
    }

    /// One part's entry, to change - which is how a wound that is not a blow is set, such as a leg at zero from an old break.
    pub fn part_mut(&mut self, id: &str) -> Option<&mut PartHealth> {
        self.parts.iter_mut().find(|part| part.id == id)
    }

    /// **Takes a blow where it lands**, answering the main part that paid, its hit points left, and what was taken - or nothing when the body has no such part.
    ///
    /// Reference: `Character::deal_damage` (`character.cpp:8299-8303`): the blow goes to `hurt->main_part`, then `mod_part_hp_cur( part_to_damage, - std::min( dam, get_part_hp_cur( ... ) ) )`.
    pub fn damage(
        &mut self,
        world: &bevy_ecs::prelude::World,
        hurt: &str,
        damage: i32,
    ) -> Option<(String, i32, i32)> {
        let main = crate::body_part_data::main_part_of(world, hurt)?;
        let part = self.parts.iter_mut().find(|part| part.id == main)?;
        let (left, taken) = damage_part(part.hp_cur, damage);
        part.hp_cur = left;
        Some((main, left, taken))
    }

    /// **Pulls the body back from a death it should not have had**, answering how many parts were raised.
    pub fn prevent_death(&mut self, world: &bevy_ecs::prelude::World) -> usize {
        prevent_death(world, &mut self.parts)
    }

    /// **One turn of mending for this body**, answering what each limb did.
    ///
    /// Reference: `Character::mend` (`character.cpp:3898-3990`). The decision is [`crate::regeneration::mend_limbs`]; this applies the answer to the body, which is the half a pure function cannot do - a
    /// limb that begins keeps its count, a limb that grew keeps the larger one, and a limb that **mended** goes back to the figure the table states and stops being broken.
    pub fn mend(
        &mut self,
        world: &bevy_ecs::prelude::World,
        healing_factor: f32,
        rate_multiplier: f32,
        mend_all: bool,
        rolls: &mut cdda_core_types::rng::Rolls,
    ) -> Vec<crate::regeneration::MendStep> {
        let steps = crate::regeneration::mend_limbs(
            world,
            healing_factor,
            rate_multiplier,
            mend_all,
            &self.mending,
            rolls,
        );
        for (limb, step) in self.mending.iter_mut().zip(steps.iter()) {
            match step {
                crate::regeneration::MendStep::Skipped => {}
                crate::regeneration::MendStep::Began(rolled) => limb.mending_turns = Some(*rolled),
                crate::regeneration::MendStep::Grew(grown) => limb.mending_turns = Some(*grown),
                crate::regeneration::MendStep::Mended => {
                    limb.broken = false;
                    limb.mending_turns = None;
                    if let Some(part) = self.parts.iter_mut().find(|part| part.id == limb.id) {
                        // **Back to the most the part can have**, which is what the reference's `set_part_hp_cur( bp, get_part_hp_max( bp ) )` does.
                        part.hp_cur = part.hp_max;
                    }
                }
            }
        }
        steps
    }

    /// **Whether a part is broken**, by the reference's `== 0` test (`character.cpp:2258-2261`). A part the body does not have is not broken.
    #[must_use]
    pub fn is_limb_broken(&self, id: &str) -> bool {
        self.part(id)
            .is_some_and(|part| is_limb_broken(part.hp_cur))
    }
}
