//! What a martial art's buffs ask for before they are worth anything.
//!
//! Reference: `ma_buff::is_valid_character` (`martialarts.cpp:713-760`) and `struct ma_requirements` (`martialarts.h:102-130`). A style's static buff states its requirement **first** and its
//! numbers second: an unarmed-only buff wants an empty hand, a melee-only one wants a weapon the style allows, and a buff that names **neither** applies to neither - which is why the reference
//! loads both flags as `false` (`martialarts.cpp:250-251`) rather than as `true`.
//!
//! The port keeps the two facts that decide it - what is in the hand, and which categories the style allows - and leaves the weapon's own damage, the buffs a technique requires and the wall
//! adjacency to the rounds that port them. **Naming what is not read is the point**: a requirement the port ignores must not silently become an allowance.

use bevy_ecs::prelude::*;

pub use crate::martial_arts_vectors::{VectorNeed, aims_available};

/// What a creature has in its hands, which a requirement asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hands<'a> {
    /// Nothing at all: the reference's `!u.is_armed()`.
    Empty,
    /// One weapon, by a name for the message, and the categories it belongs to.
    Weapon(&'a str),
}

/// What one buff or technique requires of the hands holding it.
///
/// Reference: `struct ma_requirements` (`martialarts.h:102-130`). **The two flags default to false**, so a buff that says nothing is in play for nobody; the categories are the reference's
/// `weapon_categories_allowed`, and an empty list allows any weapon category.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    /// Whether it works with an empty hand.
    pub unarmed_allowed: bool,
    /// Whether it works with a melee weapon.
    pub melee_allowed: bool,
    /// Whether the empty hand must be truly empty, ignoring a style that forces unarmed (`strictly_unarmed`).
    pub strictly_unarmed: bool,
    /// Whether it only works with a wall next to the striker.
    pub wall_adjacent: bool,
    /// The weapon categories it allows. Empty allows any weapon category.
    pub weapon_categories: Vec<String>,
}

/// Whether a requirement is met by what is in hand and what the style allows.
///
/// Reference: `ma_buff::is_valid_character` (`martialarts.cpp:713-760`), reduced to the two facts this port keeps: `valid_unarmed` is `unarmed_allowed && !is_armed`, and `valid_melee` is
/// `melee_allowed` with a weapon whose categories the requirement allows. **A requirement with neither flag is met by nothing**, which is the reference's own default.
#[must_use]
pub fn applies(requirement: &Requirement, hands: Hands<'_>, weapon_categories: &[&str]) -> bool {
    match hands {
        Hands::Empty => requirement.unarmed_allowed,
        Hands::Weapon(_) => {
            requirement.melee_allowed
                && (requirement.weapon_categories.is_empty()
                    || requirement
                        .weapon_categories
                        .iter()
                        .any(|allowed| weapon_categories.iter().any(|held| held == allowed)))
        }
    }
}

/// What a bonus's scale is multiplied by.
///
/// Reference: `enum scaling_stat` (`bonuses.h:15-45`) and `effect_scaling` (`bonuses.cpp:318-372`). The reference switches over a **compile-time enum**; the port keeps the same cases with the
/// value already read from the creature, because a bonus is a number about a body and not a thing to look up later.
#[derive(Debug, Clone, PartialEq)]
pub enum Scaling {
    /// `STAT_NULL`, which is **the scale itself** - not zero.
    None,
    /// A character stat, by name and value: `str`, `dex`, `int`, `per`.
    Stat {
        /// Which stat, for the reader.
        name: String,
        /// What the creature's stat is.
        value: f64,
    },
    /// A skill, by name and level.
    Skill {
        /// Which skill, for the reader.
        name: String,
        /// What level the creature is at.
        level: f64,
    },
    /// A name the port does not read, which answers nothing rather than guessing.
    Unknown(String),
}

/// One bonus, as the data states it: a scale and what it scales with.
#[derive(Debug, Clone, PartialEq)]
pub struct Bonus {
    /// The number the data gives.
    pub scale: f64,
    /// What it is multiplied by.
    pub scaling: Scaling,
}

/// What one bonus is worth, given the body it applies to.
///
/// Reference: `effect_scaling::get` (`bonuses.cpp:318-372`). **`STAT_NULL` answers the scale itself**, which is the line a port gets wrong by defaulting to nothing.
#[must_use]
pub fn scaled(scale: f64, scaling: &Scaling) -> f64 {
    match scaling {
        Scaling::None => scale,
        Scaling::Stat { value, .. } => scale * value,
        Scaling::Skill { level, .. } => scale * level,
        Scaling::Unknown(_) => 0.0,
    }
}

/// The flat bonuses for one stat, summed.
///
/// Reference: `bonus_container::get_flat` (`bonuses.cpp:221-240`): the bonuses for the stat **add**, and a stat with none answers zero.
#[must_use]
pub fn flat_of(bonuses: &std::collections::BTreeMap<String, Vec<Bonus>>, stat: &str) -> f64 {
    bonuses.get(stat).map_or(0.0, |found| {
        found
            .iter()
            .map(|bonus| scaled(bonus.scale, &bonus.scaling))
            .sum()
    })
}

/// The multipliers for one stat, multiplied and then clamped at nothing.
///
/// Reference: `bonus_container::get_mult` (`bonuses.cpp:242-258`): it starts at **one**, multiplies, and answers `max( 0.0f, ret )` with the reference's own comment that "all relevant effects
/// require non-negative values". A stat with no multipliers therefore answers one, which is the identity.
#[must_use]
pub fn mult_of(bonuses: &std::collections::BTreeMap<String, Vec<Bonus>>, stat: &str) -> f64 {
    bonuses.get(stat).map_or(1.0, |found| {
        let product: f64 = found
            .iter()
            .map(|bonus| scaled(bonus.scale, &bonus.scaling))
            .product();
        product.max(0.0)
    })
}

/// One move that has already qualified, and how many entries it is worth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The technique's id.
    pub id: String,
    /// Its `weighting`: how many entries it gets in the list the pick chooses from.
    pub weighting: i32,
}

/// Which move a striker makes, given the ones that qualified and one uniform roll.
///
/// Reference: `Character::pick_technique` (`melee.cpp:1406-1440`): every qualified technique is pushed once, then `weighting - 1` more times, and `random_entry` picks one uniformly - **so a
/// weighting of nothing still gets one entry**, because the first push happens whatever the weighting says. An empty list answers nothing, which the reference spells `tec_none`.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn pick(candidates: &[Candidate], roll: f64) -> Option<String> {
    if candidates.is_empty() {
        return None;
    }
    let mut entries: Vec<&str> = Vec::new();
    for candidate in candidates {
        entries.push(&candidate.id);
        for _ in 1..candidate.weighting {
            entries.push(&candidate.id);
        }
    }
    let last = entries.len() - 1;
    let index = (roll.clamp(0.0, 1.0) * entries.len() as f64).floor() as usize;
    entries.get(index.min(last)).map(|id| (*id).to_owned())
}

/// What a move says about itself, as far as whether it is offered goes.
///
/// Reference: `ma_technique` (`martialarts.h:162-247`) - the flags `evaluate_technique` reads before it ever looks at the requirement.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueFlags {
    /// How many entries the move is worth. **Negative means a chance**: `one_in( |weighting| )` decides whether it is offered at all.
    pub weighting: i32,
    /// A placeholder the reference never offers.
    pub dummy: bool,
    /// A counter rather than an attack.
    pub defensive: bool,
    /// Only offered on a critical hit.
    pub crit_tec: bool,
    /// Offered whether or not the hit was critical.
    pub crit_ok: bool,
    /// Only offered during a reach attack.
    pub reach_tec: bool,
    /// Offered during a reach attack as well as an ordinary one.
    pub reach_ok: bool,
    /// Answers a dodge.
    pub dodge_counter: bool,
    /// Answers a block.
    pub block_counter: bool,
    /// Needs a loaded weapon.
    pub needs_ammo: bool,
    /// Takes the target's weapon away.
    pub disarms: bool,
    /// Takes the target's weapon for the striker.
    pub take_weapon: bool,
}

/// The moment a move is being offered for.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// Whether the blow is critical.
    pub crit: bool,
    /// Whether the attack reaches.
    pub reach_attacking: bool,
    /// Whether the striker is looking for a dodge counter.
    pub dodge_counter: bool,
    /// Whether the striker is looking for a block counter.
    pub block_counter: bool,
    /// Whether the weapon is loaded.
    pub loaded: bool,
    /// Whether the target carries a weapon.
    pub target_armed: bool,
    /// Whether the striker carries one.
    pub self_armed: bool,
    /// Whether there is a wall beside the striker.
    pub wall_adjacent: bool,
}

