//! A turn of the world, as a schedule with the stages declared.
//!
//! The reference's turn is one function that calls twenty subsystems in the order its own comments
//! depend on (`do_turn.cpp:642-655`). This port states that order once, as system sets, and lets the
//! ECS run them: scent, then what fell, then the fields, then the light the turn left behind.
//!
//! Everything a stage needs is in the store - the smell the character made is a component on it, the
//! wind is the weather's, the dice are a thing like any other. A stage takes `&mut World` and
//! nothing else.

use crate::{Where, singletons};
use bevy_ecs::prelude::*;
use cdda_core_types::rng::Rolls;

/// The stages of an environment turn, in the order they run.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TurnStage {
    /// **The map is brought up to date before anything reads it.**
    ///
    /// Reference: `game::update_map` runs at the top of `do_turn`, before the events, the fields or a creature, because every later stage reads squares: a chunk that has
    /// not been drawn yet has no ground for a creature to stand on and no furniture for a field to burn. The port draws the ring of chunks around the avatar.
    Map,
    /// The effects whose turn has come run first.
    ///
    /// Reference: `game::process_events` runs before the map and the creatures take their turn (`do_turn.cpp`), so a timed event that changes the world is already in
    /// place when the world's other stages read it.
    Scheduled,
    /// The character's smell spreads and fades.
    Scent,
    /// Every creature that can hear takes in the sounds this turn made.
    ///
    /// Reference: `sounds::process_sound` runs as the turn ends (`do_turn.cpp`), handing each sound to every monster within earshot and then clearing the list - so a
    /// creature's memory of a noise is settled **before** it takes its step.
    Sounds,
    /// Everything whose support went away falls.
    Falling,
    /// The vehicles take their turn: the ones nobody is driving burn their idle fuel here.
    ///
    /// Reference: `do_turn.cpp:653-655` runs `m.process_falling()`, then `m.vehmove()`, then `m.process_fields()` - a vehicle moves **after** the ground has settled under
    /// it and **before** the fields it sits in act, which is the order the port keeps.
    Vehicles,
    /// Every field takes its turn: fires, incendiaries, gases, then ageing.
    Fields,
    /// Every thing in the world gets a turn older.
    ///
    /// Reference: `map::process_items` runs after the fields and before the creatures (`do_turn.cpp:655-656`), and an item's rot clock advances inside it
    /// (`item::process_internal`); the port keeps that clock as [`crate::GroundItem::age`].
    Items,
    /// Every creature banks its speed and takes its step.
    ///
    /// Reference: `game::monmove` runs inside the turn, after the fields have had theirs and before the
    /// light is recomputed (`do_turn.cpp`). The order is declared here rather than implied by the code.
    Creatures,
    /// The light the turn left behind is recomputed.
    Light,
}

impl TurnStage {
    /// **The order the stages run in**, and the one declaration of it: the schedule chains these and the gate that guards the turn reads the same list.
    ///
    /// Reference: `do_turn.cpp:642-655`, whose own comments depend on the sequence. A port that let the order live in the shape of a tuple literal would have nothing to check
    /// it against.
    pub const ORDER: [Self; 10] = [
        Self::Map,
        Self::Scheduled,
        Self::Scent,
        Self::Sounds,
        Self::Falling,
        Self::Vehicles,
        Self::Fields,
        Self::Items,
        Self::Creatures,
        Self::Light,
    ];
}

/// Where the smell comes from this turn: the character, standing at `center`, depositing `deposit`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Component)]
pub struct ScentSource {
    /// The square the smell is laid from.
    pub center: (i32, i32),
    /// How much is laid this turn; zero means nothing.
    pub deposit: i32,
}

/// Marks the one entity holding [`ScentSource`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Component)]
pub struct TheScentSource;

/// The dice the turn draws from, held as a thing in the store.
#[derive(Debug, Default, Component)]
pub struct Random {
    /// The generator, taken out for the length of a draw and put back.
    pub rolls: Option<Rolls>,
}

/// Marks the one entity holding [`Random`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Component)]
pub struct TheRandom;

/// The stages that ran this turn, in the order they ran, when anything is watching.
///
/// A receipt, not a rule: it exists so a test can prove the declared order is the executed order, and
/// so the QA surface can print what a turn did.
#[derive(Debug, Default, Clone, PartialEq, Eq, Component)]
pub struct TurnTrace {
    /// The stages, in the order they ran.
    pub stages: Vec<TurnStage>,
}

/// Marks the one entity holding [`TurnTrace`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Component)]
pub struct TheTurnTrace;

