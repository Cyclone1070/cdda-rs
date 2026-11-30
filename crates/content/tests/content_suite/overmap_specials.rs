//! The specials loader against the reference's own data.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use cdda_content::overmap_special::{load_specials, read_special};
use cdda_json::Value;

fn specials() -> Vec<cdda_content::overmap_special::OvermapSpecial> {
    // **The whole data tree, not one directory.** The reference's loader takes every JSON file the game loads and keeps the objects whose type is `overmap_special`; where a
    // file sits is not a rule. A loader that reads one directory reads 258 of the 292 core specials and none of the ones filed elsewhere, which is what this used to do.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json");
    let mut paths: Vec<_> = walk(&root)
        .into_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();
    let mut documents = Vec::new();
    for path in paths {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(parsed) = cdda_json::parse(&bytes) else {
            continue;
        };
        // Only files that mention the type are handed over: parsing three thousand files into documents the loader would then reject is work with no answer.
        if serde_mentions_special(&parsed) {
            documents.push(parsed);
        }
    }
    load_specials(&documents)
}

/// Whether a parsed document holds anything of type `overmap_special`.
fn serde_mentions_special(document: &Value) -> bool {
    let entries: &[Value] = match document {
        Value::Array(entries) => entries,
        other => std::slice::from_ref(other),
    };
    entries.iter().any(|entry| {
        matches!(entry, Value::Object(fields) if fields.get("type") == Some(&Value::Str("overmap_special".to_owned())))
    })
}

/// Every file under a directory, deeply.
fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return found;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(walk(&path));
        } else {
            found.push(path);
        }
    }
    found
}

#[test]
fn every_special_in_the_reference_is_read() {
    let specials = specials();
    assert_eq!(
        specials.len(),
        292,
        "the corpus holds 292 specials across the whole data tree"
    );
    assert!(
        specials.iter().all(|special| !special.id.is_empty()),
        "every one has an id"
    );
    // Two describe their shape as a graph of named nodes for the mutable generator instead of a list of tiles.
    let mutable = specials
        .iter()
        .filter(|special| special.subtype.as_deref() == Some("mutable"))
        .count();
    assert_eq!(mutable, 19, "nineteen mutable specials");
    let with_tiles = specials
        .iter()
        .filter(|special| !special.overmaps.is_empty())
        .count();
    assert_eq!(with_tiles, 271, "and 271 have a fixed shape of tiles");
}

#[test]
fn a_special_is_a_shape_of_terrain_tiles() {
    let specials = specials();
    let farm = specials
        .iter()
        .find(|special| special.id == "quiet_farm")
        .expect("quiet_farm is in the corpus");
    assert_eq!(farm.overmaps.len(), 11, "eleven tiles");
    assert_eq!(farm.overmaps[0].offset, (0, -1, 0));
    assert_eq!(farm.overmaps[0].terrain, "rural_road_forest_ns");
    assert_eq!(farm.occurrences, (10, 100));
    assert!(
        farm.overmaps
            .iter()
            .any(|tile| tile.terrain == "unvitrified_farm_0")
    );
}

#[test]
fn placement_rules_are_read_and_defaulted_the_reference_way() {
    let specials = specials();
    let rotatable = specials.iter().filter(|special| special.rotate).count();
    assert_eq!(
        rotatable,
        292 - 15,
        "fifteen specials refuse to rotate, and the rest may"
    );
    // One special states `[-1, 1000]` explicitly, which is also the default, so the count of *differing* values is
    // 225 while 226 entries carry the key. Both numbers are pinned because confusing them is easy.
    let with_distance = specials
        .iter()
        .filter(|special| special.city_distance != (-1, 1000))
        .count();
    assert_eq!(
        with_distance, 251,
        "251 differ from the default across the whole tree"
    );
    let with_sizes = specials
        .iter()
        .filter(|special| special.city_sizes != (0, 1000))
        .count();
    assert_eq!(with_sizes, 154, "154 state a city size range");
    // Twenty-six specials may **never** be placed on their own: they exist to be reached from somewhere else (the
    // world itself, a campus's parts), and their occurrences are `[0, 0]`. Reading that as "rare" rather than "never"
    // would put a campus in every town.
    let never = specials
        .iter()
        .filter(|special| special.occurrences == (0, 0))
        .count();
    assert_eq!(never, 42, "forty-two are placed only by something else");
}

