//! The game's own item data, turned into the registry the store answers from.
//!
//! Reference: `item_factory::load_item` reads every item type once and the game asks that table ever after. The split
//! in the port is a crate boundary rather than a class: `cdda-content` reads the JSON and knows what an `item` is,
//! `cdda-sim` knows what a survivor can do with one, and this module is the one place the two meet.
//!
//! It is a module rather than a method because the conversion is not either side's business: content must not know
//! about pockets as the simulation needs them, and the simulation must not know how JSON is spelled.

use bevy_ecs::prelude::*;
use cdda_content::items::ItemType;
use cdda_content::pockets::PocketSpec;

use crate::item_registry::{self, Kind};
use crate::pockets::Pocket;

/// The pockets of an item, as the fit rule wants them.
///
/// Reference: `itype::pockets` -> `pocket_data`. The four fields kept are the four `item_pocket::can_contain` reads when
/// a pocket is empty; the rest of the record (sealing, restrictions) is for rules that do not exist here yet, and carrying
/// it would be a lie dressed as completeness. The ablative flag travels because the fit rule reads it (`containment::put_in_pocket`).
#[must_use]
pub fn pockets_of(specs: &[PocketSpec]) -> Vec<Pocket> {
    specs
        .iter()
        .map(|spec| Pocket {
            #[allow(clippy::cast_possible_truncation)]
            capacity_ml: spec.max_volume_ml as i32,
            watertight: spec.watertight,
            airtight: spec.airtight,
            #[allow(clippy::cast_possible_truncation)]
            max_weight_g: spec.max_weight_grams as i32,
            #[allow(clippy::cast_possible_truncation)]
            max_item_ml: spec.max_item_volume_ml.map(|most| most as i32),
            #[allow(clippy::cast_possible_truncation)]
            max_item_length_mm: spec.max_length_mm as i32,
            #[allow(clippy::cast_possible_truncation)]
            min_item_length_mm: spec.min_length_mm as i32,
            holster: spec.holster,
            ablative: spec.ablative,
        })
        .collect()
}

/// Every food's rot spawn, read off the kinds' comestible slots - what `map::rotten_item_spawn` (`map.cpp:8305-8340`) reads when a food rots away.
fn rot_spawns_of(
    world: &mut World,
    kinds: &[ItemType],
) -> Vec<(crate::ItemTypeId, item_registry::RotSpawn)> {
    kinds
        .iter()
        .filter_map(|kind| {
            let comestible = kind.comestible.as_ref()?;
            Some((
                item_registry::id_of(world, &kind.id)?,
                item_registry::RotSpawn {
                    monster: comestible.rot_spawn_monster.clone(),
                    group: comestible.rot_spawn_group.clone(),
                    chance: comestible.rot_spawn_chance,
                    amount: comestible.rot_spawn.amount,
                },
            ))
        })
        .collect()
}

/// Installs each kind's weight and volume, which the workbench rule measures a craft against.
///
/// Reference: `itype::weight` (milligrams) and `itype::volume` (millilitres), read by `item::weight()` and `item::volume()`, which
/// `workbench_crafting_speed_multiplier` (`crafting.cpp:291-300`) compares with the bench's allowances.
fn install_bulk(world: &mut World, kinds: &[ItemType]) {
    let bulk: Vec<(crate::ItemTypeId, i64, i64)> = kinds
        .iter()
        .filter_map(|kind| {
            let id = item_registry::id_of(world, &kind.id)?;
            Some((id, kind.weight, kind.volume))
        })
        .collect();
    item_registry::set_item_bulk(world, &bulk);
}
/// What every kind table is filled from, in one pass: a kind's flags, qualities, chip resistance, faults, counting, edible slot and charge cost.
fn kind_facts(
    world: &mut World,
    kinds: &[ItemType],
    chip_resistance: &std::collections::BTreeMap<String, i32>,
) -> Vec<(crate::ItemTypeId, item_registry::KindFacts)> {
    let mut facts: Vec<(crate::ItemTypeId, item_registry::KindFacts)> = Vec::new();
    for kind in kinds {
        let Some(number) = item_registry::id_of(world, &kind.id) else {
            continue;
        };
        facts.push((
            number,
            item_registry::KindFacts {
                flags: kind.flags.iter().cloned().collect(),
                qualities: kind
                    .qualities
                    .iter()
                    .map(|(quality, level)| (quality.clone(), *level))
                    .collect(),
                // The dump's own figure, joined by id to the number the registry gave this kind; the reference's fallback of 2 when the dump does not mention it.
                chip_resistance: chip_resistance.get(&kind.id).copied().unwrap_or(2),
                faults: kind.faults.clone(),
                count_by_charges: kind.count_by_charges(),
                is_comestible: kind.is_comestible(),
                charges_to_use: kind.charges_to_use(),
            },
        ));
    }
    facts
}

