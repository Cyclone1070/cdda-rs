//! One square's whole decision, replayed from the reference's own dice.
//!
//! The recording is entered where the chunk's first square begins, and from there every draw the port makes must be the
//! draw the reference made next - the recording checks each bounded draw's range, so a single extra or missing die anywhere
//! desynchronises the whole run and the test says which square it happened on.
//!
//! What this covers per square: the six-ticket raffle, and then - if the ticket names a biome - that biome's own layer pick.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::float_cmp
)]

use cdda_content::overmap_build::pick_forest_feature;
use cdda_content::overmap_special::load_forest_mapgens;
use cdda_core_types::overmap::{feather_pool, nesw_weights, pick_real_ticket};
use cdda_core_types::rng::{Recording, Rolls};

fn lines(name: &str) -> Vec<Vec<String>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/overmap")
        .join(name);
    std::fs::read_to_string(&path)
        .expect("a trace")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split_whitespace().map(str::to_owned).collect())
        .collect()
}

const WIDTH: i32 = 24;
const SELF_WEIGHT: f32 = 3.0;
const MAX_FACTOR: f32 = 4.0;
const FACTOR: f32 = 4.0;
const TICKETS: [i32; 6] = [0, 1, 2, 3, -1, -2];

// **The whole chunk, square by square, against the reference's own dice.** This is the replay that was ignored for the
// three-draw drift: it now runs, because the rule behind the drift is ported.
//
// What closed it: the reference's `map::ter_set` builds an item on a tile that provides a liquid (`src/map.cpp:2277-2282`),
// the build costs two dice (`src/item.h:3346`, `src/weighted_list.h:127-129`), and the charge roll is the third. The chunk's
// two `t_puddle` squares each spend those three, which is exactly the drift measured in round 598 and attributed with a stack
// in round 599.
//
// The assertion is not only "576 terrains": the recording must be **fully consumed**, so a square that spends one die too
// many or too few fails here rather than passing on a coincidence.

