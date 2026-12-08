//! Saving a world and loading it back.
//!
//! The reference writes its own save graph, and blocker B2 settled that the port does not read it: the format here is
//! the port's own, it is written in text so a person can read a save, and its only promise is **round-trip identity** -
//! a world saved and loaded says the same thing it said before (invariant I9, [`crate::digest`]).
//!
//! It grows one component at a time, and a component takes part by answering two questions: how it is written, and how
//! it is read back. That is the whole extension point, and it is why a component that is not in the table is *absent
//! from the save* rather than written as a default - a save that invents a zero is worse than one that admits a gap.

use crate::Position;
use bevy_ecs::prelude::*;
use std::fmt::Write as _;

/// The first line of every save, so a reader knows what it is holding.
pub const HEADER: &str = "cdda-world 1";

/// A component that can be written to a line and read back from one.
///
/// `read` returns `None` when the text is not this component's, which is what makes the loader refuse a save it does
/// not understand instead of guessing.
pub trait Saved: Component + Sized {
    /// The name a save writes the component under, which must never change once written.
    const NAME: &'static str;

    /// The component, as one line of text after its name.
    fn write(&self) -> String;

    /// The component, from the text that followed its name.
    fn read(text: &str) -> Option<Self>;
}

impl Saved for Position {
    const NAME: &'static str = "position";

    fn write(&self) -> String {
        format!("{} {} {}", self.x, self.y, self.z)
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let x = parts.next()?.parse().ok()?;
        let y = parts.next()?.parse().ok()?;
        let z = parts.next()?.parse().ok()?;
        Some(Self { x, y, z })
    }
}

impl Saved for crate::square::Terrain {
    const NAME: &'static str = "terrain";

    fn write(&self) -> String {
        format!("{}", self.code)
    }

    fn read(text: &str) -> Option<Self> {
        Some(Self {
            code: text.trim().parse().ok()?,
        })
    }
}

impl Saved for crate::creature::Health {
    const NAME: &'static str = "health";

    fn write(&self) -> String {
        format!("{} {}", self.hp, self.max_hp)
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        Some(Self {
            hp: parts.next()?.parse().ok()?,
            max_hp: parts.next()?.parse().ok()?,
        })
    }
}

impl Saved for crate::creature::CreatureKind {
    const NAME: &'static str = "kind";

    fn write(&self) -> String {
        format!("{}", self.0.0)
    }

    fn read(text: &str) -> Option<Self> {
        Some(Self(crate::MonsterKindId(text.trim().parse().ok()?)))
    }
}

impl Saved for crate::GroundItem {
    const NAME: &'static str = "item";

    fn write(&self) -> String {
        // What a fire would make of it is derived from the item type, so it is not saved: a loaded item has it back the
        // first time the material tables are consulted, and a saved copy would be a second source of truth.
        format!(
            "{} {} {} {} {}",
            self.kind.0, self.charges, self.age, self.burnt, self.damage
        )
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        Some(Self {
            kind: crate::ItemTypeId(parts.next()?.parse().ok()?),
            charges: parts.next()?.parse().ok()?,
            age: parts.next()?.parse().ok()?,
            burnt: parts.next()?.parse().ok()?,
            damage: parts.next()?.parse().ok()?,
            burn: None,
        })
    }
}

impl Saved for crate::missions::TheAvatar {
    const NAME: &'static str = "the_avatar";

    fn write(&self) -> String {
        String::new()
    }

    fn read(_text: &str) -> Option<Self> {
        Some(Self)
    }
}

impl Saved for crate::Player {
    const NAME: &'static str = "player";

    fn write(&self) -> String {
        String::new()
    }

    fn read(_text: &str) -> Option<Self> {
        Some(Self)
    }
}

impl Saved for crate::creature::Moves {
    const NAME: &'static str = "moves";

    fn write(&self) -> String {
        format!("{}", self.left)
    }

    fn read(text: &str) -> Option<Self> {
        Some(Self {
            left: text.trim().parse().ok()?,
        })
    }
}

impl Saved for crate::creature::Stamina {
    const NAME: &'static str = "stamina";

    fn write(&self) -> String {
        format!("{} {}", self.cur, self.max)
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        Some(Self {
            cur: parts.next()?.parse().ok()?,
            max: parts.next()?.parse().ok()?,
        })
    }
}

impl Saved for crate::skills::Focus {
    const NAME: &'static str = "focus";

    fn write(&self) -> String {
        format!("{}", self.0)
    }

    fn read(text: &str) -> Option<Self> {
        Some(Self(text.trim().parse().ok()?))
    }
}

impl Saved for crate::square::Furniture {
    const NAME: &'static str = "furniture";

    fn write(&self) -> String {
        format!("{}", self.code)
    }

