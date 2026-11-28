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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct PartialConstruction {
    /// The construction being built.
    pub construction: usize,
    /// The moves already spent on it.
    pub counter: i32,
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
    });
}

/// The half-built thing on a square, if there is one.
#[must_use]
pub fn partial_at(world: &World, square: (i32, i32, i32)) -> Option<PartialConstruction> {
    let mut query = world.try_query::<(&crate::Position, &PartialConstruction)>()?;
    query
        .iter(world)
        .find(|(at, _)| (at.x, at.y, at.z) == square)
        .map(|(_, partial)| *partial)
}
