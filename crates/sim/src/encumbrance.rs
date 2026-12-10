//! **What an item encumbers**, which is the number nine call sites were reading from nowhere.
//!
//! Reference: `item::get_encumber` (`src/item.cpp:8340-8428`). The port keeps the four terms an item alone can answer - the portion's base, the term its **filled** pockets
//! add, the `FIT`+`VARSIZE` halving, and the rounded ceiling - and names the two it cannot: the sizing multipliers need a character's size, and the fault multipliers need
//! the faults' own modifiers, neither of which is in the store yet.
//!
//! The rule is asked **per body part**, because the data answers per body part: a hoodie covers the torso at six and each arm at six, and its torso portion goes to twelve
//! when the pockets fill while its arms do not (the dump says so: `max_encumber` 12 on the torso, 6 on each arm).

use bevy_ecs::prelude::{Component, World};

/// One portion of an item's armor, as the store keeps it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Portion {
    /// The body parts it covers, by id: `torso`, `arm_l`.
    pub covers: Vec<String>,
    /// What it encumbers when it is not full: `armor_portion_data::encumber`.
    pub encumber: i32,
    /// What it encumbers when its pockets are full: `max_encumber`, after the reference's finalize.
    pub max_encumber: i32,
    /// How much of the covered part it protects, in percent: `coverage`.
    pub coverage: i32,
    /// How carried volume becomes encumbrance: `volume_encumber_modifier`.
    pub volume_encumber_modifier: f32,
    /// Which layers it sits in: `normal`, `outer`, `skintight`. The layer is what decides whether two garments conflict.
    pub layers: Vec<String>,
}

/// Every kind's armor portions, by kind.
#[derive(Debug, Clone, Default, PartialEq, Component)]
pub struct ArmorTable(pub std::collections::BTreeMap<ItemTypeId, Vec<Portion>>);

use crate::ItemTypeId;

/// Marks the entity holding [`ArmorTable`].
#[derive(Debug, Clone, Copy, Default, Component)]
pub struct TheArmorTable;

/// Installs the armor table, which is the data `encumbrance_on` reads.
pub fn set_armor(world: &mut World, kinds: &[(ItemTypeId, Vec<Portion>)]) {
    let holder = crate::singletons::singleton::<ArmorTable, TheArmorTable>(world);
    let by_kind = kinds.iter().cloned().collect();
    world.entity_mut(holder).insert(ArmorTable(by_kind));
}

/// A kind's portions, or nothing when the data has none for it - which is the honest answer for a rock.
#[must_use]
pub fn armor_of(world: &World, kind: ItemTypeId) -> Option<Vec<Portion>> {
    let holder = crate::singletons::holder::<TheArmorTable>(world)?;
    world.get::<ArmorTable>(holder)?.0.get(&kind).cloned()
}

/// How much an item encumbers one body part, by the reference's own arithmetic.
///
/// `fullness` is how much of the pockets' capacity is used, as the fraction `item::get_encumber` calls `relative_encumbrance`: zero for empty, one for full.
///
/// Reference: `item::get_encumber` (`src/item.cpp:8340-8428`):
///
/// ```text
/// encumber = portion.encumber
/// encumber += ceil( fullness * ( max_encumber + additional - encumber ) )
/// if FIT and VARSIZE: encumber = max( encumber / 2, encumber - 10 )
/// ```
///
/// **The halving is the line a reader skips.** It is not "half if it fits": it is the larger of half and ten less, so a sixteen-encumbrance coat becomes eight under the first
/// term and six under the second - and the reference takes **eight**. Reading it as plain halving would make a fitted coat four.
#[must_use]
#[allow(clippy::cast_possible_truncation)] // the reference stores this term as an int too
pub fn encumbrance_on(
    world: &World,
    kind: ItemTypeId,
    part: &str,
    fullness: f32,
    fits_and_varsize: bool,
) -> i32 {
    let Some(portions) = armor_of(world, kind) else {
        return 0;
    };
    let Some(portion) = portions
        .iter()
        .find(|portion| portion.covers.iter().any(|covered| covered == part))
    else {
        return 0;
    };
    let base = portion.encumber;
    let grown = f64::from(portion.max_encumber - base) * f64::from(fullness.clamp(0.0, 1.0));
    let mut encumber = base + grown.ceil() as i32;
    if fits_and_varsize {
        encumber = (encumber / 2).max(encumber - 10);
    }
    encumber
}

