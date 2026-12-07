//! Drawing items out of a group, the way the reference does.
//!
//! Reference: `Item_spawn_data::create` and friends (`src/item_group.cpp`). A group is either a
//! **collection** - take every entry, each with its own chance - or a **distribution** - take exactly one, chosen by
//! weight. Getting that backwards is the difference between a crate that holds five things and a crate that holds
//! one, and both look plausible in code.
//!
//! The definitions here are read from JSON rather than from the flattened dump, because drawing needs the
//! probabilities and the nesting that the dump's totals have already summed away.

use cdda_core_types::rng::Rolls;
use cdda_json::{Object, Value};
use std::collections::BTreeMap;

/// One entry in a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A specific item, with a chance out of a hundred and a count.
    Item {
        /// The item's id.
        id: String,
        /// Chance out of a hundred, before the reference's roll.
        probability: i32,
        /// How few and how many.
        count: (i32, i32),
        /// The charges the reference rolls for this item, as the data writes them: `[ -1, -1 ]` means the entry sets none.
        charges: (i32, i32),
        /// The container the item is placed in, when the data names one (`container-item`). The container's capacity is what bounds the charge die.
        container: Option<String>,
        /// The holiday this entry belongs to, when it belongs to one (`Item_spawn_data::event`).
        ///
        /// A holiday entry carries two probabilities: its raw weight, which it keeps in the distribution's total, and its
        /// chance once the holiday gate has been applied, which is zero outside its holiday (`get_probability`, `src/item_group.cpp:901-920`).
        event: Option<String>,
    },
    /// Another group, with a chance out of a hundred.
    Group {
        /// The nested group's id.
        id: String,
        /// Chance out of a hundred, before the reference's roll.
        probability: i32,
        /// The holiday this group belongs to, when it belongs to one.
        event: Option<String>,
    },
    /// The reference's explicit "nothing", which occupies weight in a distribution.
    Nothing {
        /// Chance out of a hundred.
        probability: i32,
    },
}

impl Entry {
    /// The same entry with a different weight, which is how a collection's chances are capped.
    fn with_weight(self, weight: i32) -> Self {
        match self {
            Self::Item {
                id,
                count,
                charges,
                container,
                event,
                probability: _,
            } => Self::Item {
                id,
                probability: weight,
                count,
                charges,
                container,
                event,
            },
            Self::Group {
                id,
                event,
                probability: _,
            } => Self::Group {
                id,
                probability: weight,
                event,
            },
            Self::Nothing { .. } => Self::Nothing {
                probability: weight,
            },
        }
    }

    /// Whether the entry belongs to a holiday at all (`Item_spawn_data::is_event_based`).
    fn is_event_based(&self) -> bool {
        match self {
            Self::Item { event, .. } | Self::Group { event, .. } => event.is_some(),
            Self::Nothing { .. } => false,
        }
    }

    /// The chance once the holiday gate has been applied (`get_probability( false )`): zero outside its holiday.
    fn in_season_probability(&self, holiday: Option<&str>) -> i32 {
        match self {
            Self::Item {
                probability, event, ..
            }
            | Self::Group {
                probability, event, ..
            } => match event {
                Some(only) if holiday != Some(only.as_str()) => 0,
                _ => *probability,
            },
            Self::Nothing { probability } => *probability,
        }
    }

    /// How much of a distribution's weight this entry occupies (`get_probability( true )`, the raw weight).
    fn weight(&self) -> i32 {
        match self {
            Self::Item { probability, .. }
            | Self::Group { probability, .. }
            | Self::Nothing { probability } => *probability,
        }
    }
}

/// A group as the JSON states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    /// Its id.
    pub id: String,
    /// True when the group picks one entry, false when it takes them all.
    pub distribution: bool,
    /// What it can produce.
    pub entries: Vec<Entry>,
}

/// Reads every group definition in a file or list.
#[must_use]
pub fn load_definitions(value: &Value) -> BTreeMap<String, Definition> {
    let mut out = BTreeMap::new();
    let single = [value.clone()];
    let entries: &[Value] = match value {
        Value::Array(entries) => entries,
        Value::Object(_) => &single,
        _ => &[],
    };
    for entry in entries {
        let Value::Object(object) = entry else {
            continue;
        };
        if let Some(Value::Str(kind)) = object.get("type")
            && kind != "item_group"
        {
            continue;
        }
        let Some(Value::Str(id)) = object.get("id") else {
            continue;
        };
        let distribution =
            matches!(object.get("subtype"), Some(Value::Str(kind)) if kind == "distribution");
        let entries: Vec<Entry> = match object.get("entries") {
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(read_entry)
                // `Item_group::add_entry` drops an entry whose weight is not positive, so a `prob: 0` entry is not in the group at all
                // (`src/item_group.cpp:813-815`).
                .filter(|entry| entry.weight() > 0)
                .map(|entry| {
                    if distribution {
                        entry
                    } else {
                        // A collection's chances are percentages, and the reference caps them at a hundred (`src/item_group.cpp:818-820`).
                        let capped = entry.weight().min(100);
                        entry.with_weight(capped)
                    }
                })
                .collect(),
            _ => Vec::new(),
        };
        out.insert(
            id.clone(),
            Definition {
                id: id.clone(),
                distribution,
                entries,
            },
        );
    }
    out
}

