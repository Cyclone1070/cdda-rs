//! Light as a system over the store: it reads what is where and writes an answer.

#![allow(clippy::panic, clippy::expect_used, clippy::float_cmp)]

use bevy_ecs::prelude::*;
use cdda_core_types::field::{FieldEntry, FieldId};
use cdda_core_types::level::Level;
use cdda_sim::field_table::FieldTable;
use cdda_sim::set_field_table;
use cdda_sim::terrain_table::TerrainTable;
use cdda_sim::{
    Field, LightSource, Position, Prototypes, SOLID_TERRAIN, cast_lights_with, cast_sunlight,
    clear_light, light,
};

/// The prototypes a world with only floors and walls would have loaded: floor code 1 is air, code 0 is solid.
fn prototypes() -> Prototypes {
    let mut terrain = TerrainTable::new();
    terrain.insert(1, true);
    terrain.insert(SOLID_TERRAIN, false);
    let mut furniture = TerrainTable::new();
    furniture.insert(0, true);
    Prototypes { terrain, furniture }
}

/// The field table the data gives: smoke's three levels, in the loaded numbers.
fn field_table() -> FieldTable {
    let mut fields = FieldTable::new();
    fields.insert(1, &[1.0, 10.0, 0.0]);
    fields
}

fn world_with_floor() -> World {
    let mut world = World::new();
    let mut level = Level::new();
    level.ensure(0, 0, 1);
    for y in 0..12 {
        for x in 0..12 {
            level.set_terrain(x, y, 1, 1);
        }
    }
    cdda_sim::load_level(&mut world, &level);
    cdda_sim::set_prototypes(&mut world, prototypes());
    set_field_table(&mut world, field_table());
    world
}

/// **One roof changes the whole level's night**, which is the reference's own quirk and not the port's: `build_sunlight_cache` takes a **whole-level** shortcut while nothing on
/// the level above is roofed (`lightmap.cpp:344-348`, filling with the outdoor level) and, the moment one square is roofed, switches to the per-square walk whose **fallback is the
/// indoor floor** (`lightmap.cpp:407-410`). So an open-sky square reads zero at midnight in a world of open sky, and `LIGHT_AMBIENT_LOW` in the same world with one roof in it.
#[test]
fn one_roof_puts_the_whole_level_on_the_indoor_fallback() {
    let mut world = world_with_floor();
    cast_sunlight(&mut world, 0.0, 0.0, |_, _| true);
    assert_eq!(
        light(&world).max_at(5, 5),
        0.0,
        "no roof: the sky's own answer"
    );

    clear_light(&mut world);
    cast_sunlight(
        &mut world,
        0.0,
        cdda_core_types::light::AMBIENT_LOW,
        |x, y| !(x == 9 && y == 9),
    );
    assert_eq!(
        light(&world).max_at(5, 5),
        cdda_core_types::light::AMBIENT_LOW,
        "**one roof and an open square is the indoor floor**: {}",
        light(&world).max_at(5, 5)
    );
}

#[test]
fn a_torch_lights_the_squares_around_it() {
    let mut world = world_with_floor();
    world.spawn((
        Position { x: 5, y: 5, z: 0 },
        LightSource { luminance: 10.0 },
    ));
    cast_lights_with(&mut world);

    let light = light(&world);
    assert!(light.lit_squares() > 0, "something is lit");
    assert!(light.max_at(6, 5) > 0.0, "the square next door");
    assert!(
        light.max_at(6, 5) > light.max_at(9, 9),
        "and nearer is brighter"
    );
}

#[test]
fn smoke_standing_on_a_square_dims_the_light_that_crosses_it() {
    // The whole point of the store: the smoke is an entity, and the lighting system sees it
    // because it asks what is standing on each square - not because the map keeps a copy.
    let mut world = world_with_floor();
    world.spawn((
        Position { x: 3, y: 5, z: 0 },
        LightSource { luminance: 10.0 },
    ));
    cast_lights_with(&mut world);
    let clear = light(&world).max_at(6, 5);

    // Intensity two: the data gives smoke a translucency of ten there, which dims without stopping. Intensity three is zero and would make the square solid, which is
    // the next test's business rather than this one's.
    let mut entry = FieldEntry::new(3, 100, true, false);
    entry.set_intensity(2);
    world.spawn((
        Position { x: 5, y: 5, z: 0 },
        Field {
            id: FieldId(1),
            entry,
            priority: 0,
        },
    ));
    // A turn clears the answer before recomputing it: a stale brighter value would survive a
    // merge by maximum and hide the dimming entirely, which is what this test caught.
    //
    // Ten is what the data gives smoke at its second intensity (`field_type.json`: `translucency: 10`), and the value is a *multiplier on
    // the square's light transparency*, where higher means more absorbing. An intuitive 0.38 would make the smoke more transparent than open
    // air and brighten everything behind it - which is exactly what this test caught when the cast was first joined to the transparency rule.
    clear_light(&mut world);
    cast_lights_with(&mut world);

    let smoked = light(&world).max_at(6, 5);
    assert!(
        smoked < clear && smoked > 0.0,
        "dimmer, not dark: {smoked} against {clear}"
    );
}

#[test]
fn a_wall_in_the_store_stops_the_light_it_shadows() {
    let mut world = world_with_floor();
    for y in 0..12 {
        cdda_sim::square::set_terrain(&mut world, (8, y, 0), SOLID_TERRAIN);
    }
    world.spawn((
        Position { x: 5, y: 5, z: 0 },
        LightSource { luminance: 10.0 },
    ));
    cast_lights_with(&mut world);

    // **Behind the wall is the ambient floor, not zero.** `build_sunlight_cache` fills every square the sky cannot reach with `LIGHT_AMBIENT_LOW`
    // (`lightmap.cpp:340-341`), so the wall stops the **torch** and leaves the night's floor standing - which is the whole difference between `lit_level::LOW` and `DARK`
    // (`lightmap.cpp:686-696`). This test used to assert zero, which was the port before the light map met the sun.
    let light = light(&world);
    let in_front = light.max_at(7, 5);
    let behind = light.max_at(10, 5);
    assert!(
        in_front > behind,
        "**the torch's side is brighter than the wall's**: {in_front} against {behind}"
    );
    assert_eq!(
        behind,
        cdda_core_types::light::AMBIENT_LOW,
        "**and the wall leaves the reference's floor standing, not darkness**"
    );
}

#[test]
fn with_nothing_shining_the_answer_is_empty() {
    // **An open sky at night is dark, and that is the reference's own answer**: `build_sunlight_cache`'s `fully_outside` path fills the level with the **outdoor** light
    // (`lightmap.cpp:344-348`), which at night is zero. The ambient floor is for squares a **roof** covers - the wall test beside this one measures it at 3.5.
    let mut world = world_with_floor();
    cast_lights_with(&mut world);
    assert_eq!(light(&world).lit_squares(), 0);
}
