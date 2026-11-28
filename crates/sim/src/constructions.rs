//! **Building things**: the data's constructions, numbered, and the half-built thing standing on a square.
//!
//! Reference: `construction` (`src/construction.h`) and `partial_con` (`src/map.h`). A construction's identity is its position in the factory, and the two things that name one -
//! a blueprint zone's option (`blueprint_options::get_index`) and a square's half-built record (`partial_con::id`) - are both that number.

use bevy_ecs::prelude::*;

use crate::ItemTypeId;

/// One construction the store can look up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Building {
    /// The data's id, which is how a caller names it once.
    pub id: String,
    /// The group its menu entry belongs to, which is what a variant is searched within (`_find_alt_construction`).
    pub group: String,
    /// How long it takes, in moves.
    pub time: i64,
    /// The **terrain ids** it may be built on; empty means any ground at all. Ids and not codes, because the data's names are what a blueprint names and a square's terrain is
    /// asked by id (`terrain_id_at`), so a world that installs its terrains after its constructions still answers.
    pub pre_terrain: Vec<String>,
    /// The terrain id it leaves behind, when it changes the tile.
    pub post_terrain: Option<String>,
    /// The skills it requires, and at what level.
    pub required_skills: Vec<(String, i32)>,
    /// What it consumes, as groups of alternatives - one of each group, in the quantity given.
    pub components: Vec<crate::item_registry::Alternatives<(ItemTypeId, i32)>>,
    /// What it needs and does not consume, in the same shape.
    pub tools: Vec<crate::item_registry::Alternatives<(ItemTypeId, i32)>>,
    /// The tool qualities it needs, as groups of `(quality, level, count)`.
    pub qualities: Vec<crate::item_registry::Alternatives<(String, i32, i32)>>,
    /// **The named checks the tile must pass** (`pre_special`), all of them; a name the port has no rule for is answered "no", because a check nobody can run is not a check that
    /// passed.
    pub pre_specials: Vec<String>,
    /// The named effects that happen when it is finished (`post_special`).
    pub post_specials: Vec<String>,
}

/// The constructions, in the order the data defines them: an index is a construction's identity.
#[derive(Debug, Clone, Default, Component)]
pub struct Constructions(pub Vec<Building>);

/// Marks the entity holding the construction table.
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheConstructions;

/// Installs the constructions, replacing whatever was there.
pub fn set_constructions(world: &mut World, buildings: &[Building]) {
    let holder = crate::singletons::singleton::<Constructions, TheConstructions>(world);
    world
        .entity_mut(holder)
        .insert(Constructions(buildings.to_vec()));
}

/// The number the store gives a construction, by the data's name.
#[must_use]
pub fn id_of(world: &World, name: &str) -> Option<usize> {
    let holder = crate::singletons::holder::<TheConstructions>(world)?;
    let table = world.get::<Constructions>(holder)?;
    table.0.iter().position(|building| building.id == name)
}

/// Every construction, in the order the data defines them - which is the reference's `constructions::get_all`, the list a variant or pre-requisite search walks.
#[must_use]
pub fn all(world: &World) -> &[Building] {
    let Some(holder) = crate::singletons::holder::<TheConstructions>(world) else {
        return &[];
    };
    world
        .get::<Constructions>(holder)
        .map_or(&[], |table| table.0.as_slice())
}

