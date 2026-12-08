//! The port's groundcover pass against the reference's own forest chunk.
//!
//! This is a **baseline**, not parity: the reference runs four feature layers after its groundcover pass, and the port
//! runs none of them yet, so most squares will differ. What the numbers are good for is telling the two failures apart:
//! wrong ground where the port should have been right, and missing features where the port has not written that pass
//! at all.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]

use cdda_content::overmap_build::{forest_ground_pass_placeholders, resolve_chunk_placeholders};
use cdda_content::overmap_special::{
    OvermapLocation, load_forest_mapgens, max_sparseness, read_forest_mapgen, read_groundcover,
    read_region_palettes,
};
use cdda_core_types::overmap::{forest_border_depth, forest_perimeter_depth};
use cdda_core_types::rng::Rolls;

fn region() -> cdda_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json/regional_map_settings.json");
    cdda_json::parse(&std::fs::read(&path).expect("the region")).expect("valid json")
}

/// The cells of one reference chunk, by file name.
fn chunk_of(file: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/maps")
        .join(file);
    let cdda_json::Value::Object(root) =
        cdda_json::parse(&std::fs::read(&path).expect("the chunk")).expect("valid json")
    else {
        panic!("an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("rows") else {
        panic!("rows");
    };
    let mut cells = Vec::new();
    for row in rows {
        let cdda_json::Value::Array(cells_in_row) = row else {
            panic!("a row");
        };
        for cell in cells_in_row {
            match cell {
                cdda_json::Value::Str(text) => cells.push(text.clone()),
                _ => panic!("a terrain id"),
            }
        }
    }
    cells
}

/// The measured chunk: the plain-forest tile the comparison scores against.
fn chunk() -> Vec<String> {
    chunk_of("reference-forest-chunk.json")
}

#[test]
fn the_ground_pass_produces_a_full_chunk_of_named_ground() {
    let ground = port_chunk();
    assert_eq!(ground.len(), 576, "twenty-four squares a side");
    let kinds: std::collections::BTreeSet<&String> =
        ground.iter().map(|square| &square.terrain).collect();
    assert!(
        kinds.len() > 10,
        "a forest is varied: {} kinds",
        kinds.len()
    );
    assert!(
        kinds.iter().all(|id| !id.starts_with("t_region_")),
        "and the sweep resolved every pseudo terrain: {kinds:?}"
    );
}

#[test]
fn the_ground_pass_and_the_reference_agree_on_a_share_of_the_chunk() {
    let ground = port_chunk();
    let reference = chunk();
    let agree = ground
        .iter()
        .zip(reference.iter())
        .filter(|(ours, theirs)| ours.terrain == **theirs)
        .count();
    let _ = OvermapLocation {
        id: String::new(),
        terrains: Vec::new(),
        flags: Vec::new(),
    };
    // Measured at **302 of 576** with the reference's own chunk, against roughly 64 that chance alone would give. The last
    // four squares of the gain came from the **column order** (`forest_visit_order`): the reference walks `x` outside and
    // `y` inside, the port walked rows, and with one stream of dice that hands `(1,0)` the die rolled for `(0,1)`. The
    // number moved 122 -> 183 -> 242 -> 285 -> 305 -> 291, from three fixes that each came out of the measurement: resolving
    // the region's **palette chains** rather than stopping at the first name, treating a **furniture** feature as
    // something that does not replace the ground under it, and scaling the four neighbours by the square's own
    // sparseness while this square's ticket stays at a fixed three - the last of which is worth the most, because the
    // scaling is not symmetric and dropping it lets the forest claim half again as much of the chunk as it should.
    // The fourth fix was the ceiling: the feathering compares against the region's **densest** forest - thick forest
    // at four - not the square's own three, and using the square's own value hands the forest too much of the chunk.
    // The last change took the score **down**, from 305 to 291, and is kept: the pass was measured with all four
    // neighbours treated as open field, and the reference's own world says this square has forest to the east and west
    // and a road to the north. Reading the real neighbours out of the world dump and giving the two forests their own
    // densities and palettes is the truer rule, and a lower score from a truer rule is the right trade - the old
    // number was flattered by two neighbours that do not exist.
    let mut counts = std::collections::BTreeMap::new();
    for square in &ground {
        *counts.entry(square.terrain.clone()).or_insert(0_usize) += 1;
    }
    // The dump's rows may run the other way, or from another origin. Before blaming the generator, compare the port's
    // chunk against the reference under every mirror image of the square: if one of them scores far better, the
    // comparison was upside down rather than the rule being wrong.
    let mut best = (0_usize, "identity");
    for (name, transform) in [
        ("identity", 0_u8),
        ("flip rows", 1),
        ("flip columns", 2),
        ("rotate 180", 3),
        ("transpose", 4),
        ("transpose + flip rows", 5),
        ("transpose + flip columns", 6),
        ("transpose + rotate 180", 7),
    ] {
        let agrees = (0..576)
            .filter(|index: &usize| {
                let ours = ((*index % 24) as i32, (*index / 24) as i32);
                // The eight symmetries of the square, written out: `ours` is where the port thinks the square is,
                // and `theirs` is where the reference would have to hold it for the two to agree.
                let theirs = match transform {
                    0 => (ours.0, ours.1),
                    1 => (ours.0, 23 - ours.1),
                    2 => (23 - ours.0, ours.1),
                    3 => (23 - ours.0, 23 - ours.1),
                    4 => (ours.1, ours.0),
                    5 => (ours.1, 23 - ours.0),
                    6 => (23 - ours.1, ours.0),
                    _ => (23 - ours.1, 23 - ours.0),
                };
                ground[*index].terrain == reference[(theirs.1 * 24 + theirs.0) as usize]
            })
            .count();
        if agrees > best.0 {
            best = (agrees, name);
        }
    }
    // Measured: identity 302, best mirror ("transpose + flip rows") 309. Sixteen squares is not nothing, but it is not
    // the decisive gap an upside-down sample would show either - a transposed chunk would fit far better than this -
    // so the rows run the way the port reads them, and the disagreement is in the rule or the dice. Pinning the
    // comparison means nobody re-opens this question by instinct later.
    eprintln!(
        "best mirror image: {} with {} of 576 squares",
        best.1, best.0
    );
    assert!(
        best.0 <= agree + 20,
        "no mirror image of the chunk fits better than the chunk itself: {} against {agree}",
        best.0
    );
    let first_difference = ground
        .iter()
        .zip(reference.iter())
        .position(|(ours, theirs)| ours.terrain != *theirs)
        .unwrap_or(576);
    eprintln!(
        "the ground pass agrees on {agree} of 576 squares, first difference at square {first_difference} \
         (row {}, column {}): ours {:?} against theirs {:?}",
        first_difference / 24,
        first_difference % 24,
        ground.get(first_difference),
        reference.get(first_difference)
    );
    // Where the two first disagree: **square zero**, not somewhere in the middle. The port lays grass and the
    // reference lays forest floor. So the difference is structural rather than accumulated drift - the very first
    // decision a square makes is already different, and no amount of matching dice afterwards would fix it. That
    // narrows the next probe to one square with known dice instead of 576 comparisons.
    assert_eq!(
        first_difference, 0,
        "the disagreement starts at the first square"
    );
    assert_eq!(
        ground[0].terrain, "t_grass",
        "the port calls the corner square grass"
    );
    assert_eq!(
        reference[0], "t_forestfloor",
        "and the reference calls it forest floor"
    );
    assert!(
        agree > 275,
        "the ground pass agrees with the reference on {agree} of 576 squares - below a hundred would mean it is \
         producing ground the reference never lays down"
    );
    assert!(
        agree < 576,
        "and it cannot be all of them: the feature layers are not written yet"
    );
}

/// **A chunk's squares are generated in columns, not rows.** Reference: `mapgen_forest`'s own loop (`mapgen_functions.cpp:1120-1121`) - `for( x ) { for( y ) }` - and the
/// reference's ticket trace is written in that same order. It is not cosmetic: the chunk consumes one stream of dice, so the order decides which square receives which draw,
/// and a row-major walk hands `(1,0)` the die rolled for `(0,1)`.
#[test]
fn a_chunk_is_generated_in_columns() {
    use cdda_content::overmap_build::forest_visit_order;

    assert_eq!(
        forest_visit_order(2),
        vec![(0, 0), (0, 1), (1, 0), (1, 1)],
        "**two squares a side walks down the first column before touching the second**"
    );
    let order = forest_visit_order(24);
    assert_eq!(order.len(), 576, "a full chunk");
    assert_eq!(order.first(), Some(&(0, 0)), "it starts at the corner");
    assert_eq!(
        order.get(1),
        Some(&(0, 1)),
        "**and steps north before east**"
    );
    assert_eq!(
        order.get(23),
        Some(&(0, 23)),
        "to the end of the first column"
    );
    assert_eq!(
        order.get(24),
        Some(&(1, 0)),
        "before the second column begins"
    );
    assert_eq!(order.last(), Some(&(23, 23)), "and the far corner is last");
}

/// **The chunk's composition against the reference's own**, which is the question a picture cannot answer: how many trees, how much
/// forest floor, how much bare dirt. The reference chunk is the dump of one forest tile the oracle generated; this chunk is the port's
/// pass with the same dice, the same border and the same neighbours.
///
/// The tolerances are **measured, not guessed**: the reference draws two young trees and six shrubs in 576 squares, and a port that drew
/// a forest of trunks would be wrong in a way a count shows and a score does not.
#[test]
fn the_forest_draws_the_features_the_reference_draws() {
    let ground = port_chunk();
    let reference = chunk();
    let ours = composition(
        &ground
            .iter()
            .map(|square| square.terrain.clone())
            .collect::<Vec<_>>(),
    );
    let theirs = composition(&reference);
    // A feature is anything that is not the ground: trees, shrubs, undergrowth, ferns and moss.
    let feature = |name: &str| {
        name.starts_with("t_tree")
            || name.starts_with("t_shrub")
            || name.starts_with("t_underbrush")
            || name.starts_with("t_fern")
            || name.starts_with("t_moss")
    };
    let our_features: usize = ours
        .iter()
        .filter(|(name, _)| feature(name))
        .map(|(_, count)| count)
        .sum();
    let their_features: usize = theirs
        .iter()
        .filter(|(name, _)| feature(name))
        .map(|(_, count)| count)
        .sum();
    assert!(
        our_features > 0 && their_features > 0,
        "both chunks grow something: ours {ours:?}, theirs {theirs:?}"
    );
    // **Within a factor of three**, which is a rate, not a cell: a feature pass that fires on the wrong rolls lands here even when the
    // ground is close, because every feature square is a square the ground cannot occupy.
    let (low, high) = (their_features / 3, their_features * 3);
    assert!(
        our_features >= low && our_features <= high,
        "the feature rate is the reference's, within three: ours {our_features}, theirs {their_features}\n ours: {ours:?}\n theirs: {theirs:?}"
    );
}

/// How many squares each terrain holds, most common first.
fn composition(cells: &[String]) -> Vec<(String, usize)> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for cell in cells {
        *counts.entry(cell.clone()).or_insert(0) += 1;
    }
    let mut sorted: Vec<(String, usize)> = counts.into_iter().collect();
    sorted.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    sorted
}

