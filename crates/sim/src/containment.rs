//! Things inside other things.
//!
//! Reference: `item::contents` and `item::in_container` (`item.cpp`). The reference keeps an item's contents **inside** the item, which is a tree; the port keeps one
//! store, so a thing that is inside another is a **link**: the inner item carries [`ContainedIn`] pointing at the container, and a container's contents are a query.
//! Nothing about being inside a thing is duplicated on the container - the link is the only truth about where the inner thing is.
//!
//! A contained thing has **no square**. It is not on the floor, not in a pocket, not on a creature: it is in the container, and the container is the thing that is
//! somewhere. [`put_inside`] removes the square for exactly that reason, and [`take_out`] puts it back.

use bevy_ecs::prelude::*;

use crate::GroundItem;

/// A thing inside another thing.
///
/// Reference: the parent/child relation `item::contents` gives an item, kept here as a link so the inner thing stays an entity rather than becoming a field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainedIn(pub Entity);

/// Puts a thing inside a container, taking it off the floor.
///
/// Reference: `item::put_in( container, count )` (`item.cpp`) - the thing stops being where it was and becomes part of the container. A container cannot be put
/// inside itself or inside something it already holds, which would make a cycle no walk could end.
pub fn put_inside(world: &mut World, thing: Entity, container: Entity) -> bool {
    // `holds` walks **up** from the container: a thing may not be put inside something it already contains, or the chain would become a cycle.
    if thing == container || holds(world, container, thing) {
        return false;
    }
    if world.get::<GroundItem>(thing).is_none() {
        return false;
    }
    // What is inside a container is not on the floor, so it has no square of its own.
    let square = world.get::<crate::Position>(thing).copied();
    world.entity_mut(thing).remove::<crate::Position>();
    if let Some(at) = square {
        crate::singletons::index_mut(world).remove(thing, (at.x, at.y, at.z));
    }
    world.entity_mut(thing).remove::<crate::creature::Carried>();
    world.entity_mut(thing).insert(ContainedIn(container));
    true
}

/// Takes a thing out of whatever holds it, putting it back on a square.
///
/// Reference: `item::remove_item`/`item::spill_contents` (`item.cpp`): the thing leaves the container and lands where the container is.
pub fn take_out(world: &mut World, thing: Entity, square: (i32, i32, i32)) -> bool {
    if world.get::<ContainedIn>(thing).is_none() {
        return false;
    }
    world.entity_mut(thing).remove::<ContainedIn>();
    world.entity_mut(thing).insert(crate::Position {
        x: square.0,
        y: square.1,
        z: square.2,
    });
    crate::singletons::index_mut(world).insert(thing, square);
    true
}

/// Everything directly inside a container, in the order the store holds it.
#[must_use]
pub fn contents_of(world: &World, container: Entity) -> Vec<Entity> {
    let Some(mut query) = world.try_query::<(Entity, &ContainedIn)>() else {
        return Vec::new();
    };
    let mut found: Vec<Entity> = query
        .iter(world)
        .filter(|(_, inside)| inside.0 == container)
        .map(|(entity, _)| entity)
        .collect();
    found.sort_unstable();
    found
}

/// Whether `container` is somewhere above `thing` in the chain of contents.
fn holds(world: &World, container: Entity, thing: Entity) -> bool {
    let mut current = Some(container);
    let mut steps = 0;
    while let Some(at) = current {
        if at == thing {
            return true;
        }
        steps += 1;
        if steps > 64 {
            // A chain this deep is a cycle somebody built; refusing is better than looping.
            return true;
        }
        current = world.get::<ContainedIn>(at).map(|inside| inside.0);
    }
    false
}

/// What a thing weighs, and whether its contents count.
///
/// Reference: `item::weight( include_contents, integral )` (`item.cpp:7229-7305`): the item's own weight times its charges, plus - when contents are counted - the
/// weight of everything inside it. **A container's contents are carried weight once**, which is why the contents are not also counted from the square they are not
/// standing on: a contained thing has no square of its own.
#[must_use]
pub fn weight_of(
    world: &World,
    thing: Entity,
    names: &crate::item_registry::ItemNames,
    include_contents: bool,
) -> i64 {
    let Some(held) = world.get::<GroundItem>(thing) else {
        return 0;
    };
    let mut total = names.weight_of(held.kind) * i64::from(held.charges.max(1));
    if include_contents {
        for inside in contents_of(world, thing) {
            total += weight_of(world, inside, names, true);
        }
    }
    total
}

