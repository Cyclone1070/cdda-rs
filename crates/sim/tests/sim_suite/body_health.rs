//! **A body that carries its own wounds**: the parts a creature has, what a blow costs, and what saves it from a death it should not have had.
//!
//! Reference: `Character::get_body()` - one `bodypart` per main part, each holding `hp_cur`/`hp_max` beside its `hit_size` (`bodypart.h:502-503`). The port keeps **one record per part** on the creature, built from
//! the content tables, so a part's geometry and its hit points cannot drift apart.

#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy_ecs::prelude::*;

/// A world with a store table of parts, a sub-part hanging off one of them, and one anatomy naming them.
fn a_world(parts: &[(&str, i32, bool)], sub_parts: &[(&str, &str)], anatomy: &[&str]) -> World {
    let mut world = World::new();
    let table = parts
        .iter()
        .map(|(id, hp, vital)| cdda_content::body_parts::BodyPartType {
            id: (*id).to_owned(),
            name: (*id).to_owned(),
            base_hp: *hp,
            vital: *vital,
            ..Default::default()
        })
        .collect();
    let subs = sub_parts
        .iter()
        .map(|(id, parent)| cdda_content::sub_body_parts::SubBodyPart {
            id: (*id).to_owned(),
            parent: (*parent).to_owned(),
            side: "BOTH".to_owned(),
            secondary: false,
            max_coverage: 0,
        })
        .collect();
    cdda_sim::body_part_data::install(&mut world, table, subs);
    cdda_sim::body_part_data::install_anatomies(
        &mut world,
        vec![cdda_content::anatomies::Anatomy {
            id: "test_anatomy".to_owned(),
            parts: anatomy.iter().map(|id| (*id).to_owned()).collect(),
        }],
    );
    world
}

/// The body this world's anatomy describes.
fn a_body(world: &World) -> cdda_sim::creature::Body {
    cdda_sim::creature::body_from_store(world, "test_anatomy")
        .expect("**the anatomy is in the store**")
}

/// **A body's parts start whole**, at the figure the content states - `Character::init_body_parts`.
#[test]
fn a_body_starts_whole() {
    let world = a_world(
        &[("torso", 60, true), ("leg_l", 60, false)],
        &[],
        &["torso", "leg_l"],
    );
    let body = a_body(&world);
    assert_eq!(body.parts.len(), 2, "**two parts**");
    assert_eq!(body.part("torso").expect("the torso").hp_cur, 60);
    assert_eq!(body.part("torso").expect("the torso").hp_max, 60);
}

/// **A part the table does not hold is not on the body at all**: an anatomy naming an id with no prototype is a corpus that drifted, not a limb with zero health.
#[test]
fn an_unknown_part_is_not_on_the_body() {
    let world = a_world(&[("torso", 60, true)], &[], &["torso", "tail_third"]);
    let body = cdda_sim::creature::body_from_store(&world, "test_anatomy");
    assert!(
        body.is_none(),
        "**a body with a hole in it is refused rather than made smaller**"
    );
}

/// **A blow on a sub-part takes the arm's hit points, and the body keeps them.**
#[test]
fn a_blow_is_held_by_the_body() {
    let world = a_world(
        &[("arm_r", 60, false)],
        &[("arm_upper_r", "arm_r")],
        &["arm_r"],
    );
    let mut body = a_body(&world);
    assert_eq!(
        body.damage(&world, "arm_upper_r", 20),
        Some(("arm_r".to_owned(), 40, 20)),
        "**twenty taken from the arm**"
    );
    assert_eq!(body.part("arm_r").expect("the arm").hp_cur, 40);
    assert_eq!(
        body.damage(&world, "arm_upper_r", 40),
        Some(("arm_r".to_owned(), 0, 40)),
        "**a blow larger than the part takes what is there**"
    );
    assert_eq!(body.part("arm_r").expect("the arm").hp_cur, 0);
}

/// **A blow on a part this body does not have lands nowhere**, and nothing moves.
#[test]
fn a_blow_on_a_part_this_body_lacks() {
    let world = a_world(
        &[("arm_r", 60, false), ("leg_l", 60, false)],
        &[("arm_upper_r", "arm_r")],
        &["leg_l"],
    );
    let mut body = a_body(&world);
    assert_eq!(body.damage(&world, "arm_upper_r", 20), None);
    assert_eq!(body.part("leg_l").expect("the leg").hp_cur, 60);
}

/// **A body that should have died is pulled back through the body itself**: the vital part comes back to one and the others stay where they are.
#[test]
fn a_dying_body_is_pulled_back() {
    let world = a_world(
        &[("torso", 60, true), ("leg_l", 60, false)],
        &[],
        &["torso", "leg_l"],
    );
    let mut body = a_body(&world);
    body.part_mut("torso").expect("the torso").hp_cur = -5;
    body.part_mut("leg_l").expect("the leg").hp_cur = 0;
    assert_eq!(body.prevent_death(&world), 1, "**the torso alone**");
    assert_eq!(body.part("torso").expect("the torso").hp_cur, 1);
    assert_eq!(body.part("leg_l").expect("the leg").hp_cur, 0);
}

/// **A broken limb is one at exactly zero, asked of the body by name.**
#[test]
fn a_broken_limb_is_asked_of_the_body() {
    let world = a_world(&[("arm_r", 60, false)], &[], &["arm_r"]);
    let mut body = a_body(&world);
    assert!(!body.is_limb_broken("arm_r"));
    body.part_mut("arm_r").expect("the arm").hp_cur = 0;
    assert!(body.is_limb_broken("arm_r"));
    assert!(!body.is_limb_broken("tail_third"));
}

/// **A body is a component**, so a creature carries it in the store rather than beside it.
#[test]
fn a_body_is_a_component() {
    let world = a_world(&[("torso", 60, true)], &[], &["torso"]);
    let body = a_body(&world);
    let mut store = World::new();
    let creature = store.spawn(body).id();
    let carried = store
        .get::<cdda_sim::creature::Body>(creature)
        .expect("**the body is on the creature**");
    assert_eq!(carried.parts.len(), 1);
}
