//! Looking at the world: what is here, what it carries, and how a turn changed it.
//!
//! A debugging surface, not a rule. The headless binary prints what these answer, and the QA runner
//! compares two worlds by them; a person reading a failed gate needs to see the store, not a stack
//! trace. Nothing here writes to the world.

use crate::Position;
use bevy_ecs::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Every component this port names, for a person reading a report.
///
/// The ECS can name a component only when it is built with its debug feature, which pulls a
/// dependency tree this crate does not otherwise need. A table of our own is smaller, and it names
/// exactly the things a reader of a square report is looking for.
macro_rules! named_components {
    ($($name:literal => $type:ty),* $(,)?) => {
        /// The components a report can name, paired with the text it prints.
        const NAMED: &[(&str, std::any::TypeId)] = &[
            $(($name, std::any::TypeId::of::<$type>())),*
        ];

        /// The component's value, written out, or `None` when the thing does not carry it - **one function per type, in `NAMED`'s own order**.
        ///
        /// The first version of this was a chain of `if`s over all forty-seven types, asked once per component of every thing: a square report over a drawn
        /// neighbourhood spent four seconds answering "which of these types is this id" before it wrote anything. The table lets the walk resolve the id to a slot
        /// **once**, and call the slot.
        const DESCRIBERS: &[fn(&World, Entity) -> Option<String>] = &[$(describe_one::<$type>),*];
    };
}

named_components! {
    "Position" => Position,
    // What a creature is, since a square report is where a reader meets one: the arrow that says "this is not scenery" and the numbers that make it move and hurt.
    "Body" => crate::body::Needs,
    "Focus" => crate::skills::Focus,
    "Creature" => crate::creature::Creature,
    "CreatureKind" => crate::creature::CreatureKind,
    "Species" => crate::creature::Species,
    "Ally" => crate::npcs::Ally,
    "Health" => crate::creature::Health,
    "Speed" => crate::creature::Speed,
    "Moves" => crate::creature::Moves,
    "Dodge" => crate::creature::Dodge,
    "MeleeAttack" => crate::creature::MeleeAttack,
    "AttackCost" => crate::creature::AttackCost,
    "Skills" => crate::skills_of::Skills,
    "Stamina" => crate::creature::Stamina,
    "Morale" => crate::creature::MonsterMorale,
    "Anger" => crate::creature::Anger,
    "Nerve" => crate::creature::Nerve,
    "Armour" => crate::creature::Armour,
    "Goal" => crate::creature::Goal,
    "Wander" => crate::creature::Wander,
    "HeardSound" => crate::hearing::HeardSound,
    "BodyHealth" => crate::body::part_health::BodyHealth,
    "Mending" => crate::regeneration::Mending,
    "WeakPoints" => crate::weakpoints::WeakPoints,
    "Dexterity" => crate::creature::Dexterity,
    "Wielding" => crate::creature::Wielding,
    "Strength" => crate::creature::Strength,
    "CreatureFlags" => crate::creature_flags::CreatureFlags,
    "Materials" => crate::creature::Materials,
    "AppliedEffects" => crate::applied_effects::AppliedEffects,
    "Doing" => crate::creature::Doing,
    "Square" => crate::square::Square,
    "Ground" => crate::square::Ground,
    "Terrain" => crate::square::Terrain,
    "Furniture" => crate::square::Furniture,
    "Field" => crate::Field,
    "GroundItem" => crate::GroundItem,
    "Vehicle" => crate::vehicles::Vehicle,
    "FireFacts" => crate::fire_facts::FireFacts,
    "Radiation" => crate::radiation::Radiation,
    "Scent" => crate::scent::Scent,
    "Memory" => crate::memory::Memory,
    "SupportLost" => crate::SupportLost,
    "ScentSource" => crate::turn::ScentSource,
    "Random" => crate::turn::Random,
    "TurnTrace" => crate::turn::TurnTrace,
    "GasCapacity" => crate::turn::GasCapacity,
    "Light" => crate::Light,
}

/// One component's value, written out, for the table above.
fn describe_one<T: std::fmt::Debug + Component>(world: &World, entity: Entity) -> Option<String> {
    world.get::<T>(entity).map(|value| format!("{value:?}"))
}

