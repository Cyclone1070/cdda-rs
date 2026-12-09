//! **The buff a blow leaves behind**: karate's on-hit stance, worn for two turns and then gone.
//!
//! Reference: `character_martial_arts::ma_onhit_effects` (`martialarts.cpp:1794-1798`) applies the style's `onhit_buffs`, `ma_buff::apply_buff` (`:986-990`) adds the buff's effect for
//! `buff_duration` turns, and every stance figure is then read from the **effects** that are active (`accumulate_ma_buff_effects`, `:1822-1832`) rather than from the style's static list.

#![allow(clippy::expect_used, clippy::panic)]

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
    // **Both on-hit buffs state a minimum**: karate's wants three points of unarmed and the snake's two, so a body that has hit nothing and trained nothing earns neither.
    cdda_sim::skills_of::set_level(&mut world, me, "unarmed", 3);
    (world, me)
}

/// **Karate's on-hit buff is worth a block and a dodge for two turns**, and a body that has not hit anything is worth neither.
#[test]
fn a_hit_leaves_a_buff_behind() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_karate"
    ));
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        0,
        "**karate's blocks come from the hit, not from the stance**"
    );
    cdda_sim::martial_arts::wear_what_the_hit_earned(&mut world, me);
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        1,
        "**and after a hit it is one**"
    );
    assert_eq!(
        cdda_sim::martial_arts::dodges_bonus(&world, me),
        1,
        "**and one dodge**"
    );
    assert_eq!(
        cdda_sim::martial_arts::turns_of_the_buff(&world, me, "buff_karate_onhit"),
        Some(2),
        "**worth two turns**"
    );
    cdda_sim::martial_arts::spend_a_turn_of_the_buffs(&mut world, me);
    cdda_sim::martial_arts::spend_a_turn_of_the_buffs(&mut world, me);
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        0,
        "**and gone after two turns**"
    );
}

/// **A blow that lands leaves the buff**: the karateka's swing at a body wears the on-hit stance for its two turns.
#[test]
fn a_landed_blow_wears_the_buff() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_karate"
    ));
    // **A club in the hand**, because karate's on-hit allows a weapon as well as a fist and an empty-handed swing has no dice of its own to draw blood with.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "club",
            volume_ml: 400,
            weight_g: 700,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 10.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 5,
        }],
    );
    // **The swing needs its dice and its answer**: the rolls the world hands out, and a body that neither dodges nor wears armour, so the blow is the club's own ten.
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(7));
    let club = cdda_sim::item_registry::id_of(&mut world, "club").expect("a club");
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Wielding(club))
        .insert(cdda_sim::creature::Dexterity { base: 12 });
    let target = cdda_sim::creature::spawn_creature(&mut world, "the body", (1, 0, 0));
    world
        .entity_mut(target)
        .insert(cdda_sim::creature::Dexterity { base: 1 })
        .insert(cdda_sim::creature::Armour {
            bash: 0,
            cut: 0,
            stab: 0,
        });
    cdda_sim::creature::set_health(&mut world, target, 400);
    let dealt = cdda_sim::creature::swing_what_the_character_holds(&mut world, me, target);
    assert!(
        dealt.is_some_and(|damage| damage > 0),
        "**the swing drew blood**"
    );
    assert_eq!(
        cdda_sim::martial_arts::turns_of_the_buff(&world, me, "buff_karate_onhit"),
        Some(2),
        "**two turns of the on-hit stance**"
    );
}

/// **A buff that stacks keeps its count**: the snake's on-hit buff stacks four times, so four hits are four times the figure and a fifth is still four.
#[test]
fn a_buff_stacks_to_its_limit() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_snake"
    ));
    for _ in 0..5 {
        cdda_sim::martial_arts::wear_what_the_hit_earned(&mut world, me);
    }
    assert_eq!(
        cdda_sim::martial_arts::stacks_of_the_buff(&world, me, "buff_snake_onhit"),
        Some(4),
        "**four hits are four stacks and a fifth is four**"
    );
}

/// **A turn spends the buff's clock**: two turns of walking wear karate's on-hit stance off, and the block it was worth goes with it.
#[test]
fn a_turn_spends_the_buff() {
    let (mut world, me) = a_world();
    assert!(cdda_sim::martial_arts::learn_style(
        &mut world,
        me,
        "style_karate"
    ));
    cdda_sim::martial_arts::wear_what_the_hit_earned(&mut world, me);
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        1,
        "**the hit's block**"
    );
    // **The creature must be one that takes turns**, which is what the turn loop walks over.
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Moves::default());
    cdda_sim::creature::take_turns(&mut world);
    assert_eq!(
        cdda_sim::martial_arts::turns_of_the_buff(&world, me, "buff_karate_onhit"),
        Some(1),
        "**one turn leaves one**"
    );
    cdda_sim::creature::take_turns(&mut world);
    assert_eq!(
        cdda_sim::martial_arts::turns_of_the_buff(&world, me, "buff_karate_onhit"),
        None,
        "**and two spent it**"
    );
    assert_eq!(
        cdda_sim::martial_arts::blocks_bonus(&world, me),
        0,
        "**the block went with it**"
    );
}