/// **What everything a creature is wearing costs one body part**, which is the number nine call sites were reading from nowhere.
///
/// Reference: `outfit::item_encumb` (`src/character_attire.cpp:923-969`) sums each worn item's `get_encumber` into the part's armour encumbrance and then adds the layer
/// penalty. **The port keeps the sum and names the layer penalty as missing**: the penalty comes from `layer_item`'s conflicting-layer bookkeeping, which needs each
/// garment's layer and sub-part assignment - a machine of its own, and one the port has not ported.
///
/// A garment is found the way the store keeps wearing: the link is on the **item** (`WornBy`), so this asks the garments which name the wearer rather than holding a
/// list on the wearer that could disagree with them.
#[must_use]
pub fn worn_encumbrance(world: &World, creature: bevy_ecs::prelude::Entity, part: &str) -> i32 {
    // try_query needs only a shared world, which is what a question like this should need.
    let Some(mut query) = world.try_query::<(
        bevy_ecs::prelude::Entity,
        &crate::creature::WornBy,
        &crate::GroundItem,
    )>() else {
        return 0;
    };
    let mut worn: Vec<(ItemTypeId, bool, f32)> = Vec::new();
    for (entity, worn_by, stack) in query.iter(world) {
        if worn_by.0 != creature {
            continue;
        }
        // Fit is the item own flags: halved only when both FIT and VARSIZE (src/item.cpp:8404-8407).
        let fitted = world
            .get::<crate::creature::WornFlags>(entity)
            .is_some_and(|carried| {
                carried.0.iter().any(|flag| flag == "FIT")
                    && carried.0.iter().any(|flag| flag == "VARSIZE")
            });
        worn.push((stack.kind, fitted, fullness_of(world, entity)));
    }
    worn.into_iter()
        .map(|(kind, fitted, fullness)| encumbrance_on(world, kind, part, fullness, fitted))
        .sum()
}

/// **What a creature is encumbered by, per body part**, written by the turn so nothing can drift.
///
/// Reference: `bodypart::encumb_data` (`src/bodypart.h`), filled by `Character::calc_encumbrance` (`src/character.cpp:4026-4042`) and read by every rule that asks what a limb
/// costs its wearer. The port keeps it as one component on the creature: a part never asked about has no entry, which is the same answer as zero without a row per part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Component)]
pub struct Encumbrance(pub std::collections::BTreeMap<String, i32>);

/// What a creature is encumbered by on one part, or zero for a part nothing covers.
#[must_use]
pub fn part_encumbrance(world: &World, creature: bevy_ecs::prelude::Entity, part: &str) -> i32 {
    world
        .get::<Encumbrance>(creature)
        .and_then(|carried| carried.0.get(part).copied())
        .unwrap_or(0)
}