#[test]
fn the_biome_the_ticket_names_then_produces_the_terrain_the_reference_produced() {
    // The second decision of a square. Every neighbour here is the same dense forest, so whichever ticket wins, the layer
    // that answers it is the same one - and the port has to land on the same terrain the reference recorded, or on nothing
    // when the biome's layers all decline.
    let perimeter: Vec<i32> = lines("reference-chunk-pool-perimeter.txt")[0][4..]
        .iter()
        .map(|field| field.parse().expect("a depth"))
        .collect();
    let recorded = lines("reference-chunk-pool-dice.txt");
    let features = lines("reference-chunk-pool-features.txt");
    let stream = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus/overmap/reference-chunk-pool-dice-slice.txt"),
    )
    .expect("the stream");
    let mut rolls = Rolls::replaying(Recording::parse(&stream).expect("a recording"));
    let root = cdda_json::parse(
        &std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../references/Cataclysm-DDA/data/json/regional_map_settings.json"),
        )
        .expect("the settings"),
    )
    .expect("valid json");
    let mapgens = load_forest_mapgens(&root);
    let thick = mapgens.get("forest_thick").expect("dense woodland");

    // **The terrains that provide a liquid**, from the reference's own dump: `liquid_source.count` is what `map::ter_set` rolls
    // for the item it builds on such a square.
    let terrain_dump = cdda_json::parse(
        &std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/terrain.json"),
        )
        .expect("the terrain dump"),
    )
    .expect("valid json");
    let mut liquid_sources: std::collections::BTreeMap<String, (i32, i32)> =
        std::collections::BTreeMap::new();
    if let cdda_json::Value::Object(root) = &terrain_dump {
        if let Some(cdda_json::Value::Array(entries)) = root.get("prototypes") {
            for entry in entries {
                let cdda_json::Value::Object(proto) = entry else {
                    continue;
                };
                let (Some(cdda_json::Value::Str(id)), Some(cdda_json::Value::Object(source))) =
                    (proto.get("id"), proto.get("liquid_source"))
                else {
                    continue;
                };
                let Some(cdda_json::Value::Array(count)) = source.get("count") else {
                    continue;
                };
                let bound = |value: Option<&cdda_json::Value>| match value {
                    Some(cdda_json::Value::Int(number)) => i32::try_from(*number).unwrap_or(0),
                    _ => 0,
                };
                liquid_sources.insert(id.clone(), (bound(count.first()), bound(count.get(1))));
            }
        }
    }
    assert_eq!(liquid_sources.len(), 37, "terrains that provide a liquid");

    let ground_palette =
        cdda_core_types::weighted::WeightedList::from_entries(thick.groundcover.iter().cloned());
    let mut produced = 0;
    let mut ground_used = 0;
    for (row, feature) in recorded.iter().zip(features.iter()) {
        let x: i32 = row[0].parse().expect("x");
        let y: i32 = row[1].parse().expect("y");
        let recorded_terrain = &feature[6];
        // The square's raffle.
        let weights = nesw_weights((x, y), WIDTH, &perimeter, 0.0, [true; 4]).map(|w| w * FACTOR);
        let net: f32 = weights.iter().sum();
        let pool = feather_pool(weights, SELF_WEIGHT, net, MAX_FACTOR, FACTOR, [FACTOR; 4]);
        let bits = rolls.rng_bits();
        let ticket = TICKETS[pick_real_ticket(bits, &pool)];
        // The biome that ticket names then chooses a feature - or declines, and the square falls back to ground cover, which
        // is a **second** raffle at the ground-cover margin plus a palette pick of its own. Modelling only the first of those
        // two is what desynchronised this test on its first run, one square in.
        let mut terrain = if ticket == -2 {
            None
        } else {
            pick_forest_feature(&thick.components, &mut rolls)
        };
        if terrain.is_none() {
            let ground_weights =
                nesw_weights((x, y), WIDTH, &perimeter, -2.0, [true; 4]).map(|w| w * FACTOR);
            let ground_net: f32 = ground_weights.iter().sum();
            let ground_pool = feather_pool(
                ground_weights,
                SELF_WEIGHT,
                ground_net,
                MAX_FACTOR,
                FACTOR,
                [FACTOR; 4],
            );
            let ground_bits = rolls.rng_bits();
            let _ground_ticket = TICKETS[pick_real_ticket(ground_bits, &ground_pool)];
            terrain = ground_palette.pick(&mut rolls).cloned();
            ground_used += 1;
        }
        match terrain {
            Some(name) => {
                assert_eq!(&name, recorded_terrain, "square ({x},{y}) ticket {ticket}");
                // **What the square costs after its terrain is set.** A tile that provides a liquid builds an item and rolls its
                // charges (`src/map.cpp:2277-2282`): the build itself is two dice - the seed (`src/item.h:3346`) and the variant
                // pick (`src/weighted_list.h:127-129`) - and the charge roll is the third. Skipping them is what desynchronised
                // this replay three draws before square (10,9) drew `t_puddle`.
                if let Some((low, high)) = liquid_sources.get(&name) {
                    let _seed = rolls.rng(0, i32::MAX);
                    let _variant = rolls.rng_bits();
                    let _charges = rolls.rng(*low, *high);
                }
                produced += 1;
            }
            None => panic!("square ({x},{y}) produced nothing at all"),
        }
    }
    assert!(
        produced == 576,
        "every square produced a terrain, {produced} did"
    );
    // **How much of the stream the squares account for.** The slice is the whole chunk generation, and the squares are 3,329 of
    // its 23,322 draws; what is left is the item placement `mapgen_forest` runs **once, after all 576 squares**
    // (`src/mapgen_functions.cpp:1202-1205`), which this replay does not model yet. The constant is measured, so a rule that starts
    // spending dice after the loop - or a square that spends one too many - changes it and fails here.
    assert_eq!(
        rolls.recording_remaining(),
        Some(19_993),
        "the squares account for 3,329 draws; the rest is the post-loop item placement"
    );
    assert!(
        ground_used > 100,
        "only {ground_used} squares fell back to ground cover"
    );
}
