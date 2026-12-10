//! **The body-part table, held once for the whole world** so a rule asks the store instead of being handed a fact by a caller who had to remember it.
//!
//! Rounds 254 to 257 each took a part's `mend_rate`, `MEND_LIMB` and `vital` as a caller's assertion. The table carries them now (round 259 loaded them from the anatomy dump), so they belong
//! beside the mutations: an entity with a marker component, asked through the world.

use bevy_ecs::prelude::*;
use cdda_content::body_parts::BodyPartType;

/// Every body part the game defines, as a component so the world can hold it.
#[derive(Debug, Clone, Default, Component)]
pub struct BodyPartTable(pub Vec<BodyPartType>);

/// The body-part table, marked so the world can find it.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheBodyParts;

/// Every sub-part the game defines, as a component. The reference cannot enumerate these (`sub_body_part_factory` is file-local), so they come from the corpus the game's own
/// data file generates - see `cdda_content::sub_body_parts`.
#[derive(Debug, Clone, Default, Component)]
pub struct SubBodyPartTable(pub Vec<cdda_content::sub_body_parts::SubBodyPart>);

/// The sub-part table, marked so the world can find it.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheSubBodyParts;

/// Every anatomy the game defines, as a component: which parts each kind of body has.
#[derive(Debug, Clone, Default, Component)]
pub struct AnatomyTable(pub Vec<cdda_content::anatomies::Anatomy>);

/// The anatomy table, marked so the world can find it.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheAnatomies;

/// Installs both tables: the main parts, and the sub-parts that hang off them.
pub fn install(
    world: &mut World,
    parts: Vec<BodyPartType>,
    sub_parts: Vec<cdda_content::sub_body_parts::SubBodyPart>,
) {
    let entity = crate::singletons::singleton::<BodyPartTable, TheBodyParts>(world);
    world.entity_mut(entity).insert(BodyPartTable(parts));
    let entity = crate::singletons::singleton::<SubBodyPartTable, TheSubBodyParts>(world);
    world.entity_mut(entity).insert(SubBodyPartTable(sub_parts));
}

/// Installs the anatomies, which is what lets a creature be born with a body.
pub fn install_anatomies(world: &mut World, anatomies: Vec<cdda_content::anatomies::Anatomy>) {
    let entity = crate::singletons::singleton::<AnatomyTable, TheAnatomies>(world);
    world.entity_mut(entity).insert(AnatomyTable(anatomies));
}

/// One anatomy, when the world has it.
#[must_use]
pub fn anatomy(world: &World, id: &str) -> Option<cdda_content::anatomies::Anatomy> {
    let table = crate::singletons::holder::<TheAnatomies>(world)
        .and_then(|holder| world.get::<AnatomyTable>(holder))?;
    table.0.iter().find(|anatomy| anatomy.id == id).cloned()
}

/// One part, when the world has it.
#[must_use]
pub fn part(world: &World, id: &str) -> Option<BodyPartType> {
    let table = crate::singletons::holder::<TheBodyParts>(world)
        .and_then(|holder| world.get::<BodyPartTable>(holder))?;
    table.0.iter().find(|part| part.id == id).cloned()
}

/// **How fast a part mends**, and whether it waives the splint.
///
/// A part the table does not hold answers the reference's defaults - one, and no waiver - because that is what a `body_part_type` with nothing loaded says (`bodypart.h:294`). The port could
/// refuse instead, but a rule that refuses on an unknown part name would turn a data gap into a crash on the turn a limb broke; the caller can ask [`part`] when it needs to know whether the
/// table has it at all.
#[must_use]
pub fn mend_facts_of(world: &World, id: &str) -> (f32, bool) {
    part(world, id).map_or((1.0, false), |part| (part.mend_rate, part.mend_limb))
}