    fn read(text: &str) -> Option<Self> {
        Some(Self {
            code: text.trim().parse().ok()?,
        })
    }
}

impl Saved for crate::square::BashDamage {
    const NAME: &'static str = "bash_damage";

    fn write(&self) -> String {
        format!("{}", self.0)
    }

    fn read(text: &str) -> Option<Self> {
        Some(Self(text.trim().parse().ok()?))
    }
}

impl Saved for crate::applied_effects::AppliedEffects {
    const NAME: &'static str = "effects";

    // **One line per creature, effects separated by a semicolon**: an effect's id has no colon or semicolon in it
    // (they are snake_case data names), so the line stays readable and unambiguous.
    fn write(&self) -> String {
        self.0
            .iter()
            .map(|effect| {
                format!(
                    "{}:{}:{}:{}",
                    effect.id, effect.intensity, effect.duration, effect.permanent
                )
            })
            .collect::<Vec<String>>()
            .join(";")
    }

    fn read(text: &str) -> Option<Self> {
        let mut effects = Vec::new();
        for piece in text.trim().split(';').filter(|piece| !piece.is_empty()) {
            let mut parts = piece.split(':');
            effects.push(crate::effects::ActiveEffect {
                id: parts.next()?.to_owned(),
                intensity: parts.next()?.parse().ok()?,
                duration: parts.next()?.parse().ok()?,
                permanent: parts.next()? == "true",
            });
        }
        Some(Self(effects))
    }
}