/// **The named checks a blueprint can ask of a tile**, and whether the tile passes.
///
/// Reference: the `construct::` functions the data names in `pre_special` (`construction.cpp:1160-1650`), held there as C function pointers (`construction.h:82-88`). The port keeps the
/// **name** and answers it here: a rule is a question about the square, not a thing a construction carries.
///
/// Only the names whose rule the store can answer are here. The rest - `check_support`, `check_unblocked`, `check_up_OK` and the stair and wiring checks - are **declared unported** and
/// answer `false`, which is the honest answer for "a check nobody can run": walking a worker to a site that may not be buildable is worse than skipping it.
#[must_use]
pub fn check_passes(world: &mut World, square: (i32, i32, i32), name: &str) -> bool {
    match name {
        // `check_empty` (`construction.cpp:1471-1479`): flat ground, no furniture, nobody standing there, no trap, nothing on the floor, no vehicle.
        "check_empty" => {
            crate::square::terrain_at(world, square)
                .is_some_and(|code| crate::terrain_types::has_flag(world, code, "FLAT"))
                && crate::square::furniture_at(world, square).is_none()
                && !somebody_stands_there(world, square)
                && crate::square::trap_at(world, square).is_none()
                && nothing_on(world, square)
        }
        // `check_empty_lite` (`:1464-1469`): the same without the flat-ground question.
        "check_empty_lite" => {
            crate::square::furniture_at(world, square).is_none()
                && !somebody_stands_there(world, square)
                && crate::square::trap_at(world, square).is_none()
                && nothing_on(world, square)
        }
        // `check_no_trap` (`:1602-1605`): a trap is what stops it, and nothing else.
        "check_no_trap" => crate::square::trap_at(world, square).is_none(),
        _ => false,
    }
}

/// Whether any creature is standing on a square, which is the reference's `g->is_empty` half of the empty-tile checks.
fn somebody_stands_there(world: &mut World, square: (i32, i32, i32)) -> bool {
    let mut query = world.query::<(&crate::Position, &crate::creature::Creature)>();
    query
        .iter(world)
        .any(|(at, _)| (at.x, at.y, at.z) == square)
}

/// Whether anything lies on the ground of a square (`map::i_at( p ).empty()`).
fn nothing_on(world: &mut World, square: (i32, i32, i32)) -> bool {
    let mut query = world.query::<(&crate::Position, &crate::GroundItem)>();
    !query
        .iter(world)
        .any(|(at, _)| (at.x, at.y, at.z) == square)
}

/// A construction's record, by its number.
#[must_use]
pub fn of(world: &World, construction: usize) -> Option<&Building> {
    let holder = crate::singletons::holder::<TheConstructions>(world)?;
    world.get::<Constructions>(holder)?.0.get(construction)
}

/// A square's half-built thing: which construction, and how much work is already in it.
///
/// Reference: `partial_con` (`src/map.h`), whose `counter` is the moves spent and whose `components` are the items already consumed. The port keeps the count and not the
/// components yet - nothing reads them until the construction's own `do_turn` lands.
#[derive(Debug, Clone, PartialEq, Eq, Component)]
pub struct PartialConstruction {
    /// The construction being built.
    pub construction: usize,
    /// The moves already spent on it.
    pub counter: i32,
    /// **What the build has already spent**, which the reference keeps inside the record (`partial_con::components`, `construction.h`) and hands to the post-specials when the work
    /// finishes: `done_appliance` builds its appliance from the item it was made of (`construction.cpp:1784-1795`).
    pub components: Vec<(crate::ItemTypeId, i32)>,
}

/// **Starts a construction**: spends the components, keeps the tools, and leaves a half-built record.
///
/// Reference: `place_construction` (`construction.cpp:1300-1330`): one item of each component group is consumed (`consume_items`), the tools are used (`consume_tools`, which spends
/// charges only for a tool with a positive count), and the tile gets a `partial_con` carrying the construction's id. Returns whether the work could start at all, which is false when
/// the materials are not in hand.
pub fn begin(world: &mut World, square: (i32, i32, i32), npc: Entity, construction: usize) -> bool {
    let Some(building) = of(world, construction).cloned() else {
        return false;
    };
    // **Every component group must be payable**, and the choice of which alternative to spend is made only after that, so a half-paid start cannot happen.
    let mut payments: Vec<(ItemTypeId, i32)> = Vec::new();
    for group in &building.components {
        let Some((kind, count)) = group
            .0
            .iter()
            .find(|(kind, count)| held_pieces(world, npc, *kind) >= *count)
        else {
            return false;
        };
        payments.push((*kind, *count));
    }
    let mut charges: Vec<(ItemTypeId, i32)> = Vec::new();
    for group in &building.tools {
        let Some((kind, count)) = group
            .0
            .iter()
            .find(|(kind, count)| tool_available(world, npc, *kind, *count))
        else {
            return false;
        };
        if *count > 0 {
            charges.push((*kind, *count));
        }
    }
    for (kind, count) in payments.clone() {
        spend_pieces(world, npc, kind, count);
    }
    for (kind, count) in charges {
        spend_charges(world, npc, kind, count);
    }
    start(world, square, construction, 0);
    // **The record keeps what was spent**, because a finished appliance is made of it.
    if let Some(ground) = ground_of(world, square)
        && let Some(mut partial) = world.get_mut::<PartialConstruction>(ground)
    {
        partial.components = payments;
    }
    true
}