/// How much room a thing takes, with or without what it holds.
///
/// Reference: `item::volume( integral, ignore_contents )` (`item.cpp:7511-7590`): the type's own volume, and - unless `ignore_contents` - the contents' own volume through
/// `item_contents::item_size_modifier` (`item_contents.cpp:2673-2680`). The port's [`weight_of`] is the same shape for mass; this is the twin it was missing, and it is
/// what a pocket's capacity check should weigh a nested container by.
#[must_use]
pub fn volume_of(
    world: &World,
    thing: Entity,
    names: &crate::item_registry::ItemNames,
    include_contents: bool,
) -> i64 {
    let Some(held) = world.get::<GroundItem>(thing) else {
        return 0;
    };
    let mut total = i64::from(names.volume_of(held.kind)) * i64::from(held.charges.max(1));
    if include_contents {
        for inside in contents_of(world, thing) {
            total += volume_of(world, inside, names, true);
        }
    }
    total
}

/// Empties a container onto a square and answers how many things came out.
///
/// Reference: `item_contents::spill_contents( pos )` (`item_contents.cpp:1228-1237`), which walks the pockets and spills each one that is not marked `_no_unload`. The port walks the container's
/// **contents query** instead, which is the same set by construction - a thing is inside because it holds the link - so **spilling is taking each link out**, and "the container is empty afterwards"
/// is a consequence rather than a second step that could forget one.
///
/// **Named, not invented:** the `NO_UNLOAD` pocket exemption. The port's pocket facts carry capacity, weight and shape but not that flag, so every pocket spills today; the reference keeps the contents
/// of a `NO_UNLOAD` pocket in place.
#[must_use]
pub fn spill_contents(world: &mut World, container: Entity, square: (i32, i32, i32)) -> usize {
    // Reference: `_no_unload` is **derived, not data** - `item_factory` sets it on every pocket of a type carrying the `NO_UNLOAD` flag (`item_factory.cpp:892-896`), which is the only thing that ever
    // sets it. So the flag is the rule, and a sealed container keeps what it holds however it dies.
    if world.get::<GroundItem>(container).is_some_and(|ground| {
        crate::item_registry::kind_has_flag(&*world, ground.kind, "NO_UNLOAD")
    }) {
        return 0;
    }
    let mut spilled = 0;
    for thing in contents_of(world, container) {
        if take_out(world, thing, square) {
            spilled += 1;
        }
    }
    spilled
}

/// **Which pocket of its container a thing went into**, because a container's pockets do not share their limits.
///
/// Reference: `item::put_in` chooses a pocket with `item_pocket::can_contain`, and each `pocket_data` carries its own capacity, weight limit and shape
/// (`item_pocket.cpp:1435-1610`). A container built from several pockets therefore accepts different things in different places, which is why the pocket is part of the
/// record rather than a detail of the container.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct InWhichPocket(pub usize);

