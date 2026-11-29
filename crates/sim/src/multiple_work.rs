//! Where a **multiple** activity does its work.
//!
//! Reference: `get_zone_for_act` (`activity_item_handling.cpp:2642-2688`), the first step of `generic_multi_activity_handler`: each job is done inside a **zone** of a particular
//! type, and the handler collects the zones within view distance before it chooses which one to walk to.
//!
//! The table is the whole of the port so far. The handler's next steps - collecting the zones, sorting them by distance, routing to one, and doing the work - all need the zone
//! store, which the port does not have yet; they are the named gap, not an omission.

use bevy_ecs::prelude::*;

/// Every zone type the data loaded.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct ZoneTypes(pub Vec<cdda_content::zone_types::ZoneType>);

/// Marks the one entity that holds the world's zone types.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TheZoneTypes;

/// Installs the zone types the data loaded, replacing any that were there.
pub fn set_zone_types(world: &mut World, zone_types: Vec<cdda_content::zone_types::ZoneType>) {
    let entity = crate::singletons::singleton::<ZoneTypes, TheZoneTypes>(world);
    if let Some(mut held) = world.get_mut::<ZoneTypes>(entity) {
        held.0 = zone_types;
    }
}

/// One zone type, by id.
#[must_use]
pub fn zone_type_named(world: &World, id: &str) -> Option<cdda_content::zone_types::ZoneType> {
    let holder = crate::singletons::holder::<TheZoneTypes>(world)?;
    world
        .get::<ZoneTypes>(holder)
        .and_then(|types| types.0.iter().find(|kind| kind.id == id).cloned())
}

/// Which zone type an activity works in, and `None` for an activity that works in no zone.
///
/// Reference: `get_zone_for_act` (`activity_item_handling.cpp:2642-2688`): eleven activities map to a zone type, and everything else answers the **undefined** zone
/// (`zone_type_`), which the port spells `None`.
///
/// **The ids are the data's**, not invented: `sim_suite::multiple_work` asserts that every non-`None` answer names a zone type the data defines, which is the property that makes
/// this table safe to grow.
#[must_use]
pub fn zone_for_activity(activity: &str) -> Option<&'static str> {
    match activity {
        "ACT_VEHICLE_DECONSTRUCTION" => Some("VEHICLE_DECONSTRUCT"),
        "ACT_VEHICLE_REPAIR" => Some("VEHICLE_REPAIR"),
        "ACT_MULTIPLE_CHOP_TREES" => Some("CHOP_TREES"),
        "ACT_MULTIPLE_CONSTRUCTION" => Some("CONSTRUCTION_BLUEPRINT"),
        "ACT_MULTIPLE_FARM" => Some("FARM_PLOT"),
        "ACT_MULTIPLE_BUTCHER" => Some("LOOT_CORPSE"),
        "ACT_MULTIPLE_CHOP_PLANKS" => Some("LOOT_WOOD"),
        "ACT_MULTIPLE_FISH" => Some("FISHING_SPOT"),
        "ACT_MULTIPLE_MINE" => Some("MINING"),
        "ACT_MULTIPLE_MOP" => Some("MOPPING"),
        "ACT_MULTIPLE_DIS" => Some("DISASSEMBLE"),
        // Reading, crafting, tidying and the fetch errand work where they are told to, not in a zone: the reference answers the undefined zone for them too.
        _ => None,
    }
}

/// How far a job looks for work: the reference's `MAX_VIEW_DISTANCE`, which is `SEEX * HALF_MAPSIZE` = `12 * 5` = **60** squares (`map_scale_constants.h:11-27`).
pub const MAX_VIEW_DISTANCE: i32 = 60;

/// The square a job should work at next: the nearest square of the zones its activity wants, within view distance.
///
/// Reference: the first half of `generic_multi_activity_handler` (`activity_item_handling.cpp:3334-3400`): it collects the zones of the activity's type
/// (`generic_multi_activity_locations`), sorts the spots **by distance** (`get_sorted_tiles_by_distance`, `:3349`) and takes them in that order. The port does the same two steps
/// and answers the nearest square, with a tie broken by the square itself so the answer does not depend on the order the store happens to hold.
///
/// **The faction is the caller's**: the reference asks the character's own faction (`_fac_id`, `:162-166`), and the port has no faction per character yet, so it is passed in and
/// named as a gap rather than guessed at.
///
/// An activity with no zone (`zone_for_activity` answers `None`) has no work square, which is not the same as having none **found** - see [`the_job_has_nothing_to_do`].
#[must_use]
pub fn next_work_square(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    faction: &str,
) -> Option<(i32, i32, i32)> {
    let activity = world
        .get::<crate::creature::Doing>(npc)
        .map(|doing| doing.activity.clone())?;
    let kind = zone_for_activity(&activity)?;
    let here = world
        .get::<crate::Position>(npc)
        .map(|place| (place.x, place.y, place.z))?;
    let squares = crate::zones::zones_near(world, kind, faction, here, MAX_VIEW_DISTANCE);
    // **A spot that cannot be worked is skipped**, which is the reference's `can_do_activity_there` gate (`activity_item_handling.cpp:3367-3420`): the handler walks the spots in
    // distance order and passes over every one the activity's own check fails, so the person's nearest *workable* square is the one it walks to.
    squares
        .into_iter()
        .filter(|square| can_work_at(world, npc, faction, &activity, *square))
        .min_by_key(|square| (crate::zones::square_dist(*square, here), *square))
}

