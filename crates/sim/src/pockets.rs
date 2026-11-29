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

/// **What a refusal is called in this smaller vocabulary**, which is the mapping both entry points need.
#[must_use]
pub fn refusal_of(error: &crate::InsertError) -> Fits {
    match error {
        crate::InsertError::TooLong { .. } => Fits::TooLong,
        crate::InsertError::TooShort { .. } => Fits::TooShort,
        crate::InsertError::TooHeavy { .. } => Fits::TooHeavy,
        crate::InsertError::TooBigItem { .. } => Fits::TooBigForThePocket,
        crate::InsertError::HolsterOccupied => Fits::AlreadyFull,
        crate::InsertError::WrongPhase { phase } => match phase {
            crate::item_registry::Phase::Liquid => Fits::WontHoldLiquid,
            crate::item_registry::Phase::Gas => Fits::WontHoldGas,
            crate::item_registry::Phase::Solid => Fits::NoRoom,
        },
        // Every other refusal is a question this smaller vocabulary cannot ask; a room refusal is the honest name for it.
        _ => Fits::NoRoom,
    }
}

/// **The pocket's data as the one rule reads it**, translated from the smaller shape a caller has.
///
/// Two of the translations are meaning changes rather than field moves, and both are the reason this lives in one place: a **zero weight limit means "no limit"** in the shape and a
/// real zero grams in the data, and a **zero length limit** means the same as no limit in both.
#[must_use]
pub fn data_of(pocket: Pocket) -> crate::PocketData {
    crate::PocketData {
        capacity_ml: i64::from(pocket.capacity_ml),
        weight_capacity_grams: if pocket.max_weight_g > 0 {
            i64::from(pocket.max_weight_g)
        } else {
            i64::MAX
        },
        watertight: pocket.watertight,
        airtight: pocket.airtight,
        max_item_length_mm: i64::from(pocket.max_item_length_mm),
        min_item_length_mm: i64::from(pocket.min_item_length_mm),
        min_item_volume_ml: 0,
        items: Vec::new(),
        flags: Vec::new(),
        materials: Vec::new(),
        holster: pocket.holster,
        max_item_volume_ml: pocket.max_item_ml.map(i64::from),
        ammo: Vec::new(),
        ablative: pocket.ablative,
    }
}

/// Whether a thing fits in a pocket that already holds something.
///
/// **This is an adapter, not a second rule.** It builds the data the store's insertion asks about and hands the question to [`crate::check_in`], which is the port's one
/// implementation of `item_pocket::can_contain`. The pocket shape carries the questions this smaller signature has no room for (accept-lists, ammunition), so an empty list goes
/// with them - and the two answers cannot drift apart, because there is only one.
#[must_use]
pub fn fits(
    pocket: Pocket,
    held: Contents,
    thing_volume_ml: i32,
    thing_weight_g: i32,
    thing_length_mm: Option<i32>,
) -> Fits {
    let mut data = data_of(pocket);
    // **A caller that does not know the length gets no length question**: `None` means "not measured", which is not the same as zero - the store's rule reads a real zero as a
    // thing with no length at all, and refusing every unmeasured payload on a minimum would be the opposite mistake.
    if thing_length_mm.is_none() {
        data.max_item_length_mm = 0;
        data.min_item_length_mm = 0;
    }
    // **An unmeasured length is zero here**, which is the one place the two paths differ on purpose: `check_in` reads zero as "not measured" for the length limits
    // (`compatibility_refusal` asks `> 0` before the maximum and after the minimum), which is exactly what `None` means in this signature.
    let facts = crate::ItemFacts {
        volume_ml: i64::from(thing_volume_ml),
        weight_grams: i64::from(thing_weight_g),
        length_mm: i64::from(thing_length_mm.unwrap_or(0)),
        ..crate::ItemFacts::solid(0)
    };
    let remaining_ml = i64::from(pocket.capacity_ml) - i64::from(held.volume_ml);
    let remaining_weight_grams = data
        .weight_capacity_grams
        .saturating_sub(i64::from(held.weight_g));
    match crate::check_in(
        &data,
        &facts,
        remaining_ml,
        remaining_weight_grams,
        held.count > 0,
        None,
    ) {
        Ok(()) => Fits::Yes,
        Err(error) => refusal_of(&error),
    }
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