/// Puts a thing into one of a container's pockets, if it fits.
///
/// Reference: `item::put_in( container, count )` (`item.cpp`) for the move, and `item_pocket::can_contain` (`item_pocket.cpp:1435-1610`) for the answer - which the port asks with
/// [`crate::pockets::fits`], over what the pocket **already holds**. A pocket that is half full can refuse a thing the same pocket took when it was empty, and that is the whole
/// reason the check is here rather than at the container.
///
/// # Errors
///
/// Returns the reason the thing did not go in, as [`Fits`]. `AlreadyFull` covers a holster that already holds something as well as a container that already holds this very thing.
pub fn put_in_pocket(
    world: &mut World,
    thing: bevy_ecs::prelude::Entity,
    container: bevy_ecs::prelude::Entity,
    pocket: usize,
    shape: crate::pockets::Pocket,
    thing_length_mm: Option<i32>,
) -> Result<(), crate::pockets::Fits> {
    let Some(item) = world.get::<GroundItem>(thing).cloned() else {
        return Err(crate::pockets::Fits::TooBigForThePocket);
    };
    let volume_ml = crate::item_registry::volume_of(world, item.kind);
    let weight_g =
        i32::try_from(crate::item_registry::weight_of(world, item.kind) * i64::from(item.charges))
            .unwrap_or(i32::MAX);
    // **What the pocket already holds**, which is every contained thing that went into the same pocket.
    let mut held = crate::pockets::Contents::default();
    let mut query = world.query::<(
        bevy_ecs::prelude::Entity,
        &ContainedIn,
        &InWhichPocket,
        &GroundItem,
    )>();
    let already: Vec<bevy_ecs::prelude::Entity> = query
        .iter(world)
        .filter(|(_, inside, which, _)| inside.0 == container && which.0 == pocket)
        .map(|(entity, _, _, _)| entity)
        .collect();
    for inner in &already {
        let Some(inner_item) = world.get::<GroundItem>(*inner).cloned() else {
            continue;
        };
        held.count += 1;
        held.volume_ml += crate::item_registry::volume_of(world, inner_item.kind);
        held.weight_g += i32::try_from(
            crate::item_registry::weight_of(world, inner_item.kind) * i64::from(inner_item.charges),
        )
        .unwrap_or(i32::MAX);
    }
    // **The one rule answers, through the same translation the craft and the wearable search use.** `put_in_pocket` used to ask `will_hold` and then a second `fits`; both
    // are the store's `check_in` now, so a pocket cannot refuse here what it would accept on the way in.
    let mut data = crate::pockets::data_of(shape);
    if thing_length_mm.is_none() {
        data.max_item_length_mm = 0;
        data.min_item_length_mm = 0;
    }
    let phase = crate::item_registry::phase_of(world, item.kind);
    let facts = crate::ItemFacts {
        volume_ml: i64::from(volume_ml),
        weight_grams: i64::from(weight_g),
        phase,
        length_mm: i64::from(thing_length_mm.unwrap_or(0)),
        ..crate::ItemFacts::solid(0)
    };
    let remaining_ml = data.capacity_ml - i64::from(held.volume_ml);
    let remaining_weight = data
        .weight_capacity_grams
        .saturating_sub(i64::from(held.weight_g));
    match crate::check_in(
        &data,
        &facts,
        remaining_ml,
        remaining_weight,
        held.count > 0,
        None,
    ) {
        Ok(()) => {
            if !put_inside(world, thing, container) {
                return Err(crate::pockets::Fits::AlreadyFull);
            }
            world.entity_mut(thing).insert(InWhichPocket(pocket));
            Ok(())
        }
        Err(error) => Err(crate::pockets::refusal_of(&error)),
    }
}

/// **The shape a rule needs from a pocket's data**, which is the slice [`crate::pockets::fits`] asks about.
///
/// Reference: `pocket_data`'s own members (`item_pocket.h`), of which the fit rule reads four: the capacity, the weight limit, the biggest single thing, and whether it takes exactly one
/// (a holster). The rest of a pocket - watertight, airtight, rigid, its material and ammunition restrictions - decides what may go in **once something is already there**, which is a
/// different rule with a different receiver.
#[must_use]
pub fn shape_of(spec: &cdda_content::pockets::PocketSpec) -> crate::pockets::Pocket {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a pocket's capacity in millilitres is a small count, and the reference's own limits fit an i32"
    )]
    let capacity_ml = spec.max_volume_ml as i32;
    let watertight = spec.watertight;
    let airtight = spec.airtight;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a pocket's weight limit in grams is a small count"
    )]
    let max_weight_g = spec.max_weight_grams as i32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a pocket's longest and shortest sides are small counts in millimetres"
    )]
    let max_item_length_mm = spec.max_length_mm as i32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a pocket's longest and shortest sides are small counts in millimetres"
    )]
    let min_item_length_mm = spec.min_length_mm as i32;
    crate::pockets::Pocket {
        capacity_ml,
        watertight,
        airtight,
        max_weight_g,
        max_item_length_mm,
        min_item_length_mm,
        // **The pocket's own item-volume limit**, which is a different number from its capacity: a backpack holds fifteen litres but refuses anything bigger than a large book, and
        // that is `pocket_data::max_item_volume` (`item_pocket.cpp:1408-1416`), asked before the length and the weight.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "an item-volume limit is a small count in millilitres"
        )]
        max_item_ml: spec.max_item_volume_ml.map(|most| most as i32),
        holster: spec.holster,
        ablative: spec.ablative,
    }
}

/// **[`weight_of`], with the weights read from the store** rather than a snapshot of the registry.
///
/// The registry is a singleton the world already holds (`item_registry::weight_of`), so a rule that runs inside the store - the wind a step costs, which asks how loaded
/// a character is - can weigh what is carried without being handed a table. The snapshot-taking twin above stays for the report surface, which reads a world it does not
/// own.
#[must_use]
pub fn weight_of_now(world: &mut World, thing: Entity, include_contents: bool) -> i64 {
    let Some(held) = world.get::<GroundItem>(thing) else {
        return 0;
    };
    let kind = held.kind;
    let charges = i64::from(held.charges.max(1));
    let mut total = crate::item_registry::weight_of(world, kind) * charges;
    if include_contents {
        for inside in contents_of(world, thing) {
            total += weight_of_now(world, inside, true);
        }
    }
    total
}