/// The chance an entry is taken, out of a hundred.
///
/// The reference writes this as `prob` in its data and calls it `probability` in code; both spellings are read
/// because both appear, and a default of a hundred is the reference's own for an entry that states none.
fn probability(object: &Object) -> i32 {
    for key in ["prob", "probability"] {
        if let Some(Value::Int(value)) = object.get(key) {
            return i32::try_from(*value).unwrap_or(100);
        }
    }
    100
}

fn count_range(object: &Object) -> (i32, i32) {
    let read = |value: Option<&Value>| match value {
        Some(Value::Int(number)) => i32::try_from(*number).unwrap_or(1),
        Some(Value::Array(pair)) => match pair.first() {
            Some(Value::Int(number)) => i32::try_from(*number).unwrap_or(1),
            _ => 1,
        },
        _ => 1,
    };
    let low = read(object.get("count"));
    let high = match object.get("count") {
        Some(Value::Array(pair)) => match pair.get(1) {
            Some(Value::Int(number)) => i32::try_from(*number).unwrap_or(low),
            _ => low,
        },
        _ => low,
    };
    (low, high.max(low))
}

/// **The charges range the data writes for an entry.** A single number is a range of one; a pair is `[min, max]`; a missing one is `[-1, -1]`, which the reference
/// reads as "the entry sets none" rather than as zero charges.
fn charges_range(object: &Object) -> (i32, i32) {
    let read = |value: Option<&Value>| match value {
        Some(Value::Int(number)) => i32::try_from(*number).unwrap_or(-1),
        Some(Value::Array(pair)) => match pair.first() {
            Some(Value::Int(number)) => i32::try_from(*number).unwrap_or(-1),
            _ => -1,
        },
        _ => -1,
    };
    let low = read(object.get("charges"));
    let high = match object.get("charges") {
        Some(Value::Array(pair)) => match pair.get(1) {
            Some(Value::Int(number)) => i32::try_from(*number).unwrap_or(low),
            _ => low,
        },
        _ => low,
    };
    (low, high.max(low))
}

/// **The charges a picked item rolls, if it rolls any.**
///
/// Reference: `Single_item_creator::create` (`src/item_group.cpp:575-596`), with the clamps in the reference's own order:
/// 1. an entry that sets neither bound rolls nothing at all (`charges_not_set`), so the item keeps its own default;
/// 2. an unset **min** is zero;
/// 3. an unset **max** is the container's capacity;
/// 4. a min of -1 with a max set becomes zero;
/// 5. a max above the capacity is the capacity - and an unset max with a min other than one is too;
/// 6. a min above the max is the max.
///
/// A **zero-volume** item in a container answers `INFINITE_CHARGES` for its capacity (`item::charges_per_volume`, `item.cpp:1391-1416`), which is why one forest
/// square's loot rolls `rng( 0, 2147483647 )` - the full-range draw that desynchronised the chunk replay.
#[must_use]
pub fn charges_to_roll(charges: (i32, i32), max_capacity: i32) -> Option<(i32, i32)> {
    if charges.0 == -1 && charges.1 == -1 {
        return None;
    }
    let mut low = if charges.0 == -1 { 0 } else { charges.0 };
    let mut high = if charges.1 == -1 {
        max_capacity
    } else {
        charges.1
    };
    if low == -1 && high != -1 {
        low = 0;
    }
    if max_capacity != -1 && (high > max_capacity || (low != 1 && high == -1)) {
        high = max_capacity;
    }
    if low > high {
        low = high;
    }
    Some((low, high))
}