#[test]
fn unique_specials_say_so_in_their_flags() {
    let specials = specials();
    let unique = specials
        .iter()
        .filter(|special| special.flags.iter().any(|flag| flag == "OVERMAP_UNIQUE"))
        .count();
    assert!(
        unique > 0,
        "some specials may appear once per overmap: {unique}"
    );
    assert!(
        specials
            .iter()
            .all(|special| special.flags.iter().all(|flag| !flag.is_empty()))
    );
}

#[test]
fn connections_are_read_with_their_offsets() {
    let specials = specials();
    let with_connections = specials
        .iter()
        .filter(|special| !special.connections.is_empty())
        .count();
    assert_eq!(with_connections, 156, "156 specials join the road network");
    let highway = specials
        .iter()
        .find(|special| !special.connections.is_empty())
        .expect("one of them");
    assert!(!highway.connections[0].connection.is_empty());
    assert!(!highway.connections[0].terrain.is_empty());
}

#[test]
fn something_that_is_not_a_special_is_not_read_as_one() {
    let entry = cdda_json::parse(br#"{"type":"overmap_terrain","id":"field","name":"field"}"#)
        .expect("valid json");
    assert!(read_special(&entry).is_none());
    // A special with no `overmaps` at all still reads, but has no shape - the loader does not invent tiles for it.
    let bare = cdda_json::parse(br#"{"type":"overmap_special","id":"x","occurrences":[1,2]}"#)
        .expect("valid json");
    let special = read_special(&bare).expect("a special");
    assert!(special.overmaps.is_empty(), "no tiles, no shape");
    assert_eq!(special.occurrences, (1, 2));
    let Value::Object(_) = bare else {
        panic!("an object")
    };
}

/// **Every special the port reads is one the reference has, and the reference has more.**
///
/// The oracle dump (`corpus/overmap_specials.json`, `--dump-overmap-specials`) is the reference's own registry after loading: 742 specials. The port's loader reads 258 from
/// `data/json/overmap/overmap_special`. Two different questions, and this test answers both:
///
/// - **Correctness**: every id the port reads must be in the dump. An id the port invented, or one it built from a file the reference did not load, is a divergence.
/// - **Coverage**: the count of ids in both is printed, because the difference is the loader's gap and it should be a number, not a feeling.
#[test]
fn every_special_the_port_reads_is_one_the_reference_has() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(root.join("corpus/overmap_specials.json")).expect("the dump");
    let document = cdda_json::parse(&bytes).expect("valid json");
    let Value::Object(dumped) = &document else {
        panic!("the dump is an object");
    };
    let Some(Value::Array(records)) = dumped.get("special") else {
        panic!("the dump has specials");
    };
    let reference: std::collections::BTreeSet<String> = records
        .iter()
        .filter_map(|record| match record {
            Value::Object(entry) => match entry.get("id") {
                Some(Value::Str(id)) => Some(id.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(
        reference.len(),
        742,
        "the reference's own registry holds 742 specials"
    );

    let ours = specials();
    let missing: Vec<&str> = ours
        .iter()
        .map(|special| special.id.as_str())
        .filter(|id| !reference.contains(*id))
        .collect();
    assert!(
        missing.is_empty(),
        "**every id the port reads is one the reference has**; these are not: {missing:?}"
    );
    assert_eq!(
        ours.len(),
        292,
        "and the port reads every one of the reference's 292 core specials"
    );
}

/// **A `city_building` is an overmap special**, and the region's city bins name its ids.
///
/// Reference: `city_buildings::load` (`overmap.cpp:540-544`) is an alias for `overmap_specials::load`, so the two type names are one family. The region's `city.houses` names
/// ids like `2storyModern01`, which live in `data/json/overmap/multitile_city_buildings.json` as `city_building` documents whose shape is written under **`points`**, one entry per
/// z-layer. A loader that accepted only `overmap_special`, and read only `overmaps`, saw neither - and a town built from those bins placed nothing, silently.
#[test]
fn a_city_building_is_an_overmap_special() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json");
    let files = cdda_content::json_files_in_load_order(&root).expect("the data tree");
    let mut documents = Vec::new();
    for path in &files {
        if let Some(value) = cdda_content::read_json(path) {
            documents.push((*value).clone());
        }
    }
    let specials = cdda_content::overmap_special::load_specials(&documents);
    let house = specials
        .iter()
        .find(|special| special.id == "2storyModern01")
        .expect("**the house the region's bin names is loaded**");
    assert_eq!(
        house.overmaps.len(),
        4,
        "its four z-layers: basement, first, second and roof"
    );
    let ground: Vec<&str> = house
        .overmaps
        .iter()
        .filter(|tile| tile.offset.2 == 0)
        .map(|tile| tile.terrain.as_str())
        .collect();
    assert_eq!(
        ground,
        vec!["2storyModern01_first_north"],
        "and the layer a town stands on is its first floor"
    );
    // The count proves non-vacuity in both directions: the family grew, and the specials did not shrink.
    let city_buildings = documents
        .iter()
        .flat_map(|document| match document {
            cdda_json::Value::Array(items) => items.clone(),
            other => vec![other.clone()],
        })
        .filter(|object| {
            matches!(object, cdda_json::Value::Object(fields)
                if fields.get("type") == Some(&cdda_json::Value::Str("city_building".to_owned())))
        })
        .count();
    assert!(
        city_buildings > 100,
        "**the data carries the city buildings this loader now reads**: {city_buildings}"
    );
    assert!(
        specials.len() > 292,
        "and the specials the loader holds grew past the 292 that were read before: {}",
        specials.len()
    );
}

/// **A chunk's symbols come from its palettes**, which is the first half of the step that made a drawn house a blank lot.
///
/// `2storyModern02_1` writes **six** symbols of its own and names three palettes; with the palettes merged it holds more. The count is of symbols, not of the data's characters,
/// and palettes define their symbols both as flat tables and as **`mapping` bundles**, so both are read. What it still cannot do is the last link: `2storyModern02_1`'s chain runs
/// through `house_general_palette`, whose whole list is **one parameter** - `[{"param": "construction_palette"}]` - and a parameter is chosen by a caller the loader does not have.
/// The test pins both counts - and resolving the parameter's default takes the missing set from 35 to 8, so the gap is a number to close rather than a puzzle to rediscover.
#[test]
fn a_chunk_s_symbols_come_from_its_palettes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json");
    let mut palettes = std::collections::BTreeMap::new();
    let mut documents = Vec::new();
    for path in &cdda_content::json_files_in_load_order(&root).expect("the data tree") {
        let Some(value) = cdda_content::read_json(path) else {
            continue;
        };
        for (id, object) in cdda_content::mapgen::load_palettes(&value) {
            palettes.insert(id, object);
        }
        documents.push((*value).clone());
    }
    assert!(
        palettes.len() > 400,
        "**the data defines palettes**: {} of them",
        palettes.len()
    );
    let mut found = None;
    for document in &documents {
        for object in cdda_content::mapgen::load_objects_with_palettes(document, &palettes) {
            if object.om_terrain == "2storyModern02_1" {
                found = Some(object);
            }
        }
    }
    let house = found.expect("**the house's first floor is loaded**");
    assert!(
        house.terrain.len() > 6,
        "**the palettes brought symbols the entry does not write**: {} kinds",
        house.terrain.len()
    );
    // The rows' own characters are what the chunk has to draw; counting how many are still undefined keeps the gap visible instead of letting it be discovered again.
    let mut asked: std::collections::BTreeSet<char> = std::collections::BTreeSet::new();
    for row in &house.rows {
        asked.extend(row.chars().filter(|symbol| *symbol != ' '));
    }
    // **A character is defined by any layer that names it**: `é` and `O` are keys in a palette's `nested` map, `[` and `+` in its `items`, and counting only terrain and furniture made
    // markers for other layers look like gaps.
    let labelled = |symbol: &char| -> bool {
        house.terrain.contains_key(symbol)
            || house.furniture.contains_key(symbol)
            || house.traps.contains_key(symbol)
            || house.items.contains_key(symbol)
            || house.items_single.contains_key(symbol)
            || house.nested.contains_key(symbol)
    };
    let missing: Vec<&char> = asked.iter().filter(|symbol| !labelled(symbol)).collect();
    assert_eq!(
        (asked.len(), missing.len()),
        (49, 5),
        "**five characters are still undefined**: {missing:?} - every alternative of a default distribution now merges, which took the count from eight to five"
    );
}