/// **The named components, resolved to slots once**, so a walk over the world does not ask "which of forty-seven types is this" per component of every thing.
///
/// Built from the world, because a component that has never been spawned has no id yet; an id the table has no slot for is `?`, exactly as the scan answered.
struct Names {
    by_id: std::collections::HashMap<bevy_ecs::component::ComponentId, usize>,
}

impl Names {
    /// Resolves every named component the world knows about.
    fn of(world: &World) -> Self {
        let mut by_id = std::collections::HashMap::with_capacity(NAMED.len());
        for (index, (_, type_id)) in NAMED.iter().enumerate() {
            if let Some(id) = world.components().get_id(*type_id) {
                by_id.entry(id).or_insert(index);
            }
        }
        Self { by_id }
    }

    /// What a component is called, or `?` for one this port does not name.
    fn name(&self, id: bevy_ecs::component::ComponentId) -> &'static str {
        self.by_id
            .get(&id)
            .and_then(|index| NAMED.get(*index))
            .map_or("?", |(name, _)| *name)
    }

    /// The component's value, written out, or `None` when the thing does not carry it.
    fn describe(
        &self,
        world: &World,
        entity: Entity,
        id: bevy_ecs::component::ComponentId,
    ) -> Option<String> {
        let index = *self.by_id.get(&id)?;
        DESCRIBERS
            .get(index)
            .and_then(|describe| describe(world, entity))
    }
}

/// What a component is called, or `?` for one this port does not name.
#[must_use]
pub fn component_name(world: &World, id: bevy_ecs::component::ComponentId) -> String {
    Names::of(world).name(id).to_string()
}

/// How many things carry each kind of component, by component name.
///
/// The name is the ECS's own, so a component that exists but is never spawned shows as absent rather
/// than as a quiet zero.
#[must_use]
pub fn component_counts(world: &World) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for entity in world.iter_entities() {
        for id in entity.archetype().components() {
            *counts.entry(component_name(world, *id)).or_insert(0) += 1;
        }
    }
    counts
}

/// What stands on one square, as entity ids and the components each carries.
#[must_use]
pub fn what_is_at(world: &World, square: (i32, i32, i32)) -> Vec<(Entity, Vec<String>)> {
    what_is_at_with(world, square, &Names::of(world))
}