fn read_entry(value: &Value) -> Option<Entry> {
    let Value::Object(object) = value else {
        return None;
    };
    let probability = probability(object);
    // `null` is the reference's explicit "nothing", and it is written as an item, so it has to be recognised
    // before the item branch or it becomes an item that does not exist.
    if matches!(object.get("item"), Some(Value::Str(id)) if id == "null") {
        return Some(Entry::Nothing { probability });
    }
    // The reference's holiday gate lives on every spawn-data entry (`Item_spawn_data::event`), written as `event` in the data.
    let event = match object.get("event") {
        Some(Value::Str(holiday)) if holiday != "none" => Some(holiday.clone()),
        _ => None,
    };
    if let Some(Value::Str(id)) = object.get("item") {
        return Some(Entry::Item {
            id: id.clone(),
            probability,
            count: count_range(object),
            charges: charges_range(object),
            container: match object.get("container-item") {
                Some(Value::Str(name)) if name != "null" => Some(name.clone()),
                _ => None,
            },
            event,
        });
    }
    if let Some(Value::Str(id)) = object.get("group") {
        return Some(Entry::Group {
            id: id.clone(),
            probability,
            event,
        });
    }
    None
}

/// How many charges of one item fit in a container of another, or -1 when the caller cannot measure it.
pub type ContainerCapacity<'a> = &'a dyn Fn(&str, &str) -> i32;

/// What an expansion needs besides its dice and its output: the definitions, the holiday in season, the spawn rate the
/// reference reads one item at a time, and - when the caller knows item data - how many charges a container holds.
struct Context<'a> {
    definitions: &'a BTreeMap<String, Definition>,
    holiday: Option<&'a str>,
    spawn_rate: Option<f64>,
    /// Answers how many charges of one item fit in a container of another, or -1 when it does not know. `None` is the
    /// reference's "no container" and is what every caller that draws into the map passes.
    capacity: Option<ContainerCapacity<'a>>,
}

impl Context<'_> {
    /// The capacity the charge clamp uses for one entry: the container's, when the data names one and the caller can
    /// measure it; -1 otherwise, which is the reference's "no container".
    fn max_capacity(&self, container: Option<&str>, item: &str) -> i32 {
        match (container, self.capacity) {
            (Some(container), Some(capacity)) => capacity(container, item),
            _ => -1,
        }
    }
}

/// Draws what a group produces, with no holiday in season.
///
/// A caller that knows the date uses [`draw_with_holiday`]; this is the form every other caller wants.
///
/// # Panics
///
/// Panics if a replayed recording runs out of dice, as every replayed draw does.
#[must_use]
pub fn draw(
    definitions: &BTreeMap<String, Definition>,
    id: &str,
    rolls: &mut Rolls,
) -> Vec<(String, i32)> {
    draw_with_context(&context(definitions), id, rolls)
}

/// **Draws at a spawn rate**, which is what a map or a vehicle spawn asks for.
///
/// Reference: `item_group::items_from( id, birthday, flags )` with `spawn_flags::use_spawn_rate` - inside `Single_item_creator::create` (`item_group.cpp:285-296`), each item made rolls
/// `rng_float( 0, 1 )` and is **skipped when that is greater than the rate**. The rate is the `ITEM_SPAWNRATE` option, read one item at a time, so a rate of zero makes a group draw
/// nothing at all and a rate of one leaves it exactly as it was.
///
/// **Named, not guessed:** the reference exempts `MISSION_ITEM`s from the die; the port's draw carries no item flags and exempts nothing.
#[must_use]
pub fn draw_at_rate(
    definitions: &BTreeMap<String, Definition>,
    id: &str,
    rolls: &mut Rolls,
    spawn_rate: f64,
) -> Vec<(String, i32)> {
    let context = Context {
        definitions,
        holiday: None,
        spawn_rate: Some(spawn_rate),
        capacity: None,
    };
    draw_with_context(&context, id, rolls)
}

/// **Draws at a spawn rate, with the container capacity the caller can measure.**
///
/// This is `item_group::items_from` when the entry names a `container-item`: the item goes inside the container, and the
/// **container's capacity** bounds the charge die (`item_group.cpp:575-596`). `capacity( container, item )` answers how
/// many charges of `item` fit, and **-1 means "not known"**, which is the reference's "no container" and keeps the die's
/// bounds where [`draw_at_rate`] puts them.
#[must_use]
pub fn draw_at_rate_in_container(
    definitions: &BTreeMap<String, Definition>,
    id: &str,
    rolls: &mut Rolls,
    spawn_rate: f64,
    capacity: ContainerCapacity<'_>,
) -> Vec<(String, i32)> {
    let context = Context {
        definitions,
        holiday: None,
        spawn_rate: Some(spawn_rate),
        capacity: Some(capacity),
    };
    draw_with_context(&context, id, rolls)
}