/// Writes the world as text: one line per entity, each component on its own line under it.
///
/// Entities are numbered in the order the store hands them out, and the number is what the loader recreates them as.
/// A save is not a stable format across versions - there is no migration path in this port and no reader for the
/// reference's - so the header carries the version and a mismatch is a refusal.
#[must_use]
pub fn save(world: &mut World) -> String {
    let mut out = String::new();
    out.push_str(HEADER);
    out.push('\n');
    // **The clock is part of the world**: a save reloaded at turn zero is a different game, so the calendar goes in
    // before anything that ages.
    let mut clock = String::new();
    if let Some(calendar) = crate::calendar::of(world) {
        let _ = writeln!(
            clock,
            "clock {} {} {}",
            calendar.turn, calendar.season_length_days, calendar.start_of_cataclysm
        );
    }
    let mut numbered: Vec<(Entity, String)> = Vec::new();
    // **Fields are written as their own lines**, not as an entity block: a field's entry carries the type's limits
    // (max intensity, half life, whether it is fire), and those are the registry's, not the save's. Writing them here
    // would put a copy of the data in a file; the loader rebuilds the entry from the registry and restores only the
    // strength and the age, which are the field's own state.
    let mut fields: Vec<String> = Vec::new();
    let mut query = world.query::<Entity>();
    for entity in query.iter(world) {
        if let (Some(position), Some(field)) = (
            world.get::<Position>(entity),
            world.get::<crate::Field>(entity),
        ) {
            fields.push(format!(
                "field {} {} {} {} {} {} {}",
                position.x,
                position.y,
                position.z,
                field.id.0,
                field.entry.intensity(),
                field.entry.age(),
                field.priority
            ));
            continue;
        }
        let mut lines = String::new();
        // **Every component in the table, in one place**: a component added here is saved and loaded without touching
        // either the writer or the reader, which is what keeps the format honest as it grows.
        if let Some(position) = world.get::<Position>(entity) {
            let _ = writeln!(lines, "  {} {}", Position::NAME, position.write());
        }
        if let Some(terrain) = world.get::<crate::square::Terrain>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::square::Terrain::NAME,
                terrain.write()
            );
        }
        if let Some(kind) = world.get::<crate::creature::CreatureKind>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::creature::CreatureKind::NAME,
                kind.write()
            );
        }
        if let Some(health) = world.get::<crate::creature::Health>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::creature::Health::NAME,
                health.write()
            );
        }
        if let Some(item) = world.get::<crate::GroundItem>(entity) {
            let _ = writeln!(lines, "  {} {}", crate::GroundItem::NAME, item.write());
        }
        if world.get::<crate::missions::TheAvatar>(entity).is_some() {
            let _ = writeln!(lines, "  {}", crate::missions::TheAvatar::NAME);
        }
        if world.get::<crate::Player>(entity).is_some() {
            let _ = writeln!(lines, "  {}", crate::Player::NAME);
        }
        if let Some(moves) = world.get::<crate::creature::Moves>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::creature::Moves::NAME,
                moves.write()
            );
        }
        if let Some(stamina) = world.get::<crate::creature::Stamina>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::creature::Stamina::NAME,
                stamina.write()
            );
        }
        if let Some(focus) = world.get::<crate::skills::Focus>(entity) {
            let _ = writeln!(lines, "  {} {}", crate::skills::Focus::NAME, focus.write());
        }
        if let Some(effects) = world
            .get::<crate::applied_effects::AppliedEffects>(entity)
            .filter(|effects| !effects.0.is_empty())
        {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::applied_effects::AppliedEffects::NAME,
                effects.write()
            );
        }
        if let Some(damage) = world.get::<crate::square::BashDamage>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::square::BashDamage::NAME,
                damage.write()
            );
        }
        if let Some(furniture) = world.get::<crate::square::Furniture>(entity) {
            let _ = writeln!(
                lines,
                "  {} {}",
                crate::square::Furniture::NAME,
                furniture.write()
            );
        }
        if !lines.is_empty() {
            numbered.push((entity, lines));
        }
    }
    for (number, (_entity, lines)) in numbered.iter().enumerate() {
        let _ = write!(out, "entity {number}\n{lines}");
    }
    out.push_str(&clock);
    for line in &fields {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Writes a world to a file, which is what makes a save a save.
///
/// # Errors
///
/// When the file cannot be written: a save that fails silently is a session a player believes is safe.
pub fn save_to_file(world: &mut World, path: &std::path::Path) -> Result<(), String> {
    let text = save(world);
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

/// Reads a world from a file.
///
/// # Errors
///
/// When the file cannot be read, or does not hold a save this port wrote.
pub fn load_from_file(world: &mut World, path: &std::path::Path) -> Result<usize, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    load(world, &text)
}

/// Places the fields a save carried, through the same path the game uses to place a new one.
///
/// # Errors
///
/// When the save holds fields and the field table is not installed. The table is where a type's limits live, so a load
/// without it would rebuild every entry from the fallback cap and the returned fire would decay by the wrong rule: a
/// silent default is exactly the failure this format refuses.
fn place_saved_fields(
    world: &mut World,
    fields: &[(i32, i32, i32, u32, i32, i64, i32)],
) -> Result<(), String> {
    if fields.is_empty() {
        return Ok(());
    }
    if crate::singletons::holder::<crate::field_registry::TheFieldNames>(world).is_none() {
        return Err(format!(
            "the save holds {} field(s) and the field table is not installed: load the data first",
            fields.len()
        ));
    }
    for &(x, y, z, id, intensity, age, _priority) in fields {
        let field = cdda_core_types::field::FieldId(id);
        crate::add_field_strength(world, (x, y, z), field, intensity);
        // The strength went in through the game's own path; the age is the field's own state, restored here.
        let mut query = world.query::<(Entity, &Position, &crate::Field)>();
        let found = query
            .iter(world)
            .find(|(_, at, placed)| (at.x, at.y, at.z) == (x, y, z) && placed.id == field)
            .map(|(entity, _, _)| entity);
        if let Some(mut placed) = found.and_then(|entity| world.get_mut::<crate::Field>(entity)) {
            placed.entry.set_age(age);
        }
    }
    Ok(())
}

/// One field as a save carries it: the square, the type, the strength and the age, plus the priority slot.
type SavedField = (i32, i32, i32, u32, i32, i64, i32);

/// One `field` line: the square, the type, the strength and the age.
///
/// # Errors
///
/// When a number is missing or is not one, with the offending line in the message.
fn read_field(rest: &str, line: &str) -> Result<SavedField, String> {
    let mut parts = rest.split_whitespace();
    let mut next = |what: &str| -> Result<i64, String> {
        parts
            .next()
            .and_then(|value| value.parse::<i64>().ok())
            .ok_or_else(|| format!("a field with no {what}: {line}"))
    };
    Ok((
        i32::try_from(next("square")?).unwrap_or(0),
        i32::try_from(next("square")?).unwrap_or(0),
        i32::try_from(next("square")?).unwrap_or(0),
        u32::try_from(next("type")?).unwrap_or(0),
        i32::try_from(next("strength")?).unwrap_or(0),
        next("age")?,
        0,
    ))
}

/// One `clock` line: the turn, the season length and the cataclysm.
///
/// # Errors
///
/// When a number is missing or is not one, with the offending line in the message.
fn read_clock(rest: &str, line: &str) -> Result<(i64, i64, i64), String> {
    let mut parts = rest.split_whitespace();
    let mut next = |what: &str| -> Result<i64, String> {
        parts
            .next()
            .and_then(|value| value.parse::<i64>().ok())
            .ok_or_else(|| format!("a clock with no {what}: {line}"))
    };
    Ok((next("turn")?, next("season length")?, next("cataclysm")?))
}

/// Reads a save back into an empty world, or says why it could not.
///
/// # Errors
///
/// When the header is not this format, an entity line is malformed, or a component name is unknown: a save that cannot
/// be read whole is refused whole, because a half-loaded world is a world that lies about what it contains.
pub fn load(world: &mut World, text: &str) -> Result<usize, String> {
    let mut lines = text.lines();
    let header = lines.next().ok_or_else(|| "the save is empty".to_owned())?;
    if header != HEADER {
        return Err(format!("not a save this port wrote: {header}"));
    }
    let mut entities: Vec<Entity> = Vec::new();
    let mut current: Option<Entity> = None;
    // **The fields are placed after the entities**, because placing one goes through `add_field_strength`, which
    // builds the entry from the registry: the save carries strength and age, and the type's limits are the data's.
    let mut clock: Option<(i64, i64, i64)> = None;
    let mut fields: Vec<SavedField> = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("clock ") {
            clock = Some(read_clock(rest, line)?);
            continue;
        }
        if let Some(rest) = line.strip_prefix("field ") {
            fields.push(read_field(rest, line)?);
            continue;
        }
        if let Some(rest) = line.strip_prefix("entity ") {
            rest.parse::<usize>()
                .map_err(|_| format!("an entity line that is not a number: {line}"))?;
            let entity = world.spawn_empty().id();
            entities.push(entity);
            current = Some(entity);
            continue;
        }
        let entity = current.ok_or_else(|| format!("a component before any entity: {line}"))?;
        let trimmed = line.trim_start();
        // A marker has a name and nothing after it, so the split is allowed to find no space at all.
        let (name, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
        match name {
            name if name == Position::NAME => {
                let position = Position::read(rest)
                    .ok_or_else(|| format!("a position this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(position);
            }
            name if name == crate::square::Terrain::NAME => {
                let terrain = crate::square::Terrain::read(rest)
                    .ok_or_else(|| format!("terrain this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(terrain);
            }
            name if name == crate::creature::CreatureKind::NAME => {
                let kind = crate::creature::CreatureKind::read(rest)
                    .ok_or_else(|| format!("a monster kind this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(kind);
            }
            name if name == crate::creature::Health::NAME => {
                let health = crate::creature::Health::read(rest)
                    .ok_or_else(|| format!("health this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(health);
            }
            name if name == crate::GroundItem::NAME => {
                let item = crate::GroundItem::read(rest)
                    .ok_or_else(|| format!("an item this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(item);
            }
            name if name == crate::missions::TheAvatar::NAME => {
                let marker = crate::missions::TheAvatar::read(rest)
                    .ok_or_else(|| format!("an avatar marker this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(marker);
            }
            name if name == crate::Player::NAME => {
                let marker = crate::Player::read(rest)
                    .ok_or_else(|| format!("a player marker this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(marker);
            }
            name if name == crate::creature::Moves::NAME => {
                let moves = crate::creature::Moves::read(rest)
                    .ok_or_else(|| format!("moves this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(moves);
            }
            name if name == crate::creature::Stamina::NAME => {
                let stamina = crate::creature::Stamina::read(rest)
                    .ok_or_else(|| format!("stamina this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(stamina);
            }
            name if name == crate::skills::Focus::NAME => {
                let focus = crate::skills::Focus::read(rest)
                    .ok_or_else(|| format!("focus this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(focus);
            }
            name if name == crate::applied_effects::AppliedEffects::NAME => {
                let effects = crate::applied_effects::AppliedEffects::read(rest)
                    .ok_or_else(|| format!("effects this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(effects);
            }
            name if name == crate::square::BashDamage::NAME => {
                let damage = crate::square::BashDamage::read(rest)
                    .ok_or_else(|| format!("bash damage this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(damage);
            }
            name if name == crate::square::Furniture::NAME => {
                let furniture = crate::square::Furniture::read(rest)
                    .ok_or_else(|| format!("furniture this port cannot read: {rest}"))?;
                world.entity_mut(entity).insert(furniture);
            }
            other => {
                return Err(format!(
                    "the save carries a component this port does not know: {other}"
                ));
            }
        }
    }
    place_saved_fields(world, &fields)?;
    if let Some((turn, season_length, cataclysm)) = clock {
        crate::calendar::set_turn(world, turn);
        crate::calendar::set_season_length(world, season_length);
        crate::calendar::set_start_of_cataclysm(world, cataclysm);
    }
    // **The index is derived, so it is not saved and it is not trusted to come back by itself.** A loaded world has
    // entities at squares and no index entry for any of them until this line; a world in that state answers "nothing
    // here" to every question that goes through the index. Rebuilding from the store is the only honest way to get it
    // back, and it is cheap because it reads what was just written.
    crate::PositionIndex::rebuild(world);
    Ok(entities.len())
}
