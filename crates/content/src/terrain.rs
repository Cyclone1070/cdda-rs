//! Terrain prototypes: what the ground is made of, and what burns.
//!
//! Reference: `ter_t` and its flags (`src/mapdata.h:634-637`). Flammability is not a stored field:
//! the reference derives it from three flags, and so does the port, because a stored copy could
//! disagree with the flags it came from.
//!
//! Gated on `--dump-terrain`: **1,769** terrains, of which **643** are flammable.

use cdda_json::Value;

/// One piece of terrain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terrain {
    /// Its id, e.g. `t_door_c`.
    pub id: String,
    /// How much movement it costs to enter; zero means impassable.
    pub move_cost: i32,
    /// Its flags, as the data writes them.
    pub flags: Vec<String>,
    /// The glyph the square is drawn with.
    ///
    /// Reference: `map_data_common_t::sym` (`src/mapdata.h`), which the draw path prints into a cell. The dump writes the four bytes of its UTF-8 encoding, so the port keeps the
    /// first character - a cell holds one grapheme, and `[46, 46, 46, 46]` is four dots for the same one.
    pub symbol: char,
    /// **What taking it apart leaves**, and `None` for terrain that cannot be deconstructed.
    ///
    /// Reference: `ter_t::deconstruct` (`src/mapdata.h:665`), an `optional<map_ter_deconstruct_info>`: the tile it becomes (`ter_set`), the items it drops, whether the roof above
    /// comes down with it, and the skill the work practises. `done_deconstruct` (`construction.cpp:1798-1856`) reads exactly these. The drop is **already expanded to items** by the
    /// dump, because a block that states its items inline gets an auto-generated group id (`item_group.cpp:1072-1087`) that no reader could resolve.
    pub deconstruct: Option<Deconstruct>,
    /// Whether light and sight pass through it.
    ///
    /// Reference: `map_data_common_t::transparent` (`src/mapdata.h:573`). It is **stored**, not derived: the factory starts a new object transparent
    /// (`mapdata.cpp:576`), `set_flag` makes it transparent for `TRANSPARENT` or `TRANSLUCENT`, and a child that names its own `flags` array calls
    /// `unset_flags`, which clears it (`mapdata.cpp:1112-1122`). Recovering it from the final flag list is therefore impossible, which is why the
    /// oracle dumps it.
    pub transparent: bool,
    /// **The liquid this tile provides**, when it provides one.
    ///
    /// Reference: `ter_t::liquid_source_item_id` and `liquid_source_count` (`src/mapdata.h:556-557`, read at `mapdata.cpp:1255-1264`). Setting a
    /// square's terrain to a tile with a source also **places an item** with charges rolled from this range (`src/map.cpp:2277-2282`), which is why a
    /// puddle is not merely a wet look: the water it holds is an item on the square.
    pub liquid_source: Option<LiquidSource>,
}

/// The liquid a tile provides, and how many charges of it a square gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidSource {
    /// The liquid's id, e.g. `water`.
    pub id: String,
    /// How few and how many charges the square is given, rolled when the terrain is set.
    pub count: (i32, i32),
}

impl Terrain {
    /// Whether fire can consume this terrain.
    ///
    /// Reference: `mapdata_common_t::is_flammable` (`src/mapdata.h:634-637`), which is any of
    /// `FLAMMABLE`, `FLAMMABLE_ASH` or `FLAMMABLE_HARD`.
    #[must_use]
    pub fn is_flammable(&self) -> bool {
        self.flags.iter().any(|flag| {
            matches!(
                flag.as_str(),
                "FLAMMABLE" | "FLAMMABLE_ASH" | "FLAMMABLE_HARD"
            )
        })
    }

    /// Whether the terrain blocks movement entirely.
    #[must_use]
    pub fn is_impassable(&self) -> bool {
        self.move_cost == 0
    }
}

/// Reads the terrain dump.
///
/// # Errors
///
/// Returns the reason the dump could not be read: a shape it does not understand, or a terrain with
/// no id.
pub fn from_dump(value: &Value) -> Result<Vec<Terrain>, String> {
    from_dump_by_kind(value, "terrain")
}

/// Reads only the furniture entries of the terrain dump.
///
/// # Errors
///
/// The same reasons as [`from_dump`].
pub fn furniture_from_dump(value: &Value) -> Result<Vec<Terrain>, String> {
    from_dump_by_kind(value, "furniture")
}