/// Draws what a group produces, against the holiday the calendar is in.
///
/// Reference: `Item_group::create` (`src/item_group.cpp:832-864`), which asks `rng( 0, 99 )` per entry of a **collection** and `rng( 0, sum_prob - 1 )` once for a
/// **distribution**, then subtracts each entry's raw weight and takes the first that takes the running total below zero. The holiday test comes between the two
/// subtractions: an event-based entry outside its holiday has an in-season chance of zero, and is passed over **even when the die chose it**
/// (`( ev_based && prob == 0 ) || p >= 0` → continue).
///
/// # Panics
///
/// Panics if a replayed recording runs out of dice.
#[must_use]
pub fn draw_with_holiday(
    definitions: &BTreeMap<String, Definition>,
    id: &str,
    rolls: &mut Rolls,
    holiday: Option<&str>,
) -> Vec<(String, i32)> {
    let context = Context {
        definitions,
        holiday,
        spawn_rate: None,
        capacity: None,
    };
    draw_with_context(&context, id, rolls)
}

/// A context with nothing but the definitions: no holiday, no rate, no container.
fn context(definitions: &BTreeMap<String, Definition>) -> Context<'_> {
    Context {
        definitions,
        holiday: None,
        spawn_rate: None,
        capacity: None,
    }
}

fn draw_with_context(context: &Context<'_>, id: &str, rolls: &mut Rolls) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    draw_into(context, id, rolls, &mut out, &mut Vec::new());
    out
}

/// **The charge die a picked entry spends**, when it sets one.
///
/// Reference: `Single_item_creator::create` calls `put_into_container` **once per entry**, after the whole count loop (`item_group.cpp:318-325`), and the charge is
/// rolled there (`item_group.cpp:593-596`): `ch = charges_min == charges_max ? charges_min : rng( charges_min, charges_max )`. A range of one value draws nothing, which is
/// the same rule the count follows and the reason this is not simply `rng`.
///
/// The capacity is the container's when the entry names one and the caller can measure it, and -1 - the reference's "no container" - otherwise. A container of a
/// **zero-volume** item answers the reference's `INFINITE_CHARGES`, which is the `rng( 0, 2147483647 )` the chunk replay stopped on.
fn charge_die(charges: (i32, i32), max_capacity: i32, rolls: &mut Rolls) {
    let Some((low, high)) = charges_to_roll(charges, max_capacity) else {
        return;
    };
    if low != high {
        rolls.rng(low, high);
    }
}

/// How many of an entry to make, drawing a die only when the range can vary.
///
/// Reference: `Single_item_creator::create` (`src/item_group.cpp:277-284`): `cnt = ( modifier_count.first == modifier_count.second ) ? modifier_count.first : rng(
/// modifier_count.first, modifier_count.second )`. A range of one value is not a range: the reference asks the dice nothing, so a port that drew `rng( 5, 5 )` would be one
/// die ahead of the reference for the rest of the session. A count of zero is a count of zero - the reference's `for( ; cnt > 0; cnt-- )` makes nothing.
fn count_to_make(count: (i32, i32), rolls: &mut Rolls) -> usize {
    let made = if count.0 == count.1 {
        count.0
    } else {
        rolls.rng(count.0, count.1)
    };
    usize::try_from(made).unwrap_or(0)
}

/// Expands one group into `out`, refusing to re-enter a group it is already inside.
///
/// Reference: `Single_item_creator::create` (`src/item_group.cpp:307-312`) keeps a `RecursionList` of the groups the expansion is inside, pushes the nested group before
/// expanding it and pops it after, and treats a repeat as an **error**: `debugmsg( "recursion in item spawn list %s" )`, and the branch ends. The test is the **set of
/// names**, not a depth - a cycle of any length stops at its second visit, and a legally deep chain is drawn in full.
fn draw_into(
    context: &Context<'_>,
    id: &str,
    rolls: &mut Rolls,
    out: &mut Vec<(String, i32)>,
    chain: &mut Vec<String>,
) {
    if chain.iter().any(|inside| inside == id) {
        // The reference reports this and returns; the port has no message sink here, so the branch simply ends. What matters is that it ends **here** and not
        // eight levels down, which is what a depth guard does.
        return;
    }
    let Some(definition) = context.definitions.get(id) else {
        return;
    };
    chain.push(id.to_owned());
    expand(context, definition, rolls, out, chain);
    chain.pop();
}