/// **The turn stage that recomputes encumbrance**, so a garment put on or taken off is felt by the next rule that asks.
///
/// The reference recomputes when the outfit changes rather than every turn; the port puts it in the turn because a schedule is where the steps live, and a rule that
/// recomputed on demand would be a second writer of the same fact.
pub fn encumbrance_stage(world: &mut World) {
    let mut wearers: Vec<bevy_ecs::prelude::Entity> = Vec::new();
    let mut parts: Vec<(bevy_ecs::prelude::Entity, String)> = Vec::new();
    if let Some(mut query) =
        world.try_query::<(bevy_ecs::prelude::Entity, &crate::creature::WornBy)>()
    {
        for (item, worn_by) in query.iter(world) {
            if !wearers.contains(&worn_by.0) {
                wearers.push(worn_by.0);
            }
            let Some(stack) = world.get::<crate::GroundItem>(item) else {
                continue;
            };
            for portion in armor_of(world, stack.kind).unwrap_or_default() {
                for part in portion.covers {
                    if !parts
                        .iter()
                        .any(|(seen_by, seen)| *seen_by == worn_by.0 && *seen == part)
                    {
                        parts.push((worn_by.0, part));
                    }
                }
            }
        }
    }
    for wearer in wearers {
        let mut per_part = std::collections::BTreeMap::new();
        for (_, part) in parts.iter().filter(|(owner, _)| *owner == wearer) {
            // **The reference calls the sum `encumbrance`: the armour figure plus the layer penalty** (`character_attire.cpp:953-970`).
            let armour = worn_encumbrance(world, wearer, part);
            let layers = worn_layer_penalty(world, wearer, part);
            per_part.insert(part.clone(), armour + layers);
        }
        world.entity_mut(wearer).insert(Encumbrance(per_part));
    }
}

/// **One layer's pile of garments on one body part**, and the stacking penalty they cost.
///
/// Reference: `layer_details` (`src/bodypart.h:387-405`) and its `layer` (`src/character.cpp:4157-4180`). The reference's own comment states the rule exactly:
/// *"the stacking penalty applies by doubling the encumbrance of each item except the highest encumbrance one"* - so the penalty is the **sum minus the largest**, and it is only charged when
/// the layer is **conflicting** (a garment worn out of layer order).
///
/// **A piece of zero encumbrance is skipped**, which the reference does before anything else: a `semitangible` thing sits in the layer without costing anything, and every real garment
/// has at least two for this purpose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerStack {
    /// The encumbrances seen so far, in the order they were worn.
    pub pieces: Vec<i32>,
    /// The largest of them.
    pub max: i32,
    /// What the layer costs so far: the sum of every piece but the largest.
    pub total: i32,
    /// Whether a garment arrived out of order, which is what makes the layer charge at all.
    pub conflicting: bool,
}

impl LayerStack {
    /// Adds a garment to the layer and answers what it cost, which is what the reference's `layer` returns.
    pub fn layer(&mut self, encumbrance: i32, conflicts: bool) -> i32 {
        if encumbrance == 0 {
            return 0;
        }
        if conflicts {
            self.conflicting = true;
        }
        self.pieces.push(encumbrance);
        let before = self.total;
        if encumbrance > self.max {
            // **The old largest stops being excluded**, so it is counted now and the new piece takes its place as the free one.
            self.total += self.max;
            self.max = encumbrance;
        } else {
            self.total += encumbrance;
        }
        self.total - before
    }

    /// What the layer costs, which is **nothing unless it is conflicting**.
    #[must_use]
    pub fn penalty(&self) -> i32 {
        if self.conflicting { self.total } else { 0 }
    }
}

/// **What a garment costs the layer it joins**, which is the reference's own clamp: a garment that encumbers nothing for this purpose still costs two, and one that encumbers a lot costs
/// at most ten.
///
/// Reference: `int layering_encumbrance = clamp( encumber_val, 2, 10 );` (`character_attire.cpp:841`). The clamp is why a heavy coat cannot stack-burden a survivor without limit.
#[must_use]
pub fn layering_encumbrance(encumber: i32) -> i32 {
    encumber.clamp(2, 10)
}