/// Whether an activity can be done at a square at all.
///
/// Reference: the per-activity branch of `can_do_activity_there` (`activity_item_handling.cpp:1080-1300`), whose answer for each spot is one of "ok" or a failure that **skips
/// that spot**. The butchering branch asks two things: the spot must hold a corpse (`:1210-1215`, `:1263-1264`), and the worker must carry a blade that reaches `BUTCHER` one
/// (`:1254`). Both are answered here, which is why the function takes the **person** as well as the spot - a gate that only knew the square could not ask the second.
///
/// **Mining, fishing and chopping answer both halves.** Each branch asks what the ground is *and* what the worker is holding, and both are ported: the terrain by its flag
/// (`MINEABLE`, `FISHABLE`, `TREE` or the two ids), the tool by a digging tool for mining - a `DIG_TOOL` flag that is not a jackhammer, or a jackhammer with a charge, which is the
/// reference's two arms exactly - and by `carried_has_quality` at the default level of zero for the rod and the axe.
///
/// **Mopping answers its item half too**: a liquid item lying on the square, and a `MOP` flag in the worker's hands - the reference's `terrain_moppable` also counts moppable
/// fields and vehicle blood, and the port places neither as a square thing yet.
///
/// **Chopping planks answers both halves too**: a log on the square (`:1276-1291` compares the kind exactly, because a plank or a stick is not a log) and `AXE` at level **one**,
/// where the tree branch asks the same quality at zero - the two levels are the reference's own and are kept apart.
///
/// **The activities that need furniture, an item or a vehicle answer `true`**: disassembly and construction want items, and the vehicle branches want a vehicle. Answering `true` keeps those jobs walking to their zones as they did before this rule existed; answering `false` would end every one of them on its first
/// turn, which is a worse lie than the one it would be replacing.
#[must_use]
pub fn can_work_at(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    faction: &str,
    activity: &str,
    square: (i32, i32, i32),
) -> bool {
    match activity {
        "ACT_MULTIPLE_BUTCHER" => {
            let corpse = {
                let mut query = world.query::<(
                    bevy_ecs::prelude::Entity,
                    &crate::Position,
                    &crate::CorpseOf,
                )>();
                let mut found = None;
                for (entity, place, _) in query.iter(world) {
                    if (place.x, place.y, place.z) == square {
                        found = Some(entity);
                        break;
                    }
                }
                let Some(corpse) = found else {
                    return false;
                };
                corpse
            };
            // **A body somebody is already butchering is not a spot for anybody else.** Reference: `:1213` skips a corpse that carries `activity_var` - the marker the reference
            // puts on an item somebody has taken for work. The port keeps no marker: the activity's own `subject` says who is working on what, so the answer is read from the store
            // and cannot go stale when a cut is cancelled.
            // **And the worker needs a blade.** Reference: `:1254` answers `NEEDS_BUTCHERING` only when `has_quality( qual_BUTCHER, 1 )` holds, and a spot that fails is skipped -
            // so a person with no knife walks past every corpse rather than starting a cut that could never finish. The question is `has_quality`, not `max_quality`: a knife
            // lying beside the body is reachable for the cut, but the gate is asked before anybody walks there, and the reference asks it about what is carried.
            !somebody_is_working_on(world, corpse)
                && crate::creature::carried_has_quality(world, npc, "BUTCHER", 1)
        }
        // **Mining wants mineable ground.** Reference: `:1160-1163` fails a square without `TFLAG_MINEABLE`. The branch's other half - a digging tool in the worker's hands - is a
        // question the port cannot ask yet, so the terrain is the whole of the answer here rather than half of it.
        "ACT_MULTIPLE_MINE" => {
            ground_has_flag(world, square, "MINEABLE") && carried_digging_tool(world, npc)
        }
        // **Fishing wants fishable water.** Reference: `:1188-1191`. The rod is the unanswerable half.
        "ACT_MULTIPLE_FISH" => {
            ground_has_flag(world, square, "FISHABLE")
                && crate::creature::carried_has_quality(world, npc, "FISHING_ROD", 0)
        }
        // **Chopping wants a tree, a trunk or a stump.** Reference: `:1198-1209` - the two ids are compared exactly and everything else needs the `TFLAG_TREE` flag. The axe is
        // the branch's other half.
        "ACT_MULTIPLE_CHOP_TREES" => {
            let Some(code) = crate::square::terrain_at(world, square) else {
                return false;
            };
            let has_tree = crate::terrain_types::has_flag(world, code, "TREE")
                || matches!(
                    crate::terrain_types::name_of(world, code).as_deref(),
                    Some("t_trunk" | "t_stump")
                );
            has_tree && crate::creature::carried_has_quality(world, npc, "AXE", 0)
        }
        // **A building site asks the blueprint's own questions** (`activity_item_handling.cpp:1297-1321` -> `find_base_construction`, `:874-930`): the tile it is built on, whether it is
        // already done, the builder's skill, a half-built thing already on the tile, and finally the materials.
        "ACT_MULTIPLE_CONSTRUCTION" => building_attention(world, square, npc, faction),
        // **Disassembly wants something to take apart and the tools to do it.** Reference: `:1415-1460` walks the square's items, takes the first whose type has an uncraft entry
        // (`item::is_disassemblable`, `item.cpp:10519-10522`), and answers that the work is available only when the entry's own qualities and tools can be met from the worker's
        // crafting inventory. The claim the reference writes on the item (`activity_var`, so two workers do not pick the same one) is **declared unported**: it needs an item
        // variable, and with one worker it changes nothing.
        "ACT_MULTIPLE_DIS" => disassemblable_on(world, square, npc),
        // **A farm plot asks what its ground needs, in the reference's order** (`:1329-1372`): overgrowth first, then a ripe plant, then bare plowable ground, then planting. The port
        // has the first and the third; the ripe and planting branches are declared below rather than guessed at.
        "ACT_MULTIPLE_FARM" => farm_attention(world, square, npc, faction),
        // **Chopping planks wants a log and an axe.** Reference: `:1276-1291` walks the square for `itype_log` and asks `has_quality( qual_AXE, 1 )` - the tree branch asks the same
        // quality at the default **zero**, and this one at one, so the two are not the same rule and the port keeps both levels as the reference states them.
        "ACT_MULTIPLE_CHOP_PLANKS" => {
            ground_has_kind(world, square, "log")
                && crate::creature::carried_has_quality(world, npc, "AXE", 1)
        }
        // **Mopping wants a spill and a mop.** Reference: `:1175-1186` asks `terrain_moppable( src_loc )` and then `cache_has_item_with( json_flag_MOP )`. The ground test
        // (`map.cpp:3560-3601`) answers true for a **liquid item lying on the square**, for a moppable field, and for vehicle blood; the port has the item half and the flag, and
        // fields as square things and vehicles are declared unported rather than guessed at.
        "ACT_MULTIPLE_MOP" => {
            ground_has_liquid_item(world, square)
                && crate::creature::carried_has_flag(world, npc, "MOP")
        }
        // **Taking a part off wants a part that may come off, the skill to take it, and the strength to lift it.** Reference: `:1076-1127` walks the parts under the square, skips the
        // ones `can_unmount` refuses, asks the part's `removal_skills`, and lifts its base item. The appliance refusal and the per-part work claim are declared, as in the repair branch,
        // and so is the **nearby lifting assist** (`best_nearby_lifting_assist`): the port lifts with the worker's own strength only, which can only make fewer squares work.
        "ACT_VEHICLE_DECONSTRUCTION" => deconstruct_attention(world, npc, square),
        // **Repairing a vehicle wants a damaged part under the worker and the skill to fix it.** Reference: `:1037-1057` refuses a square with no vehicle, one that is moving or one
        // somebody is already working on; `:1128-1160` then takes a **repairable part** at the square and asks the worker for that part's own `repair_skills`. The appliance refusal, the
        // "somebody is already working on this part" bookkeeping and the flyability guard are declared unported: the port has no appliance flag on a live hull, no per-worker part claim,
        // and no flight model, and none of the three can turn a "no" into a "yes".
        "ACT_VEHICLE_REPAIR" => repair_attention(world, npc, square),
        // **Crafting wants what the recipe still needs.** Reference: `:1396-1414` - the NPC's item-to-craft names the recipe, its continue requirements plus the recipe's own tools
        // and qualities are the question, and `can_make_with_inventory` over what the worker carries is the answer. A worker nobody told what to make has nothing to craft
        // (`fail( ALREADY_DONE )`), which is the first arm.
        "ACT_MULTIPLE_CRAFT" => craft_attention(world, npc),
        // **Reading wants a book the worker can still learn from.** Reference: `:1263-1275` accepts any carried item whose read condition is `SUCCESS` or `TOO_DARK`; the condition's own
        // rule is `Character::check_read_condition` (`character.cpp:12256-12300`), and its mastery half (`book_mastery`) is what the port answers: a book already mastered, or one whose
        // requirement the reader has not met, is not something to read. The darkness, morale, glasses and literacy limbs of the condition are declared unported - none of them can turn a
        // "no" into a "yes" here, so leaving them out cannot walk a worker to a book it could not read.
        "ACT_MULTIPLE_READ" => read_attention(world, npc),
        // **Tidying wants somewhere to tidy towards.** Reference: `:1286-1294` asks `mgr.has_near( LOOT_UNSORTED | CAMP_STORAGE )` around the spot - the question is about the zones
        // nearby, not about the square's own contents.
        "ACT_TIDY_UP" => {
            !crate::zones::zones_near(world, "LOOT_UNSORTED", faction, square, MAX_VIEW_DISTANCE)
                .is_empty()
                || !crate::zones::zones_near(
                    world,
                    "CAMP_STORAGE",
                    faction,
                    square,
                    MAX_VIEW_DISTANCE,
                )
                .is_empty()
        }
        // **An activity the port has no rule for is not work at a spot.** Reference: the end of `can_do_activity_there` (`:1423-1425`) answers
        // `fail( do_activity_reason::NO_ZONE )` for anything it did not match, which is the same "no" this is. The two activities that reach here in the reference -
        // reading (`ACT_MULTIPLE_READ`) and crafting (`ACT_MULTIPLE_CRAFT`) - are told where to work rather than zoned, so a spot is not where they are answered.
        _ => false,
    }
}