/// The two group kinds, once the recursion check has been made.
fn expand(
    context: &Context<'_>,
    definition: &Definition,
    rolls: &mut Rolls,
    out: &mut Vec<(String, i32)>,
    chain: &mut Vec<String>,
) {
    if definition.distribution {
        // `sum_prob` is the sum of the **raw** weights, holiday entries included, and the whole draw is one question
        // (`int p = rng( 0, sum_prob - 1 )`, `src/item_group.cpp:844`).
        let total: i32 = definition.entries.iter().map(Entry::weight).sum();
        if total <= 0 {
            return;
        }
        let mut remaining = rolls.rng(0, total - 1);
        for entry in &definition.entries {
            remaining -= entry.weight();
            // The holiday test sits **after** the subtraction and before the answer: an event-based entry whose in-season chance is zero is passed over,
            // and its weight has already been taken off the running total (`src/item_group.cpp:846-856`).
            if (entry.is_event_based() && entry.in_season_probability(context.holiday) == 0)
                || remaining >= 0
            {
                continue;
            }
            expand_entry(context, entry, rolls, out, chain);
            return;
        }
        return;
    }
    for entry in &definition.entries {
        // `rng( 0, 99 ) >= get_probability( false )` → skip (`src/item_group.cpp:837-841`).
        if rolls.rng(0, 99) >= entry.in_season_probability(context.holiday) {
            continue;
        }
        expand_entry(context, entry, rolls, out, chain);
    }
}

/// One chosen entry: an item's count, its charge, and its spawn-rate dice - or a nested group.
fn expand_entry(
    context: &Context<'_>,
    entry: &Entry,
    rolls: &mut Rolls,
    out: &mut Vec<(String, i32)>,
    chain: &mut Vec<String>,
) {
    match entry {
        Entry::Item {
            id,
            count,
            charges,
            container,
            ..
        } => {
            let made = kept_at_rate(count_to_make(*count, rolls), context.spawn_rate, rolls);
            if made > 0 {
                charge_die(
                    *charges,
                    context.max_capacity(container.as_deref(), id),
                    rolls,
                );
                out.push((id.clone(), i32::try_from(made).unwrap_or(i32::MAX)));
            }
        }
        Entry::Group { id, .. } => {
            draw_into(context, id, rolls, out, chain);
        }
        Entry::Nothing { .. } => {}
    }
}

/// **How many of a batch survive the spawn rate**: one die per item, kept unless the die is greater than the rate.
///
/// Reference: `item_group.cpp:289-292` - `rng_float( 0, 1 ) > spawn_rate` skips the item, so a rate of one keeps everything and a rate of zero keeps nothing (a die exactly equal to
/// the rate survives, which is the reference's `>` and not a `<`).
fn kept_at_rate(made: usize, spawn_rate: Option<f64>, rolls: &mut Rolls) -> usize {
    // **No rate means no die**, which is `items_from` **without** `spawn_flags::use_spawn_rate`: the reference rolls nothing there, and a port that rolled anyway would be one die
    // ahead of every replay that uses the plain draw.
    let Some(rate) = spawn_rate else {
        return made;
    };
    // **The die is rolled even at a rate of one**, because the reference rolls it: `rng_float` can only fail on `> 1.0`, which its range cannot produce, so the answer is always the
    // whole batch - but the stream has moved by one die per item, and a replay that skipped them would fall out of step for the rest of the session.
    let mut kept = 0;
    for _ in 0..made {
        if rolls.rng_float(0.0, 1.0) <= rate {
            kept += 1;
        }
    }
    kept
}

/// Whether a group can produce an item, directly or through a nested group.
///
/// Reference: `item_group::group_contains_item( group_id, type_id )` (`item_group.cpp:1048-1055`), which asks the group's spawn data `has_item` - and a **collection or
/// distribution** answers for every entry it holds, recursing into the groups it names (`Item_group::has_item`, `item_group.cpp`, which walks the same tree `create` does).
///
/// **A group that names itself is not a crash.** The reference's data is a tree in practice, but a data error that made a cycle would recurse forever there; this walks a
/// visited set, so a cycle answers "not found" instead of hanging the loader's caller.
#[must_use]
pub fn contains(definitions: &BTreeMap<String, Definition>, group: &str, item: &str) -> bool {
    let mut visited = std::collections::BTreeSet::new();
    contains_inner(definitions, group, item, &mut visited)
}

fn contains_inner(
    definitions: &BTreeMap<String, Definition>,
    group: &str,
    item: &str,
    visited: &mut std::collections::BTreeSet<String>,
) -> bool {
    if !visited.insert(group.to_owned()) {
        return false;
    }
    let Some(definition) = definitions.get(group) else {
        return false;
    };
    for entry in &definition.entries {
        match entry {
            Entry::Item { id, .. } => {
                if id == item {
                    return true;
                }
            }
            Entry::Group { id, .. } => {
                if contains_inner(definitions, id, item, visited) {
                    return true;
                }
            }
            Entry::Nothing { .. } => {}
        }
    }
    false
}