/// **What an ordered pile of garments costs one body part in layer penalties.**
///
/// Reference: `layer_item` (`character_attire.cpp:830-906`). Walking the worn list **in the order it was put on**:
///
/// - each garment has one or more layers on that part;
/// - it **conflicts** when its layer is below the highest already worn there (*worn inside something already outside*) or when that layer already holds a garment on this part (the reference
///   asks `add_sub_location`, which answers yes for the second garment covering the same sub-part);
/// - it is charged to **every layer from its own up to the highest so far**, which is how a shirt under a jacket makes the jacket cost a layer.
///
/// The pieces are `(layer, encumbrance)` in wear order, the layer being the reference's enum order: personal 0, skintight 1, normal 2, waist 3, outer 4, belted 5, aura 6 (`src/enums.h:303-320`).
#[must_use]
pub fn part_layer_penalty(pieces: &[(u8, i32)]) -> i32 {
    let mut stacks: Vec<LayerStack> = (0..LAYER_LEVELS).map(|_| LayerStack::default()).collect();
    let mut highest: u8 = 0;
    for (level, encumbrance) in pieces {
        let layer = usize::from(*level);
        if layer >= LAYER_LEVELS {
            continue;
        }
        let cost = layering_encumbrance(*encumbrance);
        // **The two ways to be out of order**: a lower layer after a higher one, or a second garment in a layer that already holds one on this part.
        let held = stacks
            .get(layer)
            .is_some_and(|stack| !stack.pieces.is_empty());
        let conflicts = *level < highest || held;
        highest = highest.max(*level);
        for penalty in layer..=usize::from(highest) {
            if let Some(stack) = stacks.get_mut(penalty) {
                stack.layer(cost, conflicts);
            }
        }
    }
    stacks.iter().map(LayerStack::penalty).sum()
}

/// How many layers the reference keeps (`layer_level::NUM_LAYER_LEVELS`).
const LAYER_LEVELS: usize = 7;

/// The reference's order for one layer name (`layer_level`, `src/enums.h:303-320`).
fn layer_index(name: &str) -> Option<u8> {
    match name {
        "personal" => Some(0),
        "skintight" => Some(1),
        "normal" => Some(2),
        "waist" => Some(3),
        "outer" => Some(4),
        "belted" => Some(5),
        "aura" => Some(6),
        _ => None,
    }
}

/// **What a creature pays in layer penalties on one part**, walked in the order the garments were put on.
///
/// Reference: `outfit::item_encumb` (`character_attire.cpp:930-970`), which walks `worn` in dressing order and hands each garment to `layer_item`. The order is a
/// component ([`crate::creature::WornOrder`]) because the store has no order of its own, and the piece encumbrance is the one the armour data and fit already decide
/// (`encumbrance_on`), which is what `get_encumber` answers in the reference.
#[must_use]
pub fn worn_layer_penalty(world: &World, creature: bevy_ecs::prelude::Entity, part: &str) -> i32 {
    let Some(mut query) = world.try_query::<(
        bevy_ecs::prelude::Entity,
        &crate::creature::WornBy,
        &crate::GroundItem,
        Option<&crate::creature::WornOrder>,
    )>() else {
        return 0;
    };
    let mut pieces: Vec<(u64, u8, i32)> = Vec::new();
    for (entity, worn_by, stack, order) in query.iter(world) {
        if worn_by.0 != creature {
            continue;
        }
        let fitted = world
            .get::<crate::creature::WornFlags>(entity)
            .is_some_and(|carried| {
                carried.0.iter().any(|flag| flag == "FIT")
                    && carried.0.iter().any(|flag| flag == "VARSIZE")
            });
        let Some(portions) = armor_of(world, stack.kind) else {
            continue;
        };
        for portion in portions {
            if !portion.covers.iter().any(|covered| covered == part) {
                continue;
            }
            let encumber =
                encumbrance_on(world, stack.kind, part, fullness_of(world, entity), fitted);
            for name in &portion.layers {
                if let Some(index) = layer_index(name) {
                    pieces.push((order.map_or(0, |order| order.0), index, encumber));
                }
            }
        }
    }
    pieces.sort_by_key(|(order, layer, _)| (*order, *layer));
    let plain: Vec<(u8, i32)> = pieces
        .iter()
        .map(|(_, layer, enc)| (*layer, *enc))
        .collect();
    part_layer_penalty(&plain)
}