/// **Whether losing a part loses the body** (`is_vital`, `bodypart.h:329`), which the pin states for `torso`, `big_head` and `head` and for nothing else.
#[must_use]
pub fn vital_of(world: &World, id: &str) -> bool {
    part(world, id).is_some_and(|part| part.vital)
}

/// **Where a blow on this part actually lands**: the main part whose hit points it shares.
///
/// Reference: `Character::deal_damage` (`character.cpp:8299`) takes `hurt->main_part`, and a `body_part` is its own while a `sub_body_part` answers its `parent` (`subbodypart.h:49`). `None` is an
/// id neither table holds - a blow that landed nowhere, which the caller must refuse rather than apply to a part that does not exist.
#[must_use]
pub fn main_part_of(world: &World, id: &str) -> Option<String> {
    if part(world, id).is_some() {
        return Some(id.to_owned());
    }
    let table = crate::singletons::holder::<TheSubBodyParts>(world)
        .and_then(|holder| world.get::<SubBodyPartTable>(holder))?;
    table
        .0
        .iter()
        .find(|sub| sub.id == id)
        .map(|sub| sub.parent.clone())
}

/// **The weight table a blow is drawn from**: one weight per part of the body, in the body's own order.
///
/// Reference: `anatomy::select_body_part` (`anatomy.cpp:208-256`). Three terms and nothing else:
///
/// - `hit_size` is the weight, and a part **under `min_hit`** - or **over `max_hit`** when `max_hit` is above `-1` - is dropped;
/// - a short attacker (`can_attack_high` false) **cannot reach an `upper` part at all** and weighs a `lower` one **three times**;
/// - a roll above zero multiplies by **`hit_roll ^ hit_difficulty`**, so a part that is hard to hit rewards a better roll more.
#[must_use]
pub fn hit_weights(
    world: &World,
    body: &crate::body::part_health::BodyHealth,
    min_hit: i32,
    max_hit: i32,
    can_attack_high: bool,
    hit_roll: i32,
) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for entry in &body.parts {
        let Some(kind) = part(world, &entry.id) else {
            continue;
        };
        let mut weight = f64::from(kind.hit_size);
        if weight < f64::from(min_hit) || (max_hit > -1 && weight > f64::from(max_hit)) {
            continue;
        }
        if !can_attack_high {
            if kind.upper {
                continue;
            }
            if kind.lower {
                weight *= 3.0;
            }
        }
        if hit_roll > 0 {
            // **In `float`, because the reference's is**: `std::pow( static_cast<float>( hit_roll ), bp->hit_difficulty )` (`anatomy.cpp:237`) is a float raised to a float, and widening the base to `double` first
            // reaches a different last digit for every difficulty that is not a whole number.
            #[expect(
                clippy::cast_precision_loss,
                reason = "the reference casts the same i32 to float, and a hit roll is a small number"
            )]
            let scale = (hit_roll as f32).powf(kind.hit_difficulty);
            weight *= f64::from(scale);
        }
        out.push((entry.id.clone(), weight));
    }
    out
}

/// **Where a blow lands**: one part of the body, drawn from [`hit_weights`] by the reference's float-weighted pick.
///
/// Reference: `anatomy::select_body_part` (`anatomy.cpp:208-256`), whose answer is `hit_weights.pick()` - one `rng_bits()` draw through `weighted_float_list` (`weighted_list.h:284-295`). `None` is an empty table, which the
/// reference reports as a debug message and the port reports as nothing.
pub fn select_body_part(
    world: &World,
    body: &crate::body::part_health::BodyHealth,
    min_hit: i32,
    max_hit: i32,
    can_attack_high: bool,
    hit_roll: i32,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Option<String> {
    let table = hit_weights(world, body, min_hit, max_hit, can_attack_high, hit_roll);
    let weights: Vec<f64> = table.iter().map(|(_, weight)| *weight).collect();
    let index = cdda_core_types::weighted_float::weighted_float_pick(&weights, rolls.rng_bits())?;
    table.get(index).map(|(id, _)| id.clone())
}