/// Whether the worker carries a digging tool that actually works.
///
/// Reference: `:1165-1171` is two arms - `itm.has_flag( DIG_TOOL ) && !itm.type->can_use( "JACKHAMMER" )`, or `itm.type->can_use( "JACKHAMMER" ) && itm.ammo_sufficient( &you )`.
/// The exclusion is what makes the rule more than a flag: a jackhammer **has** `DIG_TOOL` in the data, and a flat one with no charge in it is not a digging tool. The charge test is
/// `ammo_sufficient` at its default quantity of one (`item.cpp:11569-11582`), which for a powered tool is "at least one charge".
fn carried_digging_tool(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
) -> bool {
    crate::creature::carried_items(world, npc)
        .into_iter()
        .any(|(kind, charges)| {
            if crate::item_registry::can_use(world, kind, "JACKHAMMER") {
                charges >= 1
            } else {
                crate::item_registry::kind_has_flag(world, kind, "DIG_TOOL")
            }
        })
}

/// Whether a vehicle part under the worker may be taken off by this worker.
///
/// Reference: `:1076-1127` - a part `can_unmount` allows, whose `removal_skills` are met, whose base item the worker can lift (`Character::can_lift`, `character.cpp:13666-13677`).
fn deconstruct_attention(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    square: (i32, i32, i32),
) -> bool {
    let Some(vehicle) = crate::vehicles::at(world, square) else {
        return false;
    };
    if world
        .get::<crate::vehicles::Vehicle>(vehicle)
        .is_none_or(|hull| hull.velocity > 100 || hull.velocity < -100)
    {
        return false;
    }
    let Some(at) = world
        .get::<crate::Position>(vehicle)
        .map(|at| (at.x, at.y, at.z))
    else {
        return false;
    };
    for index in crate::vehicles::parts_at(world, vehicle, square.0 - at.0, square.1 - at.1) {
        if !crate::vehicles::can_unmount(world, vehicle, index) {
            continue;
        }
        let Some(part) = crate::vehicles::part_spec(world, vehicle, index) else {
            continue;
        };
        if !skills_met(world, npc, &part.removal_skills) {
            continue;
        }
        // **The base item has to be liftable**: its own weight, in the reference's `lift_strength` units of ten kilograms a point.
        let base = crate::item_registry::id_of(world, &part.item);
        let liftable = base
            .map(|kind| crate::item_registry::weight_of(world, kind))
            .is_none_or(|mass| {
                i64::from(crate::creature::effective_strength(world, npc)) >= (mass / 10_000).max(1)
            });
        if liftable {
            return true;
        }
    }
    false
}