/// Whether a move is offered in this moment, given one uniform roll for its chance.
///
/// Reference: `Character::evaluate_technique` (`melee.cpp:1446-1550`), in the reference's own order, because the order is what a reader diffs against:
///
/// 1. a **dummy** is never offered;
/// 2. a **defensive** move is a counter, so it is offered only when a counter is being looked for, and the two kinds must match;
/// 3. a **reach** move needs a reach attack, and a reach attack needs a move that allows it;
/// 4. **criticality must match**: a move that is not `crit_ok` is offered only when the moment's criticality equals its own `crit_tec`;
/// 5. **ammunition** and the two weapon-taking rules;
/// 6. a **negative weighting** is a chance rather than a prohibition - `one_in( |weighting| )` - which is the line that looks like an exclusion and is not.
#[must_use]
pub fn offers(flags: &TechniqueFlags, moment: &Moment, roll: f64) -> bool {
    if flags.dummy {
        return false;
    }
    if flags.defensive
        && !(moment.dodge_counter && flags.dodge_counter
            || moment.block_counter && flags.block_counter)
    {
        return false;
    }
    if moment.dodge_counter != flags.dodge_counter || moment.block_counter != flags.block_counter {
        return false;
    }
    if flags.reach_tec && !moment.reach_attacking {
        return false;
    }
    if !(flags.reach_ok || flags.reach_tec) && moment.reach_attacking {
        return false;
    }
    if !flags.crit_ok && (moment.crit != flags.crit_tec) {
        return false;
    }
    if flags.needs_ammo && !moment.loaded {
        return false;
    }
    if flags.disarms && !moment.target_armed {
        return false;
    }
    if flags.take_weapon && (moment.self_armed || !moment.target_armed) {
        return false;
    }
    if flags.weighting < 0 {
        let chance = f64::from(flags.weighting.unsigned_abs());
        return chance > 0.0 && roll < 1.0 / chance;
    }
    true
}

/// A move as the store hands it over: what it is called and how it is offered.
#[derive(Debug, Clone, PartialEq)]
pub struct Technique {
    /// Its id.
    pub id: String,
    /// The requirement it states for the hands.
    pub requirement: Requirement,
    /// The flags that decide whether it is offered at all.
    pub flags: TechniqueFlags,
    /// What it does to the body it lands on, beyond the damage.
    pub movement: AppliedMove,
    /// **The numbers the move itself is worth** (`ma_technique::bonuses`, `martialarts.h:225`): a multiplier and a flat figure per damage type, which
    /// `Character::perform_technique` applies before any of the move's effects run.
    pub bonuses: cdda_content::martial_arts::Bonuses,
    /// What it may aim at.
    pub vectors: Vec<Vector>,
    /// **How few times it may repeat** (`ma_technique::repeat_min`, `martialarts.h:203`).
    pub repeat_min: i32,
    /// How many times it may repeat at most (`repeat_max`, `martialarts.h:204`).
    pub repeat_max: i32,
}

/// One aim a move may take, as the fight reads it.
///
/// Reference: `attack_vector` (`martialarts.h:70-97`). **The weighting is not here**: `choose_attack_vector` weights an aim by the damage it would do, and the port does not model unarmed limb damage
/// yet, so every eligible aim weighs the same and the draw is the reference's own floor for a damage-less aim (`martialarts.cpp:1568-1571`). That is named in `docs/parity.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vector {
    /// Its id.
    pub id: String,
    /// The limbs it may strike, by part name.
    pub limbs: Vec<String>,
    /// **What the strike contacts with**, by sub-bodypart: `outfit::current_unarmed_weapon( contact_area )` (`character_attire.cpp:2203-2207`) turns a covered sub-part into the worn weapon
    /// the blow is made with. A vector that names none contacts with the bare limb.
    pub contact: Vec<String>,
    /// The limbs the striker must still have, by kind and count.
    pub needs: Vec<VectorNeed>,
    /// **Whether worn armour adds its damage to this blow** (`attack_vector::armor_bonus`, `martialarts.cpp:1638`), default true in the data.
    pub armor_bonus: bool,
    /// The share of a limb's health below which it is not worth aiming at.
    pub health_limit: i32,
    /// **How much the striking limb may be carrying and still be aimed with** (`attack_vector::encumbrance_limit`, `martialarts.cpp:106`).
    ///
    /// Reference: `choose_attack_vector` keeps a limb only when `get_part_encumbrance( bp ) < vec->encumbrance_limit` (`martialarts.cpp:1560-1562`), so a heavy coat stops the elbow that needs a bare arm.
    pub encumbrance_limit: i32,
}

/// A style a creature has learned: its id and the moves it offers.
///
/// Reference: `character_martial_arts` (`martialarts.h:445-460`) keeps the **selected style**, and the moves are the style's own set (`martialart::techniques`). The port keeps the style itself as
/// a component, because a creature's training is something it carries rather than a table to look up.
#[derive(Debug, Clone, PartialEq, Component)]
pub struct Practising {
    /// The style.
    pub style: Style,
}

/// One style, as far as picking a move needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// Which style.
    pub id: String,
    /// The unarmed skill it takes to block with an arm, in percent (`arm_block`).
    pub arm_block: i32,
    /// The unarmed skill it takes to block with a leg (`leg_block`).
    pub leg_block: i32,
    /// The stances it offers, each with what it needs and what it is worth.
    pub buffs: Vec<Buff>,
    /// The moves it offers.
    pub techniques: Vec<Technique>,
    /// **The buffs that fire on an event**, each tagged with the event that wakes it (`onhit`, `onblock`, ...).
    ///
    /// Reference: the nine `martialart::on*_buffs` lists (`martialarts.h:418-427`). A temporary buff carries its own `turns`: zero means it never fires, because
    /// `ma_buff::apply_buff` adds an effect for exactly `buff_duration` turns.
    pub temporary: Vec<(String, Buff)>,
}

impl Moment {
    /// A blow with nothing special about it: no critical, no reach, no counter, nothing loaded.
    #[must_use]
    pub fn ordinary() -> Self {
        Self {
            crit: false,
            reach_attacking: false,
            dodge_counter: false,
            block_counter: false,
            loaded: false,
            target_armed: false,
            self_armed: false,
            wall_adjacent: false,
        }
    }
}

/// Which move the striker makes at this target, or nothing when the style offers none.
///
/// Reference: `Character::pick_technique` (`melee.cpp:1406-1440`): the selected style's moves are filtered by `ma_technique::is_valid_character` and by `evaluate_technique`'s refusals, and one is
/// drawn by weight. **The store's own answer**: no style answers nothing, and a style whose every move is refused answers nothing too - which is the plain blow.
#[must_use]
pub fn pick_for(
    world: &mut bevy_ecs::prelude::World,
    striker: bevy_ecs::prelude::Entity,
    target: bevy_ecs::prelude::Entity,
    moment: &Moment,
    roll: f64,
) -> Option<String> {
    let style = world.get::<Practising>(striker)?.style.clone();
    // **What is in each hand, read from the store**: a `Wielding` link says the striker carries a weapon, and the weapon's own categories decide which moves allow it.
    let held = world
        .get::<crate::creature::Wielding>(striker)
        .map(|wielded| wielded.0);
    let categories = held.map_or_else(Vec::new, |kind| {
        crate::item_registry::categories_peek(world, kind)
    });
    let borrowed: Vec<&str> = categories.iter().map(String::as_str).collect();
    let hands = if held.is_some() {
        Hands::Weapon("a weapon")
    } else {
        Hands::Empty
    };
    let moment = Moment {
        self_armed: held.is_some(),
        target_armed: world.get::<crate::creature::Wielding>(target).is_some(),
        ..moment.clone()
    };
    let qualified: Vec<Candidate> = style
        .techniques
        .iter()
        .filter(|technique| offers(&technique.flags, &moment, roll))
        .filter(|technique| applies(&technique.requirement, hands, &borrowed))
        .map(|technique| Candidate {
            id: technique.id.clone(),
            // The reference's list pushes a move once and then `weighting - 1` more times, and `pick` does the same, so a weight of nothing stays one entry.
            weighting: technique.flags.weighting,
        })
        .collect();
    pick(&qualified, roll)
}

/// One static buff as the fight reads it: what it needs, and the numbers it is worth.
///
/// Reference: `ma_buff` (`martialarts.h:247-300`): a `ma_requirement` and a `bonus_container`. **The requirement decides whether the numbers are in play at all**, which is why the two halves
/// live in one struct here rather than in two lists that could drift apart.
#[derive(Debug, Clone, PartialEq)]
pub struct Buff {
    /// Its id, which is what the data calls it.
    pub id: String,
    /// What it needs in hand.
    pub requirement: Requirement,
    /// The skill levels it needs, by skill id (`min_skill`). **A stance gated at three points of unarmed is worth nothing at two**, which is the reference requirement
    /// `ma_requirements::min_skill` and the half of it the port first forgot.
    pub min_skill: Vec<(String, i32)>,
    /// The flat numbers it states, resolved against the creature only when they are asked for.
    ///
    /// **Flat and mult are kept apart on purpose**: the reference has two accessors (`get_flat` and `get_mult`) and they are different arithmetic - one adds, the other multiplies.
    /// A single list let a multiplier be read as a bonus, which the damage test caught when the scorpion's x1.15 answered as +1.15.
    pub flat: Vec<cdda_content::martial_arts::Bonus>,
    /// The multipliers it states, which `mult_of` multiplies together.
    pub mult: Vec<cdda_content::martial_arts::Bonus>,
    /// **The blocks it grants** (`ma_buff::blocks_bonus`, `martialarts.h:310-315`): not a number in the bonus container but a pool of its own, which `apply_character` adds to the
    /// creature's.
    pub blocks_bonus: i32,
    /// The dodges it grants, the sibling of `blocks_bonus`.
    pub dodges_bonus: i32,
    /// **How many turns it lasts once worn**, in the reference's `buff_duration`. A static buff states none and is always in play.
    pub turns: i32,
    /// How many times it may stack (`max_stacks`), which is what a fourth hit on a four-stack buff leaves alone.
    pub max_stacks: i32,
}

