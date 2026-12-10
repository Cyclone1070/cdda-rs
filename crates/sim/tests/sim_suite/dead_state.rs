//! **When a body is dead**: `Character::is_dead_state` (`character.cpp:1988-2010`).
//!
//! One loop and two answers: a **vital** main part at or below zero is death, and a body with **no vital part at all** is not dead - the reference says so and warns that such a body is invincible. The port keeps the
//! rule and drops the warning, which is a message rather than a decision.

#![allow(clippy::expect_used, clippy::panic)]

use bevy_ecs::prelude::*;

/// A world with a table stated as `( id, vital )` and one anatomy naming all of it.
fn a_world(parts: &[(&str, bool)]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(|(id, vital)| cdda_content::body_parts::BodyPartType {
            id: (*id).to_owned(),
            name: (*id).to_owned(),
            base_hp: 60,
            vital: *vital,
            ..Default::default()
        })
        .collect();
    cdda_sim::body_part_data::install(&mut world, table, Vec::new());
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "test_anatomy".to_owned(),
            parts: parts.iter().map(|(id, _)| (*id).to_owned()).collect(),
        }],
    );
    world
}

/// A body built from the world's own tables.
fn a_body(world: &World) -> cdda_sim::creature::Body {
    cdda_sim::creature::body_from_store(world, "test_anatomy")
        .expect("**the anatomy is in the store**")
}

/// Something to hurt a part with, since the body is a component and this test reads it directly.
fn set_hp(body: &mut cdda_sim::creature::Body, id: &str, hp: i32) {
    if let Some(part) = body.part_mut(id) {
        part.hp_cur = hp;
    }
}

/// **A vital part at zero is death**, and one at one is not.
#[test]
fn a_vital_part_at_zero_is_death() {
    let world = a_world(&[("torso", true)]);
    let mut body = a_body(&world);
    set_hp(&mut body, "torso", 1);
    assert!(!body.is_dead_state(&world), "**one hit point is alive**");
    set_hp(&mut body, "torso", 0);
    assert!(body.is_dead_state(&world), "**zero is dead**");
}

/// **The test is `<= 0`**, so a torso driven past zero is as dead as one sitting on it.
#[test]
fn past_zero_is_death_too() {
    let world = a_world(&[("torso", true)]);
    let mut body = a_body(&world);
    set_hp(&mut body, "torso", -40);
    assert!(body.is_dead_state(&world));
}

/// **A part that is not vital can be lost without the body being dead.**
#[test]
fn an_unimportant_part_does_not_kill() {
    let world = a_world(&[("torso", true), ("leg_l", false)]);
    let mut body = a_body(&world);
    set_hp(&mut body, "leg_l", 0);
    assert!(!body.is_dead_state(&world), "**a leg is not a life**");
    set_hp(&mut body, "torso", 0);
    assert!(body.is_dead_state(&world));
}

/// **A body with no vital part at all is never dead**, which is the reference's own answer - it warns that such a body is invincible rather than killing it.
#[test]
fn a_body_with_no_vitals_is_invincible() {
    let world = a_world(&[("leg_l", false), ("arm_r", false)]);
    let mut body = a_body(&world);
    for part in &mut body.parts {
        part.hp_cur = 0;
    }
    assert!(
        !body.is_dead_state(&world),
        "**nothing vital, nothing fatal**"
    );
}

/// **`prevent_death` is what stands between the two**: a torso at minus five is dead, and after the rescue it is at one and alive again.
#[test]
fn the_rescue_undoes_the_death() {
    let world = a_world(&[("torso", true)]);
    let mut body = a_body(&world);
    set_hp(&mut body, "torso", -5);
    assert!(body.is_dead_state(&world));
    assert_eq!(body.prevent_death(&world), 1);
    assert!(!body.is_dead_state(&world), "**back from the brink**");
}

/// **A creature is dead when its own rule says so**: a body with a vital part at zero, or - for a creature with no body - a pool at zero.
///
/// Reference: `Character::is_dead_state` (`character.cpp:1988-2010`) asks the parts, and `monster::is_dead_state` (`monster.cpp:2065`) is `hp <= 0`. The turn asks before anything acts (`game.cpp:3002`).
#[test]
fn a_creature_whose_vital_part_is_spent_is_dead() {
    let mut world = a_world(&[("torso", true)]);
    // **The body comes from the store's anatomy**, the same way `spawn_creature` builds it.
    let me = world.spawn(()).id();
    let body = a_body(&world);
    world.entity_mut(me).insert(body);
    assert!(
        !cdda_sim::creature::is_dead(&world, me),
        "a fresh body is alive"
    );
    cdda_sim::creature::hurt_on(&mut world, me, "torso", 1_000.0, None);
    eprintln!(
        "DEBUG body={:?} vital={} hp_of={:?}",
        world.get::<cdda_sim::creature::Body>(me).map(|b| b
            .parts
            .iter()
            .map(|p| (p.id.clone(), p.hp_cur))
            .collect::<Vec<_>>()),
        cdda_sim::body_part_data::vital_of(&world, "torso"),
        cdda_sim::creature::hp_of(&world, me)
    );
    assert!(
        cdda_sim::creature::is_dead(&world, me),
        "**its torso is spent, so it is dead, whatever its pool says**"
    );
    let monster = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (5, 5, 0));
    world
        .entity_mut(monster)
        .insert(cdda_sim::creature::CreatureKind(cdda_sim::MonsterKindId(1)));
    world
        .entity_mut(monster)
        .insert(cdda_sim::creature::Health { hp: 10, max_hp: 10 });
    assert!(
        !cdda_sim::creature::is_dead(&world, monster),
        "a monster with hit points left is alive"
    );
    cdda_sim::creature::hurt_by(&mut world, monster, 10.0, None);
    assert!(
        cdda_sim::creature::is_dead(&world, monster),
        "**and its pool at zero kills it**"
    );
}

/// **The player's own death is not a corpse.** Reference: `game::process_turn`'s is this-turn-over test (`game.cpp:3002-3020`) shows the death screen and stops; nothing sweeps the survivor off the map, because there is
/// no map to be swept off any more. The reapers exist for bodies that fall in play - and a port that reaped the avatar would delete the thing the player is.
#[test]
fn the_players_death_does_not_sweep_the_player_away() {
    let mut world = a_world(&[("torso", true)]);
    let me = world.spawn(()).id();
    cdda_sim::missions::set_avatar(&mut world, me);
    let body = a_body(&world);
    world.entity_mut(me).insert(body);
    // **A character carries a pool as well as a body**, even though it never spends it - which is why the reaper's query must see it for this test to prove anything.
    world.entity_mut(me).insert(cdda_sim::creature::Health {
        hp: 100,
        max_hp: 100,
    });
    world
        .entity_mut(me)
        .insert(cdda_sim::Position { x: 3, y: 3, z: 0 });
    cdda_sim::singletons::index_mut(&mut world).insert(me, (3, 3, 0));
    cdda_sim::creature::hurt_on(&mut world, me, "torso", 1_000.0, None);
    assert!(
        cdda_sim::creature::is_dead(&world, me),
        "the torso is spent"
    );
    cdda_sim::creature::reap_dead_creatures(&mut world);
    assert!(
        world.get_entity(me).is_ok(),
        "**the survivor is still in the store: the game is over, the body is not deleted**"
    );
}