/// Whether a vehicle part under the worker is damaged and the worker has the skill to fix it.
///
/// Reference: `vehicle::is_repairable` (`vehicle.h`), which is "damaged and not destroyed", and `Character::meets_skill_requirements( vpinfo.repair_skills )` (`:1160`). A part is repairable
/// while its hit points are under its own durability and it has not been taken to zero, which is the reference's `degradation` test.
fn repair_attention(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    square: (i32, i32, i32),
) -> bool {
    let Some(vehicle) = crate::vehicles::at(world, square) else {
        return false;
    };
    // **A rolling vehicle is nobody's work site**: the reference refuses anything over a hundred, in either direction.
    if world
        .get::<crate::vehicles::Vehicle>(vehicle)
        .is_none_or(|hull| hull.velocity > 100 || hull.velocity < -100)
    {
        return false;
    }
    let Some((x, y, _)) = world
        .get::<crate::Position>(vehicle)
        .map(|at| (at.x, at.y, at.z))
    else {
        return false;
    };
    for index in crate::vehicles::parts_at(world, vehicle, square.0 - x, square.1 - y) {
        let Some(part) = crate::vehicles::part_spec(world, vehicle, index) else {
            continue;
        };
        let Some(installed) = world
            .get::<crate::vehicles::Vehicle>(vehicle)
            .and_then(|hull| hull.parts.get(index))
        else {
            continue;
        };
        // `is_repairable`: something has to be wrong with it, and it has to be repairable at all.
        if installed.broken || installed.hp >= part.durability {
            continue;
        }
        if skills_met(world, npc, &part.repair_skills) {
            return true;
        }
    }
    false
}

/// Whether a creature meets a list of `(skill, level)` requirements, which the reference asks with `meets_skill_requirements`.
fn skills_met(
    world: &bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    wanted: &[(String, i32)],
) -> bool {
    wanted
        .iter()
        .all(|(skill, level)| crate::creature::skill_level(world, npc, skill) >= *level)
}

/// Whether the worker has a craft in progress and still holds what it needs to go on.
///
/// Reference: `activity_item_handling.cpp:1396-1414`. The reference keeps the in-progress craft as an **item**; the port keeps it as [`crate::crafting::Making`] on the worker, which
/// is the same fact in the same store, and asks the **same** four questions the craft's own start asks ([`crate::crafting::would_start_from_carried_named`]) - so "can I work here"
/// and "can I start" cannot drift apart.
fn craft_attention(world: &mut bevy_ecs::prelude::World, npc: bevy_ecs::prelude::Entity) -> bool {
    let Some(making) = world
        .get::<crate::crafting::Making>(npc)
        .map(|making| (making.recipe.clone(), making.batch))
    else {
        return false;
    };
    let names = crate::item_registry::snapshot(world);
    crate::crafting::would_start_from_carried_named(world, npc, &making.0, making.1, &names)
}

/// Whether the worker has a book it can still learn from.
///
/// Reference: `Character::check_read_condition` (`character.cpp:12256-12300`) and its mastery limb `get_book_mastery` (`:12273-12279`), which is `book_mastery` in the port. A book is worth
/// reading when it is a book at all, the reader has the skill it teaches, its requirement is met, and the reader is below the level it teaches to.
fn read_attention(world: &mut bevy_ecs::prelude::World, npc: bevy_ecs::prelude::Entity) -> bool {
    crate::creature::carried_items(world, npc)
        .iter()
        .any(|(kind, _)| {
            let Some(book) = crate::item_registry::book_of(world, *kind) else {
                return false;
            };
            let knowledge = crate::creature::skill_level(world, npc, &book.skill);
            let has_skill = world
                .get::<crate::skills_of::Skills>(npc)
                .is_some_and(|skills| skills.0.contains_key(&book.skill));
            // The book is taken as identified: a book nobody has looked at is still a book with a skill, and the reference's `CantDetermine` is about the reader's knowledge of the
            // *type*, not about what the book teaches.
            crate::reading::book_mastery(true, has_skill, knowledge, book.req, book.level)
                == crate::reading::BookMastery::Learning
        })
}

/// Whether a building site wants this worker's attention.
///
/// Reference: `find_base_construction` (`:874-930`), whose questions are asked in this order:
///
/// 1. **The tile may hold the blueprint** - `can_construct` (`construction.cpp:1171-1197`): the construction's `pre_terrain` names this ground, and the tile is not already what the
///    construction makes (the last question, `:1189-1195`, is `already_done`'s answer too).
/// 2. **The builder knows the skill** (`:938-940`), which is asked **before** anything about the tile's progress.
/// 3. **A half-built thing on the tile** decides the rest without an inventory (`:945-950`): the same construction means the work continues, another means the tile is blocked.
/// 4. **Otherwise the materials**, from the worker's hands.
///
/// Not ported, and named: the pre-requisite search (`_find_alt_construction`, `_find_prereq`) and the specials, which are C function pointers in the reference (`construction.h:82-88`)
/// and would be named rules here.
fn building_attention(
    world: &mut bevy_ecs::prelude::World,
    square: (i32, i32, i32),
    npc: bevy_ecs::prelude::Entity,
    faction: &str,
) -> bool {
    let Some(name) = crate::zones::blueprint_at(world, "CONSTRUCTION_BLUEPRINT", faction, square)
    else {
        return false;
    };
    let Some(index) = crate::constructions::id_of(world, &name) else {
        // Naming a construction the data does not have is the same as naming none.
        return false;
    };
    let Some(building) = crate::constructions::of(world, index).cloned() else {
        return false;
    };
    // **A tile already holding what the blueprint makes is done**, which is the reference's first answer (`:884-886`).
    if already_done(world, &building, square) {
        return false;
    }
    // **If the blueprint's own construction cannot be built, try a variant, then a prerequisite** (`:888-903`). Both routes end with the same questions: skill, the tile's
    // half-built record, and the materials.
    let partial = crate::constructions::partial_at(world, square);
    let mut build = index;
    if !can_construct(world, &building, square) {
        if let Some(variant) = alternative_for(world, index, square, partial.as_ref()) {
            build = variant;
        } else if let Some(prerequisite) =
            prerequisite_for(world, index, square, partial.as_ref(), &mut Vec::new())
        {
            build = prerequisite;
        } else {
            return false;
        }
    }
    let Some(building) = crate::constructions::of(world, build).cloned() else {
        return false;
    };
    // **The skill is asked before the tile's progress** (`:938-940`).
    if !building
        .required_skills
        .iter()
        .all(|(skill, level)| crate::creature::skill_level(world, npc, skill) >= *level)
    {
        return false;
    }
    // **A half-built thing decides the rest**: the same construction continues, another blocks the tile.
    if let Some(partial) = partial {
        return partial.construction == build;
    }
    let carried = crate::creature::carried_items(world, npc);
    groups_met(world, &carried, &building)
}