/// Whether a creature has the skill levels a stance asks for.
///
/// Reference: `ma_requirements::is_valid_character` (`martialarts.cpp:713-760`), whose `min_skill` list is read as "at least this level in each named skill"; a stance that names
/// none asks for nothing, which is the empty list.
#[must_use]
pub fn skills_meet(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    min_skill: &[(String, i32)],
) -> bool {
    min_skill
        .iter()
        .all(|(skill, level)| crate::skills_of::level_of(world, creature, skill) >= *level)
}

/// What a bonus's scaling names, as a value read from the creature.
///
/// Reference: `effect_scaling::get` (`bonuses.cpp:318-372`) switching over `scaling_stat`. A name the port has no reading for answers `Unknown`, which is worth **nothing** rather than the
/// scale - a distinction the reference's own `STAT_NULL` case makes plain.
#[must_use]
pub fn scaling_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    name: &str,
) -> Scaling {
    match name {
        // `STAT_NULL`, the empty name, is the scale itself.
        "" => Scaling::None,
        "strength" => Scaling::Stat {
            name: name.to_owned(),
            value: f64::from(crate::creature::effective_strength(world, creature)),
        },
        "dexterity" => Scaling::Stat {
            name: name.to_owned(),
            value: f64::from(crate::creature::effective_dexterity(world, creature)),
        },
        "perception" => Scaling::Stat {
            name: name.to_owned(),
            value: f64::from(crate::creature::effective_perception(world, creature)),
        },
        "bashing" | "cutting" | "dodging" | "melee" | "stabbing" | "swimming" | "unarmed"
        | "marksmanship" | "pistols" | "rifles" | "shotguns" | "smgs" | "archery" | "throwing"
        | "launchers" | "driving" | "health_care" | "spellcraft" => Scaling::Skill {
            name: name.to_owned(),
            level: f64::from(crate::skills_of::level_of(world, creature, name)),
        },
        // **A stat the port does not model answers nothing rather than a guess**: the creature has no intelligence component (`creature.rs:698` says why), so a bonus scaled by it is worth
        // nothing until one exists - which is a declared gap, not a zero the rule invented.
        other => Scaling::Unknown(other.to_owned()),
    }
}

/// A buff's numbers, in the shape the bonus arithmetic reads: one entry per stat, its rows resolved.
///
/// **A stat about a damage type is keyed with it as `stat/type`**, because the reference keys bonuses by the pair `( stat, damage type )` (`affected_type`, `bonuses.h:69-80`) and a map of names
/// is how the port spells a pair.
///
/// The key is the **pair** and not just the type: the first spelling was `damage/<type>` for every row that named a type, which made an `armor` row about bash collide with the damage rows about
/// bash - the toad's armour answered as damage and its armour read zero. A stat the data pairs with a type is one stat among several for that type, so the stat must be in the key.
#[must_use]
pub fn bonuses_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    rows: &[cdda_content::martial_arts::Bonus],
) -> std::collections::BTreeMap<String, Vec<Bonus>> {
    let mut by_stat: std::collections::BTreeMap<String, Vec<Bonus>> =
        std::collections::BTreeMap::new();
    for row in rows {
        let key = if row.damage_type.is_empty() {
            row.stat.clone()
        } else {
            format!("{}/{}", row.stat, row.damage_type)
        };
        by_stat.entry(key).or_default().push(Bonus {
            scale: row.scale,
            scaling: scaling_of(world, creature, &row.scaling),
        });
    }
    by_stat
}

/// **The critical chance a creature's stance is worth**, as the reference asks it before a swing.
///
/// Reference: `Character::mabuff_critical_hit_chance_bonus` (`martialarts.cpp:1864-1870`): every active martial-art buff adds `intensity * critical_hit_chance_bonus`, and a static buff's
/// intensity is one. The answer is a **percentage**, which `Character::crit_chance` divides by a hundred (`melee.cpp:1119`) - so the port keeps the reference's unit here and converts at the
/// place that multiplies.
#[must_use]
pub fn flat_bonus(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    stat: &str,
) -> f64 {
    applying_buffs(world, creature)
        .iter()
        .map(|(buff, stacks)| {
            f64::from(*stacks) * flat_of(&bonuses_of(world, creature, &buff.flat), stat)
        })
        .sum()
}

/// **A buff a blow has earned, and how long it has left.**
///
/// Reference: the effect `ma_buff::apply_buff` adds, with the buff's `intensity` as its stacks. The port keeps the buff **and** its remaining turns in one component, because a buff without
/// its clock is a permanent stance and a clock without its buff is a mystery.
#[derive(Debug, Clone, PartialEq, bevy_ecs::prelude::Component)]
pub struct WornBuffs {
    /// The buffs in the order they were worn.
    pub worn: Vec<WornBuff>,
}

/// One worn buff: what it is, how many turns are left, and how many times it has stacked.
#[derive(Debug, Clone, PartialEq)]
pub struct WornBuff {
    /// Which buff, by the data's id.
    pub id: String,
    /// The buff itself, so the figures are read without a second lookup.
    pub buff: Buff,
    /// The turns left before it wears off.
    pub turns_left: i32,
    /// How many times it has stacked, from one up to its limit.
    pub stacks: i32,
}

/// **Wears the buffs one event earns.**
///
/// Reference: `ma_onhit_effects` -> `apply_onhit_buffs` (`martialarts.cpp:1794-1798`) -> `ma_buff::apply_buff` (`:986-990`), which adds the effect for `buff_duration` turns. A buff
/// already worn has its clock **reset** and its stacks raised by one, up to `max_stacks` - the count the reference refuses to go past.
pub fn wear_the_buffs_of(
    world: &mut bevy_ecs::prelude::World,
    striker: bevy_ecs::prelude::Entity,
    event: &str,
) {
    let Some(practising) = world
        .get::<Practising>(striker)
        .map(|style| style.style.clone())
    else {
        return;
    };
    // **The same gate the stances use**, read from the same place, so a buff that fires on a hit still needs the hands it names.
    let held = world
        .get::<crate::creature::Wielding>(striker)
        .map(|wielded| wielded.0);
    let categories = held.map_or_else(Vec::new, |kind| {
        crate::item_registry::categories_peek(world, kind)
    });
    let borrowed: Vec<&str> = categories.iter().map(String::as_str).collect();
    let hands = if held.is_some() {
        Hands::Weapon("a weapon")
    } else {
        Hands::Empty
    };
    let earning: Vec<Buff> = practising
        .temporary
        .iter()
        .filter(|(kind, _)| kind == event)
        .map(|(_, buff)| buff.clone())
        .filter(|buff| buff.turns > 0)
        .filter(|buff| applies(&buff.requirement, hands, &borrowed))
        .filter(|buff| skills_meet(world, striker, &buff.min_skill))
        .collect();
    if earning.is_empty() {
        return;
    }
    let mut worn = world
        .get::<WornBuffs>(striker)
        .cloned()
        .unwrap_or(WornBuffs { worn: Vec::new() });
    for buff in earning {
        let turns = buff.turns;
        let most = buff.max_stacks.max(1);
        if let Some(one) = worn.worn.iter_mut().find(|one| one.id == buff.id) {
            one.turns_left = turns;
            one.stacks = (one.stacks + 1).min(most);
        } else {
            worn.worn.push(WornBuff {
                id: buff.id.clone(),
                buff,
                turns_left: turns,
                stacks: 1,
            });
        }
    }
    world.entity_mut(striker).insert(worn);
}

/// **Wears what a landed blow earned**: every `onhit` buff the style states, whose requirement holds right now.
pub fn wear_what_the_hit_earned(
    world: &mut bevy_ecs::prelude::World,
    striker: bevy_ecs::prelude::Entity,
) {
    wear_the_buffs_of(world, striker, "onhit");
}

