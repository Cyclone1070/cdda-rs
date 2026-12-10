//! Every content test, in one binary.
//!
//! Cargo gives each file in `tests/` its own binary, and every binary pays the same process startup
//! before a single test runs - measured at about 1.7 seconds each on this machine, which is the
//! dominant cost of the whole suite once there are a hundred and fifty of them. The files are
//! unchanged; this one lists them so the suite runs as a handful of binaries instead of one per file.
//!
//! A case is still named after its file: `frame_diff::the_same_frame_diffs_to_nothing`.

/// A seed mixer for the tests that sample many dice.
///
/// `uniform_int` maps a small engine value to a small answer, and `minstd_rand0`'s first draw from a small seed is small too, so a test that counts `0, 1, 2, ...` and
/// reseeds samples one end of the distribution rather than the chance it means to test. (Measured, on `one_in( 100 )`: counting up fires 1,278 times in 2,000; spread
/// seeds fire the handful the chance promises.) The mixer is Knuth's multiplicative hash, so consecutive attempts land far apart in the engine's state.
#[must_use]
pub fn spread_seed(attempt: u32) -> u32 {
    attempt.wrapping_mul(2_654_435_761).wrapping_add(1)
}

mod activity_types;
mod ammo_effect_registry;
mod ammo_effects;
mod ammo_rules;
mod anatomies;
mod armour;
mod bash_info;
mod body_part_health;
mod body_parts;
mod books;
mod build_check;
mod city_settings;
mod comestibles;
mod constructions;
mod consume_drugs;
mod corpus;
mod crafting;
mod crafting_results;
mod damage_types;
mod deployables;
mod dialogue_members;
mod digest;
mod digest_ids;
mod effect_mods;
mod effects;
mod encumbrance;
mod eocs;
mod event_table;
mod examine_actions;
mod factory;
mod faults;
mod field_spawn;
mod field_spawn_end_to_end;
mod field_spawn_on_level;
mod field_spawn_place;
mod field_turn_by_intensity;
mod field_turn_data;
mod fields;
mod firestarters;
mod forest_biomes;
mod forest_chunk_alignment;
mod forest_chunk_diff;
mod forest_chunk_pair;
mod forest_edge_blend;
mod forest_ground_trace;
mod forest_items;
mod forest_layers;
mod forest_mapgen;
mod forest_neighbours;
mod forest_palette_weights;
mod forest_placeholders_placed;
mod forest_pool_arithmetic;
mod forest_pool_real_dice;
mod forest_pool_real_pipeline;
mod forest_pool_real_tickets;
mod forest_pool_trace;
mod forest_recorded_inputs;
mod forest_region_masks;
mod forest_stage_parity;
mod forest_stage_port_run;
mod forest_stage_triple;
mod forest_terrain_furniture;
mod forest_terrain_furniture_pass;
mod forest_ticket_meaning;
mod forest_trace;
mod frame_diff;
mod frame_dump;
mod generated;
mod groundcover;
mod harvest_defs;
mod holsters;
mod inheritance_corpus;
mod inline_enchantments;
mod item_catalog;
mod item_damage;
mod item_faults;
mod item_flags;
mod item_group_draw;
mod item_groups;
mod item_length;
mod item_melee_parity;
mod item_nutrition;
mod item_pockets;
mod item_techniques;
mod items;
mod limb_scores;
mod link_ups;
mod map_oracle;
mod mapdata;
mod mapgen;
mod mapgen_draw;
mod mapgen_keys;
mod mapgen_members;
mod mapgen_objects;
mod mapgen_place;
mod mapgen_terrains;
mod martial_arts;
mod material_resist;
mod material_vitamins;
mod materials;
mod math_expr;
mod melee_accuracy;
mod mission_types;
mod mod_graph;
mod mods;
mod monster_armour;
mod monster_attack;
mod monster_group_pick;
mod monster_groups;
mod monster_harvest;
mod monsters;
mod mutation_categories;
mod mutations;
mod npc_classes;
mod npc_templates;
mod overmap;
mod overmap_build;
mod overmap_connections;
mod overmap_locations;
mod overmap_specials;
mod overmap_terrain_ids;
mod overmap_world_diff;
mod passable_through;
mod pile_rules;
mod proficiencies;
mod prototype_ids;
mod qualities;
mod recipe_requirements;
mod recipe_skills;
mod recipe_tools;
mod recipes;
mod refusals;
mod resolve_placeholders;
mod rules;
mod snippets;
mod spell_flags;
mod spell_targets;
mod spells;
mod starting_kit;
mod sub_body_parts;
mod temporary_buffs;
mod terrain;
mod thrown_damage;
mod transforms;
mod traps;
mod turret_parts;
mod uncraft;
mod use_action_shapes;
mod use_methods;
mod vehicles;
mod weather;
mod weather_conditions;
mod weather_manager;
mod weather_order;
mod workbenches;
mod zone_types;
mod zones;
mod zones_probe;

mod monster_mending;
mod no_fist;

mod gun_rules;

mod harvest_drop_types;
mod math_values;
mod mutation_activation;
mod parse_memo;
mod shot_rules;
mod weakpoints;
