//! Whether a thing fits in a pocket.
//!
//! Reference: `item_pocket::can_contain` (`item_pocket.cpp:1435-1610`), whose checks a survivor feels in this order -
//! is there room left, is it too heavy, is it too big for the one thing this pocket takes, and does it beat the pocket's
//! shape. The port keeps the four that decide whether a thing goes in; it leaves out what only matters once a pocket
//! already holds something (mixing liquids, gases, ammo types), because a pocket holding nothing is the state a pickup
//! starts from and the rest needs contents the port cannot yet inspect.

/// A pocket, as much of it as decides what goes in.
///
/// Reference: the part of `pocket_data` that `can_contain` reads. `content::pockets::PocketSpec` holds all of it; this
/// is the slice the rule needs, so a test can build one without the whole record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// A pocket is a set of separate questions - watertight, airtight, holster, ablative - and the rules ask them one at a time, so a struct of bools is the honest shape;
// a bitmask would hide which question refused behind a decoder.
#[allow(clippy::struct_excessive_bools)]
pub struct Pocket {
    /// How much room it has, in millilitres.
    pub capacity_ml: i32,
    /// How much one thing may weigh, in grams; zero when the pocket does not care.
    pub max_weight_g: i32,
    /// The biggest single thing it takes, in millilitres; [`None`] when it does not care.
    pub max_item_ml: Option<i32>,
    /// Whether it holds a liquid without leaking (`pocket_data::watertight`, `item_pocket.cpp:1398-1402`).
    pub watertight: bool,
    /// Whether it holds a gas (`pocket_data::airtight`, `item_pocket.cpp:1403-1406`).
    pub airtight: bool,
    /// The longest thing it takes, in millimetres; zero when it does not care (`pocket_data::max_item_length`, `item_pocket.cpp:1418`).
    pub max_item_length_mm: i32,
    /// The shortest thing it takes, in millimetres; zero when it does not care (`pocket_data::min_item_length`, `item_pocket.cpp:1423`). A pocket that states a minimum takes
    /// nothing shorter, which is how a sheath refuses a toothpick.
    pub min_item_length_mm: i32,
    /// Whether it holds exactly one thing, like a holster.
    pub holster: bool,
    /// Whether it is an armour plate carrier (`pocket_data::ablative`, `item_pocket.cpp:1529-1554`), which takes one plate whatever its volume and refuses a second
    /// different one.
    pub ablative: bool,
}

/// What a pocket already holds, as far as the fit rule cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contents {
    /// How many things are in it.
    pub count: i32,
    /// How much room they take, in millilitres.
    pub volume_ml: i32,
    /// What they weigh, in grams.
    pub weight_g: i32,
}

/// Why a thing did or did not go in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fits {
    /// It goes in.
    Yes,
    /// It is bigger than the pocket's shape allows, whatever room is left.
    TooBigForThePocket,
    /// There is not enough room left.
    NoRoom,
    /// It is too heavy for the pocket.
    TooHeavy,
    /// The pocket takes one thing and already has it.
    AlreadyFull,
    /// It is a liquid and the pocket is not watertight (`ERR_LIQUID`, "can't contain liquid").
    WontHoldLiquid,
    /// It is a gas and the pocket is not airtight (`ERR_GAS`, "can't contain gas").
    WontHoldGas,
    /// It is longer than the pocket's shape allows (`ERR_TOO_BIG`, "item is too long").
    TooLong,
    /// It is shorter than the pocket's minimum (`ERR_TOO_SMALL`, "item is too short").
    TooShort,
}

/// Whether a thing fits in a pocket that already holds something.
///
/// Reference: `can_contain`, in the order it tests - the holster first (`item_pocket.cpp:1545`), then weight
/// (`:1559`), then volume (`:1564`), then the one-item limit.
#[must_use]
pub fn fits(
    pocket: Pocket,
    held: Contents,
    thing_volume_ml: i32,
    thing_weight_g: i32,
    thing_length_mm: Option<i32>,
) -> Fits {
    if pocket.holster && held.count > 0 {
        return Fits::AlreadyFull;
    }
    if pocket
        .max_item_ml
        .is_some_and(|most| thing_volume_ml > most)
    {
        return Fits::TooBigForThePocket;
    }
    // **The two length checks sit between the size and the weight**, as they do in the reference (`item_pocket.cpp:1418-1427`). A thing of **unknown** length skips both rather
    // than being measured as zero: zero would be shorter than any minimum and would refuse everything a caller could not measure.
    if let Some(length) = thing_length_mm {
        if pocket.max_item_length_mm > 0 && length > pocket.max_item_length_mm {
            return Fits::TooLong;
        }
        if pocket.min_item_length_mm > 0 && length < pocket.min_item_length_mm {
            return Fits::TooShort;
        }
    }
    if pocket.max_weight_g > 0 && held.weight_g + thing_weight_g > pocket.max_weight_g {
        return Fits::TooHeavy;
    }
    if held.volume_ml + thing_volume_ml > pocket.capacity_ml {
        return Fits::NoRoom;
    }
    Fits::Yes
}

/// **Whether a pocket will hold a liquid or a gas at all**, which is a different question from whether there is room.
///
/// Reference: `item_pocket::can_contain` (`item_pocket.cpp:1398-1406`): a liquid needs the pocket to be `watertight` (or to be a frozen liquid, which the port has no flag for), and a
/// gas needs it to be `airtight`. The reference asks this **before** the holster, the size and the weight, so a leaky pocket refuses water even when it is empty and huge - which is
/// why the answer is its own [`Fits`] rather than a size refusal.
#[must_use]
pub fn will_hold(pocket: Pocket, phase: crate::item_registry::Phase) -> Option<Fits> {
    match phase {
        crate::item_registry::Phase::Solid => None,
        crate::item_registry::Phase::Liquid => (!pocket.watertight).then_some(Fits::WontHoldLiquid),
        crate::item_registry::Phase::Gas => (!pocket.airtight).then_some(Fits::WontHoldGas),
    }
}
