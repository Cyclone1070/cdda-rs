//! **The damage types, as the data states them**: which are physical and melee-only, which ignore armour, and what each trains.
//!
//! The port reads these flags rather than guessing them from an id: `pure` is `no_resist`, `electric` is not physical, and `bash` is both physical and melee-only. A rule that
//! named a type by string would agree with today's data and drift the day a name changed.

#![allow(clippy::expect_used, clippy::panic)]

fn the_dump() -> cdda_content::damage_types::DamageTypes {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/damage-types.json");
    let text = std::fs::read(&path).expect("the damage type dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::damage_types::load_dump(&value).expect("the dump reads")
}

/// **Every type is read, and the flags are the data's**, not a guess from the name.
#[test]
fn the_flags_are_the_data() {
    let types = the_dump();
    // **Ten types at the pinned tag**, which is fewer than the modern game has and the number the pin actually ships: bash, cut, stab, bullet, acid, electric,
    // heat, cold, biological and pure.
    assert_eq!(types.all.len(), 10, "**the pin ships ten damage types**");
    let of = |id: &str| {
        types
            .all
            .iter()
            .find(|kind| kind.id == id)
            .unwrap_or_else(|| panic!("**{id} is in the data**"))
    };
    let bash = of("bash");
    assert!(
        bash.physical && bash.melee_only,
        "**a blunt blow is physical and melee-only**"
    );
    let pure = of("pure");
    assert!(
        pure.no_resist,
        "**pure ignores armour, which is what no_resist says**"
    );
    let electric = of("electric");
    assert!(!electric.physical, "**a shock is not physical**");
    let cut = of("cut");
    assert!(
        cut.edged,
        "**a cut type is edged, which is the data's word for it**"
    );
}
