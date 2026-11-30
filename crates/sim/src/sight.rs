//! How well a character can make out fine detail.
//!
//! Reference: `Character::fine_detail_vision_mod()` (`character.cpp:2916-2947`), which the reading rules multiply time by and the crafting rules gate on. It is **a multiplier, so smaller is
//! better**: one is "no penalty" and eleven is "you cannot see".

/// How much harder fine work is, from the light on the character and the light around them.
///
/// Reference: `Character::fine_detail_vision_mod()`:
///
/// ```text
/// if( is_blind() || ( ( boomered || darkness ) && !PER_SLIME_OK ) ) return 11.0;
/// float own_light     = std::max( 1.0f, LIGHT_AMBIENT_LIT - active_light() - 2.0f );
/// float ambient_light = std::max( 1.0f, LIGHT_AMBIENT_LIT - ambient_light_at( p ) + 1.0f );
/// return std::min( own_light, ambient_light );
/// ```
///
/// **Light the character carries is worth three more than ambient light**: the `-2` against the `+1` means a lamp is treated as three points brighter than the same brightness on the floor, because
/// they can point it where they need it. **Both answers are floored at one**, so more light than `LIGHT_AMBIENT_LIT` (ten, `lightmap.h:19`) never makes the work easier than it already is - there is no
/// bonus for standing in the sun.
#[must_use]
pub fn fine_detail_vision_mod(impaired: bool, active_light: f32, ambient_light: f32) -> f32 {
    /// `LIGHT_AMBIENT_LIT` (`lightmap.h:19`): the light level at which the penalty is gone.
    const LIGHT_AMBIENT_LIT: f32 = 10.0;
    if impaired {
        return 11.0;
    }
    let own_light = (LIGHT_AMBIENT_LIT - active_light - 2.0).max(1.0);
    let around = (LIGHT_AMBIENT_LIT - ambient_light + 1.0).max(1.0);
    own_light.min(around)
}

/// **Whether a viewer on one square can see another**, along the straight line between them.
///
/// Reference: `map::sees( from, to, range )` (`map.cpp:1290-1310`), which walks the line the opengl/`line_to` way and calls `transparency` at every step; a square whose
/// `transparency` is zero is the wall the sight fails at, and the **target itself** is not asked - a wall next to a viewer is seen, because a wall is a thing.
///
/// The reference casts a **ray** through every point of the line and asks whether the light survives; the port walks the same squares with Bresenham's integer line, which is the same
/// set of squares for the distances a character can see and does not need this port's light map to exist first. When the light map arrives, this is the function it replaces.
#[must_use]
pub fn sees(world: &bevy_ecs::prelude::World, from: (i32, i32, i32), to: (i32, i32, i32)) -> bool {
    if from == to {
        return true;
    }
    let Some(table) = crate::singletons::prototypes(world).map(|prototypes| &prototypes.terrain)
    else {
        // **A world that has never been told what is transparent** is one where nothing is known to block, and drawing everything is the honest answer rather than drawing nothing.
        return true;
    };
    let mut at = from;
    let (dx, dy) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
    let (sx, sy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    let mut error = dx - dy;
    loop {
        if at != from && at != to {
            let Some(code) = crate::square::terrain_at(world, at) else {
                return false;
            };
            if table.transparency(code) <= 0.0 {
                return false;
            }
        }
        if at == to {
            return true;
        }
        let doubled = error * 2;
        if doubled > -dy {
            error -= dy;
            at.0 += sx;
        }
        if doubled < dx {
            error += dx;
            at.1 += sy;
        }
    }
}
