//! The furniture workbenches: their speed multiplier and what they can hold.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::float_cmp
)]

/// **The furniture workbenches.** Reference: `furn_workbench_info` (`mapdata.h:141-150`), whose `multiplier`, `mass` and `volume` the craft speed reads.
/// **24 benches** are in the data, and `f_fake_bench_hands` is what a craft in the open leans on: 1.0 at 5,000 g and 10,000 ml.
#[test]
fn a_workbench_carries_its_speed_and_what_it_can_hold() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/workbenches.json");
    let text = std::fs::read_to_string(&path).expect("the workbench dump is in the corpus");
    let benches = cdda_content::workbenches::read_workbenches(&text).expect("the benches load");
    assert_eq!(
        benches.len(),
        24,
        "the data's own count of furniture workbenches"
    );
    let fake = benches
        .iter()
        .find(|bench| bench.id == "f_fake_bench_hands")
        .expect("the fake bench is in the dump");
    assert!(
        (fake.multiplier - 1.0).abs() < 1e-6,
        "a floor is one: {}",
        fake.multiplier
    );
    assert_eq!(fake.mass_grams, 5_000, "the mass it charges nothing for");
    assert_eq!(fake.volume_ml, 10_000, "the volume it charges nothing for");
}