/// **Spends one turn of every worn buff**, dropping the ones whose clock ran out.
///
/// Reference: `Character::process_turn` removes a martial-art effect when its duration ends. The port ticks the list it keeps rather than a second copy inside the effect store.
pub fn spend_a_turn_of_the_buffs(
    world: &mut bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) {
    let Some(mut worn) = world.get_mut::<WornBuffs>(creature) else {
        return;
    };
    for one in &mut worn.worn {
        one.turns_left -= 1;
    }
    worn.worn.retain(|one| one.turns_left > 0);
}

/// **How many turns a worn buff has left**, or nothing when it is not worn at all.
#[must_use]
pub fn turns_of_the_buff(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    id: &str,
) -> Option<i32> {
    world
        .get::<WornBuffs>(creature)?
        .worn
        .iter()
        .find(|one| one.id == id)
        .map(|one| one.turns_left)
}

/// **How many times a worn buff has stacked**, or nothing when it is not worn.
#[must_use]
pub fn stacks_of_the_buff(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    id: &str,
) -> Option<i32> {
    world
        .get::<WornBuffs>(creature)?
        .worn
        .iter()
        .find(|one| one.id == id)
        .map(|one| one.stacks)
}

/// **The static buffs whose requirements hold right now**, which is the gate every stance figure goes through.
///
/// Reference: `ma_static_effects` (`martialarts.cpp:1700-1710`) applies each static buff whose `is_valid_character` says yes, and `accumulate_ma_buff_effects` then sums over the effects
/// that are active. The port asks the question at the point of use rather than storing an effect - the answer is the same for a static buff, and it keeps one list instead of two that could
/// disagree.
///
/// **What is in the hand decides which buffs are in play**, exactly as it does for a move: a stance that wants an empty hand is worth nothing with a crowbar in it.
#[must_use]
pub fn applying_buffs(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> Vec<(Buff, i32)> {
    let Some(practising) = world
        .get::<Practising>(creature)
        .map(|style| style.style.clone())
    else {
        return Vec::new();
    };
    let held = world
        .get::<crate::creature::Wielding>(creature)
        .map(|wielded| wielded.0);
    let categories = held.map_or_else(Vec::new, |kind| {
        crate::item_registry::categories_peek(world, kind)
    });
    let borrowed: Vec<&str> = categories.iter().map(String::as_str).collect();
    let hands = if held.is_some() {
        Hands::Weapon("a weapon")
    } else {
        Hands::Empty
    };
    // **A static buff's intensity is one and a worn buff's is its stacks** (`ma_buff::intensity`, `martialarts.h:247-300`): the reference multiplies every figure by it, which is why a
    // four-stack snake is four times the stance and a fresh karate buff is one.
    let mut applying: Vec<(Buff, i32)> = practising
        .buffs
        .iter()
        .filter(|buff| applies(&buff.requirement, hands, &borrowed))
        .filter(|buff| skills_meet(world, creature, &buff.min_skill))
        .map(|buff| (buff.clone(), 1))
        .collect();
    if let Some(worn) = world.get::<WornBuffs>(creature) {
        for one in &worn.worn {
            applying.push((one.buff.clone(), one.stacks));
        }
    }
    applying
}

/// **The critical chance a creature's stance is worth**, as the reference asks it before a swing.
///
/// Reference: `Character::mabuff_critical_hit_chance_bonus` (`martialarts.cpp:1864-1870`): every active martial-art buff adds `intensity *
/// critical_hit_chance_bonus`, and a static buff's intensity is one. The answer is a **percentage**, which `Character::crit_chance` divides by a hundred
/// (`melee.cpp:1119`) - so the port keeps the reference's unit here and converts at the place that multiplies.
#[must_use]
pub fn critical_hit_chance_bonus(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> f64 {
    flat_bonus(world, creature, "critical_hit_chance")
}

/// **The accuracy a creature's stance is worth**, in the reference's own hit points.
///
/// Reference: `Character::mabuff_tohit_bonus` (`martialarts.cpp:1856-1862`), added to `Character::get_melee_hit_base` (`melee.cpp:383`). Its unit is the
/// same float the base is measured in, so a caller that keeps tenths multiplies by ten rather than adding the figure as if it were one.
#[must_use]
pub fn hit_bonus(world: &bevy_ecs::prelude::World, creature: bevy_ecs::prelude::Entity) -> f64 {
    flat_bonus(world, creature, "hit")
}

/// **The dodge a creature's stance is worth.**
///
/// Reference: `Character::mabuff_dodge_bonus` (`martialarts.cpp:1872-1878`), which `avatar.cpp:1046` adds to the turn's dodge bonus (`mod_dodge_bonus`), and `Creature::get_dodge`
/// reads as `get_dodge_base() + get_dodge_bonus()` (`creature.cpp:906`). The unit is whole points of dodge, and the answer may be fractional because the data may scale it.
#[must_use]
pub fn dodge_bonus(world: &bevy_ecs::prelude::World, creature: bevy_ecs::prelude::Entity) -> f64 {
    flat_bonus(world, creature, "dodge")
}

/// **The blocks a creature's stance grants**, beyond the pool it carries itself.
///
/// Reference: `ma_buff::apply_character` (`martialarts.cpp:995-999`) adds the buff's `blocks_bonus` to the creature's pool, and `Creature::get_num_blocks` (`creature.cpp:2296-2299`) is
/// `num_blocks + num_blocks_bonus` - so the stance's blocks are a **second pool that is spent first**, which is why a body with none of its own can still block once.
#[must_use]
pub fn blocks_bonus(world: &bevy_ecs::prelude::World, creature: bevy_ecs::prelude::Entity) -> i32 {
    applying_buffs(world, creature)
        .iter()
        .map(|(buff, stacks)| buff.blocks_bonus * stacks)
        .sum()
}

/// **The dodges a creature's stance grants**, the sibling of [`blocks_bonus`] (`ma_buff::apply_character`).
#[must_use]
pub fn dodges_bonus(world: &bevy_ecs::prelude::World, creature: bevy_ecs::prelude::Entity) -> i32 {
    applying_buffs(world, creature)
        .iter()
        .map(|(buff, stacks)| buff.dodges_bonus * stacks)
        .sum()
}

/// **The blocks a creature can still make**: its own pool plus its stance's.
#[must_use]
pub fn blocks_available(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> i32 {
    world
        .get::<Blocks>(creature)
        .map_or(0, |blocks| blocks.left)
        + blocks_bonus(world, creature)
}

/// **The armour penetration a creature's stance gives one damage type.**
///
/// Reference: `Character::mabuff_arpen_bonus( type )` (`martialarts.cpp:1904-1911`), added to the damage unit's penetration as it is built (`melee.cpp:1350`). The reference accumulates an
/// `int`, so a scaled figure truncates where the blow's whole points of penetration are made.
#[must_use]
pub fn arpen_bonus(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    kind: &str,
) -> f64 {
    flat_bonus(world, creature, &format!("armor_penetration/{kind}"))
}

/// **The penetration a stance gives one blow**, which is the figure the port's [`crate::melee::Damage`] can carry: one number for the three physical types.
///
/// **Declared approximation:** the reference keeps a penetration **per damage unit**, and this answers the smallest of the three physical figures so that no type is over-credited. In the pin
/// the two styles that state one state **the same figure for bash, cut and stab**, so the smallest is exact for every blow the data can build - and a style that ever states three different
/// figures would be under-credited here rather than over-credited, which is the direction a mistake should lean.
#[must_use]
pub fn arpen_of_blow(world: &bevy_ecs::prelude::World, creature: bevy_ecs::prelude::Entity) -> i32 {
    let figures: Vec<f64> = ["bash", "cut", "stab"]
        .iter()
        .map(|kind| arpen_bonus(world, creature, kind))
        .collect();
    let smallest = figures.iter().copied().fold(f64::INFINITY, f64::min);
    if smallest.is_finite() {
        #[allow(clippy::cast_possible_truncation)]
        let whole = smallest as i32;
        whole.max(0)
    } else {
        0
    }
}

/// **The armour a creature's stance is worth against one damage type.**
///
/// Reference: `Character::mabuff_armor_bonus( type )` (`martialarts.cpp:1912-1919`), the last subtraction of `Character::passive_absorb_hit` (`character.cpp:7933-7947`) and the one
/// subtraction that does not depend on the part: `du.amount -= mabuff_armor_bonus( du.type )` runs whatever the body part states. The reference accumulates an `int`, so a scaled figure
/// truncates where the caller turns it into whole points of armour.
#[must_use]
pub fn armor_bonus(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    kind: &str,
) -> f64 {
    flat_bonus(world, creature, &format!("armor/{kind}"))
}

/// **The flat damage a creature's stance adds to one damage type.**
///
/// Reference: `Character::mabuff_damage_bonus( type )` (`martialarts.cpp:1936-1942`), which adds `intensity * damage_bonus( type )` over the active buffs and answers an `int`. The data
/// states these as scaled figures - the crane's bash is `0.75 * dexterity - 0.75 * strength` - so the answer is a float here and the blow truncates where the reference does.
#[must_use]
pub fn damage_bonus(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    kind: &str,
) -> f64 {
    flat_bonus(world, creature, &format!("damage/{kind}"))
}

/// **The damage multiplier a creature's stance gives one damage type.**
///
/// Reference: `Character::mabuff_damage_mult( type )` (`martialarts.cpp:1925-1935`): starting at one, each buff multiplies `intensity * ( mult - 1 ) + 1` in - which the reference's own
/// comment explains, **two 20% buffs make 1.4 and not 2.4**. A static buff's intensity is one, so the product of the data's mults is the answer.
#[must_use]
pub fn damage_mult(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    kind: &str,
) -> f64 {
    let key = format!("damage/{kind}");
    // **`intensity * ( mult - 1 ) + 1` per buff, multiplied together** - the reference's own formula, which is what makes two 20% buffs 1.4 rather than 2.4 and what makes a four-stack buff
    // four times its multiplier.
    applying_buffs(world, creature)
        .iter()
        .map(|(buff, stacks)| {
            let mult = mult_of(&bonuses_of(world, creature, &buff.mult), &key);
            f64::from(*stacks) * (mult - 1.0) + 1.0
        })
        .product()
}

/// **What a move does to one damage type of the blow**: the flat figure it adds and the multiplier it applies, in that order.
///
/// Reference: `Character::perform_technique` (`melee.cpp:1736-1748`) multiplies when the multiplier is not one (`mult_type_damage`) and then adds the flat figure with its penetration
/// (`add_damage`). `ma_technique::damage_multiplier` (`martialarts.cpp:2063-2066`) is the same `bonuses.get_mult` a buff asks, so a move's numbers are read through the same door.
///
/// The move must be one the style offers: a move id nobody knows answers one and nothing, which is the identity a blow keeps when no move was chosen.
#[must_use]
pub fn move_damage(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    move_id: &str,
    kind: &str,
) -> (f64, f64) {
    let Some(practising) = world.get::<Practising>(creature) else {
        return (0.0, 1.0);
    };
    let Some(technique) = practising
        .style
        .techniques
        .iter()
        .find(|technique| technique.id == move_id)
    else {
        return (0.0, 1.0);
    };
    let flat = bonuses_of(world, creature, &technique.bonuses.flat);
    let mult = bonuses_of(world, creature, &technique.bonuses.mult);
    let key = format!("damage/{kind}");
    (flat_of(&flat, &key), mult_of(&mult, &key))
}

/// **What the move itself does to the swing's cost**: its multiplier and its flat penalty, which is spent once per repeat.
///
/// Reference: `Character::perform_technique` (`melee.cpp:1750-1758`): `move_cost *= technique.move_cost_multiplier( *this )` and then
/// `move_cost += technique.move_cost_penalty( *this ) * rep`. Both read the move's own `bonuses` under the `movecost` stat, which is why this is the same lookup the damage uses with a
/// different key. A body with no such move answers a multiplier of one and no flat figure - the identity, not a refusal.
#[must_use]
pub fn move_cost_numbers(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    move_id: &str,
) -> (f64, f64) {
    let Some(practising) = world.get::<Practising>(creature) else {
        return (0.0, 1.0);
    };
    let Some(technique) = practising
        .style
        .techniques
        .iter()
        .find(|technique| technique.id == move_id)
    else {
        return (0.0, 1.0);
    };
    let flat = bonuses_of(world, creature, &technique.bonuses.flat);
    let mult = bonuses_of(world, creature, &technique.bonuses.mult);
    (flat_of(&flat, "movecost"), mult_of(&mult, "movecost"))
}

/// **A swing's cost after the move has had it**: multiplied once, then the flat penalty added once per repeat.
///
/// Reference: `melee.cpp:1750-1758`. The order is the rule for the same reason the damage's is: `( cost + flat ) * mult` scales the penalty and `cost * mult + flat * rep` does not.
#[must_use]
pub fn move_cost_after_the_move(cost: f64, mult: f64, flat: f64, repeats: i32) -> f64 {
    cost * mult + flat * f64::from(repeats.max(0))
}

/// Which limb a stance would block with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limb {
    /// The arm, and everything the data counts as one (`arm_block`).
    Arm,
    /// The leg (`leg_block`).
    Leg,
}

impl Limb {
    /// The id the label data gives the limb type, which is what a body's parts are weighted by.
    const fn kind(self) -> &'static str {
        match self {
            Self::Arm => "arm",
            Self::Leg => "leg",
        }
    }

    /// The percent the style states for it.
    const fn needed(self, style: &Style) -> i32 {
        match self {
            Self::Arm => style.arm_block,
            Self::Leg => style.leg_block,
        }
    }
}

/// **The style a creature fights in**, which is the learned one or - when it has learned none - the data's `style_none`.
///
/// Reference: `Character` is constructed with `martial_arts_data( style_none )` and `Character::set_styles` replaces it, so a survivor who has never read a book still blocks with
/// an arm once they have one point of unarmed (`style_none`'s `arm_block` is 1 and its `leg_block` 99). A port that answered "no style at all" would refuse a block the reference
/// allows on the first turn of the game.
#[must_use]
pub fn style_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> Option<Style> {
    if let Some(practising) = world.get::<Practising>(creature) {
        return Some(practising.style.clone());
    }
    let holder = crate::singletons::holder::<TheStyleTable>(world)?;
    world
        .get::<StyleTable>(holder)?
        .by_id
        .get("style_none")
        .cloned()
}
/// **Whether a creature's stance lets it block with a limb, and whether the limb is worth it.**
///
/// Reference: `character_martial_arts::can_arm_block` and `can_leg_block` (`martialarts.cpp:1652-1690`): the style's percent is the **unarmed skill it takes**, and a body of standard
/// anatomy must still have `get_limb_score( limb_score_block, type ) >= 0.5f` in the limbs of that type - so a stance can permit a block and a wrecked arm can still refuse it.
///
/// The two bionic exceptions (`arm_block_with_bio_armor_arms`, `bio_cqb`) are not ported and are declared in `docs/parity.md` rather than assumed away.
#[must_use]
pub fn can_block_with(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    limb: Limb,
) -> bool {
    let Some(style) = style_of(world, creature) else {
        return false;
    };
    let unarmed = crate::skills_of::level_of(world, creature, "unarmed");
    if unarmed < limb.needed(&style) {
        return false;
    }
    // Reference: `get_limb_score( limb_score_block, body_part_type::type::arm ) >= 0.5f` - the limbs of that type, not the whole body.
    crate::creature::limb_score_of_type(world, creature, "block", limb.kind()) >= 0.5
}

/// **The block effectiveness a creature's stance is worth**: the reference's `mabuff_block_effectiveness_bonus` (`melee.cpp:2065`).
#[must_use]
pub fn block_effectiveness_bonus(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> f64 {
    flat_bonus(world, creature, "block_effectiveness")
}

/// **What a creature's block is worth**, or nothing when it cannot block at all.
///
/// Reference: `Character::block_hit`'s score (`melee.cpp:2030-2066`): a limb block is `get_arm_str() + unarmed_skill`, and every path then adds the stance's block
/// effectiveness. `get_arm_str()` is `str_cur * get_modifier( limb_str_mod )` (`character.cpp:4351-4354`), which is the lift score the data already prices.
///
/// **The shield half is not ported here and is named rather than guessed**: the reference's `best_shield()` path adds `block_bonus + melee_skill` instead of the unarmed skill, and
/// this function answers `None` for a character whose only block would be a shield. A caller that needs that path gets the honest absence.
#[must_use]
pub fn block_score_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> Option<i32> {
    if !can_block_with(world, creature, Limb::Arm) && !can_block_with(world, creature, Limb::Leg) {
        return None;
    }
    let strength = f64::from(crate::creature::effective_strength(world, creature));
    // **A body the port has no modifier table for still has its strength**: `limb_str_mod` is one when the data has not said otherwise, which is the reference's own default for a
    // character with nothing wrong with their arms.
    let lift = crate::character_modifiers::character_modifier(world, creature, "limb_str_mod")
        .unwrap_or(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps the arm's strength as an int"
    )]
    let arm_strength = (strength * lift) as i32;
    let unarmed = crate::skills_of::level_of(world, creature, "unarmed");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference adds the stance's float to an int score, which truncates"
    )]
    let stance = block_effectiveness_bonus(world, creature) as i32;
    Some(arm_strength + unarmed + stance)
}