/// Installs the registry from the game's item types.
///
/// The ids are numbers in the order the data lists them, which is the reference's own scheme (`itype_id`), and the
/// pockets of each are kept so a survivor can put something in them.
pub fn install(
    world: &mut World,
    kinds: &[ItemType],
    chip_resistance: &std::collections::BTreeMap<String, i32>,
) {
    // The pockets have to outlive the borrowed `Kind` list, so they are built first and held in one place.
    let pockets: Vec<Vec<Pocket>> = kinds.iter().map(|kind| pockets_of(&kind.pockets)).collect();
    let borrowed: Vec<Kind<'_>> = kinds
        .iter()
        .zip(&pockets)
        .map(|(kind, pockets)| Kind {
            id: &kind.id,
            volume_ml: kind.volume,
            // **Milligrams in, grams out.** The content's `ItemType::weight` is the reference's `units::mass` base, one milligram (`items.rs:38-40`), while a `Kind` weighs in grams because that is
            // what the reference's `item::weight()` reports. Copying the number across made every item in the game a thousand times too heavy - a 657 g rock weighed 657 kg - which only showed up in a
            // log line until a gate asked.
            weight_g: kind.weight / 1_000,
            pockets,
            thrown_damage: kind.thrown_damage,
            // Reference: `itype::melee_damage` (`item_factory.cpp:4109`) - the same map a swing reads, kept per damage type there and split here into the two the port's
            // `Damage` speaks. A weapon's cut and bash are carried apart because armour resists them apart.
            melee_bash: kind.melee.get("bash").copied().unwrap_or(0.0),
            melee_cut: kind.melee.get("cut").copied().unwrap_or(0.0),
            // The data's melee uses exactly three damage types - bash 1,354 times, cut 225 and stab 147 - so the port keeps those three and no more.
            melee_stab: kind.melee.get("stab").copied().unwrap_or(0.0),
            to_hit: kind.to_hit,
        })
        .collect();
    item_registry::set_item_types(world, &borrowed);
    // **And the glyph each one is drawn with** (`itype::sym`), which a viewer needs and no rule does.
    let glyphs: Vec<(crate::ItemTypeId, char)> = kinds
        .iter()
        .filter_map(|kind| {
            let glyph = char::from_u32(kind.symbol).unwrap_or(',');
            item_registry::id_of(world, &kind.id).map(|id| (id, glyph))
        })
        .collect();
    item_registry::set_item_glyphs(world, &glyphs);
    // **The stack size comes from the same records.** A kind that counts by charges says how many of them its own volume makes (`count_by_charges` and `stack_size`), which is
    // the only way a tank's capacity in millilitres becomes a number of charges: a litre of gasoline is eight hundred, not a thousand, and the rule is
    // `item::charges_per_volume`. Kinds that do not count by charges are left at one charge of themselves.
    let stacks: std::collections::BTreeMap<String, i64> = kinds
        .iter()
        .filter(|kind| kind.count_by_charges && kind.stack_size > 1)
        .map(|kind| (kind.id.clone(), i64::from(kind.stack_size)))
        .collect();
    item_registry::set_charge_stacks(world, &stacks);
    // The qualities come from the same records and are installed right after the ids exist: the reference keeps them on `itype` (`item_factory.cpp`), and a
    // world that loaded item data but not its qualities answers every requirement as if nothing had a quality.
    let mut held: Vec<(crate::ItemTypeId, Vec<(String, i32)>)> = Vec::new();
    for kind in kinds {
        let Some(number) = item_registry::id_of(world, &kind.id) else {
            continue;
        };
        let qualities: Vec<(String, i32)> = kind
            .qualities
            .iter()
            .map(|(quality, level)| (quality.clone(), *level))
            .collect();
        if !qualities.is_empty() {
            held.push((number, qualities));
        }
    }
    let borrowed: Vec<(crate::ItemTypeId, &[(String, i32)])> = held
        .iter()
        .map(|(kind, qualities)| (*kind, qualities.as_slice()))
        .collect();
    item_registry::set_item_qualities(world, &borrowed);
    // **The other three kind tables, in one pass** (round 1211's seam): a kind's flags, its chip resistance and the faults it can catch are all questions asked of the same number, and until this
    // ran the store answered every one of them with the missing-table answer - no flags, chip resistance 2, no faults - whatever the data said. Chip resistance is still the fallback here: it lives in
    // the prototypes dump rather than in the type records, and the dump's merge is the next slice.
    let facts = kind_facts(world, kinds, chip_resistance);
    item_registry::install_kind_facts(world, &facts);
    // **Which kinds are seeds**, which is the question a ripe plant is harvested by: the reference's `is_seed` is the type's seed slot, and the loader keeps it as the `SEED` subtype.
    let seeds: Vec<(crate::ItemTypeId, String)> = kinds
        .iter()
        .filter(|kind| kind.is_seed())
        .filter_map(|kind| {
            Some((
                item_registry::id_of(world, &kind.id)?,
                kind.required_terrain_flag.clone(),
            ))
        })
        .collect();
    item_registry::set_seeds(world, &seeds);
    // **What the books teach**, which is the first question a reading condition asks: a kind with a book slot is a book, and the slot's own numbers say whether a reader can learn from it.
    let books: Vec<(crate::ItemTypeId, item_registry::BookFacts)> = kinds
        .iter()
        .filter_map(|kind| {
            let book = kind.book.as_ref()?;
            Some((
                item_registry::id_of(world, &kind.id)?,
                item_registry::BookFacts {
                    skill: book.skill.clone(),
                    level: book.level,
                    req: book.req,
                    intel: book.intel,
                    dark: kind.flags.iter().any(|flag| flag == "CAN_USE_IN_DARK"),
                    time_turns: book.time_turns,
                },
            ))
        })
        .collect();
    item_registry::set_books(world, &books);
    // **How long each food keeps**, which is the question rot asks (`item::get_shelf_life`, `item.cpp:8080-8090`): the comestible slot's `spoils`, in turns.
    let spoils: Vec<(crate::ItemTypeId, i64)> = kinds
        .iter()
        .filter_map(|kind| {
            let comestible = kind.comestible.as_ref()?;
            Some((item_registry::id_of(world, &kind.id)?, comestible.spoils_in))
        })
        .collect();
    item_registry::set_item_spoils(world, &spoils);
    let rot_spawns = rot_spawns_of(world, kinds);
    item_registry::set_item_rot_spawns(world, &rot_spawns);
    install_bulk(world, kinds);
    // **And the use actions**, which are a name lookup rather than a fact about the kind's numbers: `can_use( "JACKHAMMER" )` is how the reference tells a powered digging tool from
    // a plain one, and a flag table cannot answer it.
    let mut actions: Vec<(crate::ItemTypeId, Vec<&str>)> = Vec::new();
    for kind in kinds {
        let Some(number) = item_registry::id_of(world, &kind.id) else {
            continue;
        };
        if kind.use_actions.is_empty() {
            continue;
        }
        actions.push((
            number,
            kind.use_actions.keys().map(String::as_str).collect(),
        ));
    }
    let action_slices: Vec<(crate::ItemTypeId, &[&str])> = actions
        .iter()
        .map(|(kind, names)| (*kind, names.as_slice()))
        .collect();
    item_registry::set_use_actions(world, &action_slices);
}