/// Reads the entries of one kind from the terrain dump.
///
/// The dump holds both terrains and furniture in one list, each tagged with a `kind`; the reference
/// keeps them in two registries, so they are split here rather than being counted together.
///
/// # Errors
///
/// Returns the reason the dump could not be read.
pub fn from_dump_by_kind(value: &Value, kind: &str) -> Result<Vec<Terrain>, String> {
    let Value::Object(root) = value else {
        return Err("the dump's root is not an object".to_string());
    };
    let Some(Value::Array(entries)) = root.get("prototypes") else {
        return Err("the dump has no prototypes array".to_string());
    };
    let mut terrains = Vec::with_capacity(entries.len());
    for entry in entries {
        let Value::Object(object) = entry else {
            return Err("a terrain is not an object".to_string());
        };
        if matches!(object.get("kind"), Some(Value::Str(entry_kind)) if entry_kind != kind) {
            continue;
        }

        let Some(Value::Str(id)) = object.get("id") else {
            return Err("a terrain has no id".to_string());
        };
        let move_cost = match object.get("move_cost") {
            Some(Value::Int(cost)) => i32::try_from(*cost).unwrap_or(0),
            _ => 0,
        };
        let mut flags = Vec::new();
        if let Some(Value::Array(list)) = object.get("flags") {
            for flag in list {
                let Value::Str(text) = flag else {
                    return Err(format!("a flag of {id} is not a string"));
                };
                flags.push(text.clone());
            }
        }
        let transparent = matches!(object.get("transparent"), Some(Value::Bool(true)));
        // The glyph is a byte array in the dump: the UTF-8 encoding of a one-character string, repeated four times because the reference stores a colour pair per byte. The
        // first byte of a three- or four-byte sequence alone would be half a character, so the whole run is decoded and the first character kept.
        let symbol = match object.get("symbol") {
            Some(Value::Array(bytes)) => {
                let decoded: Vec<u8> = bytes
                    .iter()
                    .filter_map(|byte| match byte {
                        Value::Int(value) => u8::try_from(*value).ok(),
                        _ => None,
                    })
                    .collect();
                String::from_utf8_lossy(&decoded)
                    .chars()
                    .next()
                    .unwrap_or(' ')
            }
            _ => ' ',
        };
        terrains.push(Terrain {
            id: id.clone(),
            move_cost,
            flags,
            symbol,
            deconstruct: deconstruct_of(object),
            transparent,
            liquid_source: liquid_source_of(object),
        });
    }
    Ok(terrains)
}

/// One tile's terrain, as the map keeps it.
#[must_use]
pub fn find<'a>(terrains: &'a [Terrain], id: &str) -> Option<&'a Terrain> {
    terrains.iter().find(|terrain| terrain.id == id)
}

/// **What deconstructing a tile leaves behind**, read from the dump's `deconstruct` block.
/// Reads a tile's liquid source, as the dump writes it.
///
/// Reference: `mapdata.cpp:1255-1264` - `id` is mandatory, `count` may be one number (the same for both ends) or a pair, and a source with no count
/// keeps the reference's default of zero, which `map::ter_set` treats as "provides nothing" (`src/map.cpp:2278`).
fn liquid_source_of(object: &cdda_json::Object) -> Option<LiquidSource> {
    let cdda_json::Value::Object(source) = object.get("liquid_source")? else {
        return None;
    };
    let cdda_json::Value::Str(id) = source.get("id")? else {
        return None;
    };
    let number = |value: Option<&cdda_json::Value>| match value {
        Some(cdda_json::Value::Int(one)) => i32::try_from(*one).unwrap_or(0),
        _ => 0,
    };
    let count = match source.get("count") {
        Some(cdda_json::Value::Int(one)) => {
            let one = i32::try_from(*one).unwrap_or(0);
            (one, one)
        }
        Some(cdda_json::Value::Array(pair)) => {
            let low = number(pair.first());
            (low, number(pair.get(1)))
        }
        _ => (0, 0),
    };
    Some(LiquidSource {
        id: id.clone(),
        count,
    })
}

fn deconstruct_of(object: &cdda_json::Object) -> Option<Deconstruct> {
    let Some(Value::Object(block)) = object.get("deconstruct") else {
        return None;
    };
    // **One line per item, not per thing**: the dump expands a group to the items it makes, so a block that names six nails arrives as six entries. Summing them keeps the drop
    // readable and keeps the port's answer a list of `(item, count)` pairs, which is what a spawn asks for.
    let mut drop: Vec<(String, i32)> = Vec::new();
    if let Some(Value::Array(items)) = block.get("drop") {
        for entry in items {
            let Value::Object(fields) = entry else {
                continue;
            };
            let (Some(Value::Str(item)), Some(Value::Int(count))) =
                (fields.get("item"), fields.get("count"))
            else {
                continue;
            };
            let count = i32::try_from(*count).unwrap_or(0);
            match drop.iter_mut().find(|(held, _)| held == item) {
                Some((_, total)) => *total += count,
                None => drop.push((item.clone(), count)),
            }
        }
    }
    Some(Deconstruct {
        // **Two key names for one meaning**: a terrain deconstructs into a `ter_set` and a piece of furniture into a `furn_set`, and the dump writes whichever the block has.
        set: match (block.get("ter_set"), block.get("furn_set")) {
            (Some(Value::Str(terrain)), _) => Some(terrain.clone()),
            (_, Some(Value::Str(furniture))) => Some(furniture.clone()),
            _ => None,
        },
        drop,
        above: matches!(block.get("above"), Some(Value::Bool(true))),
        skill: match block.get("skill") {
            Some(Value::Str(skill)) => Some(skill.clone()),
            _ => None,
        },
    })
}

/// What deconstructing a tile leaves: the tile it becomes, the items it drops, whether the roof above comes down, and the skill it practises.
///
/// Reference: `map_common_deconstruct_info` (`src/mapdata.h:98-108`) with its `map_ter_deconstruct_info` child (`:110-115`), which is the same record for terrain with a `ter_set`
/// instead of a `furn_set`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deconstruct {
    /// The terrain it becomes, empty when the block names furniture instead.
    pub set: Option<String>,
    /// The items it drops, already expanded from the block's inline group.
    pub drop: Vec<(String, i32)>,
    /// Whether the roof above is torn down first (`deconstruct_above`).
    pub above: bool,
    /// The skill the work practises, when the block names one.
    pub skill: Option<String>,
}
