//! **The techniques the data gives item types**, as the shield rule reads them.

#![allow(clippy::expect_used, clippy::panic)]

fn the_dump() -> cdda_content::item_techniques::ItemTechniques {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/items/techniques.json");
    let text = std::fs::read(&path).expect("the item technique dump");
    let value = cdda_json::parse(&text).expect("valid json");
    cdda_content::item_techniques::load_dump(&value).expect("the dump reads")
}

/// **A helmet is a shield and a sword is the best one**, and the count proves the dump was read whole.
#[test]
fn the_shields_are_the_data() {
    let types = the_dump();
    assert!(
        types.items.len() > 500,
        "**the data states techniques for hundreds of types, and this read {}**",
        types.items.len()
    );
    let of = |id: &str| {
        types
            .items
            .iter()
            .find(|item| item.id == id)
            .unwrap_or_else(|| panic!("**{id} carries a technique**"))
    };
    assert_eq!(
        of("helmet_riot").techniques,
        vec!["WBLOCK_1".to_owned()],
        "**a riot helmet blocks with the first rank**"
    );
    assert_eq!(
        of("sword_crude").techniques,
        vec!["WBLOCK_1".to_owned()],
        "**a crude sword is worth the first**"
    );
    // **One item in the whole pin carries the third rank**, which is the kind of fact a port invents when it assumes a ladder is populated.
    let third: Vec<&str> = types
        .items
        .iter()
        .filter(|item| item.techniques.iter().any(|name| name == "WBLOCK_3"))
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(
        third,
        vec!["testflames"],
        "**the third rank is the data's one flame test**"
    );
}