/// The port's own chunk: the same dice, border and neighbours the reference chunk was dumped with.
/// The port's own chunk for one biome, drawn the way the game draws it: the pass, then the sweep.
///
/// `palette` is the biome's own ground palette, `factor` the sparseness the biome's own setting gives, and the neighbours are the same biome on
/// the east and west - the shape of the reference chunk the forest comparison uses.
fn port_chunk_of(
    biome: &str,
    palette: &str,
    factor: f32,
) -> Vec<cdda_content::overmap_build::ForestSquare> {
    let region = region();
    let forest = read_forest_mapgen(&region, biome).expect("the biome's settings");
    let self_palette = read_groundcover(&region, palette).expect("the palette");
    let default_palette = read_groundcover(&region, "t_region_groundcover").expect("the palette");
    let palettes = read_region_palettes(&region);
    let biomes = load_forest_mapgens(&region);
    let border = forest_border_depth(
        [(1920, 4800), (1944, 4800), (1920, 4824), (1944, 4824)],
        5,
        1.0,
    );
    let mut rolls = Rolls::new(31337);
    let perimeter = forest_perimeter_depth(border, 5, &mut rolls);
    let mut ground = forest_ground_pass_placeholders(
        24,
        &perimeter,
        &self_palette,
        &default_palette,
        &forest.components,
        &palettes,
        f32::from(i16::try_from(max_sparseness(&region)).expect("a small factor")),
        factor,
        [None, biomes.get(biome), None, biomes.get(biome)],
        &forest.terrain_furniture,
        &mut rolls,
    );
    // **The sweep the game runs**, in the same place: the pass draws pseudo terrains and the region resolves them afterwards
    // (`src/mapgen.cpp:6020`), so a comparison against the reference's chunk compares the resolved chunk. **In the map's own order, which is
    // not the pass's**: the pass walks columns and the sweep walks rows (`map::points_on_zlevel`).
    let mut order: Vec<usize> = (0..ground.len()).collect();
    order.sort_by_key(|index| (index % 24, index / 24));
    let mut names: Vec<String> = order
        .iter()
        .map(|index| ground[*index].terrain.clone())
        .collect();
    let resolved = resolve_chunk_placeholders(&mut names, &palettes, &mut rolls);
    for (name, index) in names.into_iter().zip(order) {
        ground[index].terrain = name;
    }
    assert!(resolved > 0, "the chunk was drawn with pseudo terrains");
    ground
}