/// **Puts the construction's time into a square's half-built thing**, completing it when the time is spent.
///
/// Reference: `ACT_BUILD`'s own turn adds the moves it worked to `partial_con::counter` and calls `complete_construction` when the construction's own `time` is reached
/// (`construction.cpp:1334-1380`), which writes the `post_terrain` and erases the record. Returns whether the construction was completed by this work.
pub fn work(world: &mut World, square: (i32, i32, i32), moves: i32) -> bool {
    let Some(partial) = partial_at(world, square) else {
        return false;
    };
    let Some(building) = of(world, partial.construction).cloned() else {
        return false;
    };
    let counter = partial.counter.saturating_add(moves);
    if i64::from(counter) < building.time {
        set_counter(world, square, counter);
        return false;
    }
    // **The work is done**: the tile becomes what the construction makes, its named effects run, and the record goes.
    if let Some(post) = building.post_terrain.clone()
        && let Some(code) = crate::terrain_types::code_of(world, &post)
    {
        crate::square::set_terrain(world, square, code);
    }
    run_post_specials(world, square, &building);
    clear(world, square);
    true
}

/// Records that a square is being built on, creating its ground if it has none.
pub fn start(world: &mut World, square: (i32, i32, i32), construction: usize, counter: i32) {
    // **The half-built thing lives on the square's own entity**, the one the terrain is on: the reference keeps `partial_con` on the tile, so a square has one place to look
    // for what stands on it, whether that is ground, furniture or a wall going up.
    if crate::square::terrain_at(world, square).is_none() {
        crate::square::set_terrain(world, square, 0);
    }
    // The ground is the square's own entity: the one carrying `Terrain`, which is where the store keeps what a tile is made of.
    let ground = {
        let mut query = world.query::<(Entity, &crate::Position, &crate::square::Terrain)>();
        query
            .iter(world)
            .find(|(_, at, _)| (at.x, at.y, at.z) == square)
            .map(|(entity, _, _)| entity)
    };
    let Some(ground) = ground else {
        return;
    };
    world.entity_mut(ground).insert(PartialConstruction {
        construction,
        counter,
        components: Vec::new(),
    });
}

/// The half-built thing on a square, if there is one.
#[must_use]
pub fn partial_at(world: &World, square: (i32, i32, i32)) -> Option<PartialConstruction> {
    let mut query = world.try_query::<(&crate::Position, &PartialConstruction)>()?;
    query
        .iter(world)
        .find(|(at, _)| (at.x, at.y, at.z) == square)
        .map(|(_, partial)| partial.clone())
}

