//! **Which limb a block is made with, and what that limb is worth.**
//!
//! Reference: `anatomy::select_blocking_part` (`anatomy.cpp:258-318`): every part whose adjusted `block` score is not zero is a candidate **weighted by that score**, and a
//! part is only kept when the stance permits its kind - an arm needs `can_arm_block`, a leg `can_leg_block`, anything else `can_nonstandard_block`. `Character::block_hit`
//! then **multiplies the score by the chosen part's own block figure** (`melee.cpp:2082`), which is why two arms of different health block differently.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy_ecs::prelude::*;

fn styles_of(value: &cdda_json::Value) -> Vec<cdda_content::martial_arts::Style> {
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump is an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("styles") else {
        panic!("the dump holds styles");
    };
    rows.iter()
        .filter_map(|row| match row {
            cdda_json::Value::Object(object) => cdda_content::martial_arts::read_style(object),
            _ => None,
        })
        .collect()
}

/// A part with one limb type and a block figure.
fn part(id: &str, kind: &str, figure: f32) -> cdda_sim::hit_location::BodyPart {
    cdda_sim::hit_location::BodyPart {
        id: id.to_owned(),
        name: id.to_owned(),
        limb_scores: vec![
            ("block".to_owned(), figure, figure),
            ("lift".to_owned(), 0.5, 0.5),
        ],
        limb_types: vec![(kind.to_owned(), 1.0)],
        primary_limb_type: Some(kind.to_owned()),
        base_hp: 60,
        hp_cur: 60,
        hp_max: 60,
        encumbrance_threshold: 6,
        encumbrance_limit: 100,
        ..cdda_sim::hit_location::BodyPart::default()
    }
}

fn a_world() -> (World, Entity) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let mut world = World::new();
    cdda_sim::martial_arts::install(
        &mut world,
        &cdda_content::martial_arts::Styles {
            all: styles_of(&value),
        },
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![part("arm_l", "arm", 0.8), part("arm_r", "arm", 0.4)],
    });
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Strength { base: 8 });
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 3);
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_aikido"
    ));
    (world, me)
}

/// **The limb is drawn by its own block score, and the score is multiplied by it.**
#[test]
fn the_limb_is_drawn_by_its_score() {
    let (world, me) = a_world();
    // The base score is fourteen: eight of arm strength (this fixture installs no modifier table, so the limb strength modifier is one), three of unarmed, and the three
    // points the two aikido stances it has earned give.
    let base = cdda_sim::martial_arts::block_score_of(&world, me).expect("**aikido blocks**");
    assert_eq!(base, 14, "**eight and three and three**");
    // The healthier arm carries twice the weight, so a draw at the very start of the range lands on it and one at the very end on the other.
    let left = cdda_sim::martial_arts::blocking_limb(&world, me, true, false, false, 0.0)
        .expect("**an arm may block**");
    assert_eq!(
        left.part, "arm_l",
        "**the start of the range is the first arm**"
    );
    let right = cdda_sim::martial_arts::blocking_limb(&world, me, true, false, false, 0.99)
        .expect("**an arm may block**");
    assert_eq!(right.part, "arm_r", "**the end of it is the second**");
    // Eight tenths of a ten is eight, and four tenths is four: the chosen limb's figure multiplies the score.
    assert_eq!(
        cdda_sim::martial_arts::block_score_with_limb(&world, me, &left.part),
        Some(11),
        "**fourteen through eight tenths, truncated**"
    );
    assert_eq!(
        cdda_sim::martial_arts::block_score_with_limb(&world, me, &right.part),
        Some(5),
        "**fourteen through four tenths, truncated**"
    );
}

/// **A stance that forbids the leg leaves only the arms**, whatever the leg is worth.
#[test]
fn a_forbidden_limb_is_no_candidate() {
    let (world, me) = a_world();
    assert!(
        cdda_sim::martial_arts::blocking_limb(&world, me, false, true, false, 0.5).is_none(),
        "**aikido refuses the leg, so there is nothing to draw**"
    );
}
