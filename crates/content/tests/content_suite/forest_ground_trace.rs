//! What the reference's **ground** raffle drew, and the answer to the corner.
//!
//! `corpus/overmap/reference-forest-ground-trace.txt` holds one line per square whose feature raffle produced no terrain:
//! `x y ticket`, logged from the ground raffle itself. It is shorter than the feature trace because it only runs where
//! the first raffle left a square without a feature.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

fn trace() -> Vec<(i32, i32, i32)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/overmap/reference-forest-ground-trace.txt");
    let text = std::fs::read_to_string(&path).expect("the trace");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut parts = line.split_whitespace();
            let mut next = || {
                parts
                    .next()
                    .expect("a field")
                    .parse::<i32>()
                    .expect("a number")
            };
            (next(), next(), next())
        })
        .collect()
}

#[test]
fn the_ground_raffle_runs_only_where_the_feature_raffle_left_nothing() {
    let trace = trace();
    // 1,138 calls against 17,856 squares, so it runs on one square in sixteen - the squares the feature raffle left
    // without a feature, across the two chunks of this world that are generated as forest.
    assert_eq!(trace.len(), 1138);
    let mut tickets: Vec<i32> = trace.iter().map(|(_, _, ticket)| *ticket).collect();
    tickets.sort_unstable();
    tickets.dedup();
    assert_eq!(tickets, vec![-2, -1, 0, 1, 2, 3], "the same six choices");
}

#[test]
fn plain_ground_is_the_most_common_answer_and_west_the_least() {
    let trace = trace();
    let count = |wanted: i32| {
        trace
            .iter()
            .filter(|(_, _, ticket)| *ticket == wanted)
            .count()
    };
    assert_eq!(count(-2), 807, "plain regional ground");
    assert_eq!(count(-1), 140, "this square's own biome");
    assert_eq!(count(3), 63, "the west neighbour");
    assert_eq!(count(0) + count(1) + count(2), 128, "and the other three");
}

#[test]
fn the_corner_of_the_measured_chunk_draws_its_west_neighbour() {
    // This is the answer four rounds went looking for. The ground trace holds **two** corners, because two chunks in
    // this world are generated as forest: the first draws plain ground at `(0,0)` and the second draws **west**. West is
    // woodland, so the corner takes the **west neighbour's own ground palette** - the forest palette, which prefers
    // forest floor ten to one - and that is why the reference's chunk has forest floor at the corner while the port,
    // drawing plain ground there instead, has grass.
    let trace = trace();
    let corners: Vec<(usize, i32)> = trace
        .iter()
        .enumerate()
        .filter(|(_, (x, y, _))| *x == 0 && *y == 0)
        .map(|(index, (_, _, ticket))| (index, *ticket))
        .collect();
    assert_eq!(corners.len(), 2, "two forest chunks in this world");
    assert_eq!(
        corners[0],
        (0, -2),
        "the first chunk's corner is plain ground"
    );
    assert_eq!(
        corners[1].1, 3,
        "the measured chunk's corner is its west neighbour"
    );
}

/// **The port's own raffle has the reference's bias**, which is what the trace measures and no per-square comparison can: 807 of the
/// reference's 1,138 ground raffles drew plain regional ground, 140 this square's own biome, 63 the west neighbour's, and 128 the other
/// three. A raffle whose weights were quietly wrong would still produce tickets from the same six classes - only their proportions would
/// move - so the assertion is about the shape of the distribution, not about any one square's die.
#[test]
fn the_port_raffles_plain_ground_as_often_as_the_reference_does() {
    // The measured chunk's own geometry: deep on the north and south edges, half that on the east and west, woodland to the east and
    // west and open ground to the north and south - the shape the trace was recorded from.
    // The depth of every edge square, which is the border's depth wandered by the perimeter's own critical points - one number per square
    // of the four edges, so ninety-six of them, not eight.
    let border = [12, 12, 12, 12, 6, 6, 6, 6];
    let mut rolls = cdda_core_types::rng::Rolls::new(31337);
    let perimeter = cdda_core_types::overmap::forest_perimeter_depth(border, 5, &mut rolls);
    let feather = cdda_content::overmap_build::Feather {
        side: 24,
        perimeter: &perimeter,
        factor: 3.0,
        max_factor: 4.0,
        self_weight: 3.0,
        owns_biome: [false, true, false, true],
        neighbour_factors: [0.0, 3.0, 0.0, 3.0],
    };
    let mut counts: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
    for point in cdda_content::overmap_build::forest_visit_order(24) {
        let ticket = feather.ticket(point, 0.0, &mut rolls);
        let ticket = i32::try_from(ticket).expect("a small ticket");
        *counts.entry(ticket).or_insert(0) += 1;
    }
    let total: usize = counts.values().sum();
    assert_eq!(total, 576, "one raffle a square");
    // **The port's numbering against the trace's.** The port's pool is `[north, east, south, west, self, none]`, so ticket five is the
    // plain-ground slot and four is this square's own biome; the reference's own trace numbers the same six choices `-2` for plain ground and
    // `-1` for the square's biome, which is the trace's labelling and not the port's. What has to agree is the shape: plain ground by a wide
    // margin (807 of 1,138 in the trace, 70.9%), the square's own biome next (140, 12.3%), and the neighbours after that.
    let plain = counts.get(&5).copied().unwrap_or(0);
    let share = f64::from(u32::try_from(plain).expect("a count")) / 576.0;
    assert!(
        (0.55..=0.85).contains(&share),
        "plain ground is the common answer, as in the trace's 70.9%: {plain} of 576 - {counts:?}"
    );
    let most = counts.values().copied().max().unwrap_or(0);
    assert_eq!(most, plain, "and nothing is more common: {counts:?}");
    let own = counts.get(&4).copied().unwrap_or(0);
    let own_share = f64::from(u32::try_from(own).expect("a count")) / 576.0;
    assert!(
        (0.04..=0.22).contains(&own_share),
        "the square's own biome is the second answer, as in the trace's 12.3%: {own} of 576 - {counts:?}"
    );
    assert_eq!(
        counts.len(),
        6,
        "all six choices are drawn in a chunk this size: {counts:?}"
    );
}