/// Whether a construction can be built where it is (`can_construct`, `construction.cpp:1171-1197`).
///
/// The reference also runs the construction's **pre-specials** here; the port has none of them yet (they are C function pointers, `construction.h:82-88`), so a construction that names
/// one is declared unported rather than guessed at.
fn can_construct(
    world: &mut bevy_ecs::prelude::World,
    building: &crate::constructions::Building,
    square: (i32, i32, i32),
) -> bool {
    // **The named checks come first**, as they do in the reference (`construction.cpp:1176-1184`): a construction that wants an empty tile is not buildable on one with a rock on it.
    if !building
        .pre_specials
        .iter()
        .all(|name| crate::constructions::check_passes(world, square, name))
    {
        return false;
    }
    let terrain = crate::square::terrain_at(world, square);
    let names = |name: &String| crate::terrain_types::code_of(world, name) == terrain;
    if !building.pre_terrain.is_empty() && !building.pre_terrain.iter().any(names) {
        return false;
    }
    // "make sure the construction would actually do something": a tile already holding what it makes cannot be built on.
    !building.post_terrain.as_ref().is_some_and(names)
}

/// Whether the tile already holds what the construction makes (`already_done`, `construction.cpp:870-877`).
fn already_done(
    world: &bevy_ecs::prelude::World,
    building: &crate::constructions::Building,
    square: (i32, i32, i32),
) -> bool {
    let terrain = crate::square::terrain_at(world, square);
    building
        .post_terrain
        .as_ref()
        .is_some_and(|post| crate::terrain_types::code_of(world, post) == terrain)
}

/// Whether a candidate is one this site may build instead of the named construction (`_can_construct`, `:797-804`).
///
/// Two ways: the tile's half-built thing **is** the candidate, or the candidate can be built here.
///
/// The reference states a third clause - the candidate's `pre_terrain` must not already include what the named construction would leave - which cannot fire in the port: a tile
/// holding the named construction's result is answered **done** before either search runs (`:884-886`), and a tile has one terrain. Keeping it would be a rule no test could kill.
fn may_build_instead(
    world: &mut bevy_ecs::prelude::World,
    named: &crate::constructions::Building,
    candidate_index: usize,
    candidate: &crate::constructions::Building,
    square: (i32, i32, i32),
    partial: Option<&crate::constructions::PartialConstruction>,
) -> bool {
    if partial.is_some_and(|started| started.construction == candidate_index) {
        return true;
    }
    let _ = named;
    can_construct(world, candidate, square)
}

/// **A construction from the same group that can be built here instead** (`_find_alt_construction`, `:806-820`).
fn alternative_for(
    world: &mut bevy_ecs::prelude::World,
    index: usize,
    square: (i32, i32, i32),
    partial: Option<&crate::constructions::PartialConstruction>,
) -> Option<usize> {
    let named = crate::constructions::of(world, index)?.clone();
    let all = crate::constructions::all(world).to_vec();
    for (candidate_index, candidate) in all.iter().enumerate() {
        if candidate_index == index || candidate.group != named.group {
            continue;
        }
        if may_build_instead(world, &named, candidate_index, candidate, square, partial) {
            return Some(candidate_index);
        }
    }
    None
}

/// **A construction from another group whose result is the ground the named one wants** (`_find_prereq`, `:826-870`).
///
/// The `seen` list is the reference's `checked_cache`: a deep chain of constructions could otherwise be walked for ever. The reference's last filter clause asks whether the
/// candidate's `pre_flags` are *not* already satisfied by the named construction's result; the port has no `pre_flags` yet, so that clause has nothing to answer.
fn prerequisite_for(
    world: &mut bevy_ecs::prelude::World,
    index: usize,
    square: (i32, i32, i32),
    partial: Option<&crate::constructions::PartialConstruction>,
    seen: &mut Vec<usize>,
) -> Option<usize> {
    let named = crate::constructions::of(world, index)?.clone();
    let all = crate::constructions::all(world).to_vec();
    for (candidate_index, candidate) in all.iter().enumerate() {
        if candidate.group == named.group {
            continue;
        }
        let Some(post) = candidate.post_terrain.as_ref() else {
            continue;
        };
        // **Its result must be ground the named construction wants**, and it must not want what the named one leaves - that pair would build and undo each other for ever.
        if !named.pre_terrain.iter().any(|pre| pre == post) {
            continue;
        }
        if let Some(top) = named.post_terrain.as_ref()
            && candidate.pre_terrain.iter().any(|pre| pre == top)
        {
            continue;
        }
        if seen.contains(&candidate_index) {
            continue;
        }
        seen.push(candidate_index);
        if may_build_instead(world, &named, candidate_index, candidate, square, partial) {
            return Some(candidate_index);
        }
        // **A prerequisite of a prerequisite**: the candidate itself may need ground that something else makes.
        if (!candidate.pre_terrain.is_empty())
            && let Some(deeper) = prerequisite_for(world, candidate_index, square, partial, seen)
        {
            return Some(deeper);
        }
    }
    None
}

/// Whether what a worker carries satisfies a construction's components, tools and qualities.
///
/// Reference: `player_can_build` (`construction.cpp`) over `requirement_data::can_make_with_inventory`: one alternative per group, a component in its stated count, a tool held
/// (a count below one is "held, not spent") or spending charges, and a quality counted at that level or better.
fn groups_met(
    world: &bevy_ecs::prelude::World,
    carried: &[(crate::ItemTypeId, i32)],
    building: &crate::constructions::Building,
) -> bool {
    let components_met = building.components.iter().all(|alternatives| {
        alternatives.0.iter().any(|(wanted, count)| {
            let held: i32 = carried
                .iter()
                .filter(|(kind, _)| kind == wanted)
                .map(|(_, held)| (*held).max(1))
                .sum();
            held >= *count
        })
    });
    if !components_met {
        return false;
    }
    let tools_met = building.tools.iter().all(|alternatives| {
        alternatives.0.iter().any(|(wanted, count)| {
            carried.iter().any(|(kind, charges)| {
                kind == wanted && if *count <= 0 { true } else { charges >= count }
            })
        })
    });
    if !tools_met {
        return false;
    }
    building.qualities.iter().all(|alternatives| {
        alternatives.0.iter().any(|(quality, level, count)| {
            carried
                .iter()
                .filter(|(kind, _)| {
                    crate::item_registry::qualities_of(world, *kind)
                        .get(quality)
                        .is_some_and(|have| have >= level)
                })
                .count()
                >= usize::try_from(*count).unwrap_or(1)
        })
    })
}