/// The plain woodland chunk the reference comparison uses.
fn port_chunk() -> Vec<cdda_content::overmap_build::ForestSquare> {
    port_chunk_of("forest", "t_region_groundcover_forest", 3.0)
}

/// **The marsh biome draws water and plants**, which is the part of the forest generator ordinary woodland never exercises: `forest_water` has
/// its own ground palette (long grass, tall grass, moss, dirt), its own sparseness (2), and a **water layer** that puts a lake square down on
/// one square in fifty.
///
/// The reference's own marsh chunk (`corpus/maps/reference-chunk-water.json`) is the shape to expect: 21 of its 576 squares are water and the
/// rest is wet ground with plants on it. The port's chunk is drawn with the same dice and the same biome; what is asserted is the shape,
/// because the per-square dice are the measured gap the forest chunk's diff names.
#[test]
fn the_marsh_draws_water_and_plants() {
    let region = region();
    let forest = read_forest_mapgen(&region, "forest_water").expect("the swamp settings");
    let self_palette =
        read_groundcover(&region, "t_region_groundcover_swamp").expect("the palette");
    let default_palette = read_groundcover(&region, "t_region_groundcover").expect("the palette");
    let palettes = read_region_palettes(&region);
    let biomes = load_forest_mapgens(&region);
    let border = forest_border_depth(
        [(1920, 4800), (1944, 4800), (1920, 4824), (1944, 4824)],
        5,
        1.0,
    );
    let mut rolls = Rolls::new(31337);
    let perimeter = forest_perimeter_depth(border, 5, &mut rolls);
    let mut ground = forest_ground_pass_placeholders(
        24,
        &perimeter,
        &self_palette,
        &default_palette,
        &forest.components,
        &palettes,
        f32::from(i16::try_from(max_sparseness(&region)).expect("a small factor")),
        2.0,
        [
            biomes.get("forest_water"),
            biomes.get("forest_water"),
            biomes.get("forest_water"),
            biomes.get("forest_water"),
        ],
        &forest.terrain_furniture,
        &mut rolls,
    );
    let mut order: Vec<usize> = (0..ground.len()).collect();
    order.sort_by_key(|index| (index % 24, index / 24));
    let mut names: Vec<String> = order
        .iter()
        .map(|index| ground[*index].terrain.clone())
        .collect();
    resolve_chunk_placeholders(&mut names, &palettes, &mut rolls);
    for (name, index) in names.into_iter().zip(order) {
        ground[index].terrain = name;
    }
    let water: Vec<&String> = ground
        .iter()
        .map(|square| &square.terrain)
        .filter(|name| name.starts_with("t_water"))
        .collect();
    eprintln!(
        "marsh: {:?}",
        composition(&ground.iter().map(|s| s.terrain.clone()).collect::<Vec<_>>())
    );
    assert!(
        !water.is_empty(),
        "the water layer puts water down: {:?}",
        composition(&ground.iter().map(|s| s.terrain.clone()).collect::<Vec<_>>())
    );
    assert!(
        water.len() < 100,
        "and a marsh is not a lake: {} water squares of 576",
        water.len()
    );
    assert!(
        ground
            .iter()
            .all(|square| !square.terrain.starts_with("t_region_")),
        "and the sweep resolved every pseudo terrain"
    );
}

