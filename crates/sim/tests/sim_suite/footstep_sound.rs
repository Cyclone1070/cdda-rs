//! **A walking body is heard**: the footstep volume becomes a sound, and the monsters turn towards it.
//!
//! Reference: `Character::make_footstep_noise` (`character.cpp:2344-2360`) - nothing for a hallucination, nothing for a volume of zero or less, otherwise
//! `sounds::sound( pos, volume, sound_t::movement, _( "footsteps" ), true, "none", "none" )` - and **movement is a provocative category**, so it awakens the sleeping and pulls the wandering.
//!
//! This is the brick that closes the loop the last three rounds built: `footstep_noise_of` gives the volume, this gives the sound, and `hear_sounds` gives the monster its goal.

#![allow(
    clippy::expect_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::panic
)]

use bevy_ecs::prelude::*;

fn a_world_with_a_walker() -> (World, Entity) {
    let mut world = World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (10, 10, 0));
    (world, me)
}

/// **Six for a walk, three for a sneak, and nothing at all when a trait silences the step**: the sound either exists with a volume or does not exist.
#[test]
fn a_step_becomes_a_sound() {
    let (mut world, me) = a_world_with_a_walker();
    cdda_sim::creature::make_footstep_noise(&mut world, me, false, 1.0);
    let heard = cdda_sim::sounds::heard_this_turn(&mut world);
    assert_eq!(heard.len(), 1, "**one step, one sound**");
    assert_eq!(heard[0].volume, 6, "**a walk is six**");
    assert_eq!(
        heard[0].position,
        (10, 10, 0),
        "**at the body's own square**"
    );
    assert!(
        heard[0].description.contains("footsteps"),
        "**and it says so: {}**",
        heard[0].description
    );
}

/// **A silent step makes no sound at all**, not a sound of volume zero: the reference returns before `sounds::sound` when the volume is not positive.
#[test]
fn a_silent_step_makes_nothing() {
    let (mut world, me) = a_world_with_a_walker();
    cdda_sim::creature::make_footstep_noise(&mut world, me, false, 0.0);
    let heard = cdda_sim::sounds::heard_this_turn(&mut world);
    assert!(
        heard.is_empty(),
        "**a multiplier of zero makes no sound, and the store holds {}**",
        heard.len()
    );
}

/// **A monster five squares away turns towards the step, and one six away does not** - `monster::hear_sound` answers `volume - dist` and returns when it is not positive, so a step of six
/// carries exactly five squares. This is the whole chain: the volume rule, the sound, the earshot check, the wander goal.
#[test]
fn a_monster_hears_the_step() {
    let (mut world, me) = a_world_with_a_walker();
    let near = cdda_sim::creature::spawn_creature(&mut world, "near", (15, 10, 0));
    let far = cdda_sim::creature::spawn_creature(&mut world, "far", (16, 10, 0));
    cdda_sim::creature_flags::add_flag(&mut world, near, "HEARS");
    cdda_sim::creature_flags::add_flag(&mut world, far, "HEARS");
    // Reference: `monster::hear_sound` walks towards a noise only when `morale >= 0 && anger >= 10` (`monster.cpp:3969-3971`), so a listener that is not angry would prove nothing.
    world
        .entity_mut(near)
        .insert(cdda_sim::creature::Anger(100));
    world.entity_mut(far).insert(cdda_sim::creature::Anger(100));
    cdda_sim::creature::make_footstep_noise(&mut world, me, false, 1.0);
    cdda_sim::hearing::hear_sounds(&mut world);
    let goal = world
        .get::<cdda_sim::creature::Wander>(near)
        .map(|wander| wander.turns_left);
    assert!(
        goal.is_some_and(|turns| turns > 0),
        "**five squares of volume six is in earshot, so the monster wanders: {goal:?}**"
    );
    assert!(
        world.get::<cdda_sim::creature::Wander>(far).is_none(),
        "**and six squares is not: the step is spent by the distance**"
    );
}

/// **A step is provocative whatever its volume**: the reference passes `true` explicitly to `sounds::sound`, which the movement category alone would not do, so a footstep is something a monster
/// turns towards even when it is too quiet to be interesting on its own.
#[test]
fn a_step_provokes() {
    let (mut world, me) = a_world_with_a_walker();
    cdda_sim::creature::make_footstep_noise(&mut world, me, true, 1.0);
    let heard = cdda_sim::sounds::heard_this_turn(&mut world);
    assert_eq!(heard.len(), 1, "**a sneak is still a step**");
    assert!(
        heard[0].provocative,
        "**and it is provocative even at a sneak of three**"
    );
    assert!(
        !cdda_sim::sounds::is_provocative(heard[0].category),
        "**because its category is not what makes it so**"
    );
}