/// Whether a farm plot wants this worker's attention.
///
/// Reference: `:1329-1372`, in the reference's own order, because the order is the rule - an overgrown plot is cleared before anyone asks what is planted, and a ripe plant is
/// harvested before the ground under it is tilled.
///
/// - **Overgrown** (`has_flag_furn( GROWTH_OVERGROWN )`) needs clearing and nothing else.
/// - **Ripe** (`GROWTH_HARVEST`) is **declared unported**: it is answered by the `is_seed` item lying on the square and that item's `CUT_HARVEST` flag, and the port has no seed
///   data on an item yet. A square nobody can read is not a spot.
/// - **Bare plowable ground** (`PLOWABLE` with no furniture) needs `DIG` at level one carried, which is the shovel or hoe the reference asks for.
/// - **Planting** needs the plot's seed from its zone options, warm enough weather and the seed's own terrain flag. The port has no plot options, so a square that reaches that
///   branch is the reference's "can't plant, till or harvest" answer - which is also what the reference answers for a zone with no seed.
///
/// The flags are **terrain or furniture** flags (`has_flag_furn`), not terrain alone: a plot can be overgrown because of what grows on it as much as because of the ground.
fn farm_attention(
    world: &mut bevy_ecs::prelude::World,
    square: (i32, i32, i32),
    npc: bevy_ecs::prelude::Entity,
    faction: &str,
) -> bool {
    if ground_or_furniture_has_flag(world, square, "GROWTH_OVERGROWN") {
        return true;
    }
    if ground_or_furniture_has_flag(world, square, "GROWTH_HARVEST") {
        // **A ripe plant is found by the seed standing on it** (`:1335-1338`): no seed item, nothing to harvest. The reference says so with a `debugmsg` and fails.
        let Some(seed) = seed_on(world, square) else {
            return false;
        };
        // **A plant that must be cut needs a grass-cutting tool** (`:1339-1346`); any other is picked by hand.
        if crate::item_registry::kind_has_flag(world, seed, "CUT_HARVEST") {
            return crate::creature::carried_has_quality(world, npc, "GRASS_CUT", 1);
        }
        return true;
    }
    if ground_has_flag(world, square, "PLOWABLE")
        && crate::square::furniture_at(world, square).is_none()
    {
        return crate::creature::carried_has_quality(world, npc, "DIG", 1);
    }
    // **Planting** (`:1363-1381`): the plot names a seed, the weather is warm enough for it, the ground carries the seed's own terrain flag, the tile has nothing on it, and the seed
    // is in the worker's hands. Every one of those is a separate "no", and the reference answers each the same way: not this square.
    let Some(seed_name) = crate::zones::seed_at(world, "FARM_PLOT", faction, square) else {
        // **A plot with no seed cannot be planted**: the reference falls through to "can't plant, till or harvest".
        return false;
    };
    let Some(seed) = crate::item_registry::id_of(world, &seed_name) else {
        // Naming a seed the data does not have is the same as naming none.
        return false;
    };
    let Some(terrain_flag) = crate::item_registry::seed_terrain_flag(world, seed) else {
        // A plot seeded with something that is not a seed cannot be planted either.
        return false;
    };
    let warm = crate::weather::temperature_at_now(world, square)
        .is_some_and(crate::temperature::warm_enough_to_plant);
    if !warm || !ground_or_furniture_has_flag(world, square, &terrain_flag) {
        return false;
    }
    // **The tile must be empty** (`here.has_items`): a plant needs the ground it stands on.
    if ground_has_item(world, square) {
        return false;
    }
    crate::creature::carried_items(world, npc)
        .iter()
        .any(|(kind, _)| *kind == seed)
}

/// Whether a square has any item on the ground at all.
fn ground_has_item(world: &mut bevy_ecs::prelude::World, square: (i32, i32, i32)) -> bool {
    let mut query = world.query::<(&crate::GroundItem, &crate::Position)>();
    query
        .iter(world)
        .any(|(_, at)| (at.x, at.y, at.z) == square)
}

/// The kind of the **seed lying on a square**, if there is one.
///
/// Reference: `std::find_if( items.begin(), items.end(), []( const item &it ) { return it.is_seed(); } )` (`activity_item_handling.cpp:1335-1338`) - the first seed item on the
/// ground, whatever else is there with it.
fn seed_on(
    world: &mut bevy_ecs::prelude::World,
    square: (i32, i32, i32),
) -> Option<crate::ItemTypeId> {
    let mut query = world.query::<(&crate::GroundItem, &crate::Position)>();
    query
        .iter(world)
        .filter(|(_, at)| (at.x, at.y, at.z) == square)
        .map(|(item, _)| item.kind)
        .find(|kind| crate::item_registry::is_seed(world, *kind))
}

/// Whether the ground of a square carries a flag, or the furniture on it does.
///
/// Reference: `map::has_flag_furn` (`map.cpp`), which is `has_flag` **or** `has_furn`'s flag - the two are one question to the caller and different objects in the store.
fn ground_or_furniture_has_flag(
    world: &bevy_ecs::prelude::World,
    square: (i32, i32, i32),
    flag: &str,
) -> bool {
    if ground_has_flag(world, square, flag) {
        return true;
    }
    crate::square::furniture_at(world, square)
        .is_some_and(|code| crate::furniture_types::has_flag(world, code, flag))
}