/// A limb a block could be made with, and the weight its own score gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockLimb {
    /// The part's id, which is how everything else names a body part.
    pub part: String,
    /// The part's own block score, adjusted for its wounds and what it carries.
    pub score: f64,
}

/// **Which limb a block is made with.**
///
/// Reference: `anatomy::select_blocking_part` (`anatomy.cpp:258-318`): each eligible part is a candidate **weighted by its adjusted block score**, and a part of a kind the stance
/// forbids is dropped - an arm needs `arm`, a leg `leg`, and anything else `nonstandard`. The draw is the port's existing `weighted_float_list::pick`
/// ([`crate::martial_arts_vectors::weighted_pick`]), so a boundary draw stays with the earlier part as the reference's walk does.
///
/// **The `ALWAYS_BLOCK` and `NONSTANDARD_BLOCK` part flags and the worn shield's fivefold weight are not ported here** and are declared in `docs/parity.md`; the port has no
/// per-part flag table for them yet, and a rule that guessed would invent a number.
#[must_use]
pub fn blocking_limb(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    arm: bool,
    leg: bool,
    nonstandard: bool,
    fraction: f64,
) -> Option<BlockLimb> {
    let body = world.get::<crate::creature::Body>(creature)?;
    let mut candidates: Vec<crate::martial_arts_vectors::WeightedAim> = Vec::new();
    let mut scores: Vec<f64> = Vec::new();
    for part in &body.parts {
        let score = crate::creature::part_block_score(world, creature, part);
        if score <= 0.0 {
            continue;
        }
        let is_arm = part.limb_types.iter().any(|(kind, _)| kind == "arm");
        let is_leg = part.limb_types.iter().any(|(kind, _)| kind == "leg");
        let permitted = if is_arm {
            arm
        } else if is_leg {
            leg
        } else {
            nonstandard
        };
        if !permitted {
            continue;
        }
        candidates.push(crate::martial_arts_vectors::WeightedAim {
            id: part.id.clone(),
            weight: score,
        });
        scores.push(score);
    }
    let picked = crate::martial_arts_vectors::weighted_pick(&candidates, fraction)?;
    let index = candidates.iter().position(|aim| aim.id == picked)?;
    Some(BlockLimb {
        part: picked,
        score: scores.get(index).copied().unwrap_or_default(),
    })
}