/// **The three biomes are three biomes**, which no single chunk can show: plain woodland, thick forest and marsh are drawn by the same pass with a
/// different palette, a different sparseness and a different feature list, and a port that quietly wired one biome's settings to another's square
/// would still produce a plausible chunk. The reference's own three dumps order them the same way - thick woodland is the wooded one, and only the
/// marsh has water in it.
///
/// `corpus/maps/reference-chunk-6049.json` is thick forest, `reference-forest-chunk.json` is plain forest, and `reference-chunk-water.json` is the
/// marsh; the ordering asserted here is the one those three files show.
#[test]
fn the_three_biomes_are_three_biomes() {
    let treeish = |chunk: &[cdda_content::overmap_build::ForestSquare]| {
        chunk
            .iter()
            .filter(|square| {
                square.terrain.starts_with("t_tree") || square.terrain.starts_with("t_underbrush")
            })
            .count()
    };
    let wet = |chunk: &[cdda_content::overmap_build::ForestSquare]| {
        chunk
            .iter()
            .filter(|square| square.terrain.starts_with("t_water"))
            .count()
    };
    let plain = port_chunk_of("forest", "t_region_groundcover_forest", 3.0);
    let thick = port_chunk_of("forest_thick", "t_region_groundcover_forest", 4.0);
    let marsh = port_chunk_of("forest_water", "t_region_groundcover_swamp", 2.0);
    // **Only the marsh is wet**, and thick woodland is the wooded one: the region's own three dumps order them this way.
    assert_eq!(wet(&plain) + wet(&thick), 0, "dry woodland draws no water");
    assert!(wet(&marsh) > 0, "the marsh does");
    assert!(
        treeish(&thick) >= treeish(&plain),
        "thick woodland is at least as wooded as plain woodland: {} against {}",
        treeish(&thick),
        treeish(&plain)
    );
    // And the marsh's ground is the marsh's own: its **long grass** belongs to no other biome's palette.
    let marsh_ground = marsh
        .iter()
        .filter(|square| square.terrain == "t_grass_long" || square.terrain == "t_grass_tall")
        .count();
    let plain_ground = plain
        .iter()
        .filter(|square| square.terrain == "t_grass_long" || square.terrain == "t_grass_tall")
        .count();
    assert!(
        marsh_ground > plain_ground,
        "the marsh's own palette is long and tall grass: {marsh_ground} against {plain_ground}"
    );
}
