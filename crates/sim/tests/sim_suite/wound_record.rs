//! **Where a wound is kept**: on the part, not in a second record with the sign flipped.
//!
//! Reference: `bodypart`'s `hp_cur` (`bodypart.h:502-503`). The port used to keep a `Wounds` map of *lost* hit points beside the body, which is the same number as `hp_max - hp_cur` in the other
//! direction - the second source of truth the architecture forbids. It is now the body's when there is a body, and the map is only what a **bodiless** creature has.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// A world with one arm, and one anatomy naming it.
fn a_world() -> World {
    let mut world = World::new();
    let parts = vec![cdda_content::body_parts::BodyPartType {
        id: "arm_r".to_owned(),
        name: "arm_r".to_owned(),
        base_hp: 60,
        ..Default::default()
    }];
    cdda_sim::body_part_data::install(&mut world, parts, Vec::new());
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "human_anatomy".to_owned(),
            parts: vec!["arm_r".to_owned()],
        }],
    );
    world
}

/// **A wound is the part's lost hit points**, read from the body and not from a second map.
#[test]
fn a_wound_is_the_parts_lost_hit_points() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    cdda_sim::creature::wound(&mut world, me, "arm_r", 10);
    assert_eq!(
        cdda_sim::creature::wound_on(&world, me, "arm_r"),
        10,
        "**ten lost**"
    );
    let body = world.get::<cdda_sim::creature::Body>(me).expect("the body");
    assert_eq!(
        body.part("arm_r").expect("the arm").hp_cur,
        50,
        "**and the part says so directly**"
    );
    assert!(
        world.get::<cdda_sim::creature::Wounds>(me).is_none(),
        "**with no second record beside it**"
    );
}

/// **A creature with no body keeps its wounds in the map**, because there is no part to put them on - the one case the map is for.
#[test]
fn a_bodiless_creature_keeps_a_map() {
    let mut world = World::new();
    let it = world.spawn_empty().id();
    cdda_sim::creature::wound(&mut world, it, "torso", 7);
    assert_eq!(cdda_sim::creature::wound_on(&world, it, "torso"), 7);
    assert!(world.get::<cdda_sim::creature::Wounds>(it).is_some());
}

/// **A creature's life is the sum of its parts**, or its pool when it has no body.
///
/// Reference: `Creature::get_hp` adds every part's `hp_cur` around `get_hp( NULL_ID )` (`creature.cpp:3056`), and `get_hp_max` adds the maxima (`:3073`). A monster's pool is that same question answered by the
/// one member it has instead of a body - which is why the readout is one function and not two rule sites.
#[test]
fn the_life_left_is_the_sum_of_the_parts() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![
            cdda_sim::hit_location::BodyPart {
                id: "arm_l".to_owned(),
                name: "arm_l".to_owned(),
                hp_cur: 30,
                hp_max: 60,
                ..cdda_sim::hit_location::BodyPart::default()
            },
            cdda_sim::hit_location::BodyPart {
                id: "arm_r".to_owned(),
                name: "arm_r".to_owned(),
                hp_cur: 10,
                hp_max: 20,
                ..cdda_sim::hit_location::BodyPart::default()
            },
        ],
    });
    assert_eq!(
        cdda_sim::creature::hp_of(&world, me),
        Some(40),
        "**thirty and ten**"
    );
    assert_eq!(
        cdda_sim::creature::hp_total_of(&world, me),
        Some(80),
        "**sixty and twenty**"
    );
    let bodiless = world.spawn_empty().id();
    world
        .entity_mut(bodiless)
        .insert(cdda_sim::creature::Health { hp: 70, max_hp: 90 });
    assert_eq!(cdda_sim::creature::hp_of(&world, bodiless), Some(70));
    assert_eq!(cdda_sim::creature::hp_total_of(&world, bodiless), Some(90));
}

/// **A blow that names its part lands on the part for a survivor and in the pool for a monster.**
///
/// Reference: `Character::apply_damage` gives the damage to `bp` (`character.cpp:8301`) and `monster::deal_damage` spends `hp` (`monster.cpp:3880`) - one call site, two overrides, and the split is the
/// creature's kind rather than the caller's choice.
#[test]
fn a_named_blow_lands_on_the_part_or_in_the_pool() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    cdda_sim::creature::hurt_on(&mut world, me, "arm_r", 10.0, None);
    assert_eq!(
        cdda_sim::creature::wound_on(&world, me, "arm_r"),
        10,
        "**the part took it**"
    );
    assert_eq!(
        cdda_sim::creature::hp_of(&world, me),
        Some(50),
        "**and the body says so**"
    );
    let monster = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (2, 2, 0));
    world
        .entity_mut(monster)
        .insert(cdda_sim::creature::CreatureKind(cdda_sim::MonsterKindId(1)));
    world
        .entity_mut(monster)
        .insert(cdda_sim::creature::Health { hp: 80, max_hp: 80 });
    cdda_sim::creature::hurt_on(&mut world, monster, "arm_r", 10.0, None);
    assert_eq!(
        cdda_sim::creature::health_of(&world, monster),
        Some(70),
        "**a monster spends its pool**"
    );
}

/// **A character spends its parts and never its pool**, and a monster spends the pool; the fallback for a survivor with no body at all is the `wounds` suite's own case.
///
/// Reference: `Character::apply_damage` gives the whole blow to the part (`character.cpp:8301`) and `monster::deal_damage` spends `hp` (`monster.cpp:3880`).
#[test]
fn a_character_has_no_pool_to_spend() {
    let mut world = a_world();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (1, 1, 0));
    world.entity_mut(me).insert(cdda_sim::creature::Body {
        parts: vec![cdda_sim::hit_location::BodyPart {
            id: "torso".to_owned(),
            name: "torso".to_owned(),
            hp_cur: 80,
            hp_max: 80,
            ..Default::default()
        }],
    });
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Health { hp: 80, max_hp: 80 });
    cdda_sim::creature::hurt_by(&mut world, me, 10.0, None);
    assert_eq!(
        cdda_sim::creature::health_of(&world, me),
        Some(80),
        "**the pool is untouched: a character does not have one**"
    );
    let monster = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (2, 2, 0));
    world
        .entity_mut(monster)
        .insert(cdda_sim::creature::CreatureKind(cdda_sim::MonsterKindId(1)));
    world
        .entity_mut(monster)
        .insert(cdda_sim::creature::Health { hp: 80, max_hp: 80 });
    cdda_sim::creature::hurt_by(&mut world, monster, 10.0, None);
    assert_eq!(
        cdda_sim::creature::health_of(&world, monster),
        Some(70),
        "**and the monster spends exactly that**"
    );
}