/// **The block score with the chosen limb's own figure in it.**
///
/// Reference: `Character::block_hit` multiplies after the choice - `block_score *= get_part( bp_hit )->get_limb_score( *this, limb_score_block )` (`melee.cpp:2082`) - and the
/// score is an `int`, so the product truncates. A part the body does not have answers nothing, which is the honest absence rather than a zero.
#[must_use]
pub fn block_score_with_limb(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    part: &str,
) -> Option<i32> {
    let base = block_score_of(world, creature)?;
    let body = world.get::<crate::creature::Body>(creature)?;
    let figure = body
        .parts
        .iter()
        .find(|body_part| body_part.id == part)
        .map(|body_part| crate::creature::part_block_score(world, creature, body_part))?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps the score as an int and truncates the product"
    )]
    let scaled = (f64::from(base) * figure) as i32;
    Some(scaled)
}

/// **Gives every body its pools back for the turn ahead.**
///
/// Reference: `Character::process_turn` (`character.cpp:2519-2528`) sets both in the same place and asks the same question first: **asleep** gives `blocks_left = 0` and `dodges_left = 0`, and
/// otherwise `blocks_left = get_num_blocks()` and `dodges_left = get_num_dodges()`. The two pools are refilled together here because they are the same idea - what the body has left to spend -
/// and because separating them is how the blocks came to be spent and never given back.
///
/// A body with neither pool is passed over: a monster does not block, and a creature with no `Dodges` was never given a budget to refill (see [`crate::creature::can_try_dodge`]'s default).
/// The stance's grant is **not** part of the refill - `get_num_blocks()` is the base plus the bonus, and the bonus is asked at the point of use.
pub fn refill_the_pools(world: &mut bevy_ecs::prelude::World) {
    let mut bodies: Vec<bevy_ecs::prelude::Entity> = Vec::new();
    {
        let mut query = world.query_filtered::<bevy_ecs::prelude::Entity, (
            bevy_ecs::prelude::With<Blocks>,
            bevy_ecs::prelude::With<crate::Position>,
        )>();
        bodies.extend(query.iter(world));
        let mut query = world.query_filtered::<bevy_ecs::prelude::Entity, (
            bevy_ecs::prelude::With<crate::creature::Dodges>,
            bevy_ecs::prelude::With<crate::Position>,
        )>();
        for entity in query.iter(world) {
            if !bodies.contains(&entity) {
                bodies.push(entity);
            }
        }
    }
    for entity in bodies {
        let asleep = crate::applied_effects::has(world, entity, "sleep");
        if let Some(mut blocks) = world.get_mut::<Blocks>(entity) {
            blocks.left = i32::from(!asleep);
        }
        if let Some(mut dodges) = world.get_mut::<crate::creature::Dodges>(entity) {
            dodges.left = i32::from(!asleep);
        }
    }
}

/// **The blocks a creature has left this turn.**
///
/// Reference: `Character::blocks_left`, set by `Character::process_turn` to `get_num_blocks()` and spent by `block_hit` (`melee.cpp:2000`). The port keeps it as a component so a
/// creature without one simply never blocks, which is the honest absence for a monster.

#[derive(Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::prelude::Component)]
pub struct Blocks {
    /// How many blocks remain.
    pub left: i32,
}

/// **Why a creature would or would not block**, as the answers the block chain asks for.
///
/// Reference: `Character::block_hit` (`melee.cpp:1983-2110`). Every field is one branch of that chain, and none of them is a judgement - the roll and the spend are `block_the_blow`'s.
/// The point of the type is that an absence is **named**: the port answered `None` for every reason at once, and twice a test failed because the damage-type table was missing while the
/// `?` said nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockReadiness {
    /// The blocks it can still make: its own pool plus its stance's.
    pub blocks: i32,
    /// Whether it is awake and unshaken enough to try.
    pub can_react: bool,
    /// Its melee skill, which is the attempt's first figure.
    pub melee: i32,
    /// Its reaction limb score, the attempt's second.
    pub reaction: f64,
    /// The shield in its hand, if any - an item block needs no limb.
    pub shield: Option<(crate::melee::Shield, i32)>,
    /// The limb it would block with, when it has one that can.
    pub limb: Option<BlockLimb>,
    /// Whether the damage-type table is installed at all, without which no blow can be answered.
    pub damage_types: bool,
}

/// **The answers [`BlockReadiness`] names**, or nothing when the creature never blocks at all.
///
/// `fraction` is the draw the limb choice needs, in `[0, 1)`; it is passed in so a caller that has no rolls left can still ask the question.
#[must_use]
pub fn readiness_of(
    world: &bevy_ecs::prelude::World,
    victim: bevy_ecs::prelude::Entity,
    fraction: f64,
) -> Option<BlockReadiness> {
    world.get::<Blocks>(victim)?;
    let arm = can_block_with(world, victim, Limb::Arm);
    let leg = can_block_with(world, victim, Limb::Leg);
    Some(BlockReadiness {
        blocks: blocks_available(world, victim),
        can_react: !["sleep", "winded", "narcosis", "fearparalyze"]
            .iter()
            .any(|name| crate::applied_effects::has(world, victim, name)),
        melee: crate::skills_of::level_of(world, victim, "melee"),
        reaction: crate::creature::limb_score_with(world, victim, "reaction", None, None),
        shield: shield_of(world, victim),
        limb: blocking_limb(world, victim, arm, leg, false, fraction),
        damage_types: crate::damage_kinds::peek(world).is_some(),
    })
}

/// **A block, if the creature makes one, with the block spent.**
///
/// Reference: `Character::block_hit`'s opening (`melee.cpp:1983-2005`) and the score and limb rules that follow. In order: a creature that cannot react or has spent its blocks
/// **rolls nothing and spends nothing**; the reaction roll decides whether the attempt lands; `blocks_left--` happens **after** the roll, so a failed attempt costs no block;
/// then the limb is drawn by its own score, that score is multiplied by the limb's figure, and the blow is answered by [`crate::block::damage_blocked`].
///
/// **A shield is not ported here**: the reference's `best_shield()` path is a weapon or worn block, and this answers only the limb path, so a creature with a shield and no mind
/// for unarmed blocking gets no block at all rather than a wrong one.
pub fn block_the_blow(
    world: &mut World,
    victim: Entity,
    damage: crate::melee::Damage,
    rolls: &mut cdda_core_types::rng::Rolls,
) -> Option<crate::block::Blocked> {
    // **The stance's blocks are part of the pool** (`creature.cpp:2296-2299`): `get_num_blocks` is the body's own plus the buffs', so a brawler with none of their own still blocks once on
    // their stance - and the spend below comes off the body's pool, which is the reference's `set_num_blocks( get_num_blocks() - 1 )` and can leave it in debt.
    // **Every branch is a question, and the questions are named in one place** - [`readiness_of`] - so a missing table or a limb that cannot block is a fact a test can read rather than a
    // `None` that says "no block" for any of six reasons. **The order of the dice is the reference's**: the attempt rolls first (`melee.cpp:2000-2010`) and the limb is drawn only after it
    // passes (`blocking_limb`, `:2036-2070`), so the readiness is asked twice - once for the attempt and once, with the draw, for the limb.
    let before = readiness_of(world, victim, 0.0)?;
    if crate::melee::block_attempt(
        before.can_react,
        before.blocks,
        f64::from(before.melee),
        before.reaction,
        rolls,
    ) != crate::melee::BlockAttempt::Blocked
    {
        return None;
    }
    // The attempt landed, so the block is spent - the reference's `blocks_left--` sits after the roll.
    if let Some(mut blocks) = world.get_mut::<Blocks>(victim) {
        blocks.left -= 1;
    }
    let fraction = f64::from(rolls.rng_bits()) / f64::from(u32::MAX);
    let ready = readiness_of(world, victim, fraction)?;
    // **A shield is answered first and needs no limb** (`melee.cpp:2036-2070`): the reference asks `best_shield()` before the limb branch, and only a shield-less character falls
    // through to the arms and legs. An item block is what divides elemental damage by five, so the flag travels.
    let (score, item_blocking) = if let Some((_, bonus)) = ready.shield {
        (shield_block_score(world, victim, bonus), true)
    } else {
        let limb = ready.limb?;
        (block_score_with_limb(world, victim, &limb.part)?, false)
    };
    let flat = flat_bonus(world, victim, "block");
    let kinds = crate::damage_kinds::peek(world)?;
    let units = [
        ("bash".to_owned(), f64::from(damage.bash)),
        ("cut".to_owned(), f64::from(damage.cut)),
        ("stab".to_owned(), f64::from(damage.stab)),
    ];
    Some(crate::block::damage_blocked(
        score,
        flat,
        item_blocking,
        false,
        &units,
        &kinds.0,
    ))
}