/// Whether a square's ground will take gas spreading into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct GasCapacity {
    /// False for a square that holds gas out, as a sealed room does.
    pub accepts: bool,
}

/// Sets how much smell the character lays this turn, and where.
pub fn set_scent_source(world: &mut World, center: (i32, i32), deposit: i32) {
    let mut source = singletons::scent_source(world);
    source.center = center;
    source.deposit = deposit;
}

/// Puts a generator in the store, so a replay drives the same dice the reference did.
pub fn set_random(world: &mut World, rolls: Rolls) {
    singletons::put_rolls(world, rolls);
}

/// The stages that ran this turn.
#[must_use]
pub fn trace_of(world: &mut World) -> Vec<TurnStage> {
    singletons::turn_trace(world).stages.clone()
}

/// Every stage of an environment turn: its name, the system, and the set it runs in.
///
/// **One list, two consumers.** [`environment_schedule`] turns it into a bevy schedule, and [`run_turn`]'s profile path calls the same entries in the same order, so a
/// stage added or moved here is added or moved for both. The alternative - a second list in the profiler - is how a measurement starts lying about the thing it measures.
/// One stage: its name, the system, and the set it runs in.
pub type Stage = (&'static str, fn(&mut World), TurnStage);

/// **Every system a turn runs, in the order the stages run them**, which is the list both the schedule and the profiler walk.
///
/// The order of this list is not free: it must not go backwards through [`TurnStage::ORDER`], because the profiler runs the entries directly while the schedule runs them by set,
/// and an entry out of place makes the two disagree about what a turn is. `a_turn_has_one_order` is the gate that checks it.
pub const STAGES: &[Stage] = &[
    ("map", map_stage, TurnStage::Map),
    ("scheduled", scheduled_stage, TurnStage::Scheduled),
    ("scent", scent_stage, TurnStage::Scent),
    ("sounds", sounds_stage, TurnStage::Sounds),
    // **In the order the schedule runs them, not the order they were written.** `needs`, `digest`, `jobs` and `walk` are all in the creatures stage, and this list used to
    // put them before the falling, the vehicles and the fields - so the profiler measured a turn nobody plays. A list that is a second order for the same turn is exactly the
    // second source of truth this port is not allowed to have.
    ("falling", falling_stage, TurnStage::Falling),
    ("vehicles", vehicles_stage, TurnStage::Vehicles),
    ("fields", fields_stage, TurnStage::Fields),
    ("items", items_stage, TurnStage::Items),
    // **What a creature is wearing is recomputed before any rule asks what a limb costs** (`Character::calc_encumbrance`, `src/character.cpp:4026-4042`).
    (
        "encumbrance",
        crate::encumbrance::encumbrance_stage,
        TurnStage::Creatures,
    ),
    // **What a step costs is the body's, and the body is read after the encumbrance that moves it.**
    (
        "limb cost",
        crate::run_cost::limb_cost_stage,
        TurnStage::Creatures,
    ),
    // **The needs move the clocks the body mends on**, so the mending is chained after them inside the creatures stage rather than trusting the set to order two systems in it.
    (
        "healing",
        |world: &mut World| {
            needs_stage(world);
            healing_stage(world);
        },
        TurnStage::Creatures,
    ),
    ("digest", digest_stage, TurnStage::Creatures),
    // **Steps happen before the monsters act**, and inside the creatures stage, because `do_turn.cpp`'s creature phase is where every creature spends its turn - a survivor's
    // step is not an environment stage of its own.
    // **A job spends its turn before the steps are taken**, because the step a job decides is the step this turn walks: the reference's activity `do_turn` runs in the creature
    // phase and ends with `set_moves( 0 )` when it decided to walk (`activity_item_handling.cpp:3380-3388`).
    ("jobs", jobs_stage, TurnStage::Creatures),
    ("walk", walk_stage, TurnStage::Creatures),
    ("creatures", creatures_stage, TurnStage::Creatures),
    ("light", light_stage, TurnStage::Light),
];

// A schedule is a thing a turn **runs**, not a thing a turn **is**: rebuilding it each turn cost 160 ms of wall clock for 90 us of work, and the playtest gate paid it
// for 1,080 turns. The counter is what a test can see, because the cost itself is only wall clock.
std::thread_local! {
    static SCHEDULES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many turn schedules **this thread** has assembled.
#[must_use]
pub fn schedules_built() -> usize {
    SCHEDULES.with(std::cell::Cell::get)
}

/// The schedule a turn runs, with its stages declared in the reference's order.
#[must_use]
pub fn environment_schedule() -> Schedule {
    SCHEDULES.with(|count| count.set(count.get() + 1));
    let mut schedule = Schedule::default();
    // **The chain comes from [`TurnStage::ORDER`]**, not from a literal here: the order is declared once and both the scheduler and the gate that reads it use that declaration.
    // **`Scheduled` is part of the chain**, not a set that happens to run first: it was missing here once, so the due events floated free and the executor was within its rights
    // to run the scent before them - which it did the moment a system was added to the creatures stage.
    for pair in TurnStage::ORDER.windows(2) {
        if let [before, after] = pair {
            schedule.configure_sets((*before, *after).chain());
        }
    }
    for (_, system, set) in STAGES {
        schedule.add_systems(system.in_set(*set));
    }
    schedule
}

/// The turn's schedule, kept in the store so a turn does not rebuild it.
#[derive(Component)]
pub struct TurnSchedule(pub Schedule);

impl Default for TurnSchedule {
    /// An empty schedule, which the first turn replaces with [`environment_schedule`]'s.
    fn default() -> Self {
        Self(Schedule::default())
    }
}

/// Marks the one entity carrying the turn's schedule.
#[derive(Debug, Default, Component)]
pub struct TheTurnSchedule;

/// Runs one environment turn: the stages, in the order the schedule declares.
///
/// `CDDA_TURN_PROFILE=1` runs the same stages one at a time and prints what each cost, because a turn that
/// costs a second is a question about a stage and the schedule cannot answer it. The order comes from
/// [`STAGES`], the single list both paths read.
pub fn run_turn(world: &mut World) {
    if std::env::var_os("CDDA_TURN_PROFILE").is_some() {
        let mut spent: Vec<(&str, u128)> = Vec::with_capacity(STAGES.len());
        for (name, stage, _) in STAGES {
            let began = std::time::Instant::now();
            stage(world);
            spent.push((name, began.elapsed().as_micros()));
        }
        let total: u128 = spent.iter().map(|(_, micros)| micros).sum();
        eprintln!(
            "turn {}: {total} us - {}",
            crate::calendar::of(world).map_or(0, |calendar| calendar.turn),
            spent
                .iter()
                .map(|(name, micros)| format!("{name} {micros}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return;
    }
    // The schedule lives in the store like everything else, on one entity a marker names: built the first time a turn runs, then taken out, run, and put back. Taking it
    // out is what lets the schedule have the `&mut World` that running it needs, and a `Schedule` is two moves, not a copy.
    let holder = singletons::singleton::<TurnSchedule, TheTurnSchedule>(world);
    let mut schedule = match world.get_mut::<TurnSchedule>(holder) {
        Some(mut held) => std::mem::take(&mut held.0),
        None => Schedule::default(),
    };
    if schedule.systems_len() == 0 {
        schedule = environment_schedule();
    }
    schedule.run(world);
    if let Some(mut held) = world.get_mut::<TurnSchedule>(holder) {
        held.0 = schedule;
    } else {
        world.entity_mut(holder).insert(TurnSchedule(schedule));
    }
}

/// The reference's `Character::reset_stats`, whose first act is the minute's focus change: `once_every( 1_minutes )` calls `update_mental_focus`, and focus drifts a
/// tenth of the way towards its equilibrium each time. The port runs it with the creatures, because it is a change to a creature and not to the map.
fn focus_stage(world: &mut World) {
    // `once_every( 1_minutes )` in the reference: a minute is sixty turns of a hundred moves each.
    let Some(calendar) = crate::calendar::of(world) else {
        return;
    };
    if calendar.turn % 60 != 0 {
        return;
    }
    let mut creatures: Vec<bevy_ecs::entity::Entity> = Vec::new();
    let mut query = world
        .query_filtered::<bevy_ecs::entity::Entity, bevy_ecs::prelude::With<crate::skills::Focus>>(
        );
    for creature in query.iter(world) {
        creatures.push(creature);
    }
    for creature in creatures {
        // Reference: `Character::calc_focus_equilibrium` (`character.cpp:3852-3920`) counts the creature's **perceived pain** against its morale, and a masochist minds it
        // only past twenty. The pain is the component's own number, the morale the points on the creature.
        let morale = crate::morale::net_bonus_of(world, creature);
        let pain = world
            .get::<crate::creature::Pain>(creature)
            .map_or(0, |pain| pain.0);
        let masochist = crate::mutations::has(world, creature, "MASOCHIST");
        // Reference: `calc_focus_equilibrium` guards the subtraction with `!has_trait( trait_CENOBITE )` (`character.cpp:3868-3881`): a cenobite does not mind the pain at all.
        // Reference: `calc_focus_equilibrium` guards the subtraction with `!has_trait( trait_CENOBITE )` (`character.cpp:3868-3881`): a cenobite does not mind the pain at all.
        let effective = if crate::mutations::has(world, creature, "CENOBITE") {
            morale
        } else {
            crate::skills::effective_morale(morale, pain, masochist)
        };
        // Reference: `Character::calc_focus_equilibrium` ends by capping the answer on the creature's own sleepiness
        // (`focus_equilibrium_sleepiness_cap`, `character.cpp:3838-3850`), so a creature that has not slept for days cannot rest its mind at all.
        // Reference: `calc_focus_equilibrium` (`character.cpp:3856-3866`) lowers the equilibrium by fifty while the creature is **learning from a book**, which the port knows by
        // the lesson the reading activity leaves on it. Reading for anything else - a book it has outgrown, a magazine - costs nothing.
        let learning = world.get::<crate::reading::Lesson>(creature).is_some();
        let equilibrium = crate::skills::sleepiness_cap(
            crate::skills::focus_equilibrium_while_learning(effective, learning),
            crate::needs::sleepiness_of(world, creature),
        );
        crate::skills::update_focus_towards(world, creature, equilibrium);
    }
}

/// The body's own clock: every five minutes a creature's sleepiness climbs by `roll_remainder( rates.sleepiness * five_mins )`.
///
/// Reference: `Character::update_needs` (`character.cpp:5145-5175`), which the game runs on `once_every( 5_minutes )`. The port keeps the rates on the creature
/// (`NeedsRatesOf`), so a creature that has no rates stored is one the clock does not touch.
fn needs_stage(world: &mut World) {
    let Some(calendar) = crate::calendar::of(world) else {
        return;
    };
    if calendar.turn % 300 != 0 {
        return;
    }
    let mut creatures: Vec<(bevy_ecs::entity::Entity, crate::needs::NeedsRates)> = Vec::new();
    let mut query = world.query::<(bevy_ecs::entity::Entity, &crate::needs::NeedsRatesOf)>();
    for (creature, rates) in query.iter(world) {
        creatures.push((creature, rates.0));
    }
    let mut rolls =
        singletons::take_rolls(world).unwrap_or_else(|| cdda_core_types::rng::Rolls::new(0));
    for (creature, rates) in creatures {
        // Reference: `calc_needs_rates` ends by passing hunger, sleepiness and thirst through the enchantment cache (`character.cpp:5313-5316`), so a mutation that changes
        // how fast a creature wears out changes the clock itself rather than describing it.
        let rates = crate::needs::rates_with_enchantments(world, creature, rates);
        // Reference: `update_needs` runs one clock in two directions - a waking creature gets sleepless, a sleeping one recovers - and never both at once.
        if world.get::<crate::needs::Asleep>(creature).is_some() {
            let recovery = crate::needs::recovery_rate(0);
            let _ = crate::needs::sleep_off(world, creature, recovery, 5, &mut rolls);
            continue;
        }
        crate::needs::climb_sleepiness(world, creature, rates, 5, true, false, &mut rolls);
    }
    singletons::put_rolls(world, rolls);
}

/// **The body's mending runs in the turn.**
///
/// Reference: `Character::update_body`, which updates the needs and then calls `mend( ... )` (`character.cpp`). The port puts this in the creatures stage **chained after `needs`**, because the healing rate the
/// reference reads is the same body's state and a creature's clocks should be this turn's when its limbs are looked at.
fn healing_stage(world: &mut World) {
    let mut creatures: Vec<bevy_ecs::entity::Entity> = Vec::new();
    let mut query = world.query::<(bevy_ecs::entity::Entity, &crate::creature::Body)>();
    for (creature, body) in query.iter(world) {
        if body
            .parts
            .iter()
            .any(|part| part.mending.as_ref().is_some_and(|limb| limb.broken))
        {
            creatures.push(creature);
        }
    }
    if creatures.is_empty() {
        return;
    }
    let mut rolls =
        singletons::take_rolls(world).unwrap_or_else(|| cdda_core_types::rng::Rolls::new(0));
    for creature in creatures {
        // **The rate is the body's own**: `healing_rate_of` composes the enchantments and the rest quality, and a creature with none of either mends at the base rate the option states.
        let rate = crate::regeneration::healing_rate_of(world, creature, 1.0, 0.0, 0.0);
        let Some(mut body) = world.entity_mut(creature).take::<crate::creature::Body>() else {
            continue;
        };
        let _ = body.mend(world, rate, 1.0, false, &mut rolls);
        world.entity_mut(creature).insert(body);
    }
    singletons::put_rolls(world, rolls);
}

/// The body's food clock: every five minutes a creature digests what it has eaten.
///
/// Reference: `Character::update_stomach` (`character_body.cpp:935-1019`), run by the game on `once_every( 5_minutes )`. The rates, the figures and the body are all
/// components; the enchantment pair comes from the creature's own cache, and the dice are `roll_remainder( rates.* * five_mins )`, exactly as the reference draws them.
fn digest_stage(world: &mut World) {
    let Some(calendar) = crate::calendar::of(world) else {
        return;
    };
    if calendar.turn % 300 != 0 {
        return;
    }
    let turn = calendar.turn;
    let effects = crate::effect_registry::types_of(world);
    let mut creatures: Vec<(
        bevy_ecs::entity::Entity,
        crate::needs::NeedsRates,
        crate::body::BodyClock,
    )> = Vec::new();
    let mut query = world.query::<(
        bevy_ecs::entity::Entity,
        &crate::needs::NeedsRatesOf,
        &crate::body::BodyClock,
    )>();
    for (creature, rates, clock) in query.iter(world) {
        creatures.push((creature, rates.0, *clock));
    }
    let mut rolls =
        singletons::take_rolls(world).unwrap_or_else(|| cdda_core_types::rng::Rolls::new(0));
    for (creature, rates, clock) in creatures {
        let Some(mut body) = world.get::<crate::body::Needs>(creature).cloned() else {
            continue;
        };
        let (add, multiply) = match crate::mutation_data::holder(world) {
            Some(data) => crate::mutations::enchantment_values(
                world,
                creature,
                &data,
                "STOMACH_SIZE_MULTIPLIER",
            ),
            None => (0.0, 0.0),
        };
        let rates = crate::needs::rates_with_enchantments(world, creature, rates);
        let digestion = crate::digest::MetabolicRates {
            kcal: rates.kcal,
            hunger: rates.hunger,
            thirst: rates.thirst,
            sleepiness: rates.sleepiness,
        };
        #[allow(clippy::cast_precision_loss)]
        let hunger_roll = crate::roll_remainder(f64::from(rates.hunger * 5.0), &mut rolls);
        #[allow(clippy::cast_precision_loss)]
        let thirst_roll = crate::roll_remainder(f64::from(rates.thirst * 5.0), &mut rolls);
        // Reference: `Character::update_stomach` takes `half_hours` as the whole half hours that have gone by, so solids move in thirty-minute steps while the tick that
        // asks is five minutes long. The clock remembers how many it has already handed over.
        let half_hours = (turn / 1_800).saturating_sub(clock.half_hours_done);
        let inputs = crate::body::BodyInputs {
            five_mins: 5,
            half_hours,
            kcal_per_time: clock.kcal_per_time,
            healthy_kcal: clock.healthy_kcal,
            hunger_roll,
            thirst_roll,
            time_since_ate: clock.time_since_ate,
            foodless: clock.foodless,
            no_thirst: clock.no_thirst,
            mycus: clock.mycus,
            height_cm: clock.height_cm,
            organic_size: clock.organic_size,
        };
        // The tables the digestion consults: an empty one is a body that holds no vitamins, which is what a world with no loader installed answers.
        let vitamins = crate::vitamin_registry::vitamins_of(world);
        let effects = effects.clone();
        body.update_stomach(&digestion, &inputs, &vitamins, &effects, (add, multiply));
        world.entity_mut(creature).insert(body);
        let mut advanced = clock;
        advanced.half_hours_done = turn / 1_800;
        world.entity_mut(creature).insert(advanced);
    }
    singletons::put_rolls(world, rolls);
}

/// Hands this turn's sounds to the creatures that can hear them.
fn sounds_stage(world: &mut World) {
    note(world, TurnStage::Sounds);
    crate::hearing::hear_sounds(world);
}

/// **The people with jobs spend their turn on them.** Every creature with a `Doing` whose activity works in a zone gets one turn of [`crate::multiple_work::work_a_turn`]: look
/// for work, end if there is none, walk towards it if there is.
///
/// The faction is **the player's**, `your_followers`, because the reference asks `_fac_id( you )` (`activity_item_handling.cpp:162-166`) - the character's own faction - and the
/// port has no faction per character yet. The NPCs whose jobs this runs are the player's followers, which is the case the reference's own dialogue creates.
fn jobs_stage(world: &mut World) {
    let workers: Vec<bevy_ecs::entity::Entity> = world
        .iter_entities()
        .filter(|entity| {
            entity.get::<crate::npcs::Npc>().is_some()
                && entity.get::<crate::creature::Doing>().is_some()
        })
        .map(|entity| entity.id())
        .collect();
    for worker in workers {
        let _ = crate::multiple_work::work_a_turn(world, worker, "your_followers", (66, 66));
    }
}

fn walk_stage(world: &mut World) {
    crate::walk::take_steps(world);
}

fn creatures_stage(world: &mut World) {
    note(world, TurnStage::Creatures);
    // Reference: `Creature::process_turn` opens with `decrement_summon_timer()` (`creature.cpp:372-378`), so a summon whose lease ran out is gone **before** anything else in the
    // turn looks at it - which is why this is the first thing the creatures stage does.
    crate::summoned::expire(world);
    // What every creature is wearing is worked out before anything acts: a blow this turn asks what the armour
    // was at the start of it, not what it became afterwards.
    focus_stage(world);
    crate::creature::dress(world);
    // Reference: `monster::process_turn` mends a monster before it acts (`monster.cpp:4094`), so a creature one point from death this turn can still take its step.
    crate::regeneration::mend_everyone(world);
    // Reference: `monster::process_turn` regrows a monster's nerve in the same pass that mends it (`monster.cpp:3493-3512`), so a monster that calmed down and one that mended happen
    // before anything acts this turn.
    crate::creature::regen_everyones_nerve(world);
    // Reference: the `CORNERED_FIGHTER` block sits in the same per-turn pass (`monster.cpp:3518`), so a cornered monster is spooked before it decides where to walk.
    crate::creature::cornered_fighters_lose_their_nerve(world);
    // Reference: `Character::update_stamina` gives a character its wind back every turn (`character.cpp:7022-7082`), which is what makes a long fight cost something and a short
    // one recoverable. A creature with no wind has nothing to recover, so the sweep is written to skip it rather than to give it a pool it never had.
    let windy: Vec<Entity> = world
        .query::<(Entity, &crate::creature::Stamina)>()
        .iter(world)
        .map(|(entity, _)| entity)
        .collect();
    // Reference: **the dodge pool refills with the wind** (`character.cpp:2520-2528`: asleep sets it to zero, and a body with moves left refills it to `get_num_dodges()`). The two sit in the same
    // pass because they are the same idea - what the body has left to spend this turn - and a body that is asleep has spent both.
    let dodging: Vec<Entity> = world
        .query::<(Entity, &crate::creature::Dodges)>()
        .iter(world)
        .map(|(entity, _)| entity)
        .collect();
    for entity in dodging {
        let asleep = crate::applied_effects::has(world, entity, "sleep");
        if let Some(mut dodges) = world.get_mut::<crate::creature::Dodges>(entity) {
            dodges.left = if asleep {
                0
            } else {
                crate::creature::Dodges::default().left
            };
        }
    }
    for entity in windy {
        let winded = crate::applied_effects::has(world, entity, "winded");
        let _back = crate::regeneration::recover_wind(
            world,
            entity,
            crate::regeneration::BASE_WIND_BACK_PER_TURN,
            winded,
            1,
        );
    }
    // The dead are cleared before anything acts, so a creature killed this turn does not also walk.
    // The dead are cleared before anything acts, so a creature killed this turn does not also walk. When the content has said what a corpse is, the sweep leaves one behind -
    // `monster::die` puts a corpse on the map (`monster.cpp`), and a corpse is what can be butchered and what can get up again.
    if let Some((corpse_item, volumes)) = crate::creature::corpse_kind(world) {
        let _bodies = crate::creature::reap_dead_creatures_as_corpses(world, corpse_item, |kind| {
            volumes.get(&kind).copied().unwrap_or(0)
        });
    } else {
        crate::creature::reap_dead_creatures(world);
    }
    crate::creature::take_turns(world);
}

fn note(world: &mut World, stage: TurnStage) {
    singletons::turn_trace(world).stages.push(stage);
}

/// Runs the effects whose turn has come - the reference's `game::process_events`, which the turn loop calls before anything acts.
fn scheduled_stage(world: &mut World) {
    note(world, TurnStage::Scheduled);
    if let Some(speaker) = crate::missions::avatar(world) {
        crate::timed_events::process_due(world, speaker);
    }
}

fn scent_stage(world: &mut World) {
    note(world, TurnStage::Scent);
    let source = *singletons::scent_source(world);
    crate::scent::advance_scent(world, source.center, source.deposit);
}

fn falling_stage(world: &mut World) {
    note(world, TurnStage::Falling);
    crate::process_falling_turn(world);
}

fn vehicles_stage(world: &mut World) {
    note(world, TurnStage::Vehicles);
    // **The driver's intent, then their hand, then the step**: the press sets the cruise, the cruise sets the throttle, the throttle burns fuel and the car moves.
    crate::vehicle_move::apply_controls(world);
    crate::vehicle_move::drive_vehicles(world);
    crate::vehicle_move::move_vehicles(world);
    // **Then the cable**: a tower that has just moved drags what is behind it, which is `do_towing_move` sitting at the end of the reference's own `map::move_vehicle`.
    crate::vehicle_tow::tow_vehicles(world);
    crate::vehicle_drive::idle_vehicles(world);
}

fn fields_stage(world: &mut World) {
    note(world, TurnStage::Fields);
    let windpower = crate::weather::wind_of(world, 0);
    let refusing = singletons::refusing_gas(world);
    let mut rolls = singletons::take_rolls(world).unwrap_or_else(|| Rolls::new(0));
    // **No snapshot**: the sweep asks the store, one question at a time, so a fire that burns a plank changes what the next square's answer says. `None` is the production path.
    let sweep = crate::run_field_sweep(
        world,
        None,
        windpower,
        |_, to| !refusing.contains(&to),
        &mut rolls,
    );
    // **What the fields asked for, placed after the sweep.** The reference defers the same way - the processor records the request and
    // map::spawn_monsters puts the monsters down once processing is over - because the group table and the creatures are not the sweep's to hold.
    for pending in &sweep.spawns {
        crate::monster_spawning::spawn_the_monsters_a_field_asked_for(world, pending, &mut rolls);
    }
    burn_whoever_stands_in_fire(world, &mut rolls);
    singletons::put_rolls(world, rolls);
}

/// **Every thing in the world gets a turn older.**
///
/// Reference: `map::process_items` runs after the fields and before the creatures (`do_turn.cpp:655-656`), and an item's rot clock advances inside it
/// (`item::process_internal`); the port keeps that clock as [`crate::GroundItem::age`]. This is the 65 F rate, one turn a turn; the temperature that
/// `crate::rot::hourly_rotpoints_at_temp` gives is not applied yet.
fn items_stage(world: &mut World) {
    note(world, TurnStage::Items);
    // **A frozen thing does not rot.** Reference: `item::calc_rot` (`item.cpp:8205-8212`) returns before adding anything when `calc_hourly_rotpoints_at_temp` (`:8184-8203`)
    // says zero, which it does at or below freezing. The port's age is turns at the 65 F rate, so the gate is the exact half; the slope above freezing is declared.
    let mut frozen: Vec<bevy_ecs::entity::Entity> = Vec::new();
    {
        let mut squares = world.query::<(bevy_ecs::entity::Entity, &crate::Position)>();
        for (entity, at) in squares.iter(world) {
            if crate::weather::temperature_at_now(world, (at.x, at.y, at.z))
                .is_some_and(|kelvin| crate::rot::hourly_rotpoints_at_temp(kelvin - 273.15) <= 0.0)
            {
                frozen.push(entity);
            }
        }
    }
    // The borrow of the store is exclusive in the pass that ages, so the numbers are taken first and the shelf lives read afterwards.
    let mut aged: Vec<(bevy_ecs::entity::Entity, crate::ItemTypeId, i64)> = Vec::new();
    let mut query = world.query::<(bevy_ecs::entity::Entity, &mut crate::GroundItem)>();
    for (entity, mut item) in query.iter_mut(world) {
        if !frozen.contains(&entity) {
            item.age = item.age.saturating_add(1);
        }
        aged.push((entity, item.kind, item.age));
    }
    // **Food rots away past twice its shelf life**, and only on the map: the reference removes a rotten item only when it has no carrier (`process_temperature_rot`, `item.cpp:13622`, with
    // `has_rotten_away` at `:13359-13366`). What the reference then leaves or spawns is `map::rotten_item_spawn` (`map.cpp:8305-8340`), which the port declares rather than invents.
    let mut doomed: Vec<bevy_ecs::entity::Entity> = Vec::new();
    for (entity, kind, age) in aged {
        if world.get::<crate::creature::Carried>(entity).is_some() {
            continue;
        }
        if crate::rot::has_rotten_away(age, crate::item_registry::spoils_of(world, kind)) {
            doomed.push(entity);
        }
    }
    // What a rotten thing leaves behind, before it is removed: the monsters its data names (`map.cpp:8331-8361`). The rule needs the world to itself to spawn, so it runs here,
    // on the same pass that aged them.
    if let Some(mut rolls) = crate::singletons::take_rolls(world) {
        for entity in &doomed {
            let made = crate::rot::spawn_from_rot(world, *entity, &mut rolls);
            if made > 0 {
                crate::messages::push(world, "Something has crawled out of the rot!");
            }
        }
        crate::singletons::put_rolls(world, rolls);
    }
    for entity in doomed {
        world.despawn(entity);
    }
}

/// Burns the creatures standing in fire, once a turn.
///
/// Reference: the fire field's own creature work runs in `map::process_fields_in_submap` (`map_field.cpp:1626-1702`), which is the same pass that ages the fields - so the port runs it
/// here, in the fields stage, after the sweep. **The per-part draws are the reference's** ([`crate::burning::fire_burn`]); what the port cannot yet do is keep a body part's own hit points,
/// so the draws are **summed onto the creature's pool** and the summary says so.
fn burn_whoever_stands_in_fire(world: &mut World, rolls: &mut Rolls) {
    /// `fd_fire` in the reference's `field_type` numbering.
    const FIRE: crate::FieldId = crate::FieldId(14);

    let mut standing: Vec<bevy_ecs::entity::Entity> = Vec::new();
    let Some(mut query) = world.try_query_filtered::<bevy_ecs::entity::Entity, bevy_ecs::prelude::With<crate::creature::Health>>() else {
        return;
    };
    standing.extend(query.iter(world));
    for creature in standing {
        let Some(at) = world.get::<crate::Position>(creature).copied() else {
            continue;
        };
        let intensity = crate::field_strength_at(world, (at.x, at.y, at.z), FIRE);
        if intensity < 1 {
            continue;
        }
        // The reference asks whether the creature is on the ground; the port's creatures do not fall prone yet, so every one of them stands.
        let burns = crate::burning::fire_burn(intensity, false, &[], rolls);
        let total: i32 = burns.iter().map(|(_, damage)| *damage).sum();
        if total > 0 {
            #[allow(clippy::cast_precision_loss)]
            crate::creature::hurt(world, creature, total as f32);
        }
        // Reference: `deal_damage` with heat sets the creature alight with a chance equal to the damage (`creature.cpp:1482-1484`), which is what keeps a burning creature burning.
        let mut lit = None;
        if let Some(turns) = crate::creature::heat_sets_alight(total, rolls) {
            lit = Some(turns);
        }
        if let Some(turns) = lit
            && let Some(kind) = crate::effect_registry::kind_of(world, "onfire")
        {
            crate::applied_effects::add(
                world,
                creature,
                crate::effects::ActiveEffect::new(&kind, turns, 1),
            );
        }
    }
}

/// **Brings the map up to date around the avatar**, which is `game::update_map`'s job at the top of a turn.
///
/// A tile already drawn is not drawn again, and a tile that came into reach is; with no overmap, or a terrain with no mapgen, nothing is drawn and nothing is recorded - the
/// stage is safe in a world that has only a store.
fn map_stage(world: &mut World) {
    note(world, TurnStage::Map);
    let Some(avatar) = crate::missions::avatar(world) else {
        return;
    };
    let Some(position) = world.get::<crate::Position>(avatar) else {
        return;
    };
    let square = (position.x, position.y);
    crate::mapgen_chunks::ensure_around(world, square, 1);
}

fn light_stage(world: &mut World) {
    note(world, TurnStage::Light);
    crate::clear_light(world);
    crate::cast_lights_with(world);
}

impl TurnStage {
    /// The stages in the order they run, for a reader that wants to check the schedule.
    ///
    /// **The declaration is [`Self::ORDER`]**, not a copy of it: this used to repeat the list, so a stage added to one and not the other made the schedule and the gate that
    /// guards it disagree.
    #[must_use]
    pub fn order() -> [Self; 10] {
        Self::ORDER
    }
}

impl Where {
    /// Whether this scope covers a square.
    #[must_use]
    pub fn covers(self, square: (i32, i32, i32)) -> bool {
        self.holds(square)
    }
}