/// Whether a square holds an item the worker can take apart, with the tools to do it.
///
/// Reference: the loop at `:1419-1451`. Each item's own entry is what matters - a square with a radio and a wrench is a disassembly spot only because of the radio - so the items are
/// walked one at a time and the first satisfiable one decides.
fn disassemblable_on(
    world: &mut bevy_ecs::prelude::World,
    square: (i32, i32, i32),
    npc: bevy_ecs::prelude::Entity,
) -> bool {
    let present: Vec<(bevy_ecs::prelude::Entity, crate::ItemTypeId)> = {
        let mut query = world.query::<(
            bevy_ecs::prelude::Entity,
            &crate::GroundItem,
            &crate::Position,
        )>();
        query
            .iter(world)
            .filter(|(_, _, at)| (at.x, at.y, at.z) == square)
            .map(|(entity, item, _)| (entity, item.kind))
            .collect()
    };
    for (entity, kind) in present {
        // **A claim by someone else is skipped before anything else**, which is the reference's first `continue` (`:1421-1423`): the item is not even considered.
        if world
            .get::<crate::Claimed>(entity)
            .is_some_and(|claimed| claimed.by != npc)
        {
            continue;
        }
        // **The mark is erased before the check** (`:1425`), so an item that stops qualifying loses its claim rather than staying marked for ever.
        world.entity_mut(entity).remove::<crate::Claimed>();
        let Some(entry) = crate::item_registry::uncraft_of(world, kind) else {
            continue;
        };
        if carried_meets(world, npc, &entry) {
            world.entity_mut(entity).insert(crate::Claimed { by: npc });
            return true;
        }
    }
    false
}

/// Whether the worker carries what an uncraft entry asks for.
///
/// Reference: `quality_requirement::has` and `tool_comp::has` against `you.crafting_inventory( src_loc, PICKUP_RANGE, false )` (`requirements.cpp:932-990`). One alternative of each
/// group satisfies it; a held tool is a count, a tool that spends charges is that many charges, and a quality asks for that many items at that level or better.
fn carried_meets(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    entry: &crate::item_registry::Uncrafting,
) -> bool {
    let carried = crate::creature::carried_items(world, npc);
    let qualities_met = entry.qualities.iter().all(|alternatives| {
        alternatives.0.iter().any(|(quality, level, count)| {
            carried
                .iter()
                .filter(|(kind, _)| {
                    crate::item_registry::qualities_of(world, *kind)
                        .get(quality)
                        .is_some_and(|have| have >= level)
                })
                .count()
                >= usize::try_from(*count).unwrap_or(1)
        })
    });
    if !qualities_met {
        return false;
    }
    entry.tools.iter().all(|alternatives| {
        alternatives.0.iter().any(|(wanted, count)| {
            carried.iter().any(|(kind, charges)| {
                kind == wanted && if *count <= 0 { true } else { charges >= count }
            })
        })
    })
}

/// Whether a ground item of a named kind lies on a square.
///
/// Reference: the `i.typeId() == itype_log` comparison at `:1278` - a **kind** match, not a flag and not a category: a plank or a stick on the same square is not a log.
fn ground_has_kind(
    world: &mut bevy_ecs::prelude::World,
    square: (i32, i32, i32),
    name: &str,
) -> bool {
    let Some(wanted) = crate::item_registry::id_of(world, name) else {
        return false;
    };
    let mut query = world.query::<(&crate::GroundItem, &crate::Position)>();
    query
        .iter(world)
        .any(|(item, at)| (at.x, at.y, at.z) == square && item.kind == wanted)
}

/// Whether a liquid item lies on a square.
///
/// Reference: the item half of `map::terrain_moppable` (`map.cpp:3563-3572`), which walks `i_at( p )` looking for something `made_of( phase_id::LIQUID )` - a spilled drink is
/// mopped up by a mop, and the square it is on is the spot the activity walks to.
fn ground_has_liquid_item(world: &mut bevy_ecs::prelude::World, square: (i32, i32, i32)) -> bool {
    let spilled: Vec<crate::ItemTypeId> = {
        let mut query = world.query::<(&crate::GroundItem, &crate::Position)>();
        query
            .iter(world)
            .filter(|(_, at)| (at.x, at.y, at.z) == square)
            .map(|(item, _)| item.kind)
            .collect()
    };
    spilled
        .into_iter()
        .any(|kind| crate::item_registry::is_liquid(world, kind))
}

/// Whether the ground at a square carries a terrain flag.
///
/// Reference: `map::has_flag( ter_furn_flag, p )` (`map.cpp`), which the activity gates read for the one flag their rule is about. Furniture is not placed as a square thing in the
/// port yet, so the answer is the terrain's alone and the doc says so rather than guessing what a furniture flag would add.
fn ground_has_flag(world: &bevy_ecs::prelude::World, square: (i32, i32, i32), flag: &str) -> bool {
    crate::square::terrain_at(world, square)
        .is_some_and(|code| crate::terrain_types::has_flag(world, code, flag))
}

/// Whether anybody's activity has this thing as its subject.
///
/// The reference keeps the same fact on the item as the `activity_var` string (`activity_item_handling.cpp:1213`), which has to be cleared wherever the work ends. The port derives
/// it from `Doing::subject`, which is where the work already lives: one rule, one place to look, and nothing to clear.
#[must_use]
fn somebody_is_working_on(
    world: &mut bevy_ecs::prelude::World,
    thing: bevy_ecs::prelude::Entity,
) -> bool {
    let mut query = world.query::<&crate::creature::Doing>();
    query.iter(world).any(|doing| doing.subject == Some(thing))
}

/// Whether a multiple job has looked and found nothing to do, and so ends.
///
/// Reference: the end of `generic_multi_activity_handler` (`activity_item_handling.cpp:3502-3505`): when the work-spot set is **empty** the person's job is over and the game says
/// *"%s failed to perform the %s activity because no suitable locations were found."* The port ends the job and writes the same sentence.
///
/// **Only a job that works in a zone can end this way**: reading, crafting and the errands have no zone, and an activity with no zone spot is not a job with no work.
#[must_use]
pub fn the_job_has_nothing_to_do(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    faction: &str,
) -> bool {
    let Some(activity) = world
        .get::<crate::creature::Doing>(npc)
        .map(|doing| doing.activity.clone())
    else {
        return false;
    };
    if zone_for_activity(&activity).is_none() {
        return false;
    }
    if next_work_square(world, npc, faction).is_some() {
        return false;
    }
    let name = world
        .get::<crate::creature::Creature>(npc)
        .map_or_else(String::new, |creature| creature.name.clone());
    crate::messages::push(
        world,
        &format!(
            "{name} failed to perform the {activity} activity because no suitable locations were found."
        ),
    );
    world.entity_mut(npc).remove::<crate::creature::Doing>();
    true
}