/// **Runs the named effects a construction's completion asks for**, from the record's own components.
///
/// Reference: `complete_construction`'s `post_special` calls (`construction.cpp:1334-1420`), which run through `post_special_gate`s - a name the data states and the reference resolves to
/// a C function. Only `done_appliance` is ported: it takes the record's single component, maps the base item to the **appliance part** made of it (`vpart_appliance_from_item`,
/// `veh_appliance.cpp:72-81`), and places that one-part hull (`place_appliance`, `:83-120`). Every other name is **declared unported** and does nothing, which leaves the tile as the
/// construction made it rather than guessing at a vehicle, a roof or a stair the port has no rules for.
fn run_post_specials(world: &mut World, square: (i32, i32, i32), building: &Building) {
    // **`done_deconstruct` turns the ground into what it comes apart into** (`:1798-1856`): the terrain's own `deconstruct` gives the tile it becomes and the items it drops. Only the
    // terrain half is ported - the furniture half needs a furniture record of its own - and the practice it grants is left for the practice system to ask about.
    // **The grave's furniture** (`:1953-1958`): digging the grave itself leaves a closed coffin, and the reference sends an event about it, which the port has no bus for.
    if building
        .post_specials
        .iter()
        .any(|name| name == "done_dig_grave_nospawn")
        && let Some(coffin) = crate::furniture_types::code_of(world, "f_coffin_c")
    {
        crate::square::set_furniture(world, square, coffin);
    }
    // **What boarding a window leaves over** (`:2008-2018`): four nails, two sheets, a stick and a string, spawned where the worker is standing - which is the square it is working
    // on, because that is where a worker stands while it works.
    if building
        .post_specials
        .iter()
        .any(|name| name == "done_window_curtains")
    {
        for (item, count) in [("nail", 4), ("sheet", 2), ("stick", 1), ("string_36", 1)] {
            if let Some(kind) = crate::item_registry::id_of(world, item) {
                crate::drop_item(world, (square.0, square.1), kind, count);
            }
        }
    }
    // **Furniture comes first**, as it does in the reference: `done_deconstruct` takes the furniture when one stands there and only looks at the ground when none does
    // (`construction.cpp:1816-1818`), because a cupboard is what is being taken apart, not the floor under it.
    if building
        .post_specials
        .iter()
        .any(|name| name == "done_deconstruct")
        && let Some(deconstruct) = crate::square::furniture_at(world, square)
            .and_then(|code| crate::furniture_types::deconstruct_of(world, code))
    {
        for (item, count) in &deconstruct.drop {
            if let Some(kind) = crate::item_registry::id_of(world, item) {
                crate::drop_item(world, (square.0, square.1), kind, *count);
            }
        }
        // **An empty `furn_set` means nothing is left standing**, which is the reference's `furn_str_id::NULL_ID()` branch (`:1819-1823`); the port's own "no furniture" is code zero.
        let standing = deconstruct
            .set
            .clone()
            .and_then(|set| crate::furniture_types::code_of(world, &set))
            .unwrap_or(0);
        crate::square::set_furniture(world, square, standing);
        return;
    }
    if building
        .post_specials
        .iter()
        .any(|name| name == "done_deconstruct")
        && let Some(deconstruct) = crate::square::terrain_at(world, square)
            .and_then(|code| crate::terrain_types::deconstruct_of(world, code))
    {
        for (item, count) in &deconstruct.drop {
            if let Some(kind) = crate::item_registry::id_of(world, item) {
                crate::drop_item(world, (square.0, square.1), kind, *count);
            }
        }
        if let Some(set) = deconstruct.set.clone()
            && let Some(code) = crate::terrain_types::code_of(world, &set)
        {
            crate::square::set_terrain(world, square, code);
        }
    }
    // **The marks are traps**: `done_mark_firewood` and `done_mark_practice_target` (`:2038-2046`) are each one `trap_set`, and a trap is a thing on a square in this store.
    for (name, trap) in [
        ("done_mark_firewood", "firewood_source"),
        ("done_mark_practice_target", "practice_target"),
    ] {
        if building.post_specials.iter().any(|wanted| wanted == name) {
            crate::square::set_trap(world, square, trap);
        }
    }
    if !building
        .post_specials
        .iter()
        .any(|name| name == "done_appliance")
    {
        return;
    }
    let Some(ground) = ground_of(world, square) else {
        return;
    };
    let Some(partial) = world.get::<PartialConstruction>(ground) else {
        return;
    };
    if partial.components.len() != 1 {
        return;
    }
    let Some((base, _)) = partial.components.first() else {
        return;
    };
    let base = *base;
    let Some(part) = crate::vehicles::appliance_for(world, base) else {
        return;
    };
    crate::vehicles::place_appliance(world, square, &part);
}