/// The damage a block leaves, as the blow the rest of the strike uses.
#[must_use]
pub fn damage_after_block(blocked: &crate::block::Blocked) -> crate::melee::Damage {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps damage in whole points, which a block's fraction renders fractional"
    )]
    let whole =
        |surviving: Option<&(String, f64)>| surviving.map_or(0, |(_, amount)| *amount as i32);
    crate::melee::Damage {
        bash: whole(blocked.surviving.first()),
        cut: whole(blocked.surviving.get(1)),
        stab: whole(blocked.surviving.get(2)),
        penetration: 0,
    }
}

/// **What a creature has to block with, and what it is worth.**
///
/// Reference: `Character::best_shield` (`melee.cpp:1967-1976`) asks the weapon's `blocking_ability`, throws away a weapon's worn-only two, and prefers a **worn** shield when it ties
/// or beats the weapon. The port takes the weapon's techniques from the item table and the worn ones from the garments the creature wears - each garment's own techniques, best first.
///
/// The answer is the value from `blocking_ability` and whether it is in the hand or worn, or `None` when the creature has nothing worth blocking with.
#[must_use]
pub fn shield_of(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> Option<(crate::melee::Shield, i32)> {
    let weapon = world
        .get::<crate::creature::Wielding>(creature)
        .map(|held| held.0)
        .map_or(0, |kind| {
            let names = crate::item_registry::techniques_of(world, kind);
            let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
            let worn = crate::item_registry::kind_has_flag(world, kind, "BLOCK_WHILE_WORN");
            crate::melee::blocking_ability(&borrowed, worn)
        });
    let best_worn = worn_shield_value(world, creature);
    match crate::melee::best_shield(weapon, best_worn) {
        crate::melee::Shield::None => None,
        crate::melee::Shield::Weapon => Some((crate::melee::Shield::Weapon, weapon)),
        crate::melee::Shield::Worn => best_worn.map(|value| (crate::melee::Shield::Worn, value)),
    }
}

/// The best block any garment the creature wears is worth, by the garment's own techniques and flag.
fn worn_shield_value(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
) -> Option<i32> {
    let mut tried = world.try_query::<(&crate::creature::WornBy, &crate::GroundItem)>();
    let mut query = tried.take()?;
    let mut best: Option<i32> = None;
    for (worn, item) in query.iter(world) {
        if worn.0 != creature {
            continue;
        }
        let names = crate::item_registry::techniques_of(world, item.kind);
        let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
        let worn_flag = crate::item_registry::kind_has_flag(world, item.kind, "BLOCK_WHILE_WORN");
        let value = crate::melee::blocking_ability(&borrowed, worn_flag);
        if value > 0 && best.is_none_or(|best| value > best) {
            best = Some(value);
        }
    }
    best
}

/// **The block score when the block is made with a shield.**
///
/// Reference: `Character::block_hit`'s shield branch (`melee.cpp:2036`): `block_score = get_arm_str() + block_bonus + melee_skill`, and the stance's effectiveness is added after it like
/// every other path. A limb block answers the unarmed skill instead, so the two are alternatives rather than a sum.
#[must_use]
pub fn shield_block_score(
    world: &bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    bonus: i32,
) -> i32 {
    let strength = f64::from(crate::creature::effective_strength(world, creature));
    let lift = crate::character_modifiers::character_modifier(world, creature, "limb_str_mod")
        .unwrap_or(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps the arm's strength as an int"
    )]
    let arm_strength = (strength * lift) as i32;
    let melee = crate::skills_of::level_of(world, creature, "melee");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference adds the stance's float to an int score, which truncates"
    )]
    let stance = block_effectiveness_bonus(world, creature) as i32;
    arm_strength + bonus + melee + stance
}

/// The data's styles, kept where a creature can learn one.
///
/// Reference: `martialart` objects live in the reference's own registry (`martialarts.cpp:71`), and a character's `martial_arts_data` names one by id. The port keeps them the same way every other
/// table is kept: a component on one entity, with a marker saying which table it is.
#[derive(Debug, Clone, Default, PartialEq, Component)]
pub struct StyleTable {
    /// The styles by id.
    pub by_id: std::collections::BTreeMap<String, Style>,
}

/// Marks the stored style table.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheStyleTable;

/// Installs the data's styles, so a creature can learn one.
pub fn install(world: &mut bevy_ecs::prelude::World, styles: &cdda_content::martial_arts::Styles) {
    let mut by_id = std::collections::BTreeMap::new();
    for style in &styles.all {
        by_id.insert(style.id.clone(), from_content(style));
    }
    let holder = crate::singletons::singleton::<StyleTable, TheStyleTable>(world);
    world.entity_mut(holder).insert(StyleTable { by_id });
}

/// **One buff, as the fight reads it**: what it needs, what it is worth, how long it lasts and how far it stacks.
#[must_use]
pub fn buff_from_content(buff: &cdda_content::martial_arts::BuffRequirement) -> Buff {
    Buff {
        id: buff.id.clone(),
        requirement: Requirement {
            unarmed_allowed: buff.unarmed_allowed,
            melee_allowed: buff.melee_allowed,
            strictly_unarmed: buff.strictly_unarmed,
            wall_adjacent: buff.wall_adjacent,
            weapon_categories: buff.weapon_categories.clone(),
        },
        min_skill: buff.min_skill.clone(),
        flat: buff.bonuses.flat.clone(),
        mult: buff.bonuses.mult.clone(),
        blocks_bonus: buff.blocks_bonus,
        dodges_bonus: buff.dodges_bonus,
        turns: buff.duration,
        max_stacks: buff.max_stacks,
    }
}

/// One of the data's styles, as the fight reads it.
///
/// **The requirement is the same type the buffs use**, because the reference states it with the same `ma_requirements`; a second type here would be a second implementation of one rule.
#[must_use]
pub fn from_content(style: &cdda_content::martial_arts::Style) -> Style {
    Style {
        id: style.id.clone(),
        arm_block: style.arm_block,
        leg_block: style.leg_block,
        buffs: style.static_buffs.iter().map(buff_from_content).collect(),
        temporary: style
            .temporary
            .iter()
            .map(|(event, buff)| (event.clone(), buff_from_content(buff)))
            .collect(),
        techniques: style
            .techniques
            .iter()
            .map(|technique| Technique {
                id: technique.id.clone(),
                requirement: Requirement {
                    unarmed_allowed: technique.requirement.unarmed_allowed,
                    melee_allowed: technique.requirement.melee_allowed,
                    strictly_unarmed: technique.requirement.strictly_unarmed,
                    wall_adjacent: technique.requirement.wall_adjacent,
                    weapon_categories: technique.requirement.weapon_categories.clone(),
                },
                bonuses: technique.requirement.bonuses.clone(),
                vectors: technique
                    .attack_vectors
                    .iter()
                    .map(|vector| Vector {
                        id: vector.id.clone(),
                        limbs: vector.limbs.clone(),
                        contact: vector.contact_area.clone(),
                        armor_bonus: vector.armor_bonus,
                        needs: vector
                            .limb_req
                            .iter()
                            .map(|need| VectorNeed {
                                kind: need.kind.clone(),
                                count: need.count,
                            })
                            .collect(),
                        health_limit: vector.bp_hp_limit,
                        encumbrance_limit: vector.encumbrance_limit,
                    })
                    .collect(),
                movement: AppliedMove {
                    repeat_min: technique.repeat_min,
                    repeat_max: technique.repeat_max,
                    effects: technique
                        .effects
                        .iter()
                        .map(|effect| MoveEffect {
                            id: effect.id.clone(),
                            duration: effect.duration,
                            permanent: effect.permanent,
                            on_damage: effect.on_damage,
                            chance: effect.chance,
                        })
                        .collect(),
                    down_dur: technique.down_dur,
                    stun_dur: technique.stun_dur,
                },
                repeat_min: technique.repeat_min,
                repeat_max: technique.repeat_max,
                flags: TechniqueFlags {
                    weighting: technique.weighting,
                    dummy: technique.dummy,
                    defensive: technique.defensive,
                    crit_tec: technique.crit_tec,
                    crit_ok: technique.crit_ok,
                    reach_tec: technique.reach_tec,
                    reach_ok: technique.reach_ok,
                    dodge_counter: technique.dodge_counter,
                    block_counter: technique.block_counter,
                    needs_ammo: technique.needs_ammo,
                    disarms: technique.disarms,
                    take_weapon: technique.take_weapon,
                },
            })
            .collect(),
    }
}