/// [`what_is_at`], with the named components already resolved.
fn what_is_at_with(
    world: &World,
    square: (i32, i32, i32),
    names: &Names,
) -> Vec<(Entity, Vec<String>)> {
    let mut found = Vec::new();
    let Some(index) = crate::singletons::index(world) else {
        return found;
    };
    for entity in index.at_level(square.0, square.1, square.2) {
        let components = world
            .inspect_entity(*entity)
            .map(|inspection| {
                inspection
                    .map(|(id, _info)| match names.describe(world, *entity, id) {
                        Some(value) => format!("{} = {value}", names.name(id)),
                        None => names.name(id).to_string(),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        found.push((*entity, components));
    }
    found
}

/// A square, written out for a person to read: the things standing there and what each of them is.
#[must_use]
pub fn square_report(world: &World, square: (i32, i32, i32)) -> String {
    let here = what_is_at(world, square);
    let mut out = format!(
        "square ({}, {}, {}) holds {} thing(s)\n",
        square.0,
        square.1,
        square.2,
        here.len()
    );
    for (entity, components) in here {
        let _ = writeln!(out, "  {entity:?}: {}", components.join(", "));
    }
    out
}

/// Everything the store holds, written out by kind, largest first.
#[must_use]
pub fn store_report(world: &World) -> String {
    let mut counts: Vec<(String, usize)> = component_counts(world).into_iter().collect();
    counts.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    let mut out = format!("{} entities\n", world.entities().len());
    for (name, count) in counts {
        let _ = writeln!(out, "  {count:>7}  {name}");
    }
    out
}

/// A short number that changes when anything about a square changes, so two turns can be compared.
///
/// FNV-1a over the square's entity ids and the component names each carries: cheap, stable within a
/// run, and enough for "did this turn touch that square".
#[must_use]
pub fn square_fingerprint(world: &World, square: (i32, i32, i32)) -> u64 {
    square_fingerprint_with(world, square, &Names::of(world))
}

/// [`square_fingerprint`], with the named components already resolved.
///
/// **The same bytes as the report, folded as they are made**: a report writes `name = value` per component, and the digest below feeds those same bytes into the hash
/// without building a string for each. The walk over a drawn neighbourhood asks that of every thing on every square, so an allocation per component was four seconds
/// of a digest that should cost a tenth of one.
fn square_fingerprint_with(world: &World, square: (i32, i32, i32), names: &Names) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut fold = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    let Some(index) = crate::singletons::index(world) else {
        return hash;
    };
    for entity in index.at_level(square.0, square.1, square.2) {
        fold(&entity.to_bits().to_le_bytes());
        let Ok(inspection) = world.inspect_entity(*entity) else {
            continue;
        };
        for (id, _info) in inspection {
            fold(names.name(id).as_bytes());
            if let Some(value) = names.describe(world, *entity, id) {
                fold(b" = ");
                fold(value.as_bytes());
            }
        }
    }
    hash
}

// A fingerprint describes every component of every thing, so walking the world twice a turn cost 160 ms where the turn itself costs 90 us. The count is what a test can
// see: a turn nobody asked to watch must not pay it.
std::thread_local! {
    static FINGERPRINTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many whole-world fingerprint walks **this thread** has done.
///
/// Per thread and not per process, because the counter exists for a test, and a test that shared its count with the tests running beside it could only ever be an
/// approximation of what it did.
#[must_use]
pub fn fingerprint_count() -> usize {
    FINGERPRINTS.with(std::cell::Cell::get)
}

/// Every square that holds something, in a stable order, with its fingerprint.
#[must_use]
pub fn world_fingerprints(world: &World) -> BTreeMap<(i32, i32, i32), u64> {
    FINGERPRINTS.with(|count| count.set(count.get() + 1));
    let mut squares = BTreeMap::new();
    let mut query = world.try_query::<&Position>();
    let Some(query) = query.as_mut() else {
        return squares;
    };
    let mut seen: std::collections::BTreeSet<(i32, i32, i32)> = std::collections::BTreeSet::new();
    for position in query.iter(world) {
        seen.insert((position.x, position.y, position.z));
    }
    let names = Names::of(world);
    for square in seen {
        squares.insert(square, square_fingerprint_with(world, square, &names));
    }
    squares
}

/// The squares whose fingerprint differs between two worlds, which is what a turn report lists.
#[must_use]
pub fn squares_that_differ(
    before: &BTreeMap<(i32, i32, i32), u64>,
    after: &BTreeMap<(i32, i32, i32), u64>,
) -> Vec<(i32, i32, i32)> {
    let mut changed = Vec::new();
    for (square, hash) in after {
        if before.get(square) != Some(hash) {
            changed.push(*square);
        }
    }
    for square in before.keys() {
        if !after.contains_key(square) {
            changed.push(*square);
        }
    }
    changed.sort_unstable();
    changed.dedup();
    changed
}

/// **One number for the whole world's state**, which is what a per-turn digest compares.
///
/// Built from [`world_fingerprints`] in its own stable order (squares sorted, each hash folded in with a multiply and a rotate), so two worlds that hold the same things in the same
/// places answer the same number and a world that differs anywhere answers a different one. This is the M2 gate's `exit` building block: `docs/05-roadmap.md` asks for per-turn state hash
/// equality on environment sessions, and equality needs one number per turn rather than a diff to read.
#[must_use]
pub fn world_digest(world: &World) -> u64 {
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    for (square, hash) in world_fingerprints(world) {
        let mut fold = |value: u64| {
            digest ^= value;
            digest = digest.wrapping_mul(0x0100_0000_01b3);
        };
        fold(u64::from(square.0.cast_unsigned()));
        fold(u64::from(square.1.cast_unsigned()));
        fold(u64::from(square.2.cast_unsigned()));
        fold(hash);
    }
    digest
}