/// How many pieces of a kind a creature carries, counting a stack's charges as pieces when the kind counts by charges.
fn held_pieces(world: &mut World, npc: Entity, kind: ItemTypeId) -> i32 {
    crate::creature::carried_items(world, npc)
        .into_iter()
        .filter(|(held, _)| *held == kind)
        .map(|(_, count)| count.max(1))
        .sum()
}

/// Whether a tool is in hand: a positive count spends that many charges, anything else is the tool itself.
fn tool_available(world: &mut World, npc: Entity, kind: ItemTypeId, count: i32) -> bool {
    crate::creature::carried_items(world, npc)
        .into_iter()
        .any(|(held, charges)| held == kind && (count <= 0 || charges >= count))
}

/// Spends pieces of a kind from a creature's hands, taking whole items and charge stacks in whatever order the store lists them.
fn spend_pieces(world: &mut World, npc: Entity, kind: ItemTypeId, mut count: i32) {
    let held: Vec<(Entity, i32)> = carried_entities(world, npc)
        .into_iter()
        .filter(|(_, held_kind, _)| *held_kind == kind)
        .map(|(entity, _, charges)| (entity, charges))
        .collect();
    for (entity, charges) in held {
        if count <= 0 {
            break;
        }
        let pieces = charges.max(1);
        if pieces <= count {
            world.despawn(entity);
            count -= pieces;
        } else {
            if let Some(mut item) = world.get_mut::<crate::GroundItem>(entity) {
                item.charges = pieces - count;
            }
            count = 0;
        }
    }
}

/// Spends charges of a kind from a creature's hands, which is what a tool with a positive count costs.
fn spend_charges(world: &mut World, npc: Entity, kind: ItemTypeId, count: i32) {
    let held: Vec<(Entity, i32)> = carried_entities(world, npc)
        .into_iter()
        .filter(|(_, held_kind, _)| *held_kind == kind)
        .map(|(entity, _, charges)| (entity, charges))
        .collect();
    let mut left = count;
    for (entity, charges) in held {
        if left <= 0 {
            break;
        }
        if charges <= left {
            world.despawn(entity);
            left -= charges;
        } else if let Some(mut item) = world.get_mut::<crate::GroundItem>(entity) {
            item.charges = charges - left;
            left = 0;
        }
    }
}

/// What a creature carries: each item entity with its kind and charge count.
fn carried_entities(world: &mut World, npc: Entity) -> Vec<(Entity, ItemTypeId, i32)> {
    let mut query = world.query::<(Entity, &crate::GroundItem, &crate::creature::Carried)>();
    query
        .iter(world)
        .filter(|(_, _, holder)| holder.0 == npc)
        .map(|(entity, item, _)| (entity, item.kind, item.charges))
        .collect()
}

/// Moves a square's half-built record to a new count.
fn set_counter(world: &mut World, square: (i32, i32, i32), counter: i32) {
    let entity = ground_of(world, square);
    if let Some(entity) = entity
        && let Some(mut partial) = world.get_mut::<PartialConstruction>(entity)
    {
        partial.counter = counter;
    }
}

/// Takes the half-built record off a square.
fn clear(world: &mut World, square: (i32, i32, i32)) {
    if let Some(entity) = ground_of(world, square) {
        world.entity_mut(entity).remove::<PartialConstruction>();
    }
}

/// The square's own entity: the one carrying `Terrain`.
fn ground_of(world: &mut World, square: (i32, i32, i32)) -> Option<Entity> {
    let mut query = world.query::<(Entity, &crate::Position, &crate::square::Terrain)>();
    query
        .iter(world)
        .find(|(_, at, _)| (at.x, at.y, at.z) == square)
        .map(|(entity, _, _)| entity)
}