/// Teaches a creature a style the data defines, and answers whether it learned one.
///
/// Reference: `character_martial_arts::set_style` (`martialarts.cpp`): the style is named by id and looked up, and an id with nothing behind it is refused. **The refusal is the point**: a fighter
/// given an empty style and a fighter with none must not become the same thing here, because the pick would then answer nothing for the wrong reason.
pub fn learn_style(
    world: &mut bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    style_id: &str,
) -> bool {
    let Some(holder) = crate::singletons::holder::<TheStyleTable>(world) else {
        return false;
    };
    let Some(style) = world
        .get::<StyleTable>(holder)
        .and_then(|table| table.by_id.get(style_id).cloned())
    else {
        return false;
    };
    world.entity_mut(creature).insert(Practising { style });
    true
}

/// **One damage type of a blow after the move has had it**: the multiplier once, the flat figure once per repeat.
///
/// Reference: `Character::perform_technique` (`melee.cpp:1739-1747`): `di.mult_type_damage( mult, dt.id )` scales the unit, and then `di.add_damage( dt.id, dam, arpen, 1.0f, rep )` adds the
/// move's flat figure **`rep` times**. The order matters: `( base + flat ) * mult` would both multiply the flat figure by the multiplier and spend it once, which is a different number whenever
/// either is not one.
#[must_use]
pub fn damage_after_the_move(base: i32, flat: f64, mult: f64, repeats: i32) -> i32 {
    let flat = flat * f64::from(repeats.max(0));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the reference keeps the unit in a float and the blow truncates to whole points"
    )]
    let whole = (f64::from(base) * mult + flat) as i32;
    whole
}

/// **How many times the move being struck this turn repeats**, drawn once and read by both halves.
///
/// Reference: `Character::perform_technique` (`melee.cpp:1736`) draws `rng( repeat_min, repeat_max )` **once** and then uses that one number for the damage (`di.add_damage( ..., rep )`,
/// `:1745`) and for the effects (`for( int i = 0; i < rep; i++ )`, `:1759`). Two draws would be a second source of truth for one die, and a replayed seed would see them disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::prelude::Component)]
pub struct MoveRepeats(pub i32);

/// **Draws how many times a move repeats**, from the technique's own bounds and the store's dice.
///
/// Reference: `melee.cpp:1736`. A body with no such move, or a world with no dice, answers the lower bound - which is `repeat_min`, one by default.
pub fn draw_the_repeats(
    world: &mut bevy_ecs::prelude::World,
    creature: bevy_ecs::prelude::Entity,
    move_id: &str,
) -> i32 {
    let Some(practising) = world.get::<Practising>(creature) else {
        return 1;
    };
    let Some(technique) = practising
        .style
        .techniques
        .iter()
        .find(|one| one.id == move_id)
    else {
        return 1;
    };
    let (low, high) = (technique.repeat_min.max(1), technique.repeat_max);
    match crate::singletons::take_rolls(world) {
        Some(mut dice) => {
            let drawn = dice.rng(low, high.max(low));
            crate::singletons::put_rolls(world, dice);
            drawn
        }
        None => low,
    }
}

/// The move a striker made on its last blow, or nothing when it made the plain one.
///
/// Reference: `Character::melee_attack` carries the chosen technique with the blow it applies to (`melee.cpp:754`). The port's blow is a function rather than a struct, so the choice is **left on the
/// striker** where a turn, a test or a UI can read it - the same reason every other answer in this port is a component rather than a return value nobody keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Component)]

pub struct LastMove(pub Option<String>);

/// One effect a move may leave on the body it lands on.
///
/// Reference: `tech_effect_data` (`martialarts.h:147-160`): an id, how long it lasts, whether it is permanent, whether it needs the blow to draw blood, and a chance **out of a hundred**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveEffect {
    /// Which effect.
    pub id: String,
    /// How long it lasts, in turns.
    pub duration: i64,
    /// Whether it never wears off.
    pub permanent: bool,
    /// Whether it only lands on a blow that drew blood.
    pub on_damage: bool,
    /// Its chance, out of a hundred.
    pub chance: i32,
}

/// What a move does to the body it lands on, beyond the damage.
///
/// Reference: `ma_technique`'s `tech_effects`, `down_dur` and `stun_dur` (`martialarts.h:147-243`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppliedMove {
    /// **How few times the move may repeat** (`ma_technique::repeat_min`, `martialarts.h:203`).
    ///
    /// Reference: `Character::perform_technique` (`melee.cpp:1736`) draws `rng( repeat_min, repeat_max )` **once** per technique and then repeats the damage, the move cost and the effects
    /// that many times. The bounds travel together because one of them would not be the rule: the reference draws the count rather than reading it.
    pub repeat_min: i32,
    /// How many times it may repeat at most (`repeat_max`, `martialarts.h:204`).
    pub repeat_max: i32,
    /// The effects it may leave.
    pub effects: Vec<MoveEffect>,
    /// How long it may knock the target down, or nothing.
    pub down_dur: i32,
    /// How long it may stun the target, or nothing.
    pub stun_dur: i32,
}

/// Applies a move's effects to the body it hit, answering which ones landed.
///
/// Reference: `melee.cpp:1759-1785`. Each effect lands when **`x_in_y( chance, 100 )`** holds **and** either the blow drew blood or the effect does not need it
/// (`di.total_damage() != 0 || !eff.on_damage`). Then `down_dur` lands `downed` and `stun_dur` lands `stunned`, each for a duration drawn from **one turn up to that many** - the reference's
/// `rng( 1_turns, from_turns( n ) )`, so a move that stuns never stuns for nothing.
#[must_use]
pub fn apply_move(
    world: &mut bevy_ecs::prelude::World,
    target: bevy_ecs::prelude::Entity,
    movement: &AppliedMove,
    damage_dealt: i32,
    repeats: i32,
) -> Vec<String> {
    let mut landed = Vec::new();
    let mut rolls = crate::singletons::take_rolls(world);
    // **The count is passed in, not drawn here**: `perform_technique` draws it once (`melee.cpp:1736`) and spends the same number on the damage and on the effects, so the strike draws it and
    // both halves read that one answer ([`MoveRepeats`]). A move that repeats three times rolls its effects three separate times rather than once with a tripled chance.
    let rep = repeats.max(0);
    for _repeat in 0..rep {
        for effect in &movement.effects {
            if damage_dealt == 0 && effect.on_damage {
                continue;
            }
            // **The effect's own numbers are the registry's**, so an id the data never defined cannot land as a bare name with invented limits.
            let Some(kind) = crate::effect_registry::kind_of(world, &effect.id) else {
                continue;
            };
            // **The roll comes from the store's own dice**, never from a second source: a rule that took its own roll
            // would be a second source of truth for the same draw.
            let this_roll = rolls.as_mut().map_or(1.0, |dice| dice.rng_float(0.0, 1.0));
            if this_roll <= f64::from(effect.chance) / 100.0 {
                crate::applied_effects::add(
                    world,
                    target,
                    crate::effects::ActiveEffect::new(&kind, effect.duration, 1),
                );
                landed.push(effect.id.clone());
            }
        }
        for (duration_turns, id) in [
            (movement.stun_dur, "stunned"),
            (movement.down_dur, "downed"),
        ] {
            if duration_turns <= 0 {
                continue;
            }
            // The reference draws from **one turn up to that many**, so a stunning move never stuns for nothing.
            let duration = i64::from(match rolls.as_mut() {
                Some(dice) => dice.rng(1, duration_turns),
                None => 1,
            });
            if let Some(kind) = crate::effect_registry::kind_of(world, id) {
                crate::applied_effects::add(
                    world,
                    target,
                    crate::effects::ActiveEffect::new(&kind, duration, 1),
                );
                landed.push(id.to_owned());
            }
        }
    }
    if let Some(dice) = rolls {
        crate::singletons::put_rolls(world, dice);
    }
    landed
}
