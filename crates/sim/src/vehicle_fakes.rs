//! **The invisible copies that make a hull's edge solid.**
//!
//! Reference: `vehicle::add_fake_part` and `vehicle::get_edge_info` (`vehicle.cpp:6813-6855`, `6895-6945`), called from `vehicle::refresh` with `remove_fakes`. A part that is an
//! **obstacle** and sits on a hull edge gets a **fake copy** one square to its side, so that a crash, a sight line or a curtain treats the edge as solid. The copy is not in the
//! blueprint at all - the reference builds it at refresh time, which is why the port's prototypes carry none.
//!
//! The rule, in the reference's own order:
//! 1. every mount gets `add_fake_part( mount, "OBSTACLE" )` - the part at that mount carrying the flag, its edge info taken from the four neighbouring mounts' **first** part, and an
//!    edge mount is one whose left or right neighbour is missing, or is a protrusion;
//! 2. the fake mounts get a `PROTRUSION` pass;
//! 3. every mount gets a `CAMERA` pass, then a `CURTAIN` pass, so a camera is not blinded and a curtain blocks sight.
//!
//! The copy goes one square **north** when the mount's left edge is open and **south** otherwise, exactly as `part_fake.mount += edge_info.is_left_edge() ? point::north : point::south`.
//!
//! **Named gaps:** the reference skips the whole rule for wreckage and appliances (`has_tag( "wreckage" )`, `is_appliance()`), which the port's prototypes do not tag; and a fake part
//! keeps a pointer to its real one (`fake_part_to`), which here is the `real` index of the returned entry.

use bevy_ecs::prelude::*;
use std::collections::BTreeMap;

use crate::vehicles::{Vehicle, VehiclePart, spec_of};

/// One copy: which part it stands for, and where it sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakePart {
    /// The index of the part this one stands for.
    pub real: usize,
    /// Its offset from the vehicle's origin, in squares.
    pub x: i32,
    /// Its offset from the vehicle's origin, in squares.
    pub y: i32,
}

/// Whether a part has a flag, by its spec.
fn has_flag(world: &World, part: &VehiclePart, flag: &str) -> bool {
    spec_of(world, &part.part).is_some_and(|spec| spec.flags.contains(flag))
}

/// **Which side of a mount is open** - the part of the reference's `vpart_edge_info` (`vehicle.h:158-176`) the rule reads.
struct Sides {
    /// Whether the left side is open - `is_left_edge()`.
    left: bool,
    /// Whether the right side is open.
    right: bool,
}

impl Sides {
    /// `is_edge_mount()`: `left_edge || right_edge || left == -1 || right == -1` (`vehicle.h:170-172`).
    const fn is_edge(&self) -> bool {
        self.left || self.right
    }
}

/// **Which of the four neighbours exist, and whether a side is open.** A neighbour counts only if its **first** part is real: the reference asks
/// `!parts.at( ... ).front().is_fake`, and in the port the fakes are the indices at and past `real_count`.
fn sides(
    world: &World,
    built: &Vehicle,
    at: &BTreeMap<(i32, i32), Vec<usize>>,
    real_count: usize,
    mount: (i32, i32),
) -> Sides {
    let first = |square: (i32, i32)| -> Option<usize> {
        at.get(&square)
            .and_then(|list| list.first())
            .copied()
            .filter(|index| *index < real_count && *index < built.parts.len())
    };
    let left = first((mount.0, mount.1 - 1));
    let right = first((mount.0, mount.1 + 1));
    // `left_edge` is set when the neighbour on that side is a protrusion; a missing neighbour is an open side too.
    let protrudes = |index: usize| {
        built
            .parts
            .get(index)
            .is_some_and(|part| has_flag(world, part, "PROTRUSION"))
    };
    let left_bit = left.is_some_and(protrudes);
    let right_bit = right.is_some_and(protrudes);
    Sides {
        left: left_bit || left.is_none(),
        right: right_bit || right.is_none(),
    }
}

/// **One pass of the reference's `add_fake_part`**: the part at `mount` carrying `flag`, and if its mount is an edge, a copy one square to the open side.
fn add_copy(
    world: &World,
    built: &Vehicle,
    at: &mut BTreeMap<(i32, i32), Vec<usize>>,
    fakes: &mut Vec<FakePart>,
    mount: (i32, i32),
    flag: &str,
) {
    let real_count = built.parts.len();
    let Some(real) = at.get(&mount).and_then(|list| {
        list.iter().copied().find(|index| {
            *index < real_count
                && built
                    .parts
                    .get(*index)
                    .is_some_and(|part| has_flag(world, part, flag))
        })
    }) else {
        return;
    };
    let sides = sides(world, built, at, real_count, mount);
    if !sides.is_edge() {
        return;
    }
    // `part_fake.mount += edge_info.is_left_edge() ? point::north : point::south`, and north is one square **less** in y.
    let y = if sides.left { mount.1 - 1 } else { mount.1 + 1 };
    let index = real_count + fakes.len();
    fakes.push(FakePart {
        real,
        x: mount.0,
        y,
    });
    at.entry((mount.0, y)).or_default().push(index);
}

/// **Every fake part a hull's refresh would build**, in the order it would build them.
///
/// The list is derived, never stored: a fake is a copy of a real part one square to the side, and a second copy of the hull in the store would be a second source of truth.
#[must_use]
pub fn fake_parts(world: &World, vehicle: Entity) -> Vec<FakePart> {
    let Some(built) = world.get::<Vehicle>(vehicle) else {
        return Vec::new();
    };
    let mut at: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (index, part) in built.parts.iter().enumerate() {
        at.entry((part.x, part.y)).or_default().push(index);
    }
    let mounts: Vec<(i32, i32)> = at.keys().copied().collect();
    let mut fakes: Vec<FakePart> = Vec::new();

    for mount in &mounts {
        add_copy(world, built, &mut at, &mut fakes, *mount, "OBSTACLE");
    }
    let copies: Vec<(i32, i32)> = fakes.iter().map(|fake| (fake.x, fake.y)).collect();
    for mount in &copies {
        add_copy(world, built, &mut at, &mut fakes, *mount, "PROTRUSION");
    }
    for mount in &mounts {
        add_copy(world, built, &mut at, &mut fakes, *mount, "CAMERA");
    }
    for mount in &mounts {
        add_copy(world, built, &mut at, &mut fakes, *mount, "CURTAIN");
    }
    fakes
}