/// **How full a worn thing is**, which is what its pocket encumbrance is measured against.
///
/// Reference: `item::get_encumber` (`item.cpp:8356-8379`) scales `max_encumber - encumber` by `contents.relative_encumbrance()`, the share of the item's pockets in use.
/// The port keeps one capacity per kind rather than per pocket, so this is that share against the whole capacity - exact for a thing with one kind of pocket, and an
/// approximation for the few with several, which `docs/parity.md` names.
#[must_use]
pub fn fullness_of(world: &World, item: bevy_ecs::prelude::Entity) -> f32 {
    let Some(stack) = world.get::<crate::GroundItem>(item) else {
        return 0.0;
    };
    let Some(registry) = world
        .try_query_filtered::<&crate::item_registry::ItemTypes, bevy_ecs::prelude::With<crate::item_registry::TheItemTypes>>()
        .and_then(|mut query| query.iter(world).next().cloned())
    else {
        return 0.0;
    };
    let capacity = registry.capacity_ml_of(stack.kind);
    if capacity <= 0 {
        return 0.0;
    }
    let mut held = 0_i64;
    if let Some(mut query) = world.try_query::<(
        bevy_ecs::prelude::Entity,
        &crate::containment::ContainedIn,
        &crate::GroundItem,
    )>() {
        for (_inside, inside_of, contents) in query.iter(world) {
            if inside_of.0 != item {
                continue;
            }
            held += registry.volume_of(contents.kind) * i64::from(contents.charges.max(1));
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let share = held as f32 / capacity as f32;
    share.clamp(0.0, 1.0)
}

/// **The reference's own order for layers** (`enums.h:303-320`): personal effects sit closest, then skin,
/// normal cloth, the waist, the outer shell, strapped gear and lastly an aura. The numbers are the enum's values,
/// and the only thing that matters about them is that they compare.
///
/// A name the data does not use answers `None`, which the callers treat as "not a layer" rather than as zero - a
/// garment in an unknown layer must not be silently treated as the innermost one.
#[must_use]
pub fn layer_rank(name: &str) -> Option<i32> {
    match name {
        "PERSONAL" => Some(0),
        "SKINTIGHT" => Some(1),
        "NORMAL" => Some(2),
        "WAIST" => Some(3),
        "OUTER" => Some(4),
        "BELTED" => Some(5),
        "AURA" => Some(6),
        _ => None,
    }
}

/// **Which worn thing a strike's contact area touches**, taking the outermost piece that covers it.
///
/// Reference: `outfit::current_unarmed_weapon( contact_area )` (`character_attire.cpp:2203-2217`): walk the worn
/// items, keep the ones `covers( contact_area )`, and take the one with the highest `get_layer()`, the later item
/// winning a tie because the comparison is `>=`. An item's layer is its **highest** (`item::get_layer`), so
/// strapped gear over a coat is the weapon, not the coat.
///
/// The answer is an entity and never a pointer, and `None` means the bare limb - which is the reference's
/// `null_item_reference`, a thing with no damage rather than a missing answer.
#[must_use]
pub fn unarmed_weapon_at(
    world: &World,
    creature: bevy_ecs::prelude::Entity,
    contact: &str,
) -> Option<bevy_ecs::prelude::Entity> {
    let mut worn_query = world.try_query::<(
        bevy_ecs::prelude::Entity,
        &crate::creature::WornBy,
        &crate::GroundItem,
    )>()?;
    let mut best: Option<(i32, bevy_ecs::prelude::Entity)> = None;
    for (item, worn, thing) in worn_query.iter(world) {
        if worn.0 != creature {
            continue;
        }
        let Some(portions) = armor_of(world, thing.kind) else {
            continue;
        };
        if !portions
            .iter()
            .any(|portion| portion.covers.iter().any(|covered| covered == contact))
        {
            continue;
        }
        // **The item's layer is its highest**, which is `item::get_layer` - a coat's normal layer does not keep
        // strapped gear from being the outside.
        let layer = portions
            .iter()
            .flat_map(|portion| portion.layers.iter())
            .filter_map(|name| layer_rank(name))
            .max()
            .unwrap_or(0);
        if best.is_none_or(|(best_layer, _)| layer >= best_layer) {
            best = Some((layer, item));
        }
    }
    best.map(|(_, item)| item)
}