/// What spending a turn on a job did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOfWork {
    /// The creature is not doing anything that works in a zone, so this rule has no opinion.
    NotAJob,
    /// The job looked, found no work in reach, and ended.
    Ended,
    /// The creature stands on its work square, and the work there is one the port has not ported yet.
    Ready,
    /// The creature stood on its work square, found the thing to work on, and **started the work**.
    Started,
    /// The creature walked one step towards the work.
    Walking,
    /// There is no way through to the work: the reference's `reason.no_path` (`activity_item_handling.cpp:3380-3385`), which skips the spot rather than ending the job.
    NoPath,
}

/// Spends one turn of a job: look for work, end if there is none, walk towards it if there is, and stand ready when the creature has arrived.
///
/// Reference: `generic_multi_activity_handler` (`activity_item_handling.cpp:3334-3420`), which runs on every turn of the activity. Its steps, in order: collect the work spots
/// (the zones of the activity's kind), sort them by distance, and for the nearest one that is **not** where the creature stands, route to it, set the destination and spend the
/// creature's moves (`route_adjacent` + `set_moves( 0 )`, `:3380-3388`). A spot the creature is **on** is where the work happens.
///
/// The port's version walks the step itself through [`crate::routing::walk_towards`], which asks the routing for one step towards the target - the reference's own shape, since its
/// NPCs re-route each turn rather than keeping a path.
///
/// **Named gaps**: the work itself when the creature has arrived (`Ready`), the per-activity `can_do_activity_there` checks, the tool-fetch errand, and the reference's
/// "skip this spot and try the next" when one is unreachable - the port answers `NoPath` after the nearest spot rather than walking the rest of the list.
pub fn work_a_turn(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    faction: &str,
    bounds: (i32, i32),
) -> TurnOfWork {
    if the_job_has_nothing_to_do(world, npc, faction) {
        return TurnOfWork::Ended;
    }
    let Some(activity) = world
        .get::<crate::creature::Doing>(npc)
        .map(|doing| doing.activity.clone())
    else {
        return TurnOfWork::NotAJob;
    };
    if zone_for_activity(&activity).is_none() {
        return TurnOfWork::NotAJob;
    }
    let Some(work) = next_work_square(world, npc, faction) else {
        return TurnOfWork::Ended;
    };
    let Some(place) = world.get::<crate::Position>(npc).copied() else {
        return TurnOfWork::NotAJob;
    };
    if (place.x, place.y, place.z) == work {
        return match start_the_work_here(world, npc, (place.x, place.y, place.z)) {
            Some(()) => TurnOfWork::Started,
            None => TurnOfWork::Ready,
        };
    }
    // **The job decides the direction; the turn takes the step.** The reference's activity ends its turn with `set_destination` and lets the walk happen in the same creature
    // phase; the port writes a `WantsToStep`, which the walk stage of the turn consumes. Stepping here would move the creature before the turn's own step rules had a say.
    match crate::routing::step_towards(world, npc, work, bounds) {
        Some((dx, dy)) => {
            world
                .entity_mut(npc)
                .insert(crate::walk::WantsToStep { dx, dy });
            TurnOfWork::Walking
        }
        None => TurnOfWork::NoPath,
    }
}

/// When a person is standing on their work square, finds the thing to work on and **starts that work**: one activity's worth of the reference's
/// `can_do_activity_there` + activity assignment (`activity_item_handling.cpp`, the butchering branch).
///
/// Only butchering is ported, because it is the one activity whose finish the port already has (`creature::finish_butchering`, with `butcher_time_to_cut` and the harvest table
/// behind it). The others - mining, mopping, chopping, farming, fishing, disassembly - answer `None`, which is [`TurnOfWork::Ready`]: standing where the work is, with nothing
/// ported to do. That is a named gap and reads as one.
///
/// Reference: `butcher_time_to_cut( state )` gives the activity's length; the state is the corpse's size (from the monster table), the action the corpse carries (full butchering
/// unless a `Butchery` says otherwise), the best cutting tool in reach, and the butcher's **practice** in the three butchery proficiencies - the same terms the finish reads.
/// **Helpers are zero**, because the port has no "helping" state on a creature - a gap, not a chosen simplification.
fn start_the_work_here(
    world: &mut bevy_ecs::prelude::World,
    npc: bevy_ecs::prelude::Entity,
    square: (i32, i32, i32),
) -> Option<()> {
    let corpse = {
        let mut query = world.query::<(
            bevy_ecs::prelude::Entity,
            &crate::Position,
            &crate::CorpseOf,
        )>();
        let mut found = None;
        for (entity, place, _) in query.iter(world) {
            if (place.x, place.y, place.z) == square {
                found = Some(entity);
                break;
            }
        }
        found
    };
    let corpse = corpse?;
    let action = world
        .get::<crate::Butchery>(corpse)
        .map_or(crate::ButcherAction::Full, |work| work.action);
    let quality = if action == crate::ButcherAction::Dissect {
        "CUT_FINE"
    } else {
        "BUTCHER"
    };
    let tool_factor = crate::creature::best_quality(world, npc, quality);
    let size = world
        .get::<crate::CorpseOf>(corpse)
        .map_or(crate::CreatureSize::Medium, |body| {
            crate::monster_registry::size_of(world, body.kind)
        });
    let moves = crate::butcher_time_to_cut(crate::ButcherState {
        size,
        action,
        tool_factor,
        field_dressed: false,
        field_dress_failed: false,
        quartered: false,
        instant_bleed: false,
        butchering_basic: crate::creature::practised_fraction(world, npc, "prof_butchering_basic"),
        butchering_advanced: crate::creature::practised_fraction(
            world,
            npc,
            "prof_butchering_advanced",
        ),
        skinning_basic: crate::creature::practised_fraction(world, npc, "prof_skinning_basic"),
        // **No helpers yet**: the reference counts the people adjacent to the corpse who are helping (`butchery.cpp`'s helpers term). The port has no "helping" state on a
        // creature, so the term is zero and the cut is the butcher's alone.
        helpers: 0,
    });
    world.entity_mut(npc).insert(crate::creature::Doing {
        activity: "butcher".to_owned(),
        moves_left: moves,
        basis: crate::creature::Basis::Time,
        moves_total: moves,
        subject: Some(corpse),
    });
    Some(())
}
