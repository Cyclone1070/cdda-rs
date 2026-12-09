//! Scripted headless playtests: a world described in a file, played step by step, checked as it goes.
//!
//! A scenario is plain text, one verb per line, and it is deliberately as small as the port is:
//!
//! ```text
//! world 12 flammable
//! seed 7
//! fire 6 6 2 500
//! turn 5
//! expect changed 1
//! expect fire 6 6
//! ```
//!
//! The point is a gate a person can read: when a behaviour changes, the scenario says which turn
//! changed how many squares, and the assertion that fails names the verb that failed. Anything the
//! script does not understand is an error, not a comment - a scenario that silently ignores half its
//! lines is worse than one that refuses to run.

pub mod capture;
pub mod frames;
pub mod png;
pub mod qa;

use bevy_ecs::prelude::*;

/// One step of a scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A world of `side` by `side` squares of floor, flammable or bare.
    World {
        /// How many squares on a side.
        side: i32,
        /// Whether the floor feeds a fire.
        flammable: bool,
    },
    /// Installs the game's own vitamin and effect tables from the reference's JSON, as its factories do at start-up.
    Data,
    /// Renames the place for an hour, the way the `place_override` dialogue effect does.
    PlaceOverride(String),
    /// Asserts what the place is called now.
    ExpectPlace(String),
    /// The dice every later draw comes from.
    Seed(u32),
    /// Where the character lays its smell, and how much.
    Scent {
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// A fire, with how hard it burns and how long it has burned.
    Fire {
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
        /// Its strength.
        intensity: i32,
        /// Its age, in the reference's units.
        age: i64,
    },
    /// Take this many turns.
    Turn(u32),
    /// Sets the world's clock, in turns since the epoch, which is how a playtest reaches a rule that waits days.
    Date(i64),
    /// Says the survivor should be wearing an effect, by the data's own id.
    ExpectEffect(String),
    /// Says a monster standing on a square should be wearing an effect.
    ExpectMonsterEffect {
        /// The effect's id, as the data spells it.
        id: String,
        /// The square the monster should be standing on.
        x: i32,
        /// The square the monster should be standing on.
        y: i32,
    },
    /// Says how many monsters in the world are wearing an effect, wherever they have walked to.
    ExpectMonstersWithEffect {
        /// How many monsters should be wearing it.
        count: u32,
        /// The effect's id, as the data spells it.
        id: String,
    },
    /// The last turn changed exactly this many squares.
    ExpectChanged(usize),
    /// A fire stands on this square.
    ExpectFireAt(i32, i32),
    /// Nothing burns on this square.
    ExpectNoFireAt(i32, i32),
    /// Put a survivor on the square, which is who the item steps act through.
    Survivor {
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Install the game's own item data, so the store knows what things are.
    Items,
    /// Put one of a thing in the survivor's hands.
    Give {
        /// The item's id, as the data spells it.
        item: String,
        /// How many.
        count: i32,
    },
    /// Throws what the survivor carries at a square.
    Throw {
        /// The item's id, as the data spells it.
        item: String,
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// An item of this kind lies on exactly this square.
    ExpectItemAt {
        /// The item's id, as the data spells it.
        item: String,
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Draws the view to a PNG, so the screen a scenario produces can be diffed.
    Shot(String),
    /// Aims a gun the survivor holds, spending moves to take recoil down.
    ///
    /// Reference: the `AIM` activity's loop over `Character::aim_per_move` (`character.cpp:1146-1210`) - the gain per move, the floor that stops it, and the limit the sights impose.
    Aim {
        /// The gun being aimed, by id.
        gun: String,
        /// How many moves to spend aiming.
        moves: i32,
    },
    /// Fires a burst from a gun the survivor holds: several shots, one after another, each carrying the last one's recoil.
    ///
    /// Reference: `Character::fire_gun`'s `for( curshot < burst_size )` (`src/ranged.cpp:1130-1240`).
    Burst {
        /// The gun's id in the guns table.
        gun: String,
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
        /// How many shots to ask for. A gun that runs dry fires fewer.
        shots: i32,
        /// How many rounds the gun holds when it is handed over.
        rounds: i32,
    },
    /// Shoots a gun the survivor holds at a square, with a number of rounds in it.
    ///
    /// Reference: `Character::fire_gun` (`src/ranged.cpp:1050-1200`) - the shot's price, its own error, the range it is judged at and the blow it does on landing.
    Shoot {
        /// The gun's id in the guns table, such as `ruger_mini`.
        gun: String,
        /// Which round it fires, when the line names one: `shoot ruger_mini 556_incendiary at 4 0 1`. **The round is what carries the ammunition
        /// effects** (round 1174's dump column), so a scenario that wants a fire round has to be able to name it rather than take whatever the gun's
        /// ammunition type happens to resolve to first.
        round: Option<String>,
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
        /// How many rounds the gun holds when it is handed over.
        rounds: i32,
    },
    /// Puts an item in the survivor's hands, which is what a blow is built from.
    Wield {
        /// The item's id.
        item: String,
    },
    /// Cut up the body the survivor is standing on, quickly or as a full job.
    Butcher {
        /// Whether the job is the quick one, which is a different multiplier in `butcher_time_to_cut`.
        quick: bool,
        /// Whether it is a **dissection**: it reads the body's dissection list and asks for a fine blade (`butchery.cpp:632`).
        dissect: bool,
    },
    /// Swings at whatever stands on a square.
    Attack {
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Tells every monster to walk towards a square, which is what makes it swing at what stands there.
    Goal {
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Loads the monster definitions the game's data defines.
    Monsters,
    /// Puts a monster on the map, by the name its type has in the data.
    Monster {
        /// The type's id, as the data spells it.
        id: String,
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Expects the survivor to have lost at least this many hit points.
    ExpectHurt(i32),
    /// Expects some creature to be this close to the survivor, in squares.
    ExpectMonsterNear(i32),
    /// Expects the creature standing on this square to have exactly this many hit points left.
    ExpectMonsterHealth {
        /// How many hit points it should have.
        points: i32,
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Expects no creature to be standing on this square.
    ExpectNoMonsterAt {
        /// The square's x.
        x: i32,
        /// The square's y.
        y: i32,
    },
    /// Make a recipe, running up to this many turns for it.
    Craft {
        /// The recipe's id, as the data spells it.
        recipe: String,
        /// How many turns to give it.
        turns: u32,
    },
    /// Exactly this many of a thing are lying on the square under the survivor.
    ExpectFloor {
        /// The item's id.
        item: String,
        /// How many.
        count: i32,
    },
    /// The butchery the last `butcher` step started takes this many moves of work.
    ///
    /// Nothing else can tell a tool from no tool in a scenario: the yields are the same either way, and only the **clock** moves, so the moves are what a scenario about a blade
    /// has to assert.
    ExpectWork(i32),
    /// The survivor is carrying exactly this many of a thing.
    ExpectCarried {
        /// The item's id.
        item: String,
        /// How many.
        count: i32,
    },
}

/// What running a scenario did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// One line per step that did something worth reading.
    pub lines: Vec<String>,
    /// The moves the last `butcher` step booked, so a scenario can assert the clock a tool bought.
    pub last_work: Option<i32>,
    /// The assertions that did not hold, in the words of the scenario that made them.
    pub failures: Vec<String>,
}

impl Outcome {
    /// Whether every assertion held.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Reads a scenario, refusing anything it does not understand.
///
/// # Errors
///
/// An error naming the line and the word when a line is not a step this runner knows, or when a
/// number is not a number.
/// One `expect` line: a claim about the world that reads a square, a count or an id and nothing else.
///
/// # Errors
///
/// A word that is not a number where a number belongs, or an `expect` family this runner does not know.
fn expect_step(words: &[&str], number: usize) -> Result<Step, String> {
    match words {
        ["effect", id] => Ok(Step::ExpectEffect((*id).to_owned())),
        ["changed", count] => Ok(Step::ExpectChanged(number_of(count, number, "squares")?)),
        ["fire", x, y] => Ok(Step::ExpectFireAt(
            number_of(x, number, "x")?,
            number_of(y, number, "y")?,
        )),
        ["no", "fire", x, y] => Ok(Step::ExpectNoFireAt(
            number_of(x, number, "x")?,
            number_of(y, number, "y")?,
        )),
        ["place", rest @ ..] => Ok(Step::ExpectPlace(rest.join(" "))),
        ["item", item, "at", x, y] => Ok(Step::ExpectItemAt {
            item: (*item).to_owned(),
            x: number_of(x, number, "x")?,
            y: number_of(y, number, "y")?,
        }),
        other => Err(format!("`expect {}` is not a step I know", other.join(" "))),
    }
}

/// Reads a scenario: one step a line, `#` starting a comment, blank lines ignored.
///
/// # Errors
///
/// An error naming the line and the word when a line is not a step this runner knows, or when a number is not a number.
#[allow(clippy::too_many_lines)]
pub fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let step = match words.as_slice() {
            ["world", side, "flammable"] => Step::World {
                side: number_of(side, number, "side")?,
                flammable: true,
            },
            ["world", side, "bare"] => Step::World {
                side: number_of(side, number, "side")?,
                flammable: false,
            },
            ["seed", seed] => Step::Seed(number_of(seed, number, "seed")?),
            ["scent", x, y] => Step::Scent {
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["fire", x, y, intensity, age] => Step::Fire {
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
                intensity: number_of(intensity, number, "intensity")?,
                age: number_of(age, number, "age")?,
            },
            ["turn", count] => Step::Turn(number_of(count, number, "turns")?),
            ["date", turn] => Step::Date(number_of(turn, number, "turn")?),
            ["data"] => Step::Data,
            ["survivor", x, y] => Step::Survivor {
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["items"] => Step::Items,
            ["monsters"] => Step::Monsters,
            ["place", rest @ ..] => Step::PlaceOverride(rest.join(" ")),
            ["give", item, count] => Step::Give {
                item: (*item).to_owned(),
                count: number_of(count, number, "count")?,
            },
            ["butcher"] => Step::Butcher {
                quick: false,
                dissect: false,
            },
            ["butcher", "quick"] => Step::Butcher {
                quick: true,
                dissect: false,
            },
            ["butcher", "dissect"] => Step::Butcher {
                dissect: true,
                quick: false,
            },
            ["wield", item] => Step::Wield {
                item: (*item).to_owned(),
            },
            ["attack", x, y] => Step::Attack {
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["throw", ..] => throw_step(&words, number)?,
            ["shot", path] => Step::Shot((*path).to_owned()),
            ["aim", ..] => aim_step(&words, number)?,
            ["shoot", ..] => shoot_step(&words)?,
            ["burst", ..] => burst_step(&words)?,
            ["goal", x, y] => Step::Goal {
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["monster", id, x, y] => Step::Monster {
                id: (*id).to_owned(),
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["expect", "hurt", points] => Step::ExpectHurt(number_of(points, number, "points")?),
            ["expect", "monster", "within", squares] => {
                Step::ExpectMonsterNear(number_of(squares, number, "squares")?)
            }
            ["expect", "monsters", count, "with", "effect", id] => Step::ExpectMonstersWithEffect {
                count: number_of(count, number, "monsters")?,
                id: (*id).to_owned(),
            },
            ["expect", "monster", "effect", id, "at", x, y] => Step::ExpectMonsterEffect {
                id: (*id).to_owned(),
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["expect", "monster", "health", points, "at", x, y] => Step::ExpectMonsterHealth {
                points: number_of(points, number, "points")?,
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["expect", "no", "monster", "at", x, y] => Step::ExpectNoMonsterAt {
                x: number_of(x, number, "x")?,
                y: number_of(y, number, "y")?,
            },
            ["craft", recipe, turns] => Step::Craft {
                recipe: (*recipe).to_owned(),
                turns: number_of(turns, number, "turns")?,
            },
            ["expect", "floor", item, count] => Step::ExpectFloor {
                item: (*item).to_owned(),
                count: number_of(count, number, "count")?,
            },
            ["expect", "work", moves] => Step::ExpectWork(number_of(moves, number, "moves")?),
            ["expect", "carried", item, count] => Step::ExpectCarried {
                item: (*item).to_owned(),
                count: number_of(count, number, "count")?,
            },
            // The rest of the `expect` family lives in one helper. This arm comes last, after the ones that need more than a square or a count.
            ["expect", rest @ ..] => expect_step(rest, number)?,
            _ => {
                return Err(format!(
                    "line {}: `{line}` is not a step I know",
                    number + 1
                ));
            }
        };
        steps.push(step);
    }
    Ok(steps)
}

fn number_of<T: std::str::FromStr>(word: &str, line: usize, what: &str) -> Result<T, String> {
    word.parse()
        .map_err(|_| format!("line {}: `{word}` is not a number for {what}", line + 1))
}

/// Plays a scenario from its text.
///
/// # Errors
///
/// Whatever [`parse`] refuses: a scenario that does not parse is not played at all.
pub fn run(text: &str) -> Result<Outcome, String> {
    let steps = parse(text)?;
    // Whether any step asks what a turn changed. The fingerprint is a whole-world walk, so it is paid only for a scenario that reads it.
    let watching = steps
        .iter()
        .any(|step| matches!(step, Step::ExpectChanged(_)));
    let mut world = World::new();
    let mut outcome = Outcome::default();
    let mut last_changed = 0;
    for step in steps {
        match step {
            Step::World { side, flammable } => {
                build_world(&mut world, side, flammable);
                outcome
                    .lines
                    .push(format!("world: {side} by {side}, flammable: {flammable}"));
            }
            Step::Seed(seed) => {
                cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(seed));
            }
            Step::Scent { x, y } => {
                cdda_sim::turn::set_scent_source(&mut world, (x, y), 0);
            }
            Step::Fire {
                x,
                y,
                intensity,
                age,
            } => {
                light_a_fire(&mut world, x, y, intensity, age);
            }
            Step::Date(turn) => {
                cdda_sim::calendar::set_turn(&mut world, turn);
                outcome
                    .lines
                    .push(format!("date: the clock is at turn {turn}"));
            }
            Step::ExpectMonstersWithEffect { count, id } => {
                let wearing = cdda_sim::creature::creatures(&mut world)
                    .into_iter()
                    .filter(|entity| cdda_sim::applied_effects::has(&world, *entity, id.as_str()))
                    .count();
                if wearing == count as usize {
                    outcome
                        .lines
                        .push(format!("effects: {wearing} monster(s) are {id}"));
                } else {
                    outcome.failures.push(format!(
                        "expected {count} monster(s) to be {id}, and found {wearing}"
                    ));
                }
            }
            Step::ExpectMonsterEffect { id, x, y } => {
                let standing = cdda_sim::creature::creature_at(&world, (x, y, 0))
                    .into_iter()
                    .find(|entity| cdda_sim::applied_effects::has(&world, *entity, id.as_str()));
                if standing.is_some() {
                    outcome
                        .lines
                        .push(format!("effect: something at ({x}, {y}) is {id}"));
                } else {
                    outcome.failures.push(format!(
                        "expected something at ({x}, {y}) to be {id}, and nothing is"
                    ));
                }
            }
            Step::ExpectEffect(id) => {
                let wearing = survivor(&mut world).is_some_and(|survivor| {
                    cdda_sim::applied_effects::has(&world, survivor, id.as_str())
                });
                if wearing {
                    outcome.lines.push(format!("effect: the survivor is {id}"));
                } else {
                    outcome
                        .failures
                        .push(format!("expected the survivor to be {id}, and it is not"));
                }
            }
            Step::Turn(count) => {
                for _ in 0..count {
                    last_changed = take_turn(&mut world, watching);
                }
                outcome.lines.push(format!(
                    "turn {count}: {last_changed} square(s) changed in the last of them"
                ));
            }
            Step::ExpectChanged(count) => {
                if last_changed != count {
                    outcome.failures.push(format!(
                        "expected {count} changed square(s), the last turn changed {last_changed}"
                    ));
                }
            }
            Step::ExpectFireAt(x, y) => {
                if cdda_sim::fire_facts::fire_at(&world, (x, y, 0)).is_none() {
                    outcome
                        .failures
                        .push(format!("expected a fire at ({x}, {y})"));
                }
            }
            Step::ExpectNoFireAt(x, y) => {
                if cdda_sim::fire_facts::fire_at(&world, (x, y, 0)).is_some() {
                    outcome
                        .failures
                        .push(format!("expected no fire at ({x}, {y})"));
                }
            }
            other => {
                // The item steps are a group of their own: they all ask the registry, and keeping them in one place is
                // what stops this match from becoming a list of everything the runner can do.
                take_item_step(&mut world, &other, &mut outcome);
            }
        }
    }
    Ok(outcome)
}

/// Runs one of the steps that act on items, answering whether it was one of them.
///
/// Kept apart from [`run`]'s match for one reason worth writing down: those arms all ask the item registry, and a match
/// that grows a dozen item arms stops being readable as the shape of a scenario.
#[allow(clippy::too_many_lines)]
fn take_item_step(world: &mut World, step: &Step, outcome: &mut Outcome) -> bool {
    match step {
        Step::Data => install_the_tables(world, outcome),
        Step::Survivor { x, y } => {
            let survivor = cdda_sim::spawn_player(world, (*x, *y), 80, 0);
            cdda_sim::creature::set_speed(world, survivor, 100, 0);
            // The reference's new character starts at eight in every stat (`newcharacter.cpp:5128-5131`), and a creature with no `Strength` component reads as **zero** - which
            // would make every kick weightless and every hand perfect. The three components are set here, in the scenario's own spawn, rather than defaulted in the sim.
            world
                .entity_mut(survivor)
                .insert(cdda_sim::creature::Strength { base: 8 })
                .insert(cdda_sim::creature::Dexterity { base: 8 })
                .insert(cdda_sim::creature::Perception { base: 8 });
            outcome.lines.push(format!("survivor: at ({x}, {y})"));
        }
        Step::PlaceOverride(name) => take_place_step(world, name, outcome),
        Step::ExpectPlace(name) => check_place_step(world, name, outcome),
        Step::Items => match install_item_data(world) {
            Some(kinds) => outcome.lines.push(format!("items: {kinds} kinds")),
            None => outcome
                .failures
                .push("the game's item data is not where the scenario expects it".to_owned()),
        },
        Step::Give { item, count } => {
            let names = cdda_sim::item_registry::snapshot(world);
            let Some(kind) = names.id_of(item) else {
                outcome.failures.push(format!("no item called {item}"));
                return true;
            };
            let Some(survivor) = survivor(world) else {
                outcome.failures.push("there is no survivor".to_owned());
                return true;
            };
            for _ in 0..*count {
                let spawned = cdda_sim::drop_item(world, (0, 0), kind, 1);
                world.entity_mut(spawned).remove::<cdda_sim::Position>();
                world
                    .entity_mut(spawned)
                    .insert(cdda_sim::creature::Carried(survivor));
            }
        }
        Step::Butcher { quick, dissect } => butcher_a_step(world, outcome, *quick, *dissect),
        Step::ExpectWork(moves) => match outcome.last_work {
            Some(booked) if booked == *moves => outcome
                .lines
                .push(format!("the work is {booked} moves, as the scenario says")),
            Some(booked) => outcome.failures.push(format!(
                "the work is {booked} moves, not the {moves} the scenario expects"
            )),
            None => outcome
                .failures
                .push("no butchery has been started".to_owned()),
        },
        Step::Wield { .. } | Step::Attack { .. } => take_a_swing(world, step, outcome),
        Step::Goal { x, y } => send_the_monsters_to(outcome, world, *x, *y),
        Step::Throw { item, x, y } => throw_a_step(world, outcome, item, *x, *y),
        Step::Shot(path) => take_a_shot(world, outcome, path),
        Step::Shoot {
            gun,
            round,
            x,
            y,
            rounds,
        } => fire_a_step(world, outcome, gun, round.as_deref(), *x, *y, *rounds),
        Step::Aim { gun, moves } => aim_a_step(world, outcome, gun, *moves),
        Step::Burst {
            gun,
            x,
            y,
            shots,
            rounds,
        } => burst_a_step(world, outcome, gun, *x, *y, *shots, *rounds),
        Step::Monsters => match install_monster_data(world) {
            Some(kinds) => outcome.lines.push(format!("monsters: {kinds} kinds")),
            None => outcome
                .failures
                .push("the game's monster data is not where the scenario expects it".to_owned()),
        },
        Step::Monster { id, x, y } => put_a_monster(world, outcome, id, *x, *y),
        Step::ExpectHurt(points) => expect_a_wound(world, outcome, *points),
        Step::ExpectMonsterNear(squares) => expect_a_monster_close(world, outcome, *squares),
        Step::ExpectMonsterHealth { points, x, y } => {
            expect_monster_health(world, outcome, *points, *x, *y);
        }
        Step::ExpectNoMonsterAt { x, y } => expect_no_monster_at(world, outcome, *x, *y),
        Step::ExpectItemAt { item, x, y } => expect_one_on(world, outcome, item, *x, *y),
        Step::Craft { recipe, turns } => {
            let Some(survivor) = survivor(world) else {
                outcome.failures.push("there is no survivor".to_owned());
                return true;
            };
            let allowance = i32::try_from(*turns).unwrap_or(i32::MAX);
            match craft_a_recipe(world, survivor, recipe, allowance) {
                Some(line) => outcome.lines.push(format!("craft: {line}")),
                None => outcome.failures.push(format!("no recipe named {recipe}")),
            }
        }
        Step::ExpectFloor { item, count } => {
            let names = cdda_sim::item_registry::snapshot(world);
            let lying = ground_of(world, item, &names);
            if lying != *count {
                outcome.failures.push(format!(
                    "expected {count} {item} on the floor, found {lying}"
                ));
            }
        }
        Step::ExpectCarried { item, count } => {
            let names = cdda_sim::item_registry::snapshot(world);
            let held = survivor(world).map_or(0, |survivor| {
                cdda_sim::inventory::how_many(world, survivor, item, |kind| names.name_of(kind))
            });
            if held != *count {
                outcome
                    .failures
                    .push(format!("expected {count} {item} carried, found {held}"));
            }
        }
        _ => return false,
    }
    true
}

/// The survivor a scenario acts through: the marked player, or the first creature when there is none marked.
#[must_use]
pub fn survivor(world: &mut World) -> Option<bevy_ecs::entity::Entity> {
    let marked = {
        let mut query = world.query_filtered::<bevy_ecs::entity::Entity, With<cdda_sim::Player>>();
        query.iter(world).next()
    };
    marked.or_else(|| {
        let mut query =
            world.query_filtered::<bevy_ecs::entity::Entity, With<cdda_sim::creature::Creature>>();
        query.iter(world).next()
    })
}

/// Builds a world of `side` by `side` squares, which is what a scenario starts from.
pub fn build_world(world: &mut World, side: i32, flammable: bool) {
    // A world without a clock is not a world: the reference's calendar always exists, and every rule that reads a turn - a timed event, a scheduled effect, the sleepiness
    // clock - asks it. Scenarios used to start with none, so a step that scheduled something found no clock and quietly scheduled nothing.
    // **A scenario starts at eight in the morning, in daylight.** The reference's scenarios begin at eight; a world left at midnight is pitch black, and a craft with no
    // blindness flag is refused in the dark (`crafting.cpp:130-151`) - the port's own scenarios were crafting at midnight and the new refusal read them correctly.
    cdda_sim::calendar::set_turn(world, 12 * 3_600);
    let mut level = cdda_core_types::level::Level::new();
    for y in 0..side {
        for x in 0..side {
            level.set_terrain(x, y, 1, 0);
        }
    }
    cdda_sim::load_level(world, &level);
    // What the floor is worth to walk on. Without this a scenario's world has squares with **no move cost at all**, so routing answers "no route" for every step and a
    // monster that hears a noise honestly cannot come. The reference has this every time because terrain is loaded with its `move_cost`; a scenario builds its floor by hand.
    let mut terrain = cdda_sim::terrain_table::TerrainTable::new();
    terrain.insert(1, true);
    terrain.insert_move_cost(1, 2);
    // **The floor has a glyph.** A scenario's floor was walkable and invisible: the table knew its transparency and its move cost and not its symbol, so every picture a scenario drew was a field of
    // blank spaces - and a field of blank spaces is black, which is a picture that diffs equal to every other picture of nothing.
    terrain.insert_symbol(1, '.');
    cdda_sim::set_prototypes(
        world,
        cdda_sim::Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::new(),
        },
    );
    cdda_sim::terrain_types::set_types(world, [("t_floor".to_owned(), 1u32)]);
    // **And the sun is up**, for the clock above: a scenario in daylight is the reference's own start, and a craft in the dark is refused.
    cdda_sim::cast_sunlight_with(world, 12.0 * 3_600.0);
    for y in 0..side {
        for x in 0..side {
            cdda_sim::fire_facts::set_fire_facts(
                world,
                (x, y, 0),
                cdda_sim::TerrainFacts {
                    flammable,
                    ..cdda_sim::TerrainFacts::default()
                },
            );
        }
    }
}

/// Puts a fire on a square.
pub fn light_a_fire(world: &mut World, x: i32, y: i32, intensity: i32, age: i64) {
    let mut entry = cdda_core_types::field::FieldEntry::new(3, 1_000_000, false, true);
    entry.set_age(age);
    entry.set_intensity(intensity);
    let entity = world
        .spawn((
            cdda_sim::Field {
                id: cdda_sim::FIRE,
                entry,
                priority: 0,
            },
            cdda_sim::Position { x, y, z: 0 },
        ))
        .id();
    cdda_sim::singletons::index_mut(world).insert(entity, (x, y, 0));
}

/// Takes one turn, and answers how many squares it changed.
pub fn take_turn(world: &mut World, watched: bool) -> usize {
    // A turn is a second of the world's time, and the schedule reads the clock rather than counting its own calls: `focus_stage` asks for every sixtieth turn and
    // `digest_stage` for every three hundredth. **A clock that never moves makes those gates fire once and then never again**, which is a scenario that plays one second
    // three thousand times and reports nothing changed.
    if let Some(calendar) = cdda_sim::calendar::of(world) {
        cdda_sim::calendar::set_turn(world, calendar.turn.saturating_add(1));
    }
    // **Only a turn somebody watches pays for the fingerprint.** Describing every component of every thing twice cost 160 ms against 90 us of turn, so a scenario that
    // never asks which squares changed must not walk the world at all.
    let before = if watched {
        cdda_sim::inspect::world_fingerprints(world)
    } else {
        std::collections::BTreeMap::new()
    };
    cdda_sim::turn::run_turn(world);
    // Reference: the map asks every corpse whether it is ready to get up once a turn (`game::revive_corpse`, `game.cpp:5718-5760`), and the answer places the monster again.
    // The spawn is a closure because a monster type is content: this module loads it, the simulation owns the rule.
    let types = monster_types().unwrap_or_default();
    let _risen = cdda_sim::creature::revive_corpses(world, |world, kind, square| {
        let Some(monster_type) = types
            .iter()
            .find(|each| cdda_sim::monster_registry::id_of(world, &each.id) == Some(kind))
        else {
            return false;
        };
        cdda_sim::creature::spawn_monster_of_type(world, kind, monster_type, square, 100);
        true
    });
    if !watched {
        return 0;
    }
    let after = cdda_sim::inspect::world_fingerprints(world);
    cdda_sim::inspect::squares_that_differ(&before, &after).len()
}

/// Puts clothes on the avatar from the game's own item data.
///
/// The reference dresses a character from the item factory, and an item's protection is not a field on the item but
/// a sum over its materials and their thickness (`item::_resist`). That work is `cdda_content::armour`'s; this only
/// has to choose something to wear and hand it to the store as an item with a `WornBy` link, which is then what
/// `creature::dress` reads.
///
/// Returns a line describing what was worn, or nothing when the game data is not where the binary expects it.
/// Installs the game's own item data, so the store can answer what things are, weigh and hold.
///
/// Reference: `item_factory` reading the JSON once at start-up. Everything the item layer does - picking up, stashing,
/// wielding, crafting - asks the registry for names, volumes, weights and pockets, and until this ran a real game world
/// had an empty one: a survivor could carry a hundred anvils and put a rifle in a vest with two litres of pocket.
///
/// Answers how many kinds were installed, or [`None`] when the data is not where the binary expects it.
/// The game's item types, deserialized once per process.
///
/// The table cannot change within a run - the reference loads it once at startup, and a scenario that needs different data starts a new process - so a second
/// scenario installing it should not read 6,220 files again. `None` when the data is not where a scenario expects it, which is the caller's answer too.
fn item_types() -> Option<&'static [cdda_content::items::ItemType]> {
    static ITEMS: std::sync::OnceLock<Option<Vec<cdda_content::items::ItemType>>> =
        std::sync::OnceLock::new();
    ITEMS
        .get_or_init(|| {
            let data =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
            if !data.is_dir() {
                return None;
            }
            cdda_content::items::load_paths(&[&data]).ok()
        })
        .as_deref()
}

/// **What it takes to chip each item**, built once per process from the prototypes dump.
///
/// Reference: `item::chip_resistance()` (`item.cpp`), which weighs a type's materials by their portions. The dump computed it once with the reference's own code (round 1191),
/// and the port reads it back by id.
///
/// **Once per process, not once per world**: the dump is 7.2 MB of JSON and parsing it cost five seconds, which nineteen separate worlds in the suite each paid for the same
/// table. Cached the same way the item tree and the constructions are, for the same reason.
fn chip_resistance_table() -> &'static std::collections::BTreeMap<String, i32> {
    static TABLE: std::sync::OnceLock<std::collections::BTreeMap<String, i32>> =
        std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let chip = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus/prototypes/items.json");
        std::fs::read(chip)
            .ok()
            .and_then(|bytes| cdda_json::parse(&bytes).ok())
            .map_or_else(std::collections::BTreeMap::new, |value| {
                cdda_content::items::chip_resistance(&value)
            })
    })
}

/// The data's **constructions**, built once per process with their requirement groups folded in.
///
/// Reference: `construction::load` (`construction.cpp:2180-2260`) and `finalize_construction`, which merges each construction's `using` groups into its own. Cached because the load
/// walks the data directory and folds every requirement group, which no scenario should pay for twice.
fn constructions_table() -> Option<Vec<cdda_content::constructions::Construction>> {
    static TABLE: std::sync::OnceLock<Option<Vec<cdda_content::constructions::Construction>>> =
        std::sync::OnceLock::new();
    TABLE
        .get_or_init(|| {
            let data =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
            if !data.is_dir() {
                return None;
            }
            let loaded = cdda_content::constructions::load_paths(&[&data]).ok()?;
            let groups = cdda_content::requirements::load_paths(&[&data]).ok()?;
            let items = item_types()?;
            let mut subtypes: std::collections::BTreeMap<String, Vec<String>> =
                std::collections::BTreeMap::new();
            for kind in items {
                for parent in &kind.subtypes {
                    subtypes
                        .entry(parent.clone())
                        .or_default()
                        .push(kind.id.clone());
                }
            }
            let mut out = Vec::new();
            for construction in loaded {
                // **The needs are folded in here**, where the groups and the item table are both in hand: a construction whose requirements name another group keeps the fold
                // rather than the name, which is what `needs_of` answers.
                let mut building = construction.clone();
                let needs =
                    cdda_content::constructions::needs_of(&construction, &groups, &subtypes);
                building.components = needs.components;
                building.tools = needs.tools;
                building.qualities = needs.qualities;
                out.push(building);
            }
            Some(out)
        })
        .clone()
}

/// The **uncraft dictionary**, built once per process: the data's `uncraft` objects, the recipes from the reference's own dump, and the requirement groups they name.
///
/// Reference: `recipe_dictionary::finalize` (`recipe_dictionary.cpp:715-770`), which adds a reversible craft recipe to the dictionary under what it makes and a pulp recipe for every
/// book with volume. Cached because the three loads together walk the data directory three times and every scenario would pay for them again.
fn uncraft_dictionary() -> Option<std::collections::BTreeMap<String, cdda_content::uncraft::Uncraft>>
{
    static DICTIONARY: std::sync::OnceLock<
        Option<std::collections::BTreeMap<String, cdda_content::uncraft::Uncraft>>,
    > = std::sync::OnceLock::new();
    DICTIONARY
        .get_or_init(|| {
            let data =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
            if !data.is_dir() {
                return None;
            }
            let explicit = cdda_content::uncraft::load_paths(&[&data]).ok()?;
            let groups = cdda_content::requirements::load_paths(&[&data]).ok()?;
            let dump =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/recipes.json");
            let text = std::fs::read_to_string(dump).ok()?;
            let value = cdda_json::parse(text.as_bytes()).ok()?;
            let (recipes, _) = cdda_content::recipes::from_dump(&value)?;
            let items = item_types()?;
            Some(cdda_content::uncraft::build(
                &explicit, &recipes, items, &groups,
            ))
        })
        .clone()
}

/// Installs the data's constructions: their ids, times, skills, terrains and needs, with the ids mapped to the store's numbers.
///
/// Kept out of [`install_item_data`] so each installer reads as one thing; the table itself is cached (see `constructions_table`).
fn install_constructions(world: &mut World) {
    // A blueprint zone names a construction; the builder is told what it takes. An id the store does not know is dropped rather than guessed at.
    if let Some(constructions) = constructions_table() {
        let buildings: Vec<cdda_sim::constructions::Building> = constructions
            .iter()
            .map(|construction| cdda_sim::constructions::Building {
                id: construction.id.clone(),
                group: construction.group.clone(),
                time: construction.time,
                pre_terrain: construction.pre_terrain.clone(),
                post_terrain: Some(construction.post_terrain.clone())
                    .filter(|terrain| !terrain.is_empty()),
                required_skills: construction
                    .required_skills
                    .iter()
                    .map(|(skill, level)| (skill.clone(), *level))
                    .collect(),
                components: construction
                    .components
                    .iter()
                    .map(|group| {
                        cdda_sim::item_registry::Alternatives(
                            group
                                .iter()
                                .filter_map(|(id, count, _)| {
                                    Some((cdda_sim::item_registry::id_of(world, id)?, *count))
                                })
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect(),
                tools: construction
                    .tools
                    .iter()
                    .map(|group| {
                        cdda_sim::item_registry::Alternatives(
                            group
                                .iter()
                                .filter_map(|(id, count, _)| {
                                    Some((cdda_sim::item_registry::id_of(world, id)?, *count))
                                })
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect(),
                qualities: construction
                    .qualities
                    .iter()
                    .map(|group| {
                        cdda_sim::item_registry::Alternatives(
                            group
                                .iter()
                                .map(|(quality, level, count)| (quality.clone(), *level, *count))
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect(),
                pre_specials: construction.pre_specials.clone(),
                post_specials: construction.post_specials.clone(),
            })
            .collect();
        cdda_sim::constructions::set_constructions(world, &buildings);
    }
}

/// **What each kind covers and what it encumbers**, which is the data an item's encumbrance is made of.
///
/// Reference: `armor_portion_data` (`src/itype.h:337-400`) as `item::get_encumber` reads it (`src/item.cpp:8340-8428`). Read from the oracle's dump
/// (`corpus/items/armor.json`), because the dump is what the reference resolved after inheritance and finalize.
pub fn install_armor_data(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = std::fs::read(root.join("items/armor.json")).ok()?;
    let value = cdda_json::parse(&text).ok()?;
    let types = cdda_content::encumbrance::load_dump(&value).ok()?;
    let mut portions = Vec::new();
    for armor in &types {
        let Some(kind) = cdda_sim::item_registry::id_of(world, &armor.id) else {
            continue;
        };
        let kept: Vec<cdda_sim::encumbrance::Portion> = armor
            .portions
            .iter()
            .map(|portion| cdda_sim::encumbrance::Portion {
                covers: portion.covers.clone(),
                encumber: portion.encumber,
                max_encumber: portion.max_encumber,
                coverage: portion.coverage,
                volume_encumber_modifier: portion.volume_encumber_modifier,
                layers: portion.layers.clone(),
            })
            .collect();
        if !kept.is_empty() {
            portions.push((kind, kept));
        }
    }
    let count = portions.len();
    cdda_sim::encumbrance::set_armor(world, &portions);
    Some(count)
}

/// **Which limb scores wounds and encumbrance move**, so a rule that asks a body for its move speed asks one that the data has already decided about.
///
/// Reference: `limb_score` (`src/bodypart.h:102-130`) as `bodypart::get_limb_score` reads it (`src/bodypart.cpp:998-1018`). Read from the oracle's dump (`corpus/limb_score_types.json`),
/// because the flags are a data decision - `lift` ignores encumbrance and `balance` ignores wounds.
pub fn install_limb_score_rules(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = std::fs::read(root.join("limb_score_types.json")).ok()?;
    let value = cdda_json::parse(&text).ok()?;
    let scores = cdda_content::limb_scores::load_dump(&value).ok()?;
    let rules: Vec<(String, cdda_sim::limbs::ScoreRule)> = scores
        .iter()
        .map(|score| {
            (
                score.id.clone(),
                cdda_sim::limbs::ScoreRule {
                    affected_by_wounds: score.affected_by_wounds,
                    affected_by_encumb: score.affected_by_encumb,
                },
            )
        })
        .collect();
    let count = rules.len();
    cdda_sim::limbs::set_limb_score_rules(world, &rules);
    Some(count)
}

/// **Puts the kind predicates in the world**, which is how a container and a gun are recognised.
///
/// Reference: `item::is_container` (`item.cpp:10238-10241`) is the `CONTAINER` pocket and `item::is_gun` (`:9867-9870`) is the type's gun definition. The two dumps are read with the
/// readers the content suite already gates; a dump that is not in the checkout leaves the predicates unanswered rather than guessing them.
pub fn install_kind_predicates(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let pockets = cdda_json::parse(
        std::fs::read(root.join("items/pockets.json"))
            .ok()?
            .as_slice(),
    )
    .ok()?;
    let guns =
        cdda_json::parse(std::fs::read(root.join("items/guns.json")).ok()?.as_slice()).ok()?;
    let containers = cdda_content::pockets::container_kinds(&pockets);
    // **And the pockets themselves**, because a container's capacity and weight limit are its data's own, not a caller's idea of them.
    let specs = cdda_content::pockets::specs_of_dump(&pockets);
    cdda_sim::item_registry::set_pockets(world, &specs);
    let guns = cdda_content::guns::load_dump(&guns).ok()?;
    let gun_ids: Vec<String> = guns.into_iter().map(|gun| gun.id).collect();
    let tool_ids: Vec<String> = item_types().map_or_else(Vec::new, |types| {
        types
            .iter()
            .filter(|kind| kind.is_tool())
            .map(|kind| kind.id.clone())
            .collect()
    });
    // **The returned count is the two dumps' own**, 1,146 and 406: the tool set is the port's reading of the data's TOOL subtype and no dump pins its size yet, so it is installed
    // and not counted rather than asserted against a number this port chose.
    let count = containers.len() + gun_ids.len();
    cdda_sim::item_registry::set_predicates(world, &containers, &gun_ids, &tool_ids);
    Some(count)
}

/// **Puts what the ground comes apart into into the world**, which is what `done_deconstruct` reads.
///
/// Reference: `ter_t::deconstruct` (`mapdata.h:665`), recorded by `--dump-terrain`. The join is by **name**, because the dump names terrains and the store numbers them; a terrain
/// the store does not know is skipped there rather than landing on the wrong square.
pub fn install_terrain_deconstructs(world: &mut World) -> Option<usize> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/terrain.json");
    let bytes = std::fs::read(path).ok()?;
    let value = cdda_json::parse(&bytes).ok()?;
    let terrains = cdda_content::terrain::from_dump(&value).ok()?;
    let deconstructs: Vec<(String, cdda_content::terrain::Deconstruct)> = terrains
        .into_iter()
        .filter_map(|terrain| Some((terrain.id.clone(), terrain.deconstruct?)))
        .collect();
    let count = deconstructs.len();
    cdda_sim::terrain_types::set_deconstructs(world, deconstructs);
    // **And the furniture**, which the same dump records: 393 of the 660 pieces come apart, and a cupboard taken apart is the case the rule meets first.
    let furniture: Vec<(String, cdda_content::terrain::Deconstruct)> =
        cdda_content::terrain::from_dump_by_kind(&value, "furniture")
            .ok()?
            .into_iter()
            .filter_map(|piece| Some((piece.id.clone(), piece.deconstruct?)))
            .collect();
    let pieces = furniture.len();
    cdda_sim::furniture_types::set_deconstructs(world, furniture);
    Some(count + pieces)
}

/// **Puts the vehicles in the world**, which the binary had never done: the store, its parts and its prototypes were reachable in tests and nowhere in a running game.
///
/// The vehicle data comes from the dump, because that is where the port's vehicle content has always come from: `--dump-vehicles` records what the reference's own registries hold
/// (`vehicles::parts::get_all`, `vehicles::get_all_prototypes`, `veh_type.h:45-52`), and there is no second reader of the JSON that would have to agree with it. **The appliance parts
/// come with it** - 79 of the 701 are appliances, which the reference recognises by the `APPLIANCE` flag on the part.
///
/// Answers `None` when the dump is not in the checkout, like the other corpus joins: a machine without it skips rather than pretending the game has no vehicles.
pub fn install_vehicle_data(world: &mut World) -> Option<usize> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/vehicles.json");
    let bytes = std::fs::read(path).ok()?;
    let value = cdda_json::parse(&bytes).ok()?;
    let vehicles = cdda_content::vehicles::from_dump(&value).ok()?;
    let count = vehicles.parts.len() + vehicles.prototypes.len();
    cdda_sim::vehicles::set_store(world, vehicles);
    Some(count)
}

/// Installs the game's item data into a world: the type table, and the joins that read it.
///
/// Returns how many kinds were installed, or `None` when the data is not where a scenario expects it - the scenario reports that as a failure rather than
/// running on an empty table. The tree is deserialized once per process (see [`item_types`]), so a second scenario pays only the install.
pub fn install_item_data(world: &mut World) -> Option<usize> {
    let items = item_types()?;
    let chip_resistance = chip_resistance_table();
    cdda_sim::item_data::install(world, items, chip_resistance);
    // **What kind of weapon each item is**, joined by the name the registry just numbered: `wielded_weapon_categories` (`melee.cpp:570-578`) reads it before every swing charges
    // stamina. A type that names no category is in the list with an empty one, which is the reference's own answer for a thing that is not a weapon.
    let categories: Vec<(cdda_sim::ItemTypeId, Vec<String>)> = items
        .iter()
        .filter(|item| !item.weapon_category.is_empty())
        .filter_map(|item| {
            cdda_sim::item_registry::id_of(world, &item.id)
                .map(|kind| (kind, item.weapon_category.clone()))
        })
        .collect();
    cdda_sim::item_registry::set_item_weapon_categories(world, &categories);
    // **What each type is made of**, from the data's own `phase` string: `itype::phase`, whose default is solid. A string the port does not model is left out rather than guessed at,
    // so the table only ever states what it understood.
    let phases: Vec<(cdda_sim::ItemTypeId, cdda_sim::item_registry::Phase)> = items
        .iter()
        .filter_map(|item| {
            let phase = cdda_sim::item_registry::phase_named(&item.phase)?;
            cdda_sim::item_registry::id_of(world, &item.id).map(|kind| (kind, phase))
        })
        .collect();
    cdda_sim::item_registry::set_phases(world, &phases);
    // **The qualities the data gives each type**, which is what a butchery's blade is measured in: `max_quality` walks the items a survivor carries and the ground within
    // six squares, and without this table every tool answers zero (`Character::max_quality`, `visitable.cpp:269-300`).
    let qualities: Vec<(cdda_sim::ItemTypeId, Vec<(String, i32)>)> = items
        .iter()
        .filter(|item| !item.qualities.is_empty())
        .filter_map(|item| {
            cdda_sim::item_registry::id_of(world, &item.id).map(|kind| {
                (
                    kind,
                    item.qualities
                        .iter()
                        .map(|(name, level)| (name.clone(), *level))
                        .collect(),
                )
            })
        })
        .collect();
    let rows: Vec<(cdda_sim::ItemTypeId, &[(String, i32)])> = qualities
        .iter()
        .map(|(kind, held)| (*kind, held.as_slice()))
        .collect();
    cdda_sim::item_registry::set_item_qualities(world, &rows);
    install_constructions(world);
    // **The disassembly dictionary**: without it `item::is_disassemblable` answers nothing and no worker can take anything apart, whatever the zone says.
    if let Some(dictionary) = uncraft_dictionary() {
        let entries: Vec<(cdda_sim::ItemTypeId, cdda_sim::item_registry::Uncrafting)> = dictionary
            .iter()
            .filter_map(|(result, entry)| {
                let kind = cdda_sim::item_registry::id_of(world, result)?;
                let tools = entry
                    .tools
                    .iter()
                    .map(|group| {
                        cdda_sim::item_registry::Alternatives(
                            group
                                .iter()
                                .filter_map(|(id, count)| {
                                    Some((cdda_sim::item_registry::id_of(world, id)?, *count))
                                })
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect::<Vec<_>>();
                let qualities = entry
                    .qualities
                    .iter()
                    .map(|group| cdda_sim::item_registry::Alternatives(group.clone()))
                    .collect();
                Some((
                    kind,
                    cdda_sim::item_registry::Uncrafting {
                        time: entry.time,
                        tools,
                        qualities,
                    },
                ))
            })
            .collect();
        cdda_sim::item_registry::set_uncraft(world, &entries);
    }
    // The category table and the proficiency bonuses, from the same data directory and the corpus: the swing's third input is what the swinger knows, and the second is these two tables.
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    if let Ok(text) = std::fs::read_to_string(data.join("weapon_categories.json"))
        && let Ok(value) = cdda_json::parse(text.as_bytes())
    {
        let table: Vec<(String, Vec<String>)> = cdda_content::weapon_categories::from_data(&value)
            .into_iter()
            .map(|category| (category.id, category.proficiencies))
            .collect();
        cdda_sim::proficiencies::set_weapon_categories(world, &table);
    }
    let proficiencies =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/proficiencies.json");
    if let Ok(bytes) = std::fs::read(proficiencies)
        && let Ok(value) = cdda_json::parse(&bytes)
        && let Some((dump, _count)) = cdda_content::proficiencies::from_dump(&value)
    {
        cdda_sim::proficiencies::install(world, &dump);
    }
    // The fault catalogue's types, from the same data directory: `set_random_fault_of_type` filters a kind's faults by this, and without it every fault is ineligible.
    if let Ok(faults) = cdda_content::faults::load_paths(&[&data]) {
        let typed: Vec<(String, String)> = faults
            .iter()
            .map(|fault| (fault.id.clone(), fault.fault_type.clone()))
            .collect();
        cdda_sim::item_registry::set_fault_types(world, &typed);
        let blocks: Vec<(String, std::collections::BTreeSet<String>)> = faults
            .iter()
            .map(|fault| (fault.id.clone(), fault.block_faults.clone()))
            .collect();
        cdda_sim::item_registry::set_fault_blocks(world, &blocks);
        let spoken: Vec<(String, String)> = faults
            .into_iter()
            .map(|fault| (fault.id, fault.message))
            .collect();
        cdda_sim::item_registry::set_fault_messages(world, &spoken);
    }
    Some(items.len())
}

/// Loads every monster type the game's data defines, and lets the store answer by name.
///
/// The definitions stay in `cdda-content`: the store is given the two things a scenario needs - which number each name is, and how many hit points it starts with - so a
/// scenario that places `mon_zombie` gets the zombie's own numbers rather than a fixture's.
/// The two corpus files that describe bodies: an anatomy says which parts a body type has, and the parts table gives each part the numbers a blow needs.
///
/// The reference finalises both at load (`anatomy::finalize`, `anatomy.cpp:78-90`) and every later rule - which part a blow lands on, what armour covers it - reads the
/// result. One reader for both callers, because the avatar's body and a monster's body are the same join.
#[must_use]
pub fn body_corpus() -> Option<(
    Vec<cdda_content::anatomies::Anatomy>,
    Vec<cdda_content::body_parts::BodyPartType>,
)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let anatomies_text = std::fs::read_to_string(root.join("anatomy-parts.json")).ok()?;
    let parts_text = std::fs::read_to_string(root.join("anatomy.json")).ok()?;
    let cdda_json::Value::Array(anatomies) = cdda_json::parse(anatomies_text.as_bytes()).ok()?
    else {
        return None;
    };
    let cdda_json::Value::Object(root_object) = cdda_json::parse(parts_text.as_bytes()).ok()?
    else {
        return None;
    };
    let Some(cdda_json::Value::Array(parts)) = root_object.get("parts") else {
        return None;
    };
    let anatomies = cdda_content::anatomies::load_objects(&anatomies).ok()?;
    let parts = cdda_content::body_parts::load_objects(parts).ok()?;
    Some((anatomies, parts))
}

/// Installs every monster kind with what it needs to be a body: its corpse, its anatomy, its armour and the groups a spawn point draws from.
///
/// Answers how many kinds were installed, or nothing when the monster dump cannot be read.
pub fn install_monster_data(world: &mut World) -> Option<usize> {
    let monsters = monster_types()?;
    // What a corpse is, installed with the monsters that make them: the item the content calls `corpse`, and each monster's own volume, which is what its corpse is measured from
    // (`item::corpse_volume`). A world with no corpse kind sweeps the dead away without leaving anything, which is what every test world before this round did.
    if let (Some(corpse_item), false) = (
        cdda_sim::item_registry::id_of(world, "corpse"),
        monsters.is_empty(),
    ) {
        let volumes = monsters
            .iter()
            .filter_map(|monster| {
                let kind = cdda_sim::monster_registry::id_of(world, &monster.id)?;
                Some((kind, monster.volume))
            })
            .collect();
        cdda_sim::creature::set_corpse_kind(world, corpse_item, volumes);
    }
    // **The groups a spawn point draws from**, which is also what a `SPAWN_GROUP` summon needs (`MonsterGroupManager`). A world without them answers nothing for a group rather
    // than inventing a monster.
    // The dump beside the monsters states only how many entries each group has, so the groups themselves come from the reference's own data - the same source and loader the
    // reference reads them with.
    let groups_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json/monstergroups");
    if let Ok(groups) = cdda_content::monster_groups::load_paths(&[&groups_dir]) {
        cdda_sim::monster_groups::set_groups(world, groups);
    }
    let kinds: Vec<cdda_sim::monster_registry::MonsterKind<'_>> = monsters
        .iter()
        .map(|monster| cdda_sim::monster_registry::MonsterKind {
            id: &monster.id,
            hp: monster.hp,
        })
        .collect();
    cdda_sim::monster_registry::set_monster_types(world, &kinds);
    // **And the glyph each one is drawn with**, which is a viewer's fact and not a rule's: the kinds above need no opinion about it.
    let glyphs: Vec<(&str, char)> = monsters
        .iter()
        .map(|monster| {
            (
                monster.id.as_str(),
                monster.symbol.chars().next().unwrap_or(' '),
            )
        })
        .collect();
    cdda_sim::monster_registry::set_monster_glyphs(world, &glyphs);
    // **Every monster's body comes from its own `bodytype`** (`mtype::bodytype`, `mtype.h:236`), resolved through the same anatomy join the avatar uses. Without this a monster is a
    // creature with no parts, so a blow has nowhere to land and an attack spell cannot touch it.
    // What each kind's hide stops, by damage type (`mtype::armor_bash`, `armor_cut`, `armor_stab`).
    let armours: Vec<(cdda_sim::MonsterKindId, cdda_sim::creature::Armour)> = monsters
        .iter()
        .filter_map(|monster| {
            let kind = cdda_sim::monster_registry::id_of(world, &monster.id)?;
            Some((
                kind,
                cdda_sim::creature::Armour {
                    bash: monster.armor_bash,
                    cut: monster.armor_cut,
                    stab: monster.armor_stab,
                },
            ))
        })
        .collect();
    cdda_sim::monster_registry::set_armours(world, &armours);
    if let Some((anatomies, parts)) = body_corpus() {
        let bodies: Vec<(cdda_sim::MonsterKindId, cdda_sim::creature::Body)> = monsters
            .iter()
            .filter_map(|monster| {
                let kind = cdda_sim::monster_registry::id_of(world, &monster.id)?;
                let body = cdda_sim::creature::body_named(&monster.bodytype, &anatomies, &parts)?;
                Some((kind, body))
            })
            .collect();
        cdda_sim::monster_registry::set_bodies(world, &bodies);
    }
    // What each kind bleeds and splatters into, computed once from its own flags, materials and species (`mtype.cpp:431-470`) and kept where a death can ask for it. A monster
    // whose blood falls through to `get_bleed_type` registers **nothing**, which is the honest answer until the species' `bleeds` field is dumped.
    let species_bleeds: std::collections::BTreeMap<String, String> = monster_species()
        .into_iter()
        .map(|species| (species.id, species.bleeds))
        .collect();
    for monster in monsters {
        let Some(kind) = cdda_sim::monster_registry::id_of(world, &monster.id) else {
            continue;
        };
        let traits = cdda_content::blood::BloodTraits {
            acid: monster.flags.contains("ACID_BLOOD"),
            bile: monster.flags.contains("BILE_BLOOD"),
            arthropod: monster.flags.contains("ARTHROPOD_BLOOD"),
            warm: monster.flags.contains("WARM"),
        };
        let materials: Vec<&str> = monster.materials.keys().map(String::as_str).collect();
        // The fall-through last: a monster with no blood of its own bleeds its **species'** (`get_bleed_type`, `mtype.cpp:412-422`), which the dump answers.
        let species: Vec<&str> = monster.species.iter().map(String::as_str).collect();
        let blood = cdda_content::blood::blood_field(&traits, &materials).or_else(|| {
            cdda_content::blood::bleed_field(monster.bleed_rate, &species, |kind| {
                species_bleeds.get(kind).map(String::as_str)
            })
        });
        let gibs = cdda_content::blood::gib_field(&materials, monster.species.contains("MOLLUSK"));
        cdda_sim::monster_registry::set_remains(world, kind, blood, gibs);
        cdda_sim::monster_registry::set_death_message(world, kind, &monster.death_message);
        cdda_sim::monster_registry::set_corpse_type(world, kind, &monster.corpse_type);
        cdda_sim::monster_registry::set_broken_itype(world, kind, &monster.broken_itype);
        cdda_sim::monster_registry::set_death_drops(world, kind, &monster.death_drops);
    }
    // **The morale types**, which a spell's `effect_str` is checked against before a character is made to feel anything (`magic_spell_effect.cpp:1511-1515`). Installed
    // from the data for the same reason the harvest tables are: the list is the game's, not the port's.
    if let Ok(kinds) =
        cdda_content::morale_types::load(&["../../oracle/src/data/json/morale_types.json"])
    {
        let named: Vec<String> = kinds.into_iter().collect();
        cdda_sim::morale::set_types(world, &named);
    }
    // What each body butchers into, from the reference's own harvest definitions, and what it weighed while it was alive.
    install_harvests(
        world,
        monsters,
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json"),
    );
    Some(monsters.len())
}

/// What each body butchers into, and how much it weighed, installed so a corpse can be cut up.
///
/// Reference: `mtype::harvest` names a `harvest_definition`, whose entries `butchery.cpp`'s finish loop walks; `mtype::weight` is what a bulk entry's `mass_ratio` is a share of. Both are read from the
/// reference's data tree the same way the tests read it, because the harvest definitions are their own prototype list rather than a field of the monster.
#[allow(clippy::too_many_lines)]
fn install_harvests(
    world: &mut World,
    monsters: &[cdda_content::monsters::MonsterType],
    data: &std::path::Path,
) {
    let mut definitions = std::collections::BTreeMap::new();
    if let Ok(files) = cdda_content::json_files_in_load_order(data) {
        for path in files {
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            definitions.extend(cdda_content::harvest::load_harvests(&value));
        }
    }
    if definitions.is_empty() {
        return;
    }
    // **Most harvest lists are a `copy-from` plus an `extend`.** Resolving them here, once the whole data tree has been read, is what gives the commonest body in the game - the humanoid zombie - its
    // entries at all.
    cdda_content::harvest::resolve_harvests(&mut definitions);
    // **The drop types first**, because an entry's own `is_group` is the drop type's flag (`harvest.h:36-42`) and the loop below needs it: loading them afterwards would
    // have left every entry reading as an item type.
    let drop_types =
        cdda_content::harvest_drops::load(&["../../oracle/src/data/json/harvest_drop_type.json"])
            .unwrap_or_default();
    let mut weights = Vec::new();
    let mut sizes = Vec::new();
    let mut speeds = Vec::new();
    let mut traits = Vec::new();
    let mut tables = Vec::new();
    let mut dissections = Vec::new();
    let mut leftovers = Vec::new();
    for monster in monsters {
        let Some(kind) = cdda_sim::monster_registry::id_of(world, &monster.id) else {
            continue;
        };
        // The dump writes a monster's weight in **grams** (`units::to_gram( proto.weight )` in `dump_monsters`), which is the unit the harvest rule weighs a corpse in. **Not** milligrams: the content's own
        // field doc said milligrams, and dividing by a thousand made an eighty-one kilogram zombie weigh eighty-one grams - which a playtest then read as twenty cuts of meat.
        weights.push((kind, monster.weight));
        // The speed the body moves at, which a polymorph resets its victim to (`monster.cpp:371`).
        speeds.push((kind, monster.speed));
        // The kind's flags and species, which the revive spells ask **of a kind** rather than of a creature: a corpse's `REVIVES`, `DORMANT` and `NO_NECRO`, and whether it
        // belongs to the species a spell names. `mtype::has_flag` and `mtype::in_species` are the two questions, and both are answered from the data the dump carries.
        traits.push((kind, monster.flags.clone(), monster.species.clone()));
        // The size class is the data's own word for how big the body is, and a word the port does not know is left out rather than guessed at: the registry's default is a person's body.
        let size = match monster.size.as_str() {
            "TINY" => Some(cdda_sim::CreatureSize::Tiny),
            "SMALL" => Some(cdda_sim::CreatureSize::Small),
            "MEDIUM" => Some(cdda_sim::CreatureSize::Medium),
            "LARGE" => Some(cdda_sim::CreatureSize::Large),
            "HUGE" => Some(cdda_sim::CreatureSize::Huge),
            _ => None,
        };
        if let Some(size) = size {
            sizes.push((kind, size));
        }
        let Some(definition) = definitions.get(&monster.harvest) else {
            continue;
        };
        let mut specs = Vec::new();
        let mut ids = Vec::new();
        for entry in &definition.entries {
            let part = match entry.part {
                Some(cdda_content::harvest::Part::Flesh) => Some(cdda_sim::HarvestEntry::Flesh),
                Some(cdda_content::harvest::Part::Offal) => Some(cdda_sim::HarvestEntry::Offal),
                Some(cdda_content::harvest::Part::Skin) => Some(cdda_sim::HarvestEntry::Skin),
                Some(cdda_content::harvest::Part::Bone) => Some(cdda_sim::HarvestEntry::Bone),
                Some(cdda_content::harvest::Part::Blood) => Some(cdda_sim::HarvestEntry::Blood),
                Some(cdda_content::harvest::Part::Other) | None => {
                    Some(cdda_sim::HarvestEntry::Other)
                }
            };
            specs.push(cdda_sim::HarvestSpec {
                part,
                base_num: entry.base_num.unwrap_or((0, 0)),
                scale_num: entry.scale_num.unwrap_or((0.0, 0.0)),
                mass_ratio: entry.mass_ratio,
                max: entry.max,
                // Reference: whether the drop is a group is the **drop type's** own flag (`harvest.h:36-42`), and a group entry places nothing.
                is_group: drop_types
                    .get(&entry.type_name)
                    .is_some_and(|drop_type| drop_type.group),
            });
            ids.push(entry.drop.clone());
        }
        tables.push((kind, specs, ids));
        leftovers.push((kind, definition.leftovers.clone()));
        // The body's **dissection** list, when it names one: the reference's finish walks it instead of the harvest list for a dissection (`butchery.cpp:692-694`).
        let Some(dissection) = definitions.get(&monster.dissect) else {
            continue;
        };
        let mut specs = Vec::new();
        let mut ids = Vec::new();
        for entry in &dissection.entries {
            let part = match entry.part {
                Some(cdda_content::harvest::Part::Flesh) => Some(cdda_sim::HarvestEntry::Flesh),
                Some(cdda_content::harvest::Part::Offal) => Some(cdda_sim::HarvestEntry::Offal),
                Some(cdda_content::harvest::Part::Skin) => Some(cdda_sim::HarvestEntry::Skin),
                Some(cdda_content::harvest::Part::Bone) => Some(cdda_sim::HarvestEntry::Bone),
                Some(cdda_content::harvest::Part::Blood) => Some(cdda_sim::HarvestEntry::Blood),
                Some(cdda_content::harvest::Part::Other) | None => {
                    Some(cdda_sim::HarvestEntry::Other)
                }
            };
            specs.push(cdda_sim::HarvestSpec {
                part,
                base_num: entry.base_num.unwrap_or((0, 0)),
                scale_num: entry.scale_num.unwrap_or((0.0, 0.0)),
                mass_ratio: entry.mass_ratio,
                max: entry.max,
                // Reference: whether the drop is a group is the **drop type's** own flag (`harvest.h:36-42`), and a group entry places nothing.
                is_group: drop_types
                    .get(&entry.type_name)
                    .is_some_and(|drop_type| drop_type.group),
            });
            ids.push(entry.drop.clone());
        }
        dissections.push((kind, specs, ids));
    }
    cdda_sim::monster_registry::set_weights(world, &weights);
    cdda_sim::monster_registry::set_speeds(world, &speeds);
    cdda_sim::monster_registry::set_flags_and_species(world, &traits);
    cdda_sim::monster_registry::set_sizes(world, &sizes);
    cdda_sim::monster_registry::set_dissections(world, &dissections);
    cdda_sim::monster_registry::set_leftovers(world, &leftovers);
    // The skills each harvest drop type is judged on when a body is cut up (`harvest_drop_type.json`), which for the five ordinary tissues is nothing at all - read from the
    // same table the loop above took its group flags from.
    let by_type: std::collections::BTreeMap<String, Vec<String>> = drop_types
        .into_iter()
        .map(|(id, drop_type)| (id, drop_type.harvest_skills))
        .collect();
    cdda_sim::harvest_skills::set(world, &by_type);
    cdda_sim::monster_registry::set_harvests(world, &tables);
}

/// Every monster type the game's data defines.
/// How many times this process has parsed the monster dump.
///
/// The turn loop asks for the monster types once per turn, to see whether a corpse gets up; parsing a dump that is tens of megabytes per turn cost 160 ms against the
/// 90 us a turn's stages take. The count is what a test can see.
static MONSTER_PARSES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many times the monster dump has been parsed in this process.
#[cfg(test)]
#[must_use]
fn monster_parse_count() -> usize {
    MONSTER_PARSES.load(std::sync::atomic::Ordering::Relaxed)
}

/// The monster types from the reference's dump, parsed once per process.
fn monster_types() -> Option<&'static [cdda_content::monsters::MonsterType]> {
    static TYPES: std::sync::OnceLock<Option<Vec<cdda_content::monsters::MonsterType>>> =
        std::sync::OnceLock::new();
    TYPES.get_or_init(parse_monster_types).as_deref()
}

fn parse_monster_types() -> Option<Vec<cdda_content::monsters::MonsterType>> {
    MONSTER_PARSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // The monster loader reads the **reference's dump**, not the game's own JSON: the dump states one number per damage type (`armor_bash`, `armor_cut`, `armor_stab`) where the
    // game nests an `armor` object, and it names `melee_sides` where the game's JSON calls it `melee_dice_sides` (`monstergenerator.cpp:813`). Feeding the loader the game's own
    // files therefore gave every monster zero stab armour, zero sides and - once - a `2d0` blow. The dump is the shape this loader speaks, so the dump is what it is fed.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/monsters/monsters.json");
    let bytes = std::fs::read(path).ok()?;
    let root = cdda_json::parse(&bytes).ok()?;
    let cdda_json::Value::Object(root) = root else {
        return None;
    };
    let Some(cdda_json::Value::Array(prototypes)) = root.get("prototypes") else {
        return None;
    };
    cdda_content::monsters::load_objects(prototypes).ok()
}

/// Every monster species, from the reference's own data when it is there and from the dump otherwise.
///
/// **The data tree is the source of truth** and the dump a recording of it: the reference reads `species.json` files (`MonsterGenerator`'s `load_species`),
/// and the port loads the same files through the same order - the dump is the fallback for a checkout without the data, which is what CI's other jobs run on.
fn monster_species() -> Vec<cdda_content::monsters::SpeciesType> {
    let species_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../references/Cataclysm-DDA/data/json/monsters");
    if let Ok(species) = cdda_content::monsters::load_species_paths(&[&species_dir])
        && !species.is_empty()
    {
        return species;
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/monsters/monsters.json");
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(root) = cdda_json::parse(&bytes) else {
        return Vec::new();
    };
    cdda_content::monsters::species_from_dump(&root)
}
/// Renames the place, and checks what the place is called.
///
/// Kept apart from the match for the same reason the item steps are: two arms that only read and write one name would make the scenario interpreter longer without making it
/// clearer, and the scenario's own vocabulary is worth keeping to one screen.
fn take_place_step(world: &mut World, name: &str, outcome: &mut Outcome) {
    let Some(survivor) = survivor(world) else {
        outcome.failures.push("there is no survivor".to_owned());
        return;
    };
    let effect = cdda_content::dialogue::Effect::PlaceOverride {
        place: cdda_content::dialogue::StringSource::Literal(name.to_owned()),
        fallback: None,
        length: cdda_content::dialogue::EffectDuration::Turns(Some(3_600)),
        key: None,
    };
    cdda_sim::dialogue_effects::run_effects(world, survivor, None, &[effect]);
    outcome
        .lines
        .push(format!("place: renamed to {name} for an hour"));
}

/// Checks what the place is called.
///
/// Reference: `display::current_position_text` (`display.cpp:1243-1246`) answers the overriding name **while the event is pending** and the real name after it, which is why
/// this asks the timed event rather than a rename store of its own.
fn check_place_step(world: &World, name: &str, outcome: &mut Outcome) {
    let named = cdda_sim::timed_events::text_of(world, "OVERRIDE_PLACE");
    if named.as_deref() == Some(name) {
        outcome.lines.push(format!("place: {name}"));
    } else {
        outcome.failures.push(format!(
            "expected the place to be called {name}, and it is {named:?}"
        ));
    }
}

/// Installs the game's own vitamin types, so a body can tell a nutrient from a drug.
///
/// Reference: the `vitamin` factory reading its JSON at start-up (`src/vitamin.cpp`). Until this ran, a real game's body had no table: every level it held was of
/// unknown kind, so **every drug was silently absorbed as nothing** - the same quiet wrongness an uninstalled item registry had before round 764.
///
/// Answers how many types were installed, or [`None`] when the data is not where the binary expects it.
pub fn install_vitamin_data(world: &mut World) -> Option<usize> {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    if !data.is_dir() {
        return None;
    }
    let vitamins = cdda_content::vitamins::load_paths(&[&data]).ok()?;
    cdda_sim::vitamin_registry::set_vitamin_types(world, &vitamins);
    Some(vitamins.len())
}

/// Installs the game's own effect types, so a rule that asks what an effect does can answer.
///
/// Reference: `effect_type`'s factory reading its JSON at start-up (`src/effect.cpp`). The store could answer a type by name before this (round 908) but nothing put the
/// game's own types in it, so a real world answered "no such effect" for every one the data defines.
///
/// Answers how many types were installed, or [`None`] when the data is not where the binary expects it.
pub fn install_effect_data(world: &mut World) -> Option<usize> {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    if !data.is_dir() {
        return None;
    }
    let effects = cdda_content::effects::load_paths(&[&data]).ok()?;
    let kinds: Vec<cdda_content::effects::EffectType> = effects.into_values().collect();
    let count = kinds.len();
    cdda_sim::effect_registry::set_effect_types(world, &kinds);
    Some(count)
}

/// Installs the field names, and with them the numbers every field rule is keyed to.
///
/// The names come from `corpus/field_types.json` - the reference's `--dump-fields` output, which carries each field's own
/// `int_id` - so the store's idea of "which number is `fd_fire`" is the reference's answer rather than a constant someone
/// transcribed. Returns how many fields were installed.
pub fn install_field_data(world: &mut World) -> Option<usize> {
    let dump =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/field_types.json");
    let text = std::fs::read_to_string(dump).ok()?;
    let value = cdda_json::parse(text.as_bytes()).ok()?;
    let cdda_json::Value::Object(root) = &value else {
        return None;
    };
    let cdda_json::Value::Array(rows) = root.get("prototypes")? else {
        return None;
    };
    let mut kinds: Vec<(String, u32, i32)> = Vec::with_capacity(rows.len());
    let mut glyph_codes: std::collections::BTreeMap<String, Vec<u32>> =
        std::collections::BTreeMap::new();
    for row in rows {
        let cdda_json::Value::Object(object) = row else {
            continue;
        };
        let Some(cdda_json::Value::Str(id)) = object.get("id") else {
            continue;
        };
        let Some(cdda_json::Value::Int(num)) = object.get("num") else {
            continue;
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let number = *num as u32;
        // The type's level count is its maximum intensity (`field_type::get_max_intensity`), and it is what the runtime clamps to.
        let levels = match object.get("levels") {
            Some(cdda_json::Value::Array(levels)) => i32::try_from(levels.len()).unwrap_or(1),
            _ => 1,
        };
        let codes: Vec<u32> = match object.get("levels") {
            Some(cdda_json::Value::Array(levels)) => levels
                .iter()
                .filter_map(|level| match level {
                    cdda_json::Value::Object(fields) => match fields.get("sym") {
                        Some(cdda_json::Value::Int(code)) => u32::try_from(*code).ok(),
                        _ => None,
                    },
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        glyph_codes.insert(id.clone(), codes);
        kinds.push((id.clone(), number, levels));
    }
    let named: Vec<(&str, u32, i32)> = kinds
        .iter()
        .map(|(id, num, levels)| (id.as_str(), *num, *levels))
        .collect();
    cdda_sim::field_registry::set_field_names(world, &named);
    // **And the glyph each intensity is drawn with**, from the same dump: the reference's `--dump-fields` carries each level's `sym`, and a viewer that could not answer it would draw
    // every intensity of a fire the same.
    let glyphs: Vec<(cdda_core_types::field::FieldId, Vec<char>)> = kinds
        .iter()
        .filter_map(|(name, _number, _levels)| {
            let id = cdda_sim::field_registry::id_of(world, name)?;
            let found: Vec<char> = glyph_codes
                .get(name)
                .map(|codes| {
                    codes
                        .iter()
                        .filter_map(|code| char::from_u32(*code))
                        .collect()
                })
                .unwrap_or_default();
            (!found.is_empty()).then_some((id, found))
        })
        .collect();
    cdda_sim::field_registry::set_field_glyphs(world, &glyphs);
    Some(named.len())
}

/// Makes a recipe the game's data describes, and says what came of it.
///
/// The recipes come from `corpus/recipes.json`, the reference's own `--dump-recipes` output, because the port's recipe
/// loader reads that dump rather than the raw JSON: the dump is what the crafts are measured against, so a playtest that
/// used a different reader would be testing a different rule.
///
/// The components are put in the avatar's hands first - a survivor who had nothing could not craft anything, and the
/// point of this is to watch the craft itself run: the recipe's own duration, the turns it takes, and what appears at
/// the end.
pub fn craft_a_recipe(
    world: &mut World,
    avatar: bevy_ecs::entity::Entity,
    recipe_id: &str,
    turns: i32,
) -> Option<String> {
    let dump = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/recipes.json");
    let text = std::fs::read_to_string(dump).ok()?;
    let value = cdda_json::parse(text.as_bytes()).ok()?;
    let (recipes, _) = cdda_content::recipes::from_dump(&value)?;
    let recipe = recipes
        .iter()
        .find(|recipe| recipe.id == recipe_id)?
        .clone();

    // The QA surface teaches the recipe it is asked to make: `Character::can_make` refuses a recipe the crafter never learned (`crafting.cpp:602-616`), and a
    // scenario that hands over the components without the knowledge would be asking about bookkeeping rather than about making things. It passes the recipe's own
    // `never_learn` and overrides it, because the scenario has explicitly named the recipe it wants made - the same authority reading a book has.
    cdda_sim::recipes_known::learn(world, avatar, recipe_id, recipe.never_learn, true);
    let names = cdda_sim::item_registry::snapshot(world);
    // A craft already under way is continued rather than begun again: a scenario that splits a long recipe across two
    // lines is asking about the same craft, and `Busy` would make the second line do nothing.
    let already_making = world.get::<cdda_sim::crafting::Making>(avatar).is_some();
    for group in recipe.components.iter().take(usize::from(!already_making)) {
        let Some(component) = group.first() else {
            continue;
        };
        let kind = names.id_of(&component.item)?;
        for _ in 0..component.count.max(1) {
            let item = cdda_sim::drop_item(world, (0, 0), kind, 1);
            world.entity_mut(item).remove::<cdda_sim::Position>();
            world
                .entity_mut(item)
                .insert(cdda_sim::creature::Carried(avatar));
        }
    }

    if !already_making {
        let started =
            cdda_sim::crafting::begin_craft_from_carried(world, avatar, &recipe, 1, &names);
        if started != cdda_sim::crafting::Craft::Started {
            return Some(format!("{recipe_id} could not be started: {started:?}"));
        }
    }
    let moves = cdda_sim::creature::moves_left(world, avatar);
    let mut spent = 0;
    while spent < turns && world.get::<cdda_sim::crafting::Making>(avatar).is_some() {
        cdda_sim::turn::run_turn(world);
        spent += 1;
    }
    let after = cdda_sim::item_registry::snapshot(world);
    let carried = cdda_sim::inventory::carried_by_id(world, avatar, |kind| after.name_of(kind));
    let made = carried
        .get(&recipe.result)
        .copied()
        .unwrap_or_else(|| ground_of(world, &recipe.result, &after));
    let _ = moves;
    Some(format!(
        "{} -> {} x{} after {spent} turn(s)",
        recipe.id, recipe.result, made
    ))
}

/// How many of a named thing are lying on the square under the avatar.
fn ground_of(world: &mut World, name: &str, names: &cdda_sim::item_registry::ItemNames) -> i32 {
    let Some(wanted) = names.id_of(name) else {
        return 0;
    };
    let mut query = world.query::<(&cdda_sim::Position, &cdda_sim::GroundItem)>();
    query
        .iter(world)
        .filter(|(_, item)| item.kind == wanted)
        .map(|(_, item)| item.charges.max(1))
        .sum()
}

/// Plays one `throw` step: hands what the survivor carries to the throwing rules and reports where it stopped.
fn throw_a_step(world: &mut World, outcome: &mut Outcome, item: &str, x: i32, y: i32) {
    let Some(survivor) = survivor(world) else {
        outcome.failures.push("there is no survivor".to_owned());
        return;
    };
    let names = cdda_sim::item_registry::snapshot(world);
    let Some(held) = carried_item_of(world, survivor, item, &names) else {
        outcome
            .failures
            .push(format!("nothing called {item} is in hand to throw"));
        return;
    };
    // What the landing is worth as a noise is part of what the step reports: a thing under half a kilo lands in silence, and a scenario that expects a monster to come
    // needs to see that it never had a sound to come to.
    let weight = cdda_sim::item_registry::snapshot(world)
        .id_of(item)
        .map_or(0, |kind| {
            cdda_sim::item_registry::snapshot(world).weight_of(kind)
        });
    match cdda_sim::throwing::throw_at(world, survivor, held, (x, y, 0)) {
        cdda_sim::throwing::Toss::Landed { at, missed_by, hit } => outcome.lines.push(format!(
            "throw: {item} ({weight} g) landed at ({}, {}, {}) missing by {missed_by:.2}{}",
            at.0,
            at.1,
            at.2,
            match hit {
                Some((_, hurt)) => format!(" and did {hurt} damage"),
                None => String::new(),
            }
        )),
        other => outcome
            .failures
            .push(format!("the throw of {item} did not happen: {other:?}")),
    }
}

/// Plays the `data` step: the tables a game needs before anything asks a question of them.
///
/// What a vitamin is and what an effect does are both the reference's own JSON, read the way its factories read them at start-up.
fn install_the_tables(world: &mut World, outcome: &mut Outcome) {
    let mut parts: Vec<String> = Vec::new();
    match install_vitamin_data(world) {
        Some(count) => parts.push(format!("{count} vitamins")),
        None => outcome
            .failures
            .push("the game's vitamin data is not where the scenario expects it".to_owned()),
    }
    match install_effect_data(world) {
        Some(count) => parts.push(format!("{count} effects")),
        None => outcome
            .failures
            .push("the game's effect data is not where the scenario expects it".to_owned()),
    }
    // **What the kinds are**, so a rule can ask whether a thing holds things or shoots them.
    match install_kind_predicates(world) {
        Some(count) => parts.push(format!("{count} kind predicates")),
        None => outcome
            .failures
            .push("the item dumps are not where the scenario expects them".to_owned()),
    }
    // **Which scores a wound or a load moves**, so a limb's own data decides what costs it.
    match install_limb_score_rules(world) {
        Some(count) => parts.push(format!("{count} limb score rules")),
        None => outcome
            .failures
            .push("the limb score dump is not where the scenario expects it".to_owned()),
    }
    // **How a survivor moves**, so a run costs half of what a walk does and a crawl five times.
    match install_move_modes(world) {
        Some(count) => parts.push(format!("{count} movement modes")),
        None => outcome
            .failures
            .push("the movement mode dump is not where the scenario expects it".to_owned()),
    }
    // **What a trait does to a number**, so a fleet survivor pays 85 for a step and everyone else pays 100.
    match install_mutations(world) {
        Some(count) => parts.push(format!("{count} mutations")),
        None => outcome
            .failures
            .push("the mutation dump is not where the scenario expects it".to_owned()),
    }
    // **What the data says each modifier is worth**, so a dodge penalty is the one the game ships rather than one this port chose.
    match install_character_modifiers(world) {
        Some(count) => parts.push(format!("{count} character modifiers")),
        None => outcome
            .failures
            .push("the character modifier dump is not where the scenario expects it".to_owned()),
    }
    // **What a garment encumbers**, so a worn item can cost its wearer something.
    match install_armor_data(world) {
        Some(count) => parts.push(format!("{count} armored kinds")),
        None => outcome
            .failures
            .push("the armor dump is not where the scenario expects it".to_owned()),
    }
    // **What the ground comes apart into**, so a scenario that takes a wall down gets the wall's own drop.
    match install_terrain_deconstructs(world) {
        Some(count) => parts.push(format!("{count} deconstructible terrains")),
        None => outcome
            .failures
            .push("the game's terrain dump is not where the scenario expects it".to_owned()),
    }
    // **The vehicles too**, because a scenario that walks to a car, a bike or an appliance needs the parts and prototypes in the world the walk happens in.
    match install_vehicle_data(world) {
        Some(count) => parts.push(format!("{count} vehicle parts and prototypes")),
        None => outcome
            .failures
            .push("the game's vehicle dump is not where the scenario expects it".to_owned()),
    }
    if !parts.is_empty() {
        outcome.lines.push(format!("data: {}", parts.join(", ")));
    }
}

/// Plays one of the two steps of a fight: taking a thing in hand, and swinging it.
fn take_a_swing(world: &mut World, step: &Step, outcome: &mut Outcome) {
    match step {
        Step::Wield { item } => take_up(world, outcome, item),
        Step::Attack { x, y } => swing_at(world, outcome, *x, *y),
        _ => {}
    }
}

/// Plays one `wield` step: the survivor takes a thing in its hands, which is what its blow is built from.
fn take_up(world: &mut World, outcome: &mut Outcome, item: &str) {
    let names = cdda_sim::item_registry::snapshot(world);
    let Some(kind) = names.id_of(item) else {
        outcome.failures.push(format!("no item called {item}"));
        return;
    };
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to hold anything".to_owned());
        return;
    };
    world
        .entity_mut(survivor)
        .insert(cdda_sim::creature::Wielding(kind));
    outcome
        .lines
        .push(format!("wield: the survivor holds {item}"));
}

/// Plays one `goal` step: every monster is told where to go, which is how a playtest starts a fight the survivor did not.
fn send_the_monsters_to(outcome: &mut Outcome, world: &mut World, x: i32, y: i32) {
    let mut told = 0;
    for entity in cdda_sim::creature::creatures(world) {
        world
            .entity_mut(entity)
            .insert(cdda_sim::creature::Goal { square: (x, y, 0) });
        told += 1;
    }
    outcome
        .lines
        .push(format!("goal: {told} creature(s) sent to ({x}, {y})"));
}

/// Plays one `attack` step: the survivor swings what it holds at whatever stands on a square.
///
/// The blow is `creature::swing_what_the_character_holds`, the same rule a monster's swing goes through. A square with nothing living on it is a **failure** rather than a
/// no-op: a playtest that swung at air and passed would be a playtest that never fought.
fn swing_at(world: &mut World, outcome: &mut Outcome, x: i32, y: i32) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to swing".to_owned());
        return;
    };
    let victim = cdda_sim::creature::creature_at(world, (x, y, 0))
        .into_iter()
        .find(|entity| *entity != survivor);
    let Some(victim) = victim else {
        outcome
            .failures
            .push(format!("nothing living stands at ({x}, {y}) to hit"));
        return;
    };
    let before = cdda_sim::creature::health_of(world, victim).unwrap_or(0);
    match cdda_sim::creature::swing_what_the_character_holds(world, survivor, victim) {
        None => outcome
            .failures
            .push("the survivor could not swing at all".to_owned()),
        Some(dealt) => {
            let after = cdda_sim::creature::health_of(world, victim).unwrap_or(0);
            outcome.lines.push(format!(
                "attack: {dealt} damage at ({x}, {y}), {before} hit points became {after}"
            ));
        }
    }
}

/// Plays one `monster` step: spawns a monster of the named type and wakes it.
///
/// The type comes from the monster data the scenario loaded, and a name the data does not have is a **failure** rather than a skip: a scenario that quietly spawned nothing
/// would pass every later step by having nothing to fail.
fn put_a_monster(world: &mut World, outcome: &mut Outcome, id: &str, x: i32, y: i32) {
    let Some(kind) = cdda_sim::monster_registry::id_of(world, id) else {
        outcome
            .failures
            .push(format!("the data has no monster called `{id}`"));
        return;
    };
    // The type, not only the registry's two numbers: a monster that arrives without its type's flags is deaf and blind, and every rule that asks what it can do then
    // answers "nothing". The data is read again here because a scenario's steps are independent - the file is a few megabytes and the step runs once.
    let Some(types) = monster_types() else {
        outcome
            .failures
            .push("the game's monster data is not where the scenario expects it".to_owned());
        return;
    };
    let Some(monster_type) = types.iter().find(|monster| monster.id == id) else {
        outcome
            .failures
            .push(format!("the data has no monster called `{id}`"));
        return;
    };
    let monster =
        cdda_sim::creature::spawn_monster_of_type(world, kind, monster_type, (x, y, 0), 100);
    // A monster a scenario places is one the world will give a turn to, so it is woken the same way a type-spawned one is.
    cdda_sim::creature::set_moves(world, monster, 100);
    let flags = world
        .get::<cdda_sim::creature_flags::CreatureFlags>(monster)
        .map_or(0, |carried| carried.0.len());
    let dice = world
        .get::<cdda_sim::creature::MeleeAttack>(monster)
        .map_or((0, 0, 0), |attack| {
            (attack.0.dice, attack.0.sides, attack.0.accuracy_tenths)
        });
    outcome.lines.push(format!(
        "monster: {id} at ({x}, {y}) with {} hit points, {}d{} at {} tenths and {flags} flags{}",
        monster_type.hp,
        dice.0,
        dice.1,
        dice.2,
        if cdda_sim::creature_flags::has_flag(world, monster, "HEARS") {
            " (it hears)"
        } else {
            " (it is deaf, which is what its type says)"
        }
    ));
}

/// Plays one `expect hurt` step: the survivor must have lost at least this many hit points.
fn expect_a_wound(world: &mut World, outcome: &mut Outcome, points: i32) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to be hurt".to_owned());
        return;
    };
    let Some(health) = world.get::<cdda_sim::creature::Health>(survivor).copied() else {
        outcome
            .failures
            .push("the survivor has no hit points".to_owned());
        return;
    };
    let (hp, most) = (health.hp, health.max_hp);
    if hp > most - points {
        outcome.failures.push(format!(
            "the survivor has {hp} of {most} hit points, so fewer than {points} were lost"
        ));
    } else {
        outcome
            .lines
            .push(format!("hurt: the survivor is down to {hp} of {most}"));
    }
}

/// Plays one `expect monster within` step: some creature besides the survivor is this many squares away or fewer.
///
/// This is the step a scenario needs to say **a noise brought something**: the survivor stands still, and after the sound the world has a monster standing near it that was
/// not there before. It counts Chebyshev squares, which is the distance a sound and a walk both use.
fn expect_a_monster_close(world: &mut World, outcome: &mut Outcome, squares: i32) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to stand near".to_owned());
        return;
    };
    let Some(here) = world
        .get::<cdda_sim::Position>(survivor)
        .map(|place| (place.x, place.y))
    else {
        outcome.failures.push("the survivor is nowhere".to_owned());
        return;
    };
    let mut closest: Option<(i32, (i32, i32))> = None;
    // **Creatures only**: an item lying nearby is not a monster arriving, and a check that counted it would pass on the thrown rock itself.
    let mut query = world.query_filtered::<(Entity, &cdda_sim::Position), bevy_ecs::prelude::With<cdda_sim::creature::Creature>>();
    for (entity, place) in query.iter(world) {
        if entity == survivor {
            continue;
        }
        let distance = (place.x - here.0).abs().max((place.y - here.1).abs());
        if closest.is_none_or(|(best, _)| distance < best) {
            closest = Some((distance, (place.x, place.y)));
        }
    }
    match closest {
        Some((distance, at)) if distance <= squares => outcome.lines.push(format!(
            "close: something stands {distance} squares away at ({}, {})",
            at.0, at.1
        )),
        Some((distance, at)) => outcome.failures.push(format!(
            "the nearest thing is {distance} squares away at ({}, {}), not within {squares}",
            at.0, at.1
        )),
        None => outcome
            .failures
            .push("nothing else is in the world at all".to_owned()),
    }
}

/// Plays one `expect no monster at` step: nothing living stands on this square.
///
/// This is how a scenario says a noise **moved** something without pretending to know where it went: a monster that hears a sound walks to a guess up to ten squares out, so
/// "it is no longer where it was" is the only honest claim a playtest can make about an imprecise noise.
/// Says how many hit points the monster standing on a square has left, which is the receipt for damage actually landing.
///
/// The step exists because a scenario could otherwise only say "nothing is there any more": a blow that took a zombie to **one** hit point and a blow that took it to nothing look the same to
/// `expect no monster at`. Reading the number is what lets a playtest pin the **arithmetic** of a hit, crit included, rather than only its consequence.
fn expect_monster_health(world: &mut World, outcome: &mut Outcome, points: i32, x: i32, y: i32) {
    let player = survivor(world);
    let mut query = world.query_filtered::<(Entity, &cdda_sim::Position), bevy_ecs::prelude::With<cdda_sim::creature::Creature>>();
    let found = query
        .iter(world)
        .find(|(entity, place)| (place.x, place.y) == (x, y) && player != Some(*entity))
        .map(|(entity, _)| entity);
    let Some(monster) = found else {
        outcome
            .failures
            .push(format!("nothing stands at ({x}, {y}) to have hit points"));
        return;
    };
    let health = cdda_sim::creature::health_of(world, monster).unwrap_or(0);
    if health == points {
        outcome.lines.push(format!(
            "health: the monster at ({x}, {y}) has {health} hit points"
        ));
    } else {
        outcome.failures.push(format!(
            "the monster at ({x}, {y}) has {health} hit points, not {points}"
        ));
    }
}

fn expect_no_monster_at(world: &mut World, outcome: &mut Outcome, x: i32, y: i32) {
    let player = survivor(world);
    let mut query = world.query_filtered::<(Entity, &cdda_sim::Position), bevy_ecs::prelude::With<cdda_sim::creature::Creature>>();
    for (entity, place) in query.iter(world) {
        if (place.x, place.y) == (x, y) && player != Some(entity) {
            outcome.failures.push(format!(
                "something is still standing at ({x}, {y}), and the scenario said there would be nothing"
            ));
            return;
        }
    }
    outcome
        .lines
        .push(format!("empty: nothing stands at ({x}, {y}) any more"));
}

/// Plays one `shot` step: draws the view around the survivor and writes it as a PNG.
///
/// The capture is the port's own frame, drawn one cell per square - see [`crate::capture`]. Writing it from a scenario is what makes a **screen** checkable: the same world
/// always produces the same bytes, so a recorded picture is a gate on everything the view reads.
fn take_a_shot(world: &mut World, outcome: &mut Outcome, path: &str) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to draw around".to_owned());
        return;
    };
    let at = world
        .get::<cdda_sim::Position>(survivor)
        .map_or((0, 0), |place| (place.x, place.y));
    let capture = crate::capture::draw(world, at, 15);
    // A scenario names where its picture goes, and a directory that does not exist yet is the scenario's business rather than an error: `target/screens` is created by
    // the first scenario that draws into it.
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(path, capture.image.png()) {
        Ok(()) => outcome.lines.push(format!(
            "shot: {path}, {} squares across, {} of them lit",
            capture.squares_across, capture.lit_squares
        )),
        Err(error) => outcome
            .failures
            .push(format!("cannot write `{path}`: {error}")),
    }
}

/// Plays one `expect item ... at` step: exactly one of that item must lie on that square.
fn expect_one_on(world: &mut World, outcome: &mut Outcome, item: &str, x: i32, y: i32) {
    let names = cdda_sim::item_registry::snapshot(world);
    let here = lying_at(world, x, y, item, &names);
    if here != 1 {
        outcome
            .failures
            .push(format!("expected one {item} on ({x}, {y}), found {here}"));
    }
}

/// How many of an item lie on exactly this square.
///
/// A thrown item is found by the square it stopped on, which is what `expect item <name> at <x> <y>` reads: a port that moved the item somewhere plausible but not where
/// the rule said would pass a "is it on the floor" check and fail this one.
fn lying_at(
    world: &mut World,
    x: i32,
    y: i32,
    name: &str,
    names: &cdda_sim::item_registry::ItemNames,
) -> i32 {
    let Some(wanted) = names.id_of(name) else {
        return 0;
    };
    let mut query = world.query::<(&cdda_sim::Position, &cdda_sim::GroundItem)>();
    query
        .iter(world)
        .filter(|(place, item)| item.kind == wanted && place.x == x && place.y == y)
        .map(|(_, item)| item.charges.max(1))
        .sum()
}

/// The one item of this kind the survivor is holding, if it is holding one.
fn carried_item_of(
    world: &mut World,
    survivor: bevy_ecs::entity::Entity,
    name: &str,
    names: &cdda_sim::item_registry::ItemNames,
) -> Option<bevy_ecs::entity::Entity> {
    let wanted = names.id_of(name)?;
    let mut query = world.query::<(
        bevy_ecs::entity::Entity,
        &cdda_sim::creature::Carried,
        &cdda_sim::GroundItem,
    )>();
    query
        .iter(world)
        .find(|(_, who, item)| who.0 == survivor && item.kind == wanted)
        .map(|(entity, _, _)| entity)
}

/// Puts a garment on the avatar, so the armour rules have something to work on.
///
/// Returns a line describing what was worn, or nothing when the game data is not where the binary expects it.
pub fn dress_the_avatar(world: &mut World, avatar: bevy_ecs::entity::Entity) -> Option<String> {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    if !data.is_dir() {
        return None;
    }
    let materials = cdda_content::materials::load_paths(&[&data]).ok()?;
    // The same table the scenarios install, not a second read of it: `dress_the_avatar` runs beside a playtest, and two copies of the item tree are two answers to what an
    // id means.
    let items = item_types()?;

    // The garment that covers the most of a body, chosen by id to break ties: a playtest that dressed itself
    // differently each time would be no playtest at all, and "the first item with any torso armour" is a canteen.
    let covering = |item: &cdda_content::items::ItemType| -> std::collections::BTreeSet<String> {
        item.armor_parts
            .iter()
            .filter(|entry| {
                !cdda_content::armour::layers_on(item, &materials, "torso", "bash").is_empty()
                    || entry.thickness > 0.0
            })
            .flat_map(|entry| entry.covers.clone())
            .collect()
    };
    let candidates: Vec<(
        std::collections::BTreeSet<String>,
        &cdda_content::items::ItemType,
    )> = items
        .iter()
        .filter(|item| {
            !cdda_content::armour::layers_on(item, &materials, "torso", "bash").is_empty()
        })
        .map(|item| (covering(item), item))
        .collect();
    // Among the garments that cover a torso **and** an arm - which rules out a canteen on a strap - take the least
    // protective one: a survivor starts dressed, not armoured. Ties go by id so two runs pick the same thing, and a
    // playtest that dressed itself differently each time would be no playtest at all.
    let protection = |item: &cdda_content::items::ItemType, part: &str| -> f64 {
        cdda_content::armour::resist_of(
            &cdda_content::armour::layers_on(item, &materials, part, "bash"),
            0,
        )
    };
    let mut shirts: Vec<&cdda_content::items::ItemType> = candidates
        .into_iter()
        .filter(|(parts, _)| {
            parts.contains("torso") && (parts.contains("arm_l") || parts.contains("arm_r"))
        })
        .map(|(_, item)| item)
        // A garment whose materials add up to nothing protects nothing, whatever its data claims it covers;
        // wearing it would make the avatar look dressed and be bare.
        .filter(|item| protection(item, "torso") > 0.0)
        .collect();
    // The one closest to a jacket's weight - five points. This is a **demo choice, not a reference rule**: the
    // reference gives a character the clothes its profession names, and no profession has been ported. The least
    // protective garment rounds to nothing and the most protective is heavy plate, so a band in the middle is what
    // leaves a survivor who can be hit and survive it. Ties go by id.
    let weight = |item: &cdda_content::items::ItemType| (protection(item, "torso") - 5.0).abs();
    shirts.sort_by(|left, right| {
        weight(left)
            .partial_cmp(&weight(right))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.id.cmp(&right.id))
    });
    let shirt = shirts.first()?;

    let mut parts: Vec<String> = shirt
        .armor_parts
        .iter()
        .flat_map(|entry| entry.covers.clone())
        .collect();
    parts.sort();
    parts.dedup();
    // **One stack of layers per damage type**, because a material resists bash and cut by different figures and states nothing at all for a type it does not name
    // (`material_type::resist` over `resistances::type_resist`). The three types are the three the port's `Armour` models; the data's `acid`, `heat` and `bullet`
    // figures stay unread until a rule asks for them.
    let mut layers = Vec::new();
    for part in parts {
        for damage_type in ["bash", "cut", "stab"] {
            for layer in cdda_content::armour::layers_on(shirt, &materials, &part, damage_type) {
                layers.push((part.clone(), layer));
            }
        }
    }
    if layers.is_empty() {
        return None;
    }
    world.spawn((
        cdda_sim::creature::WornBy(avatar),
        cdda_sim::creature::Garment {
            layers: layers.clone(),
            vitals: Vec::new(),
        },
        cdda_sim::creature::Toughness::of(&shirt.flags),
        // **The garment's own flags travel with it**, so a rule that asks what a survivor is wearing - the roller-skate dodge penalty among them - can answer for a real survivor and not
        // only for a fixture.
        cdda_sim::creature::WornFlags(shirt.flags.iter().cloned().collect()),
    ));
    cdda_sim::creature::dress(world);
    let torso = world
        .get::<cdda_sim::creature::PartArmour>(avatar)
        .and_then(|armour| {
            armour
                .0
                .get("torso")
                .and_then(|figure| figure.get("bash").copied())
        })
        .unwrap_or(0);
    Some(format!("{} — {torso} point(s) on the torso", shirt.id))
}

/// Finds a spell in the game's dump by id.
///
/// The dump is the oracle's own answer for every `spell_type`, so the game casts the spell the reference would, not a
/// copy of it written out by hand.
#[must_use]
pub fn spell_named(id: &str) -> Option<cdda_content::spells::Spell> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/spells.json");
    let text = std::fs::read_to_string(path).ok()?;
    let value = cdda_json::parse(text.as_bytes()).ok()?;
    let all = cdda_content::spells::load_dump(&value).ok()?;
    all.into_iter().find(|spell| spell.id == id)
}

/// Casts a spell from the avatar at the nearest creature, and says what happened in a line.
///
/// This is the QA surface's side of P5: the rule lives in `cdda_sim::spellcasting`, and this only has to find a
/// target and report the answer. Returns nothing when there is no such spell or nothing in reach - a cast that
/// silently did nothing would be the hardest kind of bug to see in a playthrough.
/// What a spell is paid with, in words, as `spell::energy_string` names it.
fn energy_name(source: &str) -> &'static str {
    match source {
        "MANA" => "mana",
        "STAMINA" => "stamina",
        "BIONIC" => "bionic power",
        "HP" => "hit points",
        _ => "energy",
    }
}

/// Casts a named spell from the avatar at the nearest other creature, answering what happened in words.
///
/// Answers nothing when the avatar has no square or there is nothing else alive to cast at. The energy is asked for first and spent after the effect, which is the reference's order.
pub fn cast_at_nearest(
    world: &mut World,
    avatar: bevy_ecs::entity::Entity,
    spell_id: &str,
    level: i32,
) -> Option<String> {
    let spell = spell_named(spell_id)?;
    let caster = world
        .get::<cdda_sim::Position>(avatar)
        .map(|place| (place.x, place.y, place.z))?;
    let mut nearest: Option<(i64, bevy_ecs::entity::Entity)> = None;
    // Creatures only: every square, wall and dropped rock carries a `Position` too, and the nearest of those would
    // be the floor the avatar is standing on rather than anything worth casting at.
    let mut query = world
        .query_filtered::<(bevy_ecs::entity::Entity, &cdda_sim::Position), With<cdda_sim::creature::Creature>>();
    let mut found = Vec::new();
    for (entity, place) in query.iter(world) {
        if entity == avatar {
            continue;
        }
        found.push((entity, place.x, place.y));
    }
    for (entity, x, y) in found {
        let away = i64::from((x - caster.0).abs().max((y - caster.1).abs()));
        if nearest.is_none_or(|(best, _)| away < best) {
            nearest = Some((away, entity));
        }
    }
    let (_, target) = nearest?;
    // **The price comes first, and it is asked for the way the reference asks it.** `Character::cast_spell` refuses with
    // "You don't have enough %s to cast the spell." before any activity starts (`handle_action.cpp:1928-1931`), and it asks
    // `known_magic::has_enough_energy` (`magic.cpp:2638-2661`) rather than comparing numbers here.
    let somatic = cdda_sim::spellcasting::Somatic::default();
    let price = cdda_sim::spellcasting::energy_cost(&spell, level, somatic).unwrap_or(0);
    match cdda_sim::spellcasting::can_afford(world, avatar, &spell, level, somatic) {
        cdda_sim::spellcasting::Afford::Yes => {}
        cdda_sim::spellcasting::Afford::No { available } => {
            return Some(format!(
                "you don't have enough {} to cast {}: it costs {price} and you have {available}",
                energy_name(&spell.energy_source),
                spell.name
            ));
        }
        cdda_sim::spellcasting::Afford::Unknown => {
            return Some(format!(
                "{} costs {price} {}, and how it is paid is not a rule this port has",
                spell.name,
                energy_name(&spell.energy_source)
            ));
        }
    }
    // Reference: `spell::consume_spell_cost` (`magic.cpp:1889-1912`) takes the price **after** the effect has run, and a cast that failed takes
    // the failure share of it. The port's cast is one call, so the success share is the whole price.
    if !cdda_sim::spellcasting::spend(world, avatar, &spell, level, somatic, true, 1.0) {
        return Some(format!("{} could not be paid for", spell.name));
    }
    // Drawn from the store's own generator, so a playtest seeded the same way casts the same fight.
    let outcome = cdda_sim::spellcasting::cast_at(world, caster, &spell, level, target);
    Some(match outcome {
        cdda_sim::spellcasting::Cast::Hit { part, dealt } => {
            format!("{} hits the {part} for {dealt}", spell.name)
        }
        cdda_sim::spellcasting::Cast::NotAnAttack => {
            format!("{} is not an attack spell", spell.name)
        }
        cdda_sim::spellcasting::Cast::OutOfRange => {
            format!("{} does not reach", spell.name)
        }
        cdda_sim::spellcasting::Cast::NothingToHit => {
            format!("{} has nothing to hit", spell.name)
        }
    })
}

/// Whether the game's own data tree is in this checkout.
///
/// It is the reference's, fetched on the build machine and gitignored, so a test on a runner without it skips and says so - an `expect` describing another machine is a red
/// gate for the wrong reason.
#[cfg(test)]
fn game_data_present() -> bool {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../oracle/src/data/json")
        .is_dir()
}

#[cfg(test)]
mod tests {

    #![allow(clippy::panic, clippy::expect_used)]
    use super::*;

    /// **The data's mapgens load and are filed under the terrain they build.**
    ///
    /// The bridge this round added asks the data for every mapgen, files it under its `om_terrain`, and hands the lot to the store. The test counts what arrived and names one,
    /// because a bridge that loaded nothing would leave every chunk question answering "no mapgen" and look like a world with nothing in it.
    ///
    /// **What it does not do yet**: a mapgen's `om_terrain` carries **no orientation** (`2storyModern02_1`) while a placed building's overmap id does (`2storyModern02_1_east`),
    /// so matching the two needs the rule that strips the suffix and then turns the mapgen's rows - which the reference does when it draws a chunk. That step is not ported, and the
    /// last assertion says so rather than pretending the bridge is finished.
    #[test]
    fn the_data_s_mapgens_load_and_are_filed_by_terrain() {
        // `build_chunk` is the caller of the loader: a square whose terrain has no mapgen answers `None`, which is the overmap's own answer and not an error.
        let mut made = crate::generate_world(9);
        // A square with nothing on it answers nothing, and a square with terrain answers *something* - the chunk either exists or the terrain has no mapgen. Both are the
        // overmap's own answers, so the assertion is about the pair being consistent rather than about a particular square.
        let (terrain, written) = crate::build_chunk(&mut made, (0, 0));
        assert_eq!(
            terrain.is_some(),
            written.is_some() || cdda_sim::overmap::terrain_at(&made.world, (0, 0)).is_some(),
            "a square is answered only when the overmap has something to answer with"
        );

        let mapgens = crate::load_mapgens();
        assert!(
            mapgens.len() > 1000,
            "**the data's mapgens load**: {} of them",
            mapgens.len()
        );
        assert!(
            mapgens
                .iter()
                .any(|(terrain, _)| terrain == "2storyModern02_1"),
            "**and they are filed under the id the data writes, which carries no orientation** - `2storyModern02_1`, not `_north`"
        );
        // Some mapgens *are* written with an orientation in their id (48 of them in this data tree), so the rule is not "never"; what matters is that the family a town's
        // building comes from is the un-oriented one. The count records the exception rather than pretending it does not exist.
        let turned = mapgens
            .iter()
            .filter(|(terrain, _)| terrain.ends_with("_east") || terrain.ends_with("_north"))
            .count();
        assert!(
            turned < mapgens.len() / 10,
            "**most mapgens name no orientation**: {turned} of {} do",
            mapgens.len()
        );
    }

    /// **A generated world's turned building finds its mapgen and draws a chunk.**
    ///
    /// The overmap decides what stands on a square and the mapgen decides what it is made of; a placed building's id is **turned** (`2storyModern02_1_east`) while its mapgen is
    /// filed under the un-turned one (`2storyModern02_1`), which is what `oter_t::get_mapgen_id` answers (`overmap.cpp:1073-1078`). This test walks the whole bridge: generate a
    /// world, find a first floor it wrote, and ask for that square's chunk.
    ///
    /// **What it does not do yet**: the chunk is drawn **un-turned**, because the rotation of a mapgen's rows is a separate step the reference does when it draws and this round
    /// did not port. The house is a house; its door may face the wrong way.
    #[test]
    fn a_generated_worlds_turned_building_finds_its_mapgen() {
        let mut made = crate::generate_world(9);
        let house = made
            .tiles()
            .into_iter()
            .find(|((_, _), terrain)| terrain.contains("2storyModern") && terrain.contains("_1"))
            .map(|(at, _)| at);
        let Some(at) = house else {
            panic!("**the world has a first floor in it to build a chunk for**");
        };
        let (terrain, written) = crate::build_chunk(&mut made, at);
        let terrain = terrain.expect("the square answers its terrain");
        assert!(
            written.unwrap_or(0) > 0,
            "**the mapgen for the turned id `{terrain}` drew a chunk**: {written:?} squares"
        );
    }

    /// **A generated world is playable**: the player stands on a drawn square of a house the game built, and a turn runs there.
    ///
    /// This is the join the whole session has been walking toward - the turn loop on a world nobody drew by hand. The assertions are that the square under the player was **drawn**
    /// (its terrain is a code the store holds), and that after a turn the player is still there: a turn loop that threw the player out of the world would pass a smoke test and fail
    /// this one.
    #[test]
    fn a_generated_world_is_playable() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        assert!(
            cdda_sim::square::terrain_at(&world, (at.0, at.1, 0)).is_some(),
            "**the player stands on a drawn square**: {at:?}"
        );
        // **The neighbourhood is asked for here, and only here**: walking out of the house is this test's subject, so it draws the eight tiles around the player's own
        // and pays their mapgens - while the eighteen other worlds the suite builds keep the one chunk they read.
        let _ = cdda_sim::mapgen_chunks::ensure_around(&mut world, at, 1);
        // The chunk the player starts in is the **middle** of nine: (24, 24) to (48, 48).
        assert!(
            cdda_sim::square::terrain_at(&world, (at.0 - 12, at.1, 0)).is_some(),
            "the middle chunk's west edge is drawn too"
        );
        // The neighbourhood is drawn, so at least one square of the chunk across the street exists. A neighbour with **no mapgen** (a field) has no chunk at all, which is the
        // overmap's own answer - so the assertion counts the drawn area rather than naming one square.
        // The four corners of the eight neighbouring chunks, named relative to the player's own chunk.
        let side = cdda_sim::mapgen_chunks::CHUNK_SIDE;
        let tile = cdda_sim::mapgen_chunks::tile_of(at);
        let corner = |dx: i32, dy: i32| {
            (
                (tile.0 + dx) * side + side / 2,
                (tile.1 + dy) * side + side / 2,
            )
        };
        let outside = [corner(-1, -1), corner(1, -1), corner(-1, 1), corner(1, 1)]
            .into_iter()
            .filter(|(x, y)| cdda_sim::square::terrain_at(&world, (*x, *y, 0)).is_some())
            .count();
        assert!(
            outside > 0,
            "**and something across the street**, which is what walking out needs"
        );
        let me = cdda_sim::spawn_player(&mut world, at, 100, 0);
        cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(9));
        cdda_sim::turn::run_turn(&mut world);
        assert_eq!(
            world
                .get::<cdda_sim::Position>(me)
                .map(|position| (position.x, position.y)),
            Some(at),
            "**and is still where it was put**, after a turn"
        );
    }

    /// **The towns are joined by roads**, which is the pass that was named in the generator's own comment and never run.
    ///
    /// The test takes the first two towns and walks the L between their centres: **more than nine tenths of those squares carry a road**. A world where the towns stand unconnected
    /// has forest there, and that is what the count says.
    #[test]
    fn the_towns_are_joined_by_roads() {
        let made = crate::generate_world(9);
        assert!(
            made.generated.cities.len() >= 2,
            "**the world has two towns to join**: {}",
            made.generated.cities.len()
        );
        let (Some(from), Some(to)) = (made.generated.cities.first(), made.generated.cities.get(1))
        else {
            return;
        };
        let path = cdda_sim::overmap_generation::between(from.centre, to.centre);
        let mut road = 0;
        for at in &path {
            if cdda_sim::overmap::terrain_at(&made.world, *at).is_some_and(|id| id.contains("road"))
            {
                road += 1;
            }
        }
        assert!(
            road * 10 > path.len() * 9,
            "**the road runs the whole way**: {road} of {} squares between the first two towns",
            path.len()
        );
    }

    /// **A noon sun lights a generated world**, which is the first time the sunlight rule has met a world the port made rather than one a test built.
    ///
    /// The first version of this test asked for lit squares with the world's clock at its start - **midnight** - and got zero, correctly: a port that lit the night would be the
    /// wrong one. At noon the same world has lit squares, and that is the assertion. The altitude is the rule's own (`sun_altitude_degrees`), so the test says "when the sun is up"
    /// rather than "some light".
    #[test]
    fn a_noon_sun_lights_a_generated_world() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        // **Noon is found rather than assumed**: the rule's own altitude is asked at a hundred points across a day and the highest is noon, so the test does not encode a clock
        // convention it would then be testing itself against.
        // A turn is a second (`calendar.cpp`'s `TURN`), so a day is 86 400 of them and the scan walks the hours.
        let (noon, altitude) = (0..24)
            .map(|hour| f64::from(hour) * 3_600.0)
            .map(|turns| {
                (
                    turns,
                    cdda_core_types::astronomy::sun_altitude_degrees(turns),
                )
            })
            .fold(
                (0.0, f64::MIN),
                |best, next| if next.1 > best.1 { next } else { best },
            );
        assert!(
            altitude > 30.0,
            "**the day has a high sun**: {altitude} degrees"
        );
        cdda_sim::cast_sunlight_with(&mut world, noon);
        let light = cdda_sim::singletons::light(&world);
        assert!(
            light.lit_squares() > 100,
            "**the noon sun reaches the world**: {} square(s) lit",
            light.lit_squares()
        );
        let _ = at;
    }

    /// **The sun makes a generated world day, and leaves it merely dim at night**, which is the reference's three-way answer (`lit_level::LIT`, `LOW`, `DARK`) rather than two.
    ///
    /// The first versions of this test counted **squares**, and every count was the level's own size: the sun pass records every square, and it leaves `LIGHT_AMBIENT_LOW` on the ones
    /// the sky cannot reach, exactly as `build_sunlight_cache` does (`lightmap.cpp:340-341`). So the test asks for **brightness** at one square and uses the reference's own boundaries:
    /// above `LIGHT_AMBIENT_LIT` by day, between nothing and that by night.
    #[test]
    fn the_sun_makes_a_generated_world_day() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        cdda_sim::calendar::set_turn(&mut world, 12 * 3_600);
        cdda_sim::turn::run_turn(&mut world);
        // **The brightest square of the level**, not the player's: the player spawns indoors, and an indoor square is *supposed* to stay below daylight (`lightmap.cpp:340-341`).
        let brightest = |world: &bevy_ecs::prelude::World| {
            cdda_sim::singletons::light(world)
                .squares_for_the_rules()
                .into_values()
                .map(|quarters| quarters.max())
                .fold(0.0_f32, f32::max)
        };
        let noon = brightest(&world);
        let lit = cdda_core_types::light::AMBIENT_LIT;
        let low = cdda_core_types::light::AMBIENT_LOW;
        assert!(
            noon >= lit,
            "**the noon sun makes the player's square LIT**: {noon} against a floor of {lit}"
        );
        cdda_sim::calendar::set_turn(&mut world, 0);
        cdda_sim::turn::run_turn(&mut world);
        let midnight = brightest(&world);
        let _ = at;
        // **The night's ambient floor is not ported yet** (`LIGHT_AMBIENT_LOW` on every square, `lightmap.cpp:340-341`): this port's night is black, and the named gap is in
        // `docs/parity.md`. The test pins the day it does have, and that the night is not day.
        assert!(
            midnight < lit,
            "**and midnight is not day**: {midnight} against {lit}"
        );
        assert!(
            low > 0.0,
            "**the reference's floor is a number, not a mood**"
        );
    }

    /// **A scripted walk replays cell for cell**, which is the P10 gate: the same seed, the same steps and the same window must draw the same characters, with no tolerance.
    ///
    /// The baselines are committed files (`corpus/frames/<session>.txt`), recorded by `cdda-cli frames <session> --record` and compared by `cdda-cli qa`. The assertions are the two
    /// things a baseline needs to be worth having: it has **frames in it**, and replaying it produces **none of the differences** the gate reports.
    ///
    /// **One test per session**, not one test over both: generating a world is what costs the time, and a single test that walked both sessions held five of the gate's six cores idle
    /// for seven minutes while one of them worked. The assertions are the same ones, over the same committed baselines - only the scheduling changed.
    fn replay(session: crate::frames::Session) -> usize {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus/frames")
            .join(format!("{}.txt", session.name));
        let recorded = std::fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("**the baseline is missing, so the gate has nothing to compare**: {error}")
        });
        let recorded = crate::frames::frames_of(&recorded);
        assert_eq!(
            recorded.len(),
            session.turns,
            "**every turn of `{}` was recorded**",
            session.name
        );
        let differences =
            crate::frames::differences(&recorded, &crate::frames::of_session(session));
        assert!(
            differences.is_empty(),
            "**`{}` replays exactly**: {differences:#?}",
            session.name
        );
        recorded.len()
    }

    /// The eastward walk, replayed against its committed baseline.
    #[test]
    fn an_eastward_walk_replays_cell_for_cell() {
        let drawn = replay(crate::frames::SESSIONS[0]);
        assert_eq!(drawn, 4, "**four frames were drawn**");
    }

    /// The southward walk, replayed against its committed baseline.
    #[test]
    fn a_southward_walk_replays_cell_for_cell() {
        let drawn = replay(crate::frames::SESSIONS[1]);
        assert_eq!(drawn, 4, "**four frames were drawn**");
    }

    /// **Both baselines hold eight frames between them**, which is the aggregate the split tests no longer state by themselves.
    ///
    /// This reads the committed files and nothing else, so it costs milliseconds and still fails if a baseline is truncated.
    #[test]
    fn the_two_baselines_hold_eight_frames() {
        let mut total = 0;
        for session in crate::frames::SESSIONS {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../corpus/frames")
                .join(format!("{}.txt", session.name));
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("**the baseline is missing**: {error}"));
            total += crate::frames::frames_of(&text).len();
        }
        assert_eq!(total, 8, "**two sessions, four frames each**");
    }
    /// **A room is seen and dim, and the level grid is where that shows**, which is the renderer gap round 533 named: the characters for an interior square are the same at noon and at
    /// midnight, so the level grid must carry the difference - a `l` (low) or `B` (bright) somewhere in the window, and the two answers must not be all-dots.
    #[test]
    fn the_level_grid_shows_what_the_characters_hide() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        cdda_sim::calendar::set_turn(&mut world, 12 * 3_600);
        cdda_sim::cast_lights_with(&mut world);
        let rows = crate::look_levels(&mut world, at, 10);
        assert_eq!(rows.len(), 21, "**the window is the radius's own size**");
        let grid: String = rows.concat();
        let shown = grid.chars().filter(|glyph| *glyph != '.').count();
        assert!(
            shown > 5,
            "**the levels are not all dark, so the difference is visible**: {shown} of {}",
            grid.chars().count()
        );
    }

    /// **At noon some square of a generated town is in full sun**, which is the round-531 question as a test: a street square under open sky must take the sun's own light, not the level's
    /// indoor fallback.
    ///
    /// The bar is deliberately low and the measurement deliberately blunt - the **brightest** square in a 21x21 window - because the question is binary: is the whole level on the fallback
    /// (every square at `LIGHT_AMBIENT_LOW`), or does the sun reach the street? A world that answers 3.5 everywhere fails, and that is the reading the port had.
    #[test]
    fn at_noon_some_square_of_a_town_is_in_full_sun() {
        let (mut world, _at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        cdda_sim::calendar::set_turn(&mut world, 12 * 3_600);
        cdda_sim::cast_lights_with(&mut world);
        let light = cdda_sim::singletons::light(&world);
        let mut brightest: f32 = 0.0;
        for y in 845..866 {
            for x in 1155..1176 {
                brightest = brightest.max(light.max_at(x, y));
            }
        }
        assert!(
            brightest > 50.0,
            "**the sun reaches a street**: the brightest square of the window is {brightest}"
        );
    }

    /// **A world of open sky is dark at midnight and drawn at noon**, which is the window's light rule end to end: the same squares, the same terrain, and the only difference the hour.
    ///
    /// The world here has **no roofs**, which is what makes it the interesting case: the reference's whole-level shortcut answers zero at night (`lightmap.cpp:344-348`), so the window
    /// must go blank apart from the player, and at noon it must fill again. A gate that never fired would draw both windows the same.
    #[test]
    fn an_open_world_is_dark_at_midnight_and_drawn_at_noon() {
        let count = |world: &mut bevy_ecs::prelude::World| -> usize {
            crate::look(world, (6, 6), 6)
                .iter()
                .flat_map(|row| row.chars())
                .filter(|glyph| *glyph != ' ')
                .count()
        };
        let mut world = bevy_ecs::prelude::World::new();
        crate::build_world(&mut world, 12, false);
        cdda_sim::calendar::set_turn(&mut world, 0);
        cdda_sim::turn::run_turn(&mut world);
        let midnight = count(&mut world);
        cdda_sim::calendar::set_turn(&mut world, 12 * 3_600);
        cdda_sim::turn::run_turn(&mut world);
        let noon = count(&mut world);
        assert_eq!(
            midnight, 1,
            "**at midnight the window is the player alone**: {midnight}"
        );
        assert!(noon > 100, "**and at noon it is a world**: {noon}");
    }

    /// **The same seed replays to the same digest, turn for turn**, which is the M2 gate's shape: `docs/05-roadmap.md` asks for per-turn state hash equality, and equality is only worth
    /// something if the hash also *changes* as the world does.
    ///
    /// Two runs of seed 9 must agree on every turn, and the sequence must not be constant - a digest that never changed would pass the first half and prove nothing.
    #[test]
    fn the_same_seed_replays_to_the_same_digest() {
        let session = || -> Vec<u64> {
            let (mut world, at) =
                crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
            // **A world with nobody in it does not move**: the turn runs and nothing the digest covers changes. The player is what makes the sequence a sequence.
            let _ = cdda_sim::spawn_player(&mut world, at, 100, 0);
            let mut digests = vec![cdda_sim::inspect::world_digest(&world)];
            for _ in 0..3 {
                cdda_sim::turn::run_turn(&mut world);
                digests.push(cdda_sim::inspect::world_digest(&world));
            }
            digests
        };
        let first = session();
        let second = session();
        assert_eq!(first, second, "**the same seed replays identically**");
        let distinct: std::collections::BTreeSet<u64> = first.iter().copied().collect();
        assert!(
            distinct.len() > 1,
            "**and the world moves, so the digest moves**: {first:?}"
        );
    }

    /// **A field is drawn at the intensity it burns at**, which is a layer the window never showed.
    ///
    /// The test lights a fire next to the player and asks the registry for the glyph the data gives that intensity; a viewer that drew the ground under a fire, or drew every
    /// intensity the same, would not find it.
    #[test]
    fn a_field_is_drawn_at_its_intensity() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let fire = cdda_sim::field_registry::id_of(&mut world, "fd_fire").expect("the fire field");
        let glyph = cdda_sim::field_registry::glyph_of(&world, fire, 1).expect("its glyph at one");
        cdda_sim::add_field_strength(&mut world, (at.0 + 1, at.1, 0), fire, 1);
        let rows = crate::look(&mut world, at, 6);
        let shown: std::collections::BTreeSet<char> =
            rows.iter().flat_map(|row| row.chars()).collect();
        assert!(
            shown.contains(&glyph),
            "**the fire is drawn as `{glyph}`**: {shown:?}"
        );
    }

    /// **A real trap from the data can be sprung**, which is what installing the traps buys: before it, a bear trap was an id nothing could look up and every step was safe.
    ///
    /// The test puts the data's `tr_beartrap` under the player's feet and springs it, then requires the rule to have **done something**: a `false` is what a world without the trap
    /// registry answers, and a test that only checked the square had a trap on it would pass in exactly that world.
    #[test]
    fn a_trap_from_the_data_can_be_sprung() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let me = cdda_sim::spawn_player(&mut world, at, 100, 0);
        cdda_sim::square::set_trap(&mut world, (at.0, at.1, 0), "tr_beartrap");
        let sprung = cdda_sim::trap_spring::spring(&mut world, me, (at.0, at.1, 0));
        assert!(
            sprung,
            "**the bear trap springs**: a world without its traps answers false here"
        );
    }

    /// **A trap on a square is drawn and can be sprung**, which needs the traps installed before the chunk is written.
    ///
    /// The test sets a trap the data carries on the square next to the player and requires its **own glyph** in the window - the registry's `sym` (`trap.h:109`), not a character chosen
    /// here - and requires the world to have read more than a hundred traps, which is what installing them means.
    #[test]
    fn a_trap_is_drawn_and_known() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let known = cdda_sim::trap_registry::len(&world);
        assert!(
            known > 100,
            "**the data's traps are installed**: {known} of them"
        );
        let glyph =
            cdda_sim::trap_registry::symbol_of(&world, "tr_beartrap").expect("the bear trap");
        cdda_sim::square::set_trap(&mut world, (at.0 + 1, at.1, 0), "tr_beartrap");
        let rows = crate::look(&mut world, at, 6);
        let shown: std::collections::BTreeSet<char> =
            rows.iter().flat_map(|row| row.chars()).collect();
        assert!(
            shown.contains(&glyph),
            "**the bear trap is drawn as `{glyph}`**: {shown:?}"
        );
    }

    /// **A scripted walk keeps its pictures**, and the pictures differ: the player's `@` is in a different column in the first frame and the last.
    ///
    /// This is the playtest surface in its smallest form - a turn, a step, a window - and the assertion is the one that matters: **the character moved**, which a loop that banked
    /// moves and forgot to spend them, or spent them and forgot to bank, would not show.
    #[test]
    fn a_scripted_walk_keeps_its_pictures() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let me = cdda_sim::spawn_player(&mut world, at, 100, 0);
        let frames = crate::walk_with_views(&mut world, me, (1, 0), 4, 6);
        assert_eq!(frames.len(), 4, "four turns asked for, four frames drawn");
        let places: Vec<(i32, i32)> = frames.iter().map(|(where_, _)| *where_).collect();
        assert_ne!(
            places.first(),
            places.last(),
            "**the player is somewhere else by the last frame**: {places:?}"
        );
        // **And the window scrolls with them**: every frame has the player in the middle, so a picture that changed is a world that changed under the player.
        assert_ne!(
            frames.first().map(|(_, rows)| rows),
            frames.last().map(|(_, rows)| rows),
            "the world under the player differs four steps on"
        );
    }

    /// **The window shows what the viewer can see**, which is the reference's rule and the difference between a map and a view.
    ///
    /// The test counts the squares in the window that **have terrain** against the ones the window draws: a house with walls has squares behind them, so **some squares that exist are
    /// hidden**. A view that drew everything would show every one, and a view that drew nothing would show none.
    #[test]
    fn the_window_shows_what_the_viewer_can_see() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let radius = 10;
        let mut existing = 0;
        let mut hidden = 0;
        let rows = crate::look(&mut world, at, radius);
        for (row, dy) in rows.iter().zip(-radius..=radius) {
            for (drawn, dx) in row.chars().zip(-radius..=radius) {
                let square = (at.0 + dx, at.1 + dy, 0);
                if cdda_sim::square::terrain_at(&world, square).is_some() {
                    existing += 1;
                    if drawn == ' ' {
                        hidden += 1;
                    }
                }
            }
        }
        assert!(
            existing > 200,
            "**there is a world in the window**: {existing} square(s) with terrain"
        );
        assert!(
            hidden > 20,
            "**and walls hide some of it**: {hidden} of {existing} square(s) are behind something"
        );
    }

    /// **What lies on the ground is drawn too**, by the glyph of what it holds: the house's television is a `;` on the window, where before it was invisible.
    ///
    /// The test asks the registry for the television's own glyph and then looks for it, so it pins the **link** between the item on the square and the character drawn for it rather
    /// than a character somebody typed here.
    #[test]
    fn what_lies_on_the_ground_is_drawn() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let television =
            cdda_sim::item_registry::id_of(&mut world, "television").expect("the television");
        let glyph = cdda_sim::item_registry::glyph_of(&world, television).expect("its glyph");
        let rows = crate::look(&mut world, at, 12);
        let shown: std::collections::BTreeSet<char> =
            rows.iter().flat_map(|row| row.chars()).collect();
        assert!(
            shown.contains(&glyph),
            "**the television is drawn as `{glyph}`**: {shown:?}"
        );
    }

    /// **A creature is drawn by its own glyph**, which is what separates a rat from a hulk on a screen.
    ///
    /// Reference: `mtype::sym` (`mtype.h`) - every monster kind carries the character it is drawn with. The test puts a zombie a few squares from the player and looks for its
    /// `Z`: a viewer that drew every creature the same would show something, just not this.
    #[test]
    fn a_creature_is_drawn_by_its_glyph() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let kinds = &[cdda_sim::monster_registry::MonsterKind {
            id: "mon_zombie",
            hp: 80,
        }];
        cdda_sim::monster_registry::set_monster_types(&mut world, kinds);
        cdda_sim::monster_registry::set_monster_glyphs(&mut world, &[("mon_zombie", 'Z')]);
        let kind = cdda_sim::monster_registry::id_of(&mut world, "mon_zombie").expect("the zombie");
        let mut spawn = world.spawn(cdda_sim::Position {
            x: at.0 + 2,
            y: at.1,
            z: 0,
        });
        spawn.insert(cdda_sim::creature::CreatureKind(kind));
        let rows = crate::look(&mut world, at, 8);
        let shown: std::collections::BTreeSet<char> =
            rows.iter().flat_map(|row| row.chars()).collect();
        assert!(
            shown.contains(&'Z'),
            "**the zombie is drawn as a Z**: {shown:?}"
        );
    }

    /// **A house holds the thing its mapgen names**, which is what the last four rounds' four gaps were hiding.
    ///
    /// `2storyModern02_1`'s `place_loot` is **one entry**: a television at `(15, 2)` (`data/json/mapgen/house/2storyModern02.json`). So the house having one item was never a bug - it
    /// was the data - and the test says so exactly: exactly one stack, and its kind's name is `television`. A test that asked for a "stocked" house would have been asking the data for
    /// something it never wrote.
    #[test]
    fn a_house_holds_the_television_its_mapgen_names() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let side = cdda_sim::mapgen_chunks::CHUNK_SIDE;
        let tile = cdda_sim::mapgen_chunks::tile_of(at);
        let mut found: Vec<String> = Vec::new();
        for x in 0..side {
            for y in 0..side {
                for entity in cdda_sim::items_at(&mut world, (tile.0 * side + x, tile.1 * side + y))
                {
                    let kind = world
                        .get::<cdda_sim::GroundItem>(entity)
                        .map(|item| item.kind);
                    if let Some(name) =
                        kind.and_then(|kind| cdda_sim::item_registry::name_of(&mut world, kind))
                    {
                        found.push(name);
                    }
                }
            }
        }
        assert_eq!(
            found.len(),
            1,
            "**the house's mapgen places one thing**: {found:?}"
        );
        assert_eq!(
            found.first().map(String::as_str),
            Some("television"),
            "**and that thing is the television the data names**"
        );
    }

    /// **A house is furnished**, and the furniture is what the window draws over the floor.
    ///
    /// The mapgen names furniture by symbol; the world has to know what number each name is before any of it lands in a square, and the window has to look for it before any of it
    /// is drawn. The test counts both ends: squares with furniture in the house's chunk, and a symbol in the window that is not terrain.
    #[test]
    fn a_house_is_furnished() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let side = cdda_sim::mapgen_chunks::CHUNK_SIDE;
        let tile = cdda_sim::mapgen_chunks::tile_of(at);
        let mut furnished = 0;
        for x in 0..side {
            for y in 0..side {
                if cdda_sim::square::furniture_at(&world, (tile.0 * side + x, tile.1 * side + y, 0))
                    .is_some()
                {
                    furnished += 1;
                }
            }
        }
        assert!(
            furnished > 10,
            "**the house is furnished**: {furnished} square(s) of furniture"
        );
        // The symbols the window shows, against the terrain-only symbols: a house with furniture shows something the terrain table does not have.
        let rows = crate::look(&mut world, at, 10);
        let shown: std::collections::BTreeSet<char> =
            rows.iter().flat_map(|row| row.chars()).collect();
        let terrain: std::collections::BTreeSet<char> = cdda_sim::singletons::prototypes(&world)
            .map(|prototypes| {
                (0..u32::try_from(furnished + 200).unwrap_or(0))
                    .map(|code| prototypes.terrain.symbol(code))
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            shown.difference(&terrain).count() > 0,
            "**and the window shows it**: {shown:?}"
        );
    }

    /// **The player can see the world**, which is the first thing a human can read to tell whether it is right.
    ///
    /// The window is drawn from the store: each square's terrain code becomes its own symbol, and the player is `@` in the middle. The assertions are what a **room** has and a
    /// blank window does not: a centre, walls, a floor, and more than one kind of thing to look at.
    #[test]
    fn the_player_can_see_the_world() {
        let (mut world, at) =
            crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let rows = crate::look(&mut world, at, 8);
        assert_eq!(
            rows.len(),
            17,
            "seventeen rows: eight either side of the player"
        );
        assert!(
            rows.iter().all(|row| row.chars().count() == 17),
            "and seventeen squares in every row"
        );
        assert_eq!(
            rows.get(8).and_then(|row| row.chars().nth(8)),
            Some('@'),
            "**the player is in the middle**"
        );
        let mut kinds: std::collections::BTreeSet<char> = std::collections::BTreeSet::new();
        for row in &rows {
            kinds.extend(row.chars());
        }
        assert!(
            kinds.len() >= 3,
            "**a room is more than one symbol**: {kinds:?}"
        );
        assert!(kinds.contains(&'#'), "and it has walls: {kinds:?}");
    }

    /// **A drawn square has a price to walk on**, which is what the walk rule charges and what the world was missing.
    ///
    /// The mapgen writes terrain **codes**; the walk rule reads each code's `move_cost` from the world's prototype table. A world with codes and no prototypes answers `None` for
    /// every square, so nothing can be crossed - the diagnostic that found this printed `cost None price 100`. The count here is what proves the table is installed: a house has
    /// floor, and a floor is a hundred.
    #[test]
    fn a_drawn_square_has_a_price() {
        let (world, at) = crate::a_generated_world_to_play_in(9).expect("**a world to play in**");
        let side = cdda_sim::mapgen_chunks::CHUNK_SIDE;
        let tile = cdda_sim::mapgen_chunks::tile_of(at);
        let mut prices: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
        for x in 0..side {
            for y in 0..side {
                let square = (tile.0 * side + x, tile.1 * side + y, 0);
                if let Some(cost) = cdda_sim::routing::square_cost(&world, square) {
                    *prices.entry(cost).or_default() += 1;
                }
            }
        }
        let walkable: usize = prices.values().sum();
        assert!(
            walkable > 100,
            "**most of a house is walkable**: {walkable} of 576 squares have a price"
        );
        let (commonest, count) = prices
            .iter()
            .max_by_key(|(_, count)| **count)
            .map_or((0, 0), |(cost, count)| (*cost, *count));
        assert!(
            (1..=200).contains(&commonest) && count > 100,
            "**and a floor has a price**: {count} square(s) at {commonest}, of {walkable}; the prices are {prices:?}"
        );
    }

    /// **A generated building draws as a building**, which is the picture the last four rounds were about.
    ///
    /// The test does not compare against a picture - it asserts the properties a building has and a blank lot does not: **at least four kinds of square**, **no single kind covering
    /// most of the chunk**, and **more than a hundred squares of the commonest interior**. A chunk drawn from unresolved symbols fails all three, which is exactly what it looked
    /// like before the palettes and their parameters were read.
    #[test]
    fn a_generated_building_draws_as_a_building() {
        let mut made = crate::generate_world(9);
        let (terrain, rows) = crate::chunk_picture(&mut made).expect("**a building to draw**");
        assert!(terrain.contains("2storyModern"), "a house: {terrain}");
        assert_eq!(rows.len(), 24, "24 rows");
        assert!(
            rows.iter().all(|row| row.len() == 24),
            "and 24 squares in every row"
        );
        let mut kinds: std::collections::BTreeMap<char, usize> = std::collections::BTreeMap::new();
        for row in &rows {
            for square in row.chars() {
                *kinds.entry(square).or_default() += 1;
            }
        }
        assert!(
            kinds.len() >= 4,
            "**a building is not one colour**: {} kind(s), {kinds:?}",
            kinds.len()
        );
        let commonest = kinds.values().copied().max().unwrap_or(0);
        assert!(
            commonest < 24 * 24 * 2 / 3,
            "**and no kind owns the chunk**: the commonest covers {commonest} of 576 squares"
        );
    }

    /// **A generated world's towns have houses in them**, and the house is one the region's own bin names.
    ///
    /// This is the test last round said should come first: the bins name `city_building` ids, the loader read only `overmap_special`, and every town was streets with nothing beside
    /// them. The assertion names the **bin's own first house** rather than "some building", so a world that grew a shop by accident cannot pass it.
    #[test]
    fn a_generated_worlds_towns_have_houses_in_them() {
        let region = region_data().expect("the data tree, which the gate machine has");
        let house = region
            .city
            .houses
            .first()
            .map(|(id, _)| id.clone())
            .expect("the region names houses");
        let made = crate::generate_world(9);
        let found = made
            .tiles()
            .iter()
            .filter(|((_, _), terrain)| terrain.starts_with(&house))
            .count();
        assert!(
            found > 0,
            "**the town holds the bin's own house `{house}`**: {found} square(s) of it"
        );
        // The buildings are not the whole map either: a pass that wrote `house_` everywhere would satisfy the count above and be wrong.
        let total = made.tiles().len();
        assert!(
            found < total / 4,
            "and they are buildings, not the world: {found} of {total}"
        );
    }

    /// **The overmap is drawn at one pixel a tile, in more than one colour, and the same world draws the same picture.**
    ///
    /// A picture that is one flat colour is a picture of nothing, and every such picture is equal to every other - the same trap the demo world's glyph table had. The test counts
    /// distinct colours and requires forests, roads and town ground to all be present, which is the three things the generator is supposed to make.
    #[test]
    fn the_overmap_is_drawn_in_its_kinds() {
        let made = crate::generate_world(9);
        let image = crate::overmap_image(&made);
        let side = u32::try_from(cdda_sim::city_placement::OVERMAP_SIDE).expect("a positive side");
        assert_eq!(image.width, side, "**one pixel per overmap tile**");
        assert_eq!(image.height, side);
        let mut colours = std::collections::BTreeSet::new();
        for pixel in image.rgba.as_chunks::<4>().0 {
            colours.insert(*pixel);
        }
        assert!(
            colours.len() >= 3,
            "**the world has more than one kind of ground**: {} colour(s)",
            colours.len()
        );
        // The same world draws the same picture, byte for byte: a picture that changed between runs would diff against itself.
        let again = crate::overmap_image(&crate::generate_world(9));
        assert_eq!(image.png(), again.png(), "the same seed draws the same map");
    }

    /// **The same seed generates the same world through the library**, and a world has forests and its specials placed.
    ///
    /// This is the wiring test `worldgen` never had: the pass-by-pass tests live in `cdda_sim`, and nothing checked that **this** driver reaches them, in one order, from one seed.
    /// It is also why the driver moved into the library - a `fn` in `main.rs` cannot be called by a test at all.
    #[test]
    fn the_same_seed_generates_the_same_world() {
        let first = crate::generate_world(9);
        let second = crate::generate_world(9);
        assert!(!first.tiles().is_empty(), "**the world has terrain**");
        assert_eq!(
            first.digest(),
            second.digest(),
            "the same seed generates the same world"
        );
        assert_eq!(
            first.tiles().len(),
            second.tiles().len(),
            "and the same number of squares"
        );
        assert!(
            first.forests() > 0,
            "**the forest pass ran**: {} forest squares",
            first.forests()
        );
        let other = crate::generate_world(10);
        assert!(
            first.digest() != other.digest(),
            "a different seed generates a different world"
        );
    }

    /// **The digest is stable and it separates worlds.**
    ///
    /// The command prints this number and a script compares it, so it has to be the same on every run and every platform - and it has to change when the world does. The two
    /// negative cases matter as much as the positive: a digest that ignored the terrain, or the coordinates, would call two different worlds the same.
    #[test]
    fn the_world_digest_is_stable_and_separates_worlds() {
        let one = vec![((0, 0), "field".to_owned()), ((1, 0), "road_ew".to_owned())];
        let same = one.clone();
        let other_terrain = vec![((0, 0), "field".to_owned()), ((1, 0), "road_ns".to_owned())];
        let other_place = vec![((0, 0), "field".to_owned()), ((2, 0), "road_ew".to_owned())];
        assert_eq!(
            super::digest_of(&one),
            super::digest_of(&same),
            "**the same world digests the same**"
        );
        assert_ne!(
            super::digest_of(&one),
            super::digest_of(&other_terrain),
            "terrain is part of it"
        );
        assert_ne!(
            super::digest_of(&one),
            super::digest_of(&other_place),
            "and so is where the square is"
        );
        assert_eq!(
            super::digest_of(&[]),
            0xcbf2_9ce4_8422_2325,
            "an empty world is the bare hash"
        );
    }

    /// **A turn nobody watches pays no fingerprint.** The fingerprint describes every component of every thing, and doing it twice per turn was the largest single cost in
    /// the playtest gate - so the walk happens only for a scenario that reads `expect changed`.
    #[test]
    fn an_unwatched_turn_does_not_fingerprint_the_world() {
        let mut world = World::new();
        let start = cdda_sim::inspect::fingerprint_count();
        take_turn(&mut world, false);
        assert_eq!(
            cdda_sim::inspect::fingerprint_count(),
            start,
            "**an unwatched turn walks the world zero times**"
        );

        take_turn(&mut world, true);
        assert_eq!(
            cdda_sim::inspect::fingerprint_count(),
            start + 2,
            "**a watched turn walks it before and after, and no more**"
        );
    }

    /// **The monster dump is parsed once per process.** The turn loop asks for the monster types every turn - a corpse may get up - and parsing the dump per turn
    /// cost 160 ms against the 90 us a turn's stages take.
    #[test]
    fn the_monster_dump_is_parsed_once_per_process() {
        let first = monster_types()
            .expect("the dump is where the corpus keeps it")
            .len();
        assert!(
            first > 100,
            "the dump holds more than a hundred types: {first}"
        );
        let after_first = monster_parse_count();

        let again = monster_types().expect("and the second ask answers").len();
        assert_eq!(again, first, "**the same dump, the same types**");
        assert_eq!(
            monster_parse_count(),
            after_first,
            "**the second ask parsed nothing**"
        );
    }

    /// **The item tree is deserialized once for the whole process**, not once per scenario.
    ///
    /// Every scenario that names `items` installs the game's data, and the data cannot change within a run - the reference loads it once at startup. Before the
    /// cache, nineteen scenarios paid nineteen times: the playtest gate cost 1,070 s and this one step was almost all of it.
    #[test]
    fn installing_the_item_data_twice_deserializes_it_once() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut first = World::new();
        let kinds = install_item_data(&mut first)
            .expect("the game's data is where the scenario expects it");
        assert!(
            kinds > 1_000,
            "the item tree has more than a thousand kinds: {kinds}"
        );
        let after_first = cdda_content::items::load_count();

        let mut second = World::new();
        let again = install_item_data(&mut second).expect("and it installs into a fresh world too");
        assert_eq!(again, kinds, "**the same table, the same kinds**");
        assert_eq!(
            cdda_content::items::load_count(),
            after_first,
            "**the second install did not read the tree again**"
        );
    }

    /// **A cast the caster cannot pay for does not happen, and says what it costs.**
    ///
    /// Reference: `Character::cast_spell` refuses with "You don't have enough %s to cast the spell." before an activity is started
    /// (`handle_action.cpp:1928-1931`), and only then does `spell::consume_spell_cost` take the price (`magic.cpp:1889-1912`). The QA verb is
    /// where this is visible: `crates/sim` has the rule, and the headless game has to ask it.
    #[test]
    fn a_cast_without_the_energy_is_refused_and_the_energy_is_spent_when_it_happens() {
        use cdda_sim::creature::Mana;
        let mut world = World::new();
        let avatar = cdda_sim::spawn_player(&mut world, (6, 6), 80, 0);
        // **The spell names the monsters it may affect** (`overcharge_yrax`: `mon_yrax_delta`, `mon_yrax_quadraphract`), and round 1475 made that rule decide, so the body it is
        // aimed at is one of them rather than whatever the world happened to hold.
        cdda_sim::monster_registry::set_monster_types(
            &mut world,
            &[cdda_sim::monster_registry::MonsterKind {
                id: "mon_yrax_delta",
                hp: 30,
            }],
        );
        let named = cdda_sim::monster_registry::id_of(&mut world, "mon_yrax_delta")
            .expect("just registered");
        let zombie = cdda_sim::spawn_monster(&mut world, (7, 6), named, 30);
        let torso = cdda_sim::hit_location::BodyPart {
            id: "torso".to_owned(),
            name: "torso".to_owned(),
            hit_size: 36.0,
            hit_difficulty: 1.0,
            upper: false,
            lower: false,
            ..Default::default()
        };
        world
            .entity_mut(zombie)
            .insert(cdda_sim::creature::Body { parts: vec![torso] });
        cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(1));
        // `overcharge_yrax` is a hundred mana and an attack, so a pool of ninety-nine is one short.
        world.entity_mut(avatar).insert(Mana { cur: 99, max: 200 });
        let refused =
            cast_at_nearest(&mut world, avatar, "overcharge_yrax", 0).expect("the spell exists");
        assert!(
            refused.contains("99") && refused.contains("100"),
            "**the refusal names the price and what the caster had**: {refused}"
        );
        assert_eq!(
            world.get::<Mana>(avatar).map(|mana| mana.cur),
            Some(99),
            "and a cast that did not happen spends nothing"
        );
        world.entity_mut(avatar).insert(Mana { cur: 100, max: 200 });
        let cast =
            cast_at_nearest(&mut world, avatar, "overcharge_yrax", 0).expect("the spell exists");
        assert!(cast.contains("hits the torso"), "the cast lands: {cast}");
        assert_eq!(
            world.get::<Mana>(avatar).map(|mana| mana.cur),
            Some(0),
            "**and exactly its price comes off the pool**"
        );
    }

    /// A burst step fires several shots, and each one costs moves and is aimed worse than the one before.
    ///
    /// Reference: `ranged.cpp:1130-1240`. The gate plays the step through the scenario machinery rather than calling the sim directly, because the claim is about **the step**: a burst is a
    /// line in a scenario, it spends the survivor's moves shot by shot, and its report lists what each shot did.
    #[test]
    fn a_burst_step_fires_every_shot_and_charges_for_each() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let outcome = run(
            "world 12 bare\nsurvivor 0 0\nitems\nmonsters\ndata\nseed 31\nmonster mon_zombie 6 0\nwield ruger_mini\nburst ruger_mini at 6 0 3 3\n",
        )
        .expect("the scenario parses and runs");
        assert!(
            outcome.failures.is_empty(),
            "the scenario's own claims held: {:?}",
            outcome.failures
        );
        let fired: Vec<&String> = outcome
            .lines
            .iter()
            .filter(|line| line.starts_with("burst:"))
            .collect();
        assert_eq!(fired.len(), 1, "one burst report: {fired:?}");
        assert!(
            fired
                .first()
                .is_some_and(|line| line.contains("fired 3 of 3")),
            "and it fired three: {fired:?}"
        );
        let shots: Vec<&String> = outcome
            .lines
            .iter()
            .filter(|line| line.trim_start().starts_with("shot:"))
            .collect();
        assert_eq!(shots.len(), 3, "with three shot lines under it: {shots:?}");
        // The dispersion climbs with the recoil, so the misses are not all the same number.
        let misses: Vec<f64> = shots
            .iter()
            .filter_map(|line| {
                line.split("missed by ")
                    .nth(1)
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|text| text.parse().ok())
            })
            .collect();
        assert_eq!(misses.len(), 3, "three parsed misses: {misses:?}");
        // **The `seed` line is what puts dice in the world**: without it `take_rolls` answers `None` and every roll is zero, so three shots would report the same 0.000 miss. The
        // first version of this gate did exactly that and the identical misses were the evidence.
        assert!(
            misses.iter().any(|missed| *missed > 0.0),
            "the seed line put dice in the world: {misses:?}"
        );
        assert!(
            misses
                .windows(2)
                .any(|pair| matches!(pair, [a, b] if (a - b).abs() > f64::EPSILON)),
            "and the shots are not identical: {misses:?}"
        );
    }

    /// A gun that names an ammunition type which is not a round id still finds its round.
    ///
    /// The two namespaces are the reference's own (`gun_type::ammo` against `islot_ammo::type`), and the `shoot` step assumed they agreed until a shotgun was tried: a pipe shotgun's `ammo`
    /// is `"shot"`, and the rounds are `shot_bird` and `shot_00`. **This is the gate for the second lookup**, and it is a differential: `223` resolves by id, `shot` by type.
    #[test]
    fn a_gun_that_names_an_ammunition_type_finds_a_round_of_that_type() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let read = |name: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../corpus/{name}"));
            let bytes = std::fs::read(path).expect("the corpus file exists");
            cdda_json::parse(&bytes).expect("valid JSON")
        };
        let rounds =
            cdda_content::ammo::load_dump(&read("items/ammo.json")).expect("the ammo loads");
        let guns = cdda_content::guns::load_dump(&read("items/guns.json")).expect("the guns load");

        let gun = |id: &str| {
            guns.iter()
                .find(|gun| gun.id == id)
                .expect("the gun is in the dump")
                .clone()
        };
        let by_id = gun("ruger_mini").ammo;
        assert_eq!(
            by_id, "223",
            "a rifle names a type that is also a round's id"
        );
        assert!(
            rounds.iter().any(|round| round.id == by_id),
            "so the id lookup finds it"
        );

        let by_type = gun("pipe_shotgun").ammo;
        assert_eq!(
            by_type, "shot",
            "and a shotgun names a type that is no round's id"
        );
        assert!(
            !rounds.iter().any(|round| round.id == by_type),
            "which is what makes the second lookup necessary rather than decorative"
        );
        let found: Vec<&str> = rounds
            .iter()
            .filter(|round| round.ammo_type == by_type)
            .map(|round| round.id.as_str())
            .collect();
        assert!(
            found.len() > 1,
            "and there are several rounds of it: {found:?}"
        );
        assert!(
            found.contains(&"shot_bird"),
            "birdshot among them: {found:?}"
        );
        assert!(
            round_of_type(&rounds, &by_type).is_some_and(|round| round.ammo_type == by_type),
            "and the resolver the step uses finds one"
        );
    }

    /// Every table the scenarios install is **non-empty**, which is the one check that catches a loader fed the wrong shape.
    ///
    /// Round 1100's defect was a file name: the monster loader was handed the game's own JSON, which names dice faces `melee_dice_sides`, so every monster it loaded had **zero
    /// sides** and the world looked populated. A count of kinds says nothing about that; what says something is asking each installed table for a **specific field** the wrong shape
    /// would leave empty. Three fields, one per loader, chosen because each is the field the wrong shape loses.
    #[test]
    fn every_table_a_scenario_installs_is_filled_from_the_source_its_loader_speaks() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let items = install_item_data(&mut world).expect("the item data is in the repository");
        assert!(items > 9_000, "every item type: {items}");

        let monsters =
            install_monster_data(&mut world).expect("the monster data is in the repository");
        assert!(monsters > 1_000, "every monster prototype: {monsters}");

        let Some(types) = monster_types() else {
            panic!("the monster data is in the repository")
        };
        let zombie = types
            .iter()
            .find(|monster| monster.id == "mon_zombie")
            .expect("the data has a zombie");
        // The three fields the wrong shape loses: dice faces, stab armour and the bashing armour that lives in a nested object in the game's JSON.
        assert_eq!(zombie.melee_sides, 3, "a zombie's dice have faces");
        assert!(zombie.melee_dice > 0, "and there is more than none of them");
        assert!(
            types.iter().any(|monster| monster.armor_stab > 0),
            "and some monster resists stabbing at all"
        );
        assert!(
            types.iter().any(|monster| monster.armor_bash > 0),
            "and some monster resists bashing, which the game's JSON nests in an object"
        );
    }

    #[test]
    fn the_avatar_can_be_dressed_from_the_game_s_data() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let avatar = cdda_sim::spawn_player(&mut world, (0, 0), 80, 0);
        let worn =
            dress_the_avatar(&mut world, avatar).expect("the game data is in the repository");
        assert!(
            worn.contains("point"),
            "the line says what it is worth: {worn}"
        );
        let torso = cdda_sim::creature::armour_on(&world, avatar, "torso", None);
        assert!(
            torso >= 1,
            "a garment that protects nothing is not a garment: {worn}"
        );
        assert_eq!(
            cdda_sim::creature::armour_on(&world, avatar, "foot_l", None),
            0,
            "and it says nothing about a part it does not cover"
        );
        // **The flags the garment's type states travel with it**, which is what lets a rule ask what a real survivor is wearing. The dresser picks the shirt by weight, so the test asks the
        // store rather than naming a flag the data might stop carrying.
        let worn_any_flag = {
            let mut flags = world.get::<cdda_sim::creature::WornFlags>(avatar);
            let _ = &mut flags;
            let mut query =
                world.query::<(&cdda_sim::creature::WornBy, &cdda_sim::creature::WornFlags)>();
            let mut carried = 0;
            for (worn_by, flags) in query.iter(&world) {
                if worn_by.0 == avatar {
                    carried += flags.0.len();
                }
            }
            carried
        };
        assert!(
            worn_any_flag > 0,
            "**the worn garment carries its type's flags**, or no rule can ask what the survivor has on"
        );
    }

    #[test]
    fn the_avatar_can_cast_the_taser_from_the_game_s_data_at_what_is_next_to_it() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let avatar = cdda_sim::spawn_player(&mut world, (0, 0), 80, 0);
        // The taser is a bionic spell and costs five kilojoules, so the caster has to have the power: what fills a character's
        // stored power is not ported, and this test states it the way the QA world does.
        world
            .entity_mut(avatar)
            .insert(cdda_sim::creature::BionicPower { joules: 200_000 });
        // A cast draws where it lands from the store's generator, so a world without one cannot cast - which is the
        // rule, not an accident: a cast that invented its own randomness could not be replayed.
        cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(3));
        let torso = cdda_sim::hit_location::BodyPart {
            id: "torso".to_owned(),
            name: "torso".to_owned(),
            hit_size: 36.0,
            hit_difficulty: 1.0,
            upper: false,
            lower: false,
            ..Default::default()
        };
        let zombie = cdda_sim::spawn_monster(&mut world, (1, 0), cdda_sim::MonsterKindId(0), 30);
        world
            .entity_mut(zombie)
            .insert(cdda_sim::creature::Body { parts: vec![torso] });

        let said = cast_at_nearest(&mut world, avatar, "bio_taser_spell", 0)
            .expect("the dump has the taser and the zombie is next to the avatar");

        assert!(
            said.contains("torso"),
            "the line names where it landed: {said}"
        );
        assert_eq!(
            cdda_sim::creature::health_of(&world, zombie),
            Some(15),
            "fifteen off thirty, because the zombie brought no armour"
        );
    }

    #[test]
    fn a_scenario_that_says_what_it_means_runs_and_passes() {
        let outcome = run("world 12 flammable\n\
             seed 7\n\
             fire 6 6 2 500\n\
             turn 3\n\
             expect changed 1\n\
             expect fire 6 6\n")
        .expect("the scenario parses");

        assert!(
            outcome.passed(),
            "the assertions held: {:?}",
            outcome.failures
        );
        assert!(
            outcome
                .lines
                .iter()
                .any(|line| line.contains("1 square(s) changed")),
            "the run reports what happened: {:?}",
            outcome.lines
        );
    }

    #[test]
    fn an_assertion_that_does_not_hold_is_named() {
        let outcome = run("world 12 bare\nfire 6 6 2 500\nturn 1\nexpect no fire 6 6\n")
            .expect("the scenario parses");

        assert!(!outcome.passed(), "the fire is still there after one turn");
        assert_eq!(
            outcome.failures,
            vec!["expected no fire at (6, 6)".to_string()],
            "and the failure says which assertion failed"
        );
    }

    #[test]
    fn every_scenario_in_the_repository_passes() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        // The directory is the gate: a scenario committed here is one that runs, so a behaviour change
        // that breaks a playtest shows up as a failing test and not as a file nobody executed.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
        let mut ran = 0;
        let mut failures = Vec::new();
        let entries = std::fs::read_dir(&dir).expect("the scenarios directory");
        for entry in entries {
            let entry = entry.expect("a directory entry");
            let path = entry.path();
            if path.extension().and_then(|kind| kind.to_str()) != Some("txt") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a scenario");
            match run(&text) {
                Ok(outcome) if outcome.passed() => ran += 1,
                Ok(outcome) => failures.push(format!("{}: {:?}", path.display(), outcome.failures)),
                Err(error) => failures.push(format!("{}: {error}", path.display())),
            }
        }
        assert!(
            ran >= 2,
            "the gate ran {ran} scenario(s), which is not enough to say anything"
        );
        assert!(
            failures.is_empty(),
            "scenarios failed:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn a_line_nobody_understands_stops_the_run() {
        let error = parse("world 12 flammable\ndance\n").expect_err("dance is not a step");

        assert!(
            error.contains("line 2") && error.contains("dance"),
            "the error names the line and the word: {error}"
        );
    }
}

#[cfg(test)]
mod item_data_tests {
    #![allow(clippy::panic, clippy::expect_used)]
    use bevy_ecs::prelude::*;

    /// **A playtest world knows what its books teach**, because a reading condition asks whether a reader can still learn from one.
    ///
    /// Reference: `islot_book` (`src/itype.h:569-620`), read by the port's item loader; this is the join into the store, and the check on the data's own count keeps the join from passing
    /// by installing nothing.
    #[test]
    fn the_binary_s_world_knows_what_its_books_teach() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let books = super::item_types()
            .expect("the game data is in the repository")
            .iter()
            .filter(|kind| kind.book.is_some())
            .count();
        assert!(books > 50, "the data has {books} books, which is too few");
        let mut world = World::new();
        super::install_item_data(&mut world).expect("the game data is in the repository");
        // **A known manual**: it teaches dodging, and the data says how far.
        let dodge = cdda_sim::item_registry::id_of(&mut world, "manual_dodge").expect("the manual");
        let book = cdda_sim::item_registry::book_of(&world, dodge).expect("it is a book");
        assert_eq!(book.skill, "dodge", "it teaches dodging");
        assert!(book.level > 0, "and takes a reader to a level: {book:?}");
        // **And a rock is not a book.**
        let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
        assert!(
            cdda_sim::item_registry::book_of(&world, rock).is_none(),
            "a rock is not a book"
        );
    }

    /// **A playtest world knows the data's constructions**, because a blueprint zone names one by id.
    ///
    /// Reference: `construction::load` (`construction.cpp:2180-2260`) and its finalisation; the port's loader is replayed against the reference's own kit answers in `build_check`, so
    /// this test is the join: the table reaches the store, the terrains become codes, and the needs become items.
    #[test]
    fn the_binary_s_world_knows_the_constructions() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        super::install_item_data(&mut world).expect("the game data is in the repository");
        let beaded = cdda_sim::constructions::id_of(&world, "constr_beaded_door")
            .expect("the data has a beaded door");
        let building = cdda_sim::constructions::of(&world, beaded).expect("its record");
        assert_eq!(building.time, 360_000, "an hour of work");
        assert_eq!(
            building.required_skills,
            vec![("fabrication".to_owned(), 1)],
            "a fabricator's work"
        );
        // **The terrains came through as the data names them**, the ground it wants and the tile it leaves.
        assert_eq!(
            building.pre_terrain,
            vec!["t_door_frame".to_owned()],
            "it wants a frame"
        );
        assert!(building.post_terrain.is_some(), "and leaves a door behind");
        // **And the requirements came with it**: beads, sticks and string.
        assert!(
            !building.components.is_empty(),
            "a beaded door is made of something"
        );
    }

    /// **A playtest world knows which things are seeds**, because a ripe plant is harvested by finding one on the square.
    ///
    /// Reference: `item::is_seed()` (`item.cpp`) is the type's seed slot, which the factory creates for the `SEED` subtype (`item_factory.cpp:2914`). The check on the data's own
    /// count is here so the join cannot pass by installing nothing.
    #[test]
    fn the_binary_s_world_knows_which_things_are_seeds() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let seeds = super::item_types()
            .expect("the game data is in the repository")
            .iter()
            .filter(|kind| kind.is_seed())
            .count();
        assert!(
            seeds > 100,
            "the data marks {seeds} seeds, which is too few"
        );
        let mut world = World::new();
        super::install_item_data(&mut world).expect("the game data is in the repository");
        let wheat =
            cdda_sim::item_registry::id_of(&mut world, "seed_wheat").expect("the data has wheat");
        assert!(
            cdda_sim::item_registry::is_seed(&world, wheat),
            "a wheat seed is a seed"
        );
        // **And what ground each wants**: wheat takes any plantable soil, a cattail wants shallow water. The default is the reference's own `TFLAG_PLANTABLE`
        // (`itype.h:1204`), and the cattail's `"SHALLOW_WATER"` is the data's (`data/json/items/comestibles/seed.json:383`).
        assert_eq!(
            cdda_sim::item_registry::seed_terrain_flag(&world, wheat).as_deref(),
            Some("PLANTABLE"),
            "wheat is planted in soil"
        );
        let cattail = cdda_sim::item_registry::id_of(&mut world, "seed_cattail")
            .expect("the data has cattail seeds");
        assert_eq!(
            cdda_sim::item_registry::seed_terrain_flag(&world, cattail).as_deref(),
            Some("SHALLOW_WATER"),
            "cattails are planted in shallow water"
        );
        let plank = cdda_sim::item_registry::id_of(&mut world, "2x4").expect("the data has planks");
        assert!(
            !cdda_sim::item_registry::is_seed(&world, plank),
            "a two by four is not"
        );
    }

    /// **A playtest world knows what comes apart, and what taking it apart needs.**
    ///
    /// Reference: the dictionary `recipe_dictionary::finalize` builds (`recipe_dictionary.cpp:715-770`) and `item::is_disassemblable` asks (`item.cpp:10519-10522`). Without this join
    /// the disassembly gate answers nothing in every scenario, which reads as "nothing to do here" rather than as a missing loader.
    #[test]
    fn the_binary_s_world_knows_what_comes_apart() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        super::install_item_data(&mut world).expect("the game data is in the repository");
        // A pair of socks comes apart in ten minutes, yielding thread, and wants `CUT_FINE` at level one - all four from the data's own uncraft object.
        let socks =
            cdda_sim::item_registry::id_of(&mut world, "socks_ankle").expect("the data has a sock");
        let entry =
            cdda_sim::item_registry::uncraft_of(&world, socks).expect("a sock can be taken apart");
        assert_eq!(entry.time, 60_000, "ten minutes is sixty thousand moves");
        assert_eq!(
            entry.qualities,
            vec![cdda_sim::item_registry::Alternatives(vec![(
                "CUT_FINE".to_owned(),
                1,
                1
            )])],
            "and it wants a fine cut"
        );
        // **A reversible recipe is in the dictionary too**, which is the rule the data does not state: `boots` are made by a reversible recipe and the craft's own
        // state is copied in, with the disassembly time the `reversible` object gives.
        let boots =
            cdda_sim::item_registry::id_of(&mut world, "boots").expect("the data has boots");
        let boots_entry = cdda_sim::item_registry::uncraft_of(&world, boots)
            .expect("boots come apart because their recipe is reversible");
        assert_eq!(
            boots_entry.time, 18_000,
            "three minutes, not the craft's ten hours"
        );
        // And something nobody takes apart answers nothing.
        let water = cdda_sim::item_registry::id_of(&mut world, "water_clean");
        if let Some(water) = water {
            assert!(
                cdda_sim::item_registry::uncraft_of(&world, water).is_none(),
                "water is not disassembled"
            );
        }
    }

    /// A playtest world knows what things are, because it loaded the game's own data.
    ///
    /// Without this the survivor could carry a hundred anvils: every item-layer rule asks the registry, and an empty
    /// registry answers "weightless, takes no room, holds nothing" for everything, which looks like working code.
    #[test]
    fn the_binary_s_world_knows_the_game_s_items() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let kinds =
            super::install_item_data(&mut world).expect("the game data is in the repository");
        assert!(kinds > 9_000, "installed {kinds} kinds, which is too few");
        assert_eq!(
            cdda_sim::item_registry::count(&mut world),
            kinds,
            "and the store knows every one of them"
        );
        // A known item, by the name the data uses, weighs something and takes room - which is the whole point.
        let two_by_four =
            cdda_sim::item_registry::id_of(&mut world, "2x4").expect("the data has a two by four");
        assert!(
            cdda_sim::item_registry::weight_of(&mut world, two_by_four) > 0,
            "a two by four weighs something"
        );
        assert!(
            cdda_sim::item_registry::volume_of(&mut world, two_by_four) > 0,
            "and takes room"
        );
    }

    /// The same world knows which proficiencies a weapon uses, because the swing asks before it charges stamina.
    ///
    /// Reference: `wielded_weapon_categories` (`melee.cpp:570-578`) and `get_total_melee_stamina_cost` (`melee.cpp:979-995`). **Three tables have to reach the store**: the item's own
    /// `weapon_category`, the category's proficiency list, and each proficiency's bonus. A world with the first and not the other two pays full stamina for every swing and looks fine.
    #[test]
    fn the_binary_s_world_knows_what_a_weapon_is_mastered_with() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        super::install_item_data(&mut world).expect("the game data is in the repository");
        let sword = cdda_sim::item_registry::id_of(&mut world, "sword_wood")
            .expect("the data has a wooden sword");
        assert_eq!(
            cdda_sim::item_registry::weapon_categories_of(&mut world, sword),
            vec!["MEDIUM_SWORDS".to_owned()],
            "**the item knows its own kind**"
        );
        // A creature that knows the master's proficiency gets the discount, which needs all three tables to agree.
        let dump = cdda_content::proficiencies::from_dump(&{
            let text = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../corpus/proficiencies.json"),
            )
            .expect("the proficiency dump is in the corpus");
            cdda_json::parse(text.as_bytes()).expect("the proficiency dump parses")
        })
        .expect("the proficiency dump loads")
        .0;
        cdda_sim::proficiencies::install(&mut world, &dump);
        let survivor = cdda_sim::spawn_player(&mut world, (0, 0), 80, 0);
        assert!(
            (cdda_sim::proficiencies::stamina_multiplier(&mut world, survivor, sword) - 1.0).abs()
                < 1e-6,
            "a survivor who knows nothing gets no discount"
        );
        cdda_sim::proficiencies::learn(&mut world, survivor, "prof_medium_swords_master");
        let discount = cdda_sim::proficiencies::stamina_multiplier(&mut world, survivor, sword);
        assert!(
            (discount - 0.95).abs() < 1e-6,
            "**and a master of the medium sword gets five percent off**: {discount}"
        );
    }
}

#[cfg(test)]
mod craft_tests {
    #![allow(clippy::panic, clippy::expect_used)]
    use bevy_ecs::prelude::*;

    /// A survivor with the ingredients can make a thing the game's data describes, and the turns it takes are the
    /// recipe's own.
    ///
    /// `cordage_36_leather` is six strands into one cord and takes 30,000 moves, which is 300 turns at a hundred a turn - so this also proves the craft is not
    /// finishing early. **The recipe is chosen because it needs no tool and no quality**: the CLI hands a crafter the components and nothing else, and a craft
    /// that refuses for a missing tool is the right answer rather than a bug (see `crafting::begin_craft`).
    #[test]
    fn a_real_recipe_runs_to_its_result() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(1));
        super::install_item_data(&mut world).expect("the game data is in the repository");
        let avatar = cdda_sim::spawn_player(&mut world, (0, 0), 80, 0);
        cdda_sim::creature::set_speed(&mut world, avatar, 100, 0);

        let line = super::craft_a_recipe(&mut world, avatar, "cordage_36_leather", 400)
            .expect("the data has the cord recipe");

        assert!(
            line.starts_with("cordage_36_leather -> cordage_36_leather"),
            "unexpected line: {line}"
        );
        assert!(
            line.contains("x1"),
            "one cord came out of it, not nothing: {line}"
        );
        let turns: i32 = line
            .rsplit("after ")
            .next()
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|count| count.parse().ok())
            .expect("the line states how many turns it took");
        assert_eq!(turns, 300, "30,000 moves is 300 turns at a hundred a turn");
    }
}

/// Installs the data's emissions, so an `emit` spell has a table to look its `effect_str` up in.
///
/// The same shape as [`install_field_data`] and the same reason: an effect that reads a table the tests build by hand is right
/// in the tests and empty in the game, which is a difference no behaviour test can see.
pub fn install_emit_data(world: &mut World) -> Option<usize> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../oracle/src/data/json/emit.json");
    let text = std::fs::read_to_string(path).ok()?;
    let value = cdda_json::parse(text.as_bytes()).ok()?;
    let cdda_json::Value::Array(rows) = &value else {
        return None;
    };
    let mut emits: Vec<(String, Vec<cdda_content::emit::Emission>)> = Vec::new();
    for row in rows {
        let Some(emission) = cdda_content::emit::read_emit(row) else {
            continue;
        };
        let cdda_json::Value::Object(object) = row else {
            continue;
        };
        let Some(cdda_json::Value::Str(id)) = object.get("id") else {
            continue;
        };
        match emits.iter_mut().find(|(known, _)| known == id) {
            Some((_, emissions)) => emissions.push(emission),
            None => emits.push((id.clone(), vec![emission])),
        }
    }
    cdda_sim::emit_registry::set_emits(world, &emits);
    Some(emits.len())
}

#[cfg(test)]
#[allow(clippy::panic)]
mod field_data_tests {
    use super::*;
    use bevy_ecs::prelude::World;
    use cdda_core_types::field::FieldId;

    /// The emissions the data defines are installed, and each keeps every row that names it.
    ///
    /// The same gap the field numbers had: the emit table was built by hand in tests, so every `emit` spelling worked in the
    /// test and none in the game. This is the wiring that makes the difference visible.
    #[allow(clippy::panic)]
    #[test]
    fn the_installed_emissions_come_from_the_data() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let Some(count) = install_emit_data(&mut world) else {
            panic!("the emit data is in the repository");
        };
        // The data defines 61 emission ids, and 48 of them are emissions of **things** - they carry a `qty`, which the port
        // refuses rather than placing one of something where the data says three. So the field emissions the port can run are
        // 13, and the number is the honest size of the `emit` machine as ported.
        assert_eq!(
            count, 61,
            "the data defines 61 emission ids, all of them installed"
        );
        let Some(gas) = cdda_sim::emit_registry::emissions_of(&world, "emit_toxic_leak") else {
            panic!("the toxic leak emission is defined");
        };
        assert!(!gas.is_empty(), "and it puts something down");
        // The six `emit` spells name ids that carry a `qty`, which the reference spreads with `map::propagate_field`
        // (`map_field.cpp:2212-2224`); those are installed too, with their quantity kept, and spread by the effect.
        let Some(blast) = cdda_sim::emit_registry::emissions_of(&world, "emit_toxic_blast") else {
            panic!("the toxic blast emission is installed");
        };
        assert!(
            blast.iter().any(|emission| emission.qty > 1),
            "and it carries a quantity, which is what makes a blast a cloud"
        );
        assert!(
            cdda_sim::emit_registry::emissions_of(&world, "emit_nothing_at_all").is_none(),
            "an id nobody defines is absent rather than empty"
        );
    }

    /// The store's field numbers are the reference's, read from its dump rather than transcribed.
    ///
    /// The port kept fourteen field constants and, until `corpus/field_types.json` carried each field's own `int_id`, nothing
    /// could check them. One of them was wrong for two rounds and nothing failed, because a rule keyed to a field that is
    /// never placed on a map has nothing to do. This installs the numbers the reference states and asks the store what it
    /// believes - the constants have to agree with the data.
    #[test]
    fn the_installed_field_names_carry_the_reference_numbers() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let Some(count) = install_field_data(&mut world) else {
            panic!("the field dump is present");
        };
        assert_eq!(count, 145, "the reference has 145 field types");

        // The level counts come from the dump, not from a constant: `fd_electricity` carries ten intensity levels, so its maximum
        // intensity is ten. Before this round every field clamped at three - right for `fd_blood`, wrong for this one.
        let Some(electricity) = cdda_sim::field_registry::id_of(&mut world, "fd_electricity")
        else {
            panic!("the field is installed");
        };
        assert_eq!(
            cdda_sim::field_registry::max_intensity_of(&mut world, electricity),
            10,
            "a ten-level field holds ten, which is the data's number"
        );
        let Some(blood) = cdda_sim::field_registry::id_of(&mut world, "fd_blood") else {
            panic!("the field is installed");
        };
        assert_eq!(
            cdda_sim::field_registry::max_intensity_of(&mut world, blood),
            3,
            "and a three-level field still holds three"
        );

        assert_eq!(
            cdda_sim::field_registry::id_of(&mut world, "fd_fire"),
            Some(cdda_sim::FIRE),
            "fire is the constant fire"
        );
        assert_eq!(
            cdda_sim::field_registry::id_of(&mut world, "fd_incendiary"),
            Some(cdda_sim::INCENDIARY),
            "and the incendiary field is the one the rule sweeps for"
        );
        assert_eq!(
            cdda_sim::field_registry::id_of(&mut world, "fd_null"),
            Some(FieldId(0)),
            "null is zero"
        );
        assert_eq!(
            cdda_sim::field_registry::name_of(&mut world, cdda_sim::SMOKE).as_deref(),
            Some("fd_smoke"),
            "and the name comes back for a number"
        );
        // Every constant the port has must be one the data names, and both directions must agree.
        for (name, constant) in [
            ("fd_fire", cdda_sim::FIRE),
            ("fd_smoke", cdda_sim::SMOKE),
            ("fd_extinguisher", cdda_sim::EXTINGUISHER),
            ("fd_flame_burst", cdda_sim::FLAME_BURST),
            ("fd_fire_vent", cdda_sim::FIRE_VENT),
            ("fd_acid_vent", cdda_sim::ACID_VENT),
            ("fd_shock_vent", cdda_sim::SHOCK_VENT),
            ("fd_electricity", cdda_sim::ELECTRICITY),
            ("fd_incendiary", cdda_sim::INCENDIARY),
            ("fd_push_items", cdda_sim::PUSH_ITEMS),
            ("fd_hot_air1", cdda_sim::HOT_AIR_1),
            ("fd_hot_air2", cdda_sim::HOT_AIR_2),
            ("fd_hot_air3", cdda_sim::HOT_AIR_3),
            ("fd_hot_air4", cdda_sim::HOT_AIR_4),
        ] {
            assert_eq!(
                cdda_sim::field_registry::id_of(&mut world, name),
                Some(constant),
                "{name}"
            );
            assert_eq!(
                cdda_sim::field_registry::name_of(&mut world, constant).as_deref(),
                Some(name),
                "and back again for {name}"
            );
        }
    }

    #[allow(clippy::expect_used)]
    /// The `throw` step hands the item to the rules and the `expect item ... at` step reads the square back.
    ///
    /// Reference: the same chain the scenario plays - `Character::throw_item` (`ranged.cpp:1467-1600`) through `projectile_attack_roll` (`ballistics.cpp:204-231`) to the
    /// miss branch of `projectile_attack` (`ballistics.cpp:314-352`). The world here is bare, so there is no item data: the test only proves the **steps** parse and that a
    /// throw with nothing in hand is a failure with a sentence, not a panic.
    #[test]
    fn a_throw_with_nothing_in_hand_says_so() {
        let outcome = crate::run("world 4 bare\nsurvivor 0 0\nthrow rock at 3 0\n")
            .expect("the scenario parses");
        assert!(
            outcome
                .failures
                .iter()
                .any(|line| line.contains("nothing called rock is in hand")),
            "a throw with no item is a sentence: {:?}",
            outcome.failures
        );
    }

    /// An expectation about a square with nothing on it fails, and says what it found.
    #[allow(clippy::expect_used)]
    #[test]
    fn expecting_an_item_on_an_empty_square_fails() {
        let outcome = crate::run("world 4 bare\nsurvivor 0 0\nexpect item rock at 2 2\n")
            .expect("the scenario parses");
        assert!(
            outcome
                .failures
                .iter()
                .any(|line| line.contains("expected one rock on (2, 2), found 0")),
            "the square is named in the failure: {:?}",
            outcome.failures
        );
    }

    /// A turn moves the world's clock, which is what every gated stage reads.
    ///
    /// **The schedule does not count its own calls**: `focus_stage` asks for every sixtieth turn of the calendar and `digest_stage` for every three hundredth, so a
    /// clock that never moves runs those rules once and then never again - and a scenario that says `turn 3000` would report the same second three thousand times.
    #[test]
    fn a_turn_advances_the_clock() {
        let mut world = World::new();
        super::build_world(&mut world, 4, false);
        assert_eq!(
            cdda_sim::calendar::of(&world).map(|calendar| calendar.turn),
            Some(43_200),
            "a fresh scenario world starts at noon, in daylight: the reference starts its scenarios at dawn and a craft in the dark is refused"
        );
        for _ in 0..5 {
            super::take_turn(&mut world, false);
        }
        assert_eq!(
            cdda_sim::calendar::of(&world).map(|calendar| calendar.turn),
            Some(43_205),
            "and five turns are five seconds"
        );
    }

    /// The game's own vitamin and effect tables are installed at start-up, so a body can tell a drug from a nutrient and a
    /// spell can ask what an effect does.
    ///
    /// Without this the tables are empty, and an empty vitamin table is not a neutral default: `update_stomach` asks the type
    /// whether a level skips the guts, so **every drug is absorbed as nothing at all** and no test notices, because a test may
    /// install whatever table it likes.
    #[test]
    fn the_binary_s_world_knows_what_a_vitamin_and_an_effect_are() {
        if !crate::game_data_present() {
            eprintln!("skipped: the game's data is not in this checkout");
            return;
        }
        let mut world = World::new();
        let vitamins = super::install_vitamin_data(&mut world).unwrap_or(0);
        assert!(
            vitamins > 40,
            "installed {vitamins} vitamins, which is too few"
        );
        assert_eq!(
            cdda_sim::vitamin_registry::count(&world),
            vitamins,
            "and the store knows every one"
        );
        let effects = super::install_effect_data(&mut world).unwrap_or(0);
        assert!(
            effects > 100,
            "installed {effects} effect types, which is too few"
        );
        // A known effect, by the name the data uses, is one the store can answer with its own caps.
        let poison = cdda_sim::effect_registry::kind_of(&mut world, "poison");
        assert!(poison.is_some(), "the data has a poison effect");
        let Some(poison) = poison else {
            return;
        };
        assert_eq!(poison.id, "poison", "and it is the one asked for");
        assert!(
            poison.max_duration > 0,
            "with a duration the rules can count against: {}",
            poison.max_duration
        );
    }
}

#[cfg(test)]
mod grammar_tests {
    #![allow(clippy::panic, clippy::expect_used)]
    use super::parse;

    /// Every line in `docs/cli-steps.md` is a line this runner understands.
    ///
    /// The grammar is the one place a scenario and the code can drift apart without either failing: a step with a handler and **no parser** is invisible to the compiler (round 1120
    /// found `Step::Data` in exactly that state), and a parser arm that is deleted is invisible until a scenario uses it. The document is short enough to read and exact enough to
    /// execute, so it is executed.
    #[test]
    fn every_line_of_the_documented_grammar_parses() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/cli-steps.md");
        let text =
            std::fs::read_to_string(path).expect("the grammar document is in the repository");
        let mut checked = 0;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with("```")
                || line.contains(" is one of these")
            {
                continue;
            }
            // Prose lines in the document are skipped; grammar lines all begin with a lowercase keyword followed by a space or nothing.
            let first = line.split_whitespace().next().unwrap_or("");
            if !matches!(
                first,
                "world"
                    | "seed"
                    | "scent"
                    | "fire"
                    | "turn"
                    | "date"
                    | "data"
                    | "survivor"
                    | "items"
                    | "monsters"
                    | "place"
                    | "give"
                    | "wield"
                    | "attack"
                    | "throw"
                    | "shot"
                    | "goal"
                    | "monster"
                    | "craft"
                    | "expect"
            ) {
                continue;
            }
            parse(line).unwrap_or_else(|error| {
                panic!("the document says `{line}`, and the parser says: {error}")
            });
            checked += 1;
        }
        assert!(
            checked >= 30,
            "the grammar document has the whole grammar: {checked} lines"
        );
    }
}

/// Fires a gun the survivor holds, and reports what the shot cost, where it went and what it did.
///
/// Reference: `Character::fire_gun` (`src/ranged.cpp:1050-1200`). The gun and the skills come from the oracle's own dumps - `corpus/items/guns.json` and `corpus/skills.json` - because
/// **the shot's price is the skill's figure and its accuracy is the gun's**, and a scenario that invented either would be testing the scenario.
///
/// The gun is an item entity the survivor wields, with `rounds` in it: the port keeps "how many of these are here" in the item's own charges, so firing is a component write on that entity.
fn fire_a_step(
    world: &mut World,
    outcome: &mut Outcome,
    gun_id: &str,
    round_id: Option<&str>,
    x: i32,
    y: i32,
    rounds: i32,
) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to fire".to_owned());
        return;
    };
    let Some((gun, lines, mut round)) = fire_tables(gun_id, outcome) else {
        return;
    };
    // A named round wins over the gun's own ammunition type, which is the only way a scenario can ask for an incendiary load.
    if let Some(round_id) = round_id {
        let Some(named) = round_of_id(round_id) else {
            outcome.failures.push(format!("no round called {round_id}"));
            return;
        };
        round = Some(named);
    }
    let names = cdda_sim::item_registry::snapshot(world);
    // The gun is carried: a weapon in the survivor's own hands, which is what `wield` puts there.
    let Some(held) = carried_item_of(world, survivor, gun_id, &names).or_else(|| {
        let kind = cdda_sim::drop_item(world, (0, 0), cdda_sim::ItemTypeId(0), rounds);
        world
            .entity_mut(kind)
            .insert(cdda_sim::creature::WieldedBy(survivor));
        Some(kind)
    }) else {
        outcome
            .failures
            .push(format!("nothing called {gun_id} is in hand to fire"));
        return;
    };
    // A gun handed over with no rounds is loaded here: the step says how many it holds, and a scenario should not have to. The charges are the store's own count, so this is one write.
    if let Some(mut item) = world.get_mut::<cdda_sim::GroundItem>(held)
        && item.charges == 0
    {
        item.charges = rounds;
    }
    // The gun's own flag, put on the gun's own entity: `flag_NEVER_JAMS` is a fact about the weapon, and the misfire rule reads it from there.
    if has_item_flag(gun_id, "NEVER_JAMS") {
        world.entity_mut(held).insert(cdda_sim::shot::NeverJams);
    }
    let before = cdda_sim::creature::moves_left(world, survivor);
    let shot = cdda_sim::shot::fire_at(
        world,
        survivor,
        &gun,
        &lines,
        (x, y, 0),
        18.0,
        round.as_ref(),
        Some(held),
        gun_weight(gun_id),
        reloads_and_shoots(gun_id),
    );
    let spent = before - cdda_sim::creature::moves_left(world, survivor);
    outcome.lines.push(format!(
        "fire: {gun_id} {} the shot, {spent} moves, missed by {:.3}, hurt {} {:?}, noise {}",
        if shot.loaded {
            "made"
        } else {
            "could not make"
        },
        shot.aim.missed_by,
        shot.hurt,
        shot.hit,
        shot.noise
    ));
}

/// The gun and the skills table, read from the oracle's dumps.
///
/// Both are the reference's resolved data rather than the port's opinion: the guns dump carries the weapon's dispersion and its skill's name, and the skills dump carries the line that prices
/// the shot. A missing file is a scenario failure with the path in it, because a silent zero would be a shot priced at nothing.
fn fire_tables(
    gun_id: &str,
    outcome: &mut Outcome,
) -> Option<(
    cdda_content::guns::GunType,
    Vec<cdda_content::skills::SkillTime>,
    Option<cdda_content::ammo::AmmoType>,
)> {
    let read = |name: &str| -> Option<cdda_json::Value> {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../corpus/{name}"));
        let bytes = std::fs::read(&path).ok()?;
        cdda_json::parse(&bytes).ok()
    };
    let Some(guns) =
        read("items/guns.json").and_then(|value| cdda_content::guns::load_dump(&value).ok())
    else {
        outcome
            .failures
            .push("the guns dump is not where the scenario expects it".to_owned());
        return None;
    };
    let Some(lines) =
        read("skills.json").and_then(|value| cdda_content::skills::load_dump(&value).ok())
    else {
        outcome
            .failures
            .push("the skills dump is not where the scenario expects it".to_owned());
        return None;
    };
    // The round is the gun's own `ammo` field, looked up in the ammo table: **a firearm's blow lives there, not in the gun** (rounds 1146 and 1147), so a shot fired without it does
    // nothing at all - which is what the first run of the shooting scenario showed.
    let rounds =
        read("items/ammo.json").and_then(|value| cdda_content::ammo::load_dump(&value).ok());
    let Some(gun) = guns.into_iter().find(|gun| gun.id == gun_id) else {
        outcome
            .failures
            .push(format!("`{gun_id}` is not a gun in the corpus"));
        return None;
    };
    // Two namespaces, and the port tries both: the round's **id** (which is what `223` is) and, failing that, the **ammunition type** the gun names (which is what `shot` is).
    let round = rounds.and_then(|rounds| {
        rounds
            .iter()
            .find(|round| round.id == gun.ammo)
            .or_else(|| round_of_type(&rounds, &gun.ammo))
            .cloned()
    });
    Some((gun, lines, round))
}

/// `shoot <gun> [<round>] at <x> <y> <rounds>`: a gun fired at a square with a number of rounds in it.
///
/// # Errors
///
/// When the line is not that shape, or a coordinate is not a number.
fn shoot_step(words: &[&str]) -> Result<Step, String> {
    // Two shapes: the round is named, or the gun's own ammunition type decides.
    let (gun, round, rest) = match words {
        ["shoot", gun, "at", rest @ ..] => (*gun, None, rest),
        ["shoot", gun, round, "at", rest @ ..] => (*gun, Some((*round).to_owned()), rest),
        _ => return Err(format!("`{}` is not a shoot step", words.join(" "))),
    };
    let [x, y, rounds] = rest else {
        return Err(format!("`{}` is not a shoot step", words.join(" ")));
    };
    let number = words.len();
    Ok(Step::Shoot {
        gun: gun.to_owned(),
        round,
        x: number_of(x, number, "x")?,
        y: number_of(y, number, "y")?,
        rounds: number_of(rounds, number, "rounds")?,
    })
}

/// What a gun weighs, in grams, from the reference's own item dump.
///
/// Reference: `item::weight()` (`item.cpp:7256-7261`), which the recoil rule divides by 333 g. The prototypes dump writes `weight_mg` in **milligrams**, and a gun it does not know
/// weighs nothing - which prices its kick as if the weapon were weightless rather than inventing a figure.
fn gun_weight(id: &str) -> f64 {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/prototypes/items.json");
    let Ok(bytes) = std::fs::read(&path) else {
        return 0.0;
    };
    let Ok(value) = cdda_json::parse(&bytes) else {
        return 0.0;
    };
    let cdda_json::Value::Object(root) = &value else {
        return 0.0;
    };
    let Some(cdda_json::Value::Array(items)) = root.get("prototypes") else {
        return 0.0;
    };
    for item in items {
        let cdda_json::Value::Object(object) = item else {
            continue;
        };
        if object.get("id") != Some(&cdda_json::Value::Str(id.to_owned())) {
            continue;
        }
        if let Some(cdda_json::Value::Int(mg)) = object.get("weight_mg") {
            #[allow(clippy::cast_precision_loss)]
            return *mg as f64 / 1000.0;
        }
    }
    0.0
}

/// Whether a weapon reloads as it fires, which the reference calls `RELOAD_AND_SHOOT`.
///
/// Reference: `flag_RELOAD_AND_SHOOT` (`ranged.cpp:1230-1233`), read from the item's own flags in the prototypes dump: a **longbow** and a **compound bow** state it and a rifle states
/// nothing. A weapon the dump does not know answers **no**, which is the cautious answer - it leaves recoil accumulating rather than resetting to the cap.
fn reloads_and_shoots(id: &str) -> bool {
    has_item_flag(id, "RELOAD_AND_SHOOT")
}

/// Parses the `throw` step: an item thrown at a square.
///
/// # Errors
///
/// When the line is not `throw <item> at <x> <y>`, or a coordinate is not a number.
fn throw_step(words: &[&str], number: usize) -> Result<Step, String> {
    let ["throw", item, "at", x, y] = words else {
        return Err(format!(
            "line {}: expected `throw <item> at <x> <y>`",
            number + 1
        ));
    };
    Ok(Step::Throw {
        item: (*item).to_owned(),
        x: number_of(x, number, "x")?,
        y: number_of(y, number, "y")?,
    })
}

/// Parses the `aim` step, which is short enough to keep out of `parse`'s own hundred-line budget.
fn aim_step(words: &[&str], number: usize) -> Result<Step, String> {
    let ["aim", gun] = words else {
        let ["aim", gun, moves] = words else {
            return Err(format!("line {}: expected `aim <gun> [moves]`", number + 1));
        };
        return Ok(Step::Aim {
            gun: (*gun).to_owned(),
            moves: number_of(moves, number, "moves")?,
        });
    };
    Ok(Step::Aim {
        gun: (*gun).to_owned(),
        moves: 1,
    })
}

/// Aim a gun for a number of moves, which is the step that spends the recoil a shot leaves behind.
///
/// Reference: the `AIM` activity (`activity_actor.cpp`) looping `Character::aim_per_move` until the gain falls below `MIN_RECOIL_IMPROVEMENT`. The limit is the **point-shooting** limit
/// (`point_shooting_limit`), because the port has no sights to switch to; the sight speed comes from the gun's own sights in the shooter's eyes.
///
/// The moves are spent from the shooter's `Moves`, and the recoil is written back to the shooter's `Recoil` - **one store, one field each**, which is what makes the step a rule rather than a
/// display.
#[allow(clippy::cast_possible_truncation)]
fn aim_a_step(world: &mut World, outcome: &mut Outcome, gun_id: &str, moves: i32) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to aim".to_owned());
        return;
    };
    let Some((gun, lines, _)) = fire_tables(gun_id, outcome) else {
        return;
    };
    let skill = lines
        .iter()
        .find(|line| line.id == gun.skill)
        .map_or(0, |line| {
            cdda_sim::creature::skill_level(world, survivor, &line.id)
        });
    let perception = cdda_sim::creature::effective_perception(world, survivor);
    let archery = gun.skill == "archery";
    let limit = f64::from(cdda_sim::aim::point_shooting_limit(skill, archery));
    let recoil = world
        .get::<cdda_sim::shot::Recoil>(survivor)
        .map_or(0.0, |recoil| f64::from(recoil.points));
    let (_, sight_speed) = cdda_sim::aim::sight_report(&gun, perception, recoil as i32, false);
    let (after, spent) = cdda_sim::aim::spend_aim(recoil, limit, skill, sight_speed, moves);
    cdda_sim::creature::spend_moves(world, survivor, f64::from(spent));
    if let Some(mut carried) = world.get_mut::<cdda_sim::shot::Recoil>(survivor) {
        let points = after.round() as i32;
        carried.points = points;
    }
    // The aim UI's own question, answered by the same rule: how many moves a shot needs to line up at the point-shooting limit.
    let needed = cdda_sim::aim::moves_to_reach(recoil, limit, skill, sight_speed);
    outcome.lines.push(format!(
        "aim: {gun_id} spent {spent} of {moves} moves, recoil {recoil:.1} -> {after:.3}, limit {limit:.0}, {needed} more to reach it"
    ));
}

/// The round a gun's ammunition type names, when the round's own id does not.
///
/// Reference: a gun states an **ammunition type** (`gun_type::ammo`, `"shot"`), and the rounds that fit it are separate items keyed by their own ids (`shot_bird`, `shot_00`). The reference
/// picks between them by what is **loaded** (`item::ammo_current`); the port has no magazine entity yet, so it takes the **first round of that type in the table's order** and says so - a
/// deterministic choice from the data rather than an invented favourite. When no round carries the type, the answer is `None` and the step fails rather than firing nothing.
fn round_of_type<'a>(
    rounds: &'a [cdda_content::ammo::AmmoType],
    kind: &str,
) -> Option<&'a cdda_content::ammo::AmmoType> {
    rounds.iter().find(|round| round.ammo_type == kind)
}

/// `burst <gun> at <x> <y> <shots> <rounds>`: several shots in one step.
///
/// # Errors
///
/// When the line is not that shape, or a number is not a number.
fn burst_step(words: &[&str]) -> Result<Step, String> {
    let ["burst", gun, "at", x, y, shots, rounds] = words else {
        return Err(format!("`{}` is not a burst step", words.join(" ")));
    };
    let number = words.len();
    Ok(Step::Burst {
        gun: (*gun).to_owned(),
        x: number_of(x, number, "x")?,
        y: number_of(y, number, "y")?,
        shots: number_of(shots, number, "shots")?,
        rounds: number_of(rounds, number, "rounds")?,
    })
}

/// Fires a burst, and reports each shot the gun actually made.
///
/// Reference: `ranged.cpp:1130-1240` - the loop that spends a round, charges a shot and adds recoil per shot, and stops when the gun will not load.
fn burst_a_step(
    world: &mut World,
    outcome: &mut Outcome,
    gun_id: &str,
    x: i32,
    y: i32,
    shots: i32,
    rounds: i32,
) {
    let Some(survivor) = survivor(world) else {
        outcome
            .failures
            .push("there is no survivor to fire".to_owned());
        return;
    };
    let Some((gun, lines, round)) = fire_tables(gun_id, outcome) else {
        return;
    };
    let names = cdda_sim::item_registry::snapshot(world);
    // The same rule the single shot uses: a gun in hand, or one put into it by the step itself.
    let Some(held) = carried_item_of(world, survivor, gun_id, &names).or_else(|| {
        let kind = cdda_sim::drop_item(world, (0, 0), cdda_sim::ItemTypeId(0), rounds);
        world
            .entity_mut(kind)
            .insert(cdda_sim::creature::WieldedBy(survivor));
        Some(kind)
    }) else {
        outcome
            .lines
            .push(format!("nothing called {gun_id} is in hand to fire"));
        return;
    };
    if let Some(mut item) = world.get_mut::<cdda_sim::GroundItem>(held)
        && item.charges == 0
    {
        item.charges = rounds;
    }
    let before = cdda_sim::creature::moves_left(world, survivor);
    // Zero shots means **the gun's own trigger pull**: the data's `DEFAULT` mode qty, which is what a burst really is. A scenario that says a number overrides it.
    let shots = if shots == 0 { gun.burst } else { shots };
    let made = cdda_sim::shot::fire_burst(
        world,
        survivor,
        &gun,
        &lines,
        (x, y, 0),
        18.0,
        round.as_ref(),
        Some(held),
        gun_weight(gun_id),
        reloads_and_shoots(gun_id),
        shots,
        has_item_flag(gun_id, "WONT_TRAIN_MARKSMANSHIP"),
    );
    let spent = before - cdda_sim::creature::moves_left(world, survivor);
    outcome.lines.push(format!(
        "burst: {gun_id} fired {} of {shots} shots for {spent} moves",
        made.len()
    ));
    for shot in &made {
        outcome.lines.push(format!(
            "  shot: missed by {:.3}, hurt {}, noise {}",
            shot.aim.missed_by, shot.hurt, shot.noise
        ));
    }
    if made.is_empty() {
        outcome
            .failures
            .push(format!("{gun_id} fired no shot at all"));
    }
}

/// Whether an item carries a flag, read from the reference's own prototypes dump.
///
/// Reference: `item::has_flag` over `itype::flags`. The port reads the dump directly because the item registry's snapshot is keyed by kind, not by id, and a scenario names an id.
fn has_item_flag(id: &str, flag: &str) -> bool {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/prototypes/items.json");
    let Ok(bytes) = std::fs::read(&path) else {
        return false;
    };
    let Ok(cdda_json::Value::Object(root)) = cdda_json::parse(&bytes) else {
        return false;
    };
    let Some(cdda_json::Value::Array(items)) = root.get("prototypes") else {
        return false;
    };
    items.iter().any(|item| {
        let cdda_json::Value::Object(object) = item else {
            return false;
        };
        if object.get("id") != Some(&cdda_json::Value::Str(id.to_owned())) {
            return false;
        }
        matches!(object.get("flags"), Some(cdda_json::Value::Array(flags)) if flags.iter().any(
            |stated| *stated == cdda_json::Value::Str(flag.to_owned())
        ))
    })
}

/// A round by its own id, from the reference's ammo dump.
///
/// Reference: `itype_ammo`'s table keyed by `itype_id`, which is what a magazine holds and what `guns` name in `ammo`. The two namespaces differ (round 1148): a gun names an
/// **ammunition type** (`"223"`), and the round it fires is an id in the ammo table (`556_incendiary`), so a scenario that wants a particular load has to name the round.
#[must_use]
fn round_of_id(id: &str) -> Option<cdda_content::ammo::AmmoType> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/items/ammo.json");
    let bytes = std::fs::read(&path).ok()?;
    let value = cdda_json::parse(&bytes).ok()?;
    cdda_content::ammo::load_dump(&value)
        .ok()?
        .into_iter()
        .find(|round| round.id == id)
}

#[cfg(test)]
mod round_naming_tests {
    #![allow(clippy::panic, clippy::expect_used)]

    /// A shoot step can name the round it fires, and the named round is the one the corpus holds.
    ///
    /// Reference: a magazine's contents are `itype_id`s (`item::ammo_current`), not ammunition types - so a scenario that wants an incendiary load names `556_incendiary` rather than
    /// hoping the gun's `"223"` resolves to it. Round 1148's namespace split is the reason the two shapes exist at all.
    #[test]
    fn a_shoot_step_can_name_the_round_it_fires() {
        let one = |line: &str| -> super::Step {
            let mut steps = super::parse(line).expect("the line parses");
            steps.pop().expect("one step")
        };
        let without = one("shoot ruger_mini at 4 0 1");
        assert!(
            matches!(without, super::Step::Shoot { round: None, .. }),
            "no round named: {without:?}"
        );
        let with = one("shoot ruger_mini 556_incendiary at 4 0 1");
        match with {
            super::Step::Shoot {
                round: Some(round),
                x,
                y,
                rounds,
                gun,
            } => {
                assert_eq!(round, "556_incendiary");
                assert_eq!((gun.as_str(), x, y, rounds), ("ruger_mini", 4, 0, 1));
            }
            other => panic!("a named round should parse: {other:?}"),
        }
        // And the round is in the dump with the effect the fire rules read.
        let round = super::round_of_id("556_incendiary").expect("the round is in the corpus");
        assert_eq!(
            round.ammo_type, "223",
            "it fits a .223 chamber, which the Mini-14 has"
        );
        assert!(
            round.has_effect("INCENDIARY"),
            "and it is an incendiary round"
        );
        assert!(
            super::round_of_id("no_such_round").is_none(),
            "an unknown round is nothing rather than a guess"
        );
    }
}

/// Plays one `butcher` step: cuts up the body the survivor is standing on, and reports what the last turn left behind.
///
/// The activity is the reference's shape - `player_activity` with `ACT_BUTCHER`, whose `moves_left` is `butcher_time_to_cut` and whose finish draws the body's harvest onto the square. The port keeps that
/// clock on the **creature** (`Doing`), because that is where the reference keeps it and where the turn loop already spends every other activity's moves.
fn butcher_a_step(world: &mut World, outcome: &mut Outcome, quick: bool, dissect: bool) {
    let Some(survivor) = survivor(world) else {
        outcome.failures.push("there is no survivor".to_owned());
        return;
    };
    let Some(at) = world
        .get::<cdda_sim::Position>(survivor)
        .map(|position| (position.x, position.y))
    else {
        outcome
            .failures
            .push("the survivor has no square".to_owned());
        return;
    };
    // The body the survivor can reach: one on their own square, or on one of the eight beside it. The reference picks a corpse from the squares within `PICKUP_RANGE` and walks to it; the port models
    // no walk for an activity yet, so a body out of arm's reach is a step that fails rather than one that cuts something across the room.
    let reachable = |x: i32, y: i32| (x - at.0).abs() <= 1 && (y - at.1).abs() <= 1;
    let corpse = {
        let mut query = world.query::<(
            bevy_ecs::entity::Entity,
            &cdda_sim::Position,
            &cdda_sim::CorpseOf,
        )>();
        query
            .iter(world)
            .find(|(_, position, _)| reachable(position.x, position.y))
            .map(|(entity, _, _)| entity)
    };
    let Some(corpse) = corpse else {
        outcome.failures.push(format!(
            "there is no corpse within reach of {} {} to cut up",
            at.0, at.1
        ));
        return;
    };
    let Some(corpse_of) = world.get::<cdda_sim::CorpseOf>(corpse).copied() else {
        return;
    };
    // The body's size decides the base time; a kind the data does not describe is cut up as a person's body, which is the reference's own default for a size it cannot read.
    let size = monster_types()
        .and_then(|types| {
            let name = cdda_sim::monster_registry::name_of(world, corpse_of.kind)?;
            types
                .iter()
                .find(|monster| monster.id == name)
                .map(|monster| monster.size.clone())
        })
        .map_or(cdda_sim::CreatureSize::Medium, |size| match size.as_str() {
            "TINY" => cdda_sim::CreatureSize::Tiny,
            "SMALL" => cdda_sim::CreatureSize::Small,
            "LARGE" => cdda_sim::CreatureSize::Large,
            "HUGE" => cdda_sim::CreatureSize::Huge,
            _ => cdda_sim::CreatureSize::Medium,
        });
    let state = cdda_sim::ButcherState {
        size,
        action: if dissect {
            cdda_sim::ButcherAction::Dissect
        } else if quick {
            cdda_sim::ButcherAction::Quick
        } else {
            cdda_sim::ButcherAction::Full
        },
        // Reference: `butcher_time_to_cut` reads `max_quality( qual_BUTCHER, PICKUP_RANGE )` (`butchery.cpp:385`), so a knife on the survivor or on the floor beside the
        // body shortens the work.
        // Reference: a dissection asks for a **fine** blade and everything else for a butchering one (`butchery.cpp:385`, `:632`).
        tool_factor: cdda_sim::creature::best_quality(
            world,
            survivor,
            if dissect { "CUT_FINE" } else { "BUTCHER" },
        ),
        field_dressed: false,
        field_dress_failed: false,
        quartered: false,
        instant_bleed: false,
        butchering_basic: 0.0,
        butchering_advanced: 0.0,
        skinning_basic: 0.0,
        helpers: 0,
    };
    // The work goes on the **body** (`Butchery`) as well as on the creature's turn, which is what the reference does: the activity is the character's clock and the corpse is what the finish reads its action
    // from. `start_butchery` refuses a thing that is not a corpse, and its refusals are the reference's own.
    let Some(moves) = cdda_sim::start_butchery(world, corpse, state) else {
        outcome
            .failures
            .push("that thing is not a body to cut up".to_owned());
        return;
    };
    world
        .entity_mut(survivor)
        .insert(cdda_sim::creature::Doing {
            activity: "butcher".to_owned(),
            moves_left: moves,
            basis: cdda_sim::creature::Basis::Time,
            moves_total: moves,
            subject: Some(corpse),
        });
    // What the body is worth, printed as the step starts: the weight is what a `mass_ratio` entry is a share of, so a body weighed in the wrong unit is visible here before the meat is counted.
    let weight = cdda_sim::monster_registry::weight_of(world, corpse_of.kind);
    outcome.lines.push(format!(
        "butcher: a {size:?} body of {weight} g, {moves} moves of work"
    ));
    // Kept for `expect work`: **the clock is the only thing a tool changes**, so it is the only thing a scenario about one can assert.
    outcome.last_work = Some(moves);
}

#[cfg(test)]
mod vehicle_install_tests {
    #![allow(clippy::expect_used)]

    use bevy_ecs::prelude::World;

    /// **The binary's world knows the vehicles**, which it did not: the store existed for tests only.
    ///
    /// Reference: `vehicles::parts::get_all` and `vehicles::get_all_prototypes` (`src/veh_type.h:45-52`), recorded by `--dump-vehicles`. The counts keep the join from passing by
    /// installing nothing, and the appliance parts are asked about by name because they are what 70 of the data's constructions build.
    #[test]
    fn the_binary_s_world_knows_the_vehicles() {
        let mut world = World::new();
        let Some(count) = super::install_vehicle_data(&mut world) else {
            eprintln!("skipped: the vehicles dump is not in this checkout");
            return;
        };
        assert!(
            count > 900,
            "the dump holds {count} parts and prototypes, which is too few"
        );
        let holder = cdda_sim::singletons::holder::<cdda_sim::vehicles::TheVehicleStore>(&world)
            .expect("the store is installed");
        let store = world
            .get::<cdda_sim::vehicles::VehicleStore>(holder)
            .expect("the store is there");
        assert!(
            store.prototypes.len() > 200,
            "{} prototypes is too few",
            store.prototypes.len()
        );
        // **A known prototype and a known part**: the two-seater is in the data, and a wheel has a rolling resistance and a durability.
        assert!(
            store.prototypes.contains_key("2seater2"),
            "the two-seater is a prototype"
        );
        let wheel = store.parts.get("wheel").expect("a wheel is a part");
        assert!(wheel.durability > 0, "a wheel has a durability");
        // **And the appliance parts came with the rest**: a standing lamp is an appliance whose base item is the lamp.
        let lamp = store
            .parts
            .get("ap_standing_lamp")
            .expect("the standing lamp is a part");
        assert!(
            lamp.flags.contains("APPLIANCE"),
            "the standing lamp is an appliance: {:?}",
            lamp.flags
        );
        assert_eq!(lamp.item, "standing_lamp", "and it is made of one");
    }
}

#[cfg(test)]
mod terrain_install_tests {
    #![allow(clippy::expect_used)]

    use bevy_ecs::prelude::World;

    /// **The binary's world knows what its ground comes apart into**, which is what `done_deconstruct` reads.
    ///
    /// Reference: `ter_t::deconstruct` and `furn_t::deconstruct` (`src/mapdata.h:665,712`) via `--dump-terrain`. The count keeps the join from passing by installing nothing: 276 of the
    /// dump's 1,109 terrains carry a block and so do 393 of its 660 pieces of furniture, and the dock and the cupboard are the two this test names.
    #[test]
    fn the_binary_s_world_knows_what_the_ground_comes_apart_into() {
        let mut world = World::new();
        cdda_sim::terrain_types::set_types(
            &mut world,
            [("t_dock".to_owned(), 4u32), ("t_floor".to_owned(), 9u32)],
        );
        cdda_sim::furniture_types::set_types(&mut world, [("f_bookcase".to_owned(), 7u32)]);
        let Some(count) = super::install_terrain_deconstructs(&mut world) else {
            eprintln!("skipped: the terrain dump is not in this checkout");
            return;
        };
        assert!(
            count > 600,
            "the dump has {count} deconstructible terrains and pieces of furniture"
        );
        let dock = cdda_sim::terrain_types::code_of(&world, "t_dock").expect("the dock");
        let apart =
            cdda_sim::terrain_types::deconstruct_of(&world, dock).expect("a dock comes apart");
        assert_eq!(apart.set.as_deref(), Some("t_water_sh"), "it becomes water");
        assert_eq!(
            apart.drop,
            vec![("nail".to_owned(), 6), ("2x4".to_owned(), 8)],
            "and leaves six nails and eight 2x4s"
        );
        // **And ground that does not come apart says so.**
        let floor = cdda_sim::terrain_types::code_of(&world, "t_floor").expect("the floor");
        assert!(
            cdda_sim::terrain_types::deconstruct_of(&world, floor).is_none(),
            "a floor is not taken apart"
        );
        // **The furniture came with it**: a bookcase comes apart into boards and leaves nothing standing.
        let bookcase =
            cdda_sim::furniture_types::code_of(&world, "f_bookcase").expect("the bookcase");
        let apart = cdda_sim::furniture_types::deconstruct_of(&world, bookcase)
            .expect("a bookcase comes apart");
        // **`f_null` is nothing standing**: the reference writes the null furniture id rather than omitting the field, and a code the store does not know is the same "no furniture"
        // the port's zero means.
        assert_eq!(
            apart.set.as_deref(),
            Some("f_null"),
            "**and leaves nothing standing where it was**"
        );
        assert!(
            cdda_sim::furniture_types::code_of(&world, "f_null").is_none(),
            "**which the store has no code for, so the square ends up bare**"
        );
        assert!(
            !apart.drop.is_empty(),
            "**dropping what it was made of**: {:?}",
            apart.drop
        );
    }
}

#[cfg(test)]
mod phase_install_tests {
    #![allow(clippy::expect_used)]

    use crate::install_item_data;

    /// **The binary's world knows which kinds are liquids**, because that is the exemption a pocket's item limit turns on.
    ///
    /// Reference: `itype::phase`, whose data default is solid. Water is a liquid in the data and a rock is not, so the install must answer both ways: a table that answered liquid
    /// for everything would pass the first check and fail the second, and one that answered nothing would pass neither.
    #[test]
    fn the_binary_s_world_knows_liquids_from_solids() {
        let mut world = bevy_ecs::prelude::World::new();
        let Some(count) = install_item_data(&mut world) else {
            eprintln!("skipped: the game's item data is not present");
            return;
        };
        assert!(count > 1_000, "**the types came from the data**: {count}");
        if let Some(water) = cdda_sim::item_registry::id_of(&mut world, "water") {
            assert_eq!(
                cdda_sim::item_registry::phase_of(&world, water),
                cdda_sim::item_registry::Phase::Liquid,
                "**water is a liquid**"
            );
        }
        if let Some(rock) = cdda_sim::item_registry::id_of(&mut world, "rock") {
            assert_eq!(
                cdda_sim::item_registry::phase_of(&world, rock),
                cdda_sim::item_registry::Phase::Solid,
                "**and a rock is not**"
            );
        }
    }
}

#[cfg(test)]
mod predicate_install_tests {
    #![allow(clippy::expect_used)]

    use bevy_ecs::prelude::World;

    /// **The binary's world knows what a garment encumbers**, which is the number nine call sites were reading from nowhere.
    ///
    /// Reference: `item::get_encumber` (`src/item.cpp:8340-8428`) over the dump's portions. A hoodie is the case to pin: the data says six on the torso and six on each arm, and
    /// its torso portion rises to twelve when the pockets fill while the arms do not - so a table that installed nothing answers zero, and one that installed the wrong
    /// numbers answers twelve everywhere.
    #[test]
    fn the_binary_s_world_knows_what_a_garment_encumbers() {
        let mut world = World::new();
        cdda_sim::item_registry::set_item_types(
            &mut world,
            &[cdda_sim::item_registry::Kind {
                id: "hoodie",
                volume_ml: 2_500,
                weight_g: 600,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            }],
        );
        let Some(count) = super::install_armor_data(&mut world) else {
            eprintln!("skipped: the armor dump is not in this checkout");
            return;
        };
        assert!(count >= 1, "**the hoodie resolved**: {count}");
        let hoodie = cdda_sim::item_registry::id_of(&mut world, "hoodie").expect("a hoodie");
        assert_eq!(
            cdda_sim::encumbrance::encumbrance_on(&world, hoodie, "torso", 1.0, false),
            12,
            "**twelve on the torso when full**"
        );
        assert_eq!(
            cdda_sim::encumbrance::encumbrance_on(&world, hoodie, "arm_l", 1.0, false),
            6,
            "and six on an arm"
        );
    }

    /// **The binary's world knows containers from guns**, which is what a rule asks before it gives a thing contents or a shot.
    ///
    /// Reference: `item::is_container` and `item::is_gun` (`item.cpp:10238-1041,9867-9870`). The counts are the dumps' own: 1,146 container types and 406 gun types, so an install
    /// that put nothing in would fail the first count and one that put everything in would fail the spot checks.
    #[test]
    fn the_binary_s_world_knows_containers_from_guns() {
        let mut world = World::new();
        let names = ["backpack", "rock", "glock_19"];
        cdda_sim::item_registry::set_item_types(
            &mut world,
            &names.map(|id| cdda_sim::item_registry::Kind {
                id,
                volume_ml: 1_000,
                weight_g: 500,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 1.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: 0,
            }),
        );
        let Some(count) = super::install_kind_predicates(&mut world) else {
            eprintln!("skipped: the item dumps are not in this checkout");
            return;
        };
        assert_eq!(count, 1_552, "1,146 containers and 406 guns in the dumps");
        let backpack =
            cdda_sim::item_registry::id_of(&mut world, "backpack").expect("the backpack");
        let rock = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
        let glock = cdda_sim::item_registry::id_of(&mut world, "glock_19").expect("the glock");
        assert!(
            cdda_sim::item_registry::is_container(&world, backpack),
            "**a backpack holds things**"
        );
        assert!(
            cdda_sim::item_registry::is_gun(&world, glock),
            "**a glock shoots**"
        );
        assert!(
            !cdda_sim::item_registry::is_container(&world, rock)
                && !cdda_sim::item_registry::is_gun(&world, rock),
            "**a rock is neither**"
        );
        // **And the container's own pockets came with it**, which is where its limits live: a backpack holds things in more than one place.
        // **And the data's own watertightness comes with them**, which is what lets a pocket hold water at all (`item_pocket.cpp:1398-1402`).
        if let Some(bottle) = cdda_sim::item_registry::id_of(&mut world, "bottle_plastic") {
            let specs = cdda_sim::item_registry::pocket_specs_of(&world, bottle);
            assert!(
                !specs.is_empty() && specs.iter().all(|spec| spec.watertight),
                "**a plastic bottle holds water**: {specs:?}"
            );
        }
        assert!(
            cdda_sim::item_registry::pocket_specs_of(&world, backpack).len() > 1,
            "**a backpack's pockets are its data's**: {:?}",
            cdda_sim::item_registry::pocket_specs_of(&world, backpack)
        );
    }
}

/// **The digest a generated world is compared by**, and the same one the `worldgen` command prints.
///
/// A digest is how a script tells two worlds apart without comparing every square, and it must be **stable**: FNV-1a over each square's coordinates and terrain in the order the
/// overmap settles them, so the same world gives the same number on every run, machine and platform. A `HashMap`'s order would not, which is why the squares come from a sorted walk.
#[must_use]
pub fn digest_of(tiles: &[((i32, i32), String)]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for ((x, y), terrain) in tiles {
        for byte in x
            .to_le_bytes()
            .iter()
            .chain(y.to_le_bytes().iter())
            .chain(terrain.as_bytes().iter())
        {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// **A generated world, and what making it produced** - the thing `cdda-cli worldgen` prints and the thing a test can hold.
///
/// It is in the library rather than in the command for a reason this session has now paid for twice: a driver in `main.rs` is a driver **no test can call**, and a pass that is
/// correct but never reached looks exactly like a pass that works. The command parses arguments and prints; the decision about what a world is lives here.
pub struct GeneratedWorld {
    /// The world itself.
    pub world: bevy_ecs::prelude::World,
    /// What the passes made: towns, tiles, and the standalone specials with their counts.
    pub generated: cdda_sim::overmap_generation::Generated,
    /// How many specials the region contributed, and how many places they may stand on.
    pub region_specials: usize,
    /// How many locations the region's specials may stand on.
    pub region_locations: usize,
    /// Why the region could not be read, when it could not.
    pub region_trouble: Option<String>,
}

impl GeneratedWorld {
    /// The terrain of every square the world holds, in a settled order - what the digest is taken over.
    #[must_use]
    pub fn tiles(&self) -> Vec<((i32, i32), String)> {
        cdda_sim::overmap::tiles(&self.world)
    }

    /// The digest a script compares.
    #[must_use]
    pub fn digest(&self) -> u64 {
        digest_of(&self.tiles())
    }

    /// How many squares are forest of either kind.
    #[must_use]
    pub fn forests(&self) -> usize {
        self.tiles()
            .iter()
            .filter(|((_, _), terrain)| terrain.starts_with("forest"))
            .count()
    }
}

/// **Generates a world from a seed**, with the region's data when it can be read and without it when it cannot.
///
/// The order is the reference's and lives in `cdda_sim::overmap_generation::generate_towns`; this function only decides **what data** the passes are given.
#[must_use]
pub fn generate_world(seed: u32) -> GeneratedWorld {
    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(seed));
    let region = region_data();
    // **The forest settings go in before anything is drawn**: a forest tile is generated by the builtin generator, which reads them
    // from the world, and a world without them draws no forest at all.
    if let Ok(loaded) = &region
        && let Some(forest) = &loaded.forest
    {
        cdda_sim::forest_mapgen::set_forest_region(&mut world, forest.clone());
    }
    let (specials, locations, connection, places, city) = match &region {
        Ok(region) => (
            region.specials.clone(),
            region.locations.clone(),
            region.connection.clone(),
            region.places.clone(),
            region.city.clone(),
        ),
        Err(_) => (
            Vec::new(),
            Vec::new(),
            empty_connection(),
            empty_places(),
            empty_city(),
        ),
    };
    let generated = cdda_sim::overmap_generation::generate_towns(
        &mut world,
        &cdda_sim::overmap_generation::WorldData {
            specials: &specials,
            special_locations: &locations,
            connection: &connection,
            road_locations: &places,
            city: &city,
            forest: &region_forest(),
            seed,
            default_ground: "field",
        },
        cdda_sim::city_placement::CitySettings {
            city_size: 8,
            city_spacing: 4,
            maximum_urbanity: 8,
        },
        0,
        0.0,
        &mut cdda_core_types::rng::Rolls::new(seed),
    );
    GeneratedWorld {
        world,
        generated,
        region_specials: specials.len(),
        region_locations: locations.len(),
        region_trouble: region.err(),
    }
}

/// **The region's generation data, read from the data tree** - or nothing when the tree is not there.
///
/// The five parts are read in one walk because that is what `overmap_connection::read_all`, `overmap_special::load_specials` and `load_locations` and `read_city_settings` each
/// expect: a document, whatever kind it holds. `region_settings` is where the reference keeps the bins and radii (`region_settings.cpp`, `city` block), and `local_road` is the
/// connection a town's streets are made of (`overmap_connection.cpp`).
struct RegionData {
    specials: Vec<cdda_content::overmap_special::OvermapSpecial>,
    locations: Vec<cdda_content::overmap_special::OvermapLocation>,
    connection: cdda_content::overmap_connection::Connection,
    places: std::collections::BTreeMap<String, cdda_content::overmap_connection::Location>,
    city: cdda_content::overmap_special::CitySettings,
    forest: Option<cdda_sim::forest_mapgen::ForestRegion>,
}

/// Reads the data tree the binary looks for: `references/Cataclysm-DDA/data/json` first, then the oracle's copy, and nothing if neither is there.
///
/// A missing tree is not an error: the command still generates a world, it just has no buildings in it, which is the honest answer to "generate me a world" on a machine with no data.
fn region_data() -> Result<RegionData, String> {
    let candidates = [
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../references/Cataclysm-DDA/data/json"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json"),
    ];
    let Some(root) = candidates.iter().find(|path| path.is_dir()) else {
        return Err("no data tree at either path".to_owned());
    };
    let files = cdda_content::json_files_in_load_order(root)
        .map_err(|error| format!("the data tree could not be walked: {error}"))?;
    let mut documents = Vec::new();
    for path in &files {
        if let Some(value) = cdda_content::read_json(path) {
            documents.push((*value).clone());
        }
    }
    if documents.is_empty() {
        return Err(format!("{} file(s) found but none read", files.len()));
    }
    let (connections, locations) = cdda_content::overmap_connection::read_all(&documents);
    let count = connections.len();
    let Some(connection) = connections
        .into_iter()
        .find(|candidate| candidate.id == "local_road")
    else {
        return Err(format!(
            "{count} connection(s) read, none of them local_road"
        ));
    };
    let places = locations
        .into_iter()
        .map(|location| (location.id.clone(), location))
        .collect();
    let Some(city) = city_settings(&documents) else {
        return Err("no region_settings document carries a city block".to_owned());
    };
    Ok(RegionData {
        specials: cdda_content::overmap_special::load_specials(&documents),
        locations: cdda_content::overmap_special::load_locations(&documents),
        connection,
        places,
        city,
        forest: forest_region(&documents),
    })
}

/// **The region's forest settings**, from whichever document carries `forest_mapgen_settings`.
///
/// Reference: `load_forest_mapgen` (`src/regional_settings.cpp`), which reads each biome by its terrain and hands the result to
/// `mapgen_forest`. The palettes the biome names (`t_region_groundcover`, the tree palettes) live in the same document, so the two are
/// read together: a biome without its palettes is a generator that draws names nothing can resolve.
fn forest_region(documents: &[cdda_json::Value]) -> Option<cdda_sim::forest_mapgen::ForestRegion> {
    for document in documents {
        let values: Vec<&cdda_json::Value> = match document {
            cdda_json::Value::Array(items) => items.iter().collect(),
            other => vec![other],
        };
        for value in values {
            let cdda_json::Value::Object(fields) = value else {
                continue;
            };
            if fields.get("forest_mapgen_settings").is_none() {
                continue;
            }
            let biomes = cdda_content::overmap_special::load_forest_mapgens(value);
            if biomes.is_empty() {
                continue;
            }
            let palettes = palettes_of_entry(value);
            // The default ground cover is a **weighted list of palette names**, not of terrains, so it is read as one and resolved
            // through the palettes the same way a biome's own cover is.
            let default_groundcover = weighted_pairs(fields.get("default_groundcover"))
                .or_else(|| palettes.get("t_region_groundcover").cloned())
                .unwrap_or_else(|| vec![("t_grass".to_string(), 1)]);
            let max_sparseness = biomes
                .values()
                .map(|biome| biome.sparseness_adjacency_factor)
                .max()
                .unwrap_or(4);
            return Some(cdda_sim::forest_mapgen::ForestRegion {
                biomes,
                palettes,
                default_groundcover,
                max_sparseness,
            });
        }
    }
    None
}

/// A weighted list written either as `[[id, weight], ...]` or as `{id: weight, ...}`, in data order.
fn weighted_pairs(value: Option<&cdda_json::Value>) -> Option<Vec<(String, i32)>> {
    let value = value?;
    let entries: Vec<(String, i32)> = match value {
        cdda_json::Value::Array(items) => items
            .iter()
            .filter_map(|item| {
                let cdda_json::Value::Array(pair) = item else {
                    return None;
                };
                let (Some(cdda_json::Value::Str(id)), Some(weight)) = (pair.first(), pair.get(1))
                else {
                    return None;
                };
                Some((id.clone(), integer(weight)?))
            })
            .collect(),
        cdda_json::Value::Object(fields) => fields
            .members()
            .iter()
            .filter_map(|(id, weight)| Some((id.clone(), integer(weight)?)))
            .collect(),
        _ => return None,
    };
    (!entries.is_empty()).then_some(entries)
}

/// A JSON number as the small integer a weight is.
fn integer(value: &cdda_json::Value) -> Option<i32> {
    match value {
        cdda_json::Value::Int(number) => i32::try_from(*number).ok(),
        cdda_json::Value::Float(number) => {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a weight is a small integer the data may write as a float"
            )]
            let weight = number.round() as i32;
            Some(weight)
        }
        _ => None,
    }
}

/// The region's named palettes: `region_terrain_and_furniture.terrain`, each a weighted list of terrain ids.
fn palettes_of_entry(
    fields: &cdda_json::Value,
) -> std::collections::BTreeMap<String, Vec<(String, i32)>> {
    let cdda_json::Value::Object(fields) = fields else {
        return std::collections::BTreeMap::new();
    };
    let Some(cdda_json::Value::Object(block)) = fields.get("region_terrain_and_furniture") else {
        return std::collections::BTreeMap::new();
    };
    let Some(cdda_json::Value::Object(palettes)) = block.get("terrain") else {
        return std::collections::BTreeMap::new();
    };
    palettes
        .members()
        .iter()
        .filter_map(|(name, list)| Some((name.clone(), weighted_pairs(Some(list))?)))
        .collect()
}

/// The region's city settings, from whichever document carries a `city` block.
///
/// A data file may hold **one object or a list of them** - `regional_map_settings.json` holds a list - so a document is read as both: the value itself when it is an object, and
/// each of its elements when it is an array. Looking only at the top level is how this returned nothing while the block was right there.
fn city_settings(
    documents: &[cdda_json::Value],
) -> Option<cdda_content::overmap_special::CitySettings> {
    for document in documents {
        for object in objects_in(document) {
            let cdda_json::Value::Object(map) = object else {
                continue;
            };
            let kind = map.get("type").and_then(|kind| match kind {
                cdda_json::Value::Str(kind) => Some(kind.as_str()),
                _ => None,
            });
            if kind != Some("region_settings") {
                continue;
            }
            if let Some(settings) = map
                .get("city")
                .and_then(cdda_content::overmap_special::read_city_settings)
            {
                return Some(settings);
            }
        }
    }
    None
}

/// A document's objects: itself when it is one, and its elements when it is a list.
fn objects_in(document: &cdda_json::Value) -> Vec<&cdda_json::Value> {
    match document {
        cdda_json::Value::Array(items) => items.iter().collect(),
        other => vec![other],
    }
}

/// A road that crosses only field, for a machine with no data tree.
fn empty_connection() -> cdda_content::overmap_connection::Connection {
    cdda_content::overmap_connection::Connection {
        id: "local_road".to_owned(),
        subtypes: vec![cdda_content::overmap_connection::Subtype {
            terrain: "road".to_owned(),
            locations: vec!["field".to_owned()],
            basic_cost: 5,
            flags: vec![],
        }],
    }
}

fn empty_places() -> std::collections::BTreeMap<String, cdda_content::overmap_connection::Location>
{
    [(
        "field".to_owned(),
        cdda_content::overmap_connection::Location {
            id: "field".to_owned(),
            terrains: vec!["field".to_owned()],
        },
    )]
    .into_iter()
    .collect()
}

fn empty_city() -> cdda_content::overmap_special::CitySettings {
    cdda_content::overmap_special::CitySettings {
        shop_radius: 0,
        shop_sigma: 0,
        park_radius: 0,
        park_sigma: 0,
        houses: Vec::new(),
        shops: Vec::new(),
        parks: Vec::new(),
    }
}

/// The region's forest thresholds, or the reference's own defaults when the data tree is absent.
fn region_forest() -> cdda_core_types::overmap::ForestSettings {
    // The data tree's `regional_map_settings.json` carries `overmap_forest`, but the reader that would find it is the same one the content tests use, and this command has no
    // content handle; the reference's **header defaults** are the region's own defaults, so a machine with no data and a machine with data agree on the thresholds.
    cdda_core_types::overmap::ForestSettings::default()
}

/// **Draws a generated world's overmap as an image**: one pixel per overmap tile, coloured by what is on it.
///
/// This is the generation passes made visible. The colours are fixed and few - field, forest of each kind, road, town ground, and whatever a special wrote - because the point is to
/// see the **shape** of a world at a glance: forests as a field of green, towns as crosses of road with their buildings beside them, and the standalone specials as scattered marks.
#[must_use]
pub fn overmap_image(made: &GeneratedWorld) -> crate::png::Image {
    let side = u32::try_from(cdda_sim::city_placement::OVERMAP_SIDE).unwrap_or(180);
    let mut image = crate::png::Image::blank(side, side, colour_of("field"));
    let in_city = {
        let mut city = vec![false; (side * side) as usize];
        for x in 0..cdda_sim::city_placement::OVERMAP_SIDE {
            for y in 0..cdda_sim::city_placement::OVERMAP_SIDE {
                let inside = cdda_sim::cities::is_in_city(&made.world, (x, y));
                if let Some(slot) = index_of(x, y, side).and_then(|at| city.get_mut(at)) {
                    *slot = inside;
                }
            }
        }
        city
    };
    for ((x, y), terrain) in made.tiles() {
        let Ok(px) = u32::try_from(x) else { continue };
        let Ok(py) = u32::try_from(y) else { continue };
        let mut colour = colour_of(&terrain);
        // City ground is tinted brighter than the ground it stands on, so a town reads as a town even where its squares are streets of the same grey.
        if index_of(x, y, side)
            .and_then(|at| in_city.get(at))
            .copied()
            .unwrap_or(false)
        {
            colour = tint(colour);
        }
        image.set(px, py, colour);
    }
    image
}

/// A tile's place in a row-major buffer of the overmap's size, or nothing when the tile is not on it.
///
/// The conversion is done once, with `try_from` on both axes, rather than with a cast that could wrap a negative coordinate into a positive index.
fn index_of(x: i32, y: i32, side: u32) -> Option<usize> {
    let width = usize::try_from(side).ok()?;
    let column = usize::try_from(x).ok()?;
    let row = usize::try_from(y).ok()?;
    (column < width && row < width).then(|| row * width + column)
}

/// The colour a terrain is drawn with: the terrain's **kind**, not its id, because the overmap has hundreds of ids and about six kinds.
fn colour_of(terrain: &str) -> [u8; 4] {
    if terrain.starts_with("forest_thick") {
        [0x11, 0x44, 0x11, 0xff]
    } else if terrain.starts_with("forest") {
        [0x22, 0x66, 0x22, 0xff]
    } else if terrain.starts_with("road") {
        [0x88, 0x88, 0x88, 0xff]
    } else if terrain.starts_with("house_") || terrain.contains("shop") || terrain.contains("park")
    {
        [0xcc, 0x99, 0x66, 0xff]
    } else {
        [0x55, 0x77, 0x55, 0xff]
    }
}

/// A brighter version of a colour, for city ground.
fn tint(colour: [u8; 4]) -> [u8; 4] {
    let up = |channel: u8| channel.saturating_add(0x30);
    [up(colour[0]), up(colour[1]), up(colour[2]), colour[3]]
}

/// **Every mapgen the data tree carries**, filed under the overmap terrain it builds.
///
/// This is the bridge the port was missing between the two halves of world generation: `generate_world` decides **what** stands on an overmap square, and `mapgen` decides what
/// that square is made of. The reference keeps both in one process and calls the second as a chunk is needed (`mapgen_factory::generate`, `mapgen.cpp:1070-1090`).
///
/// A mapgen object names its terrain in `om_terrain`, which may be one id or a list, so one object can be filed under several.
#[must_use]
pub fn load_mapgens() -> Vec<(String, cdda_content::mapgen::MapgenObject)> {
    let mut filed = Vec::new();
    let Some(root) = data_root() else {
        return filed;
    };
    let Ok(paths) = cdda_content::json_files_in_load_order(&root) else {
        return filed;
    };
    // **Two passes.** A chunk names its symbols through palettes that live in their own files, so the palettes are collected from every document before any chunk is read.
    let mut palettes = std::collections::BTreeMap::new();
    for path in &paths {
        let Some(value) = cdda_content::read_json(path) else {
            continue;
        };
        for (id, object) in cdda_content::mapgen::load_palettes(&value) {
            palettes.insert(id, object);
        }
    }
    for path in &paths {
        let Some(value) = cdda_content::read_json(path) else {
            continue;
        };
        for object in cdda_content::mapgen::load_objects_with_palettes(&value, &palettes) {
            let terrain = object.om_terrain.clone();
            filed.push((terrain, object));
        }
    }
    filed
}

/// The data tree the binary looks for, when there is one.
fn data_root() -> Option<std::path::PathBuf> {
    [
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../references/Cataclysm-DDA/data/json"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json"),
    ]
    .into_iter()
    .find(|path| path.is_dir())
}

/// **Builds the chunk for one overmap square of a generated world**, answering how many squares the mapgen wrote.
///
/// The steps are the reference's: make the world, find what stands on a square, install the mapgens the data carries, and let `mapgen_tile::generate` draw the chunk under it. A
/// square whose terrain has no mapgen answers `None` - which is the overmap's own answer for that tile, not an error.
pub fn build_chunk(made: &mut GeneratedWorld, at: (i32, i32)) -> (Option<String>, Option<usize>) {
    let terrain = cdda_sim::overmap::terrain_at(&made.world, at).map(str::to_owned);
    let Some(terrain) = terrain else {
        return (None, None);
    };
    let mapgens = load_mapgens();
    cdda_sim::mapgen_update::set_mapgens(&mut made.world, mapgens);
    // **A drawn terrain needs a number before it can be written to a square.** The mapgen engine writes codes, and the code of a terrain is the world's own - so the bridge
    // installs one for every terrain the mapgens name, plus the ids already on the overmap. Numbers are assigned in sorted order so the same data gives the same codes on every
    // run, which is what makes a chunk comparison possible at all.
    cdda_sim::mapgen_update::set_terrain_codes(&mut made.world, terrain_codes());
    let written = cdda_sim::mapgen_tile::generate(&mut made.world, &terrain, (0, 0, 0));
    (Some(terrain), written)
}

/// **A number for every terrain the data names**, so a drawn chunk can be written to squares.
///
/// The world calls a square's terrain by a number, and the mapgen engine writes terrain ids - so something has to bridge them. The bridge assigns numbers in **sorted id order**,
/// which is stable across runs and machines; a `HashMap`'s order would not be, and a chunk drawn with different numbers would not compare to itself.
#[must_use]
pub fn terrain_codes() -> std::collections::BTreeMap<String, u32> {
    let mut names = std::collections::BTreeSet::new();
    for (terrain, mapgen) in load_mapgens() {
        names.insert(terrain);
        for piece in mapgen.terrain.values() {
            if let cdda_content::mapgen::Piece::Id(id) = piece {
                names.insert(id.clone());
            }
        }
    }
    // **And every terrain the forest can draw**, which no mapgen names: the builtin generator's ground cover, its palettes and the
    // furniture that follows them are data of their own, and a square whose id has no number is a square left blank. The picture
    // showed exactly that before this: a hole in the middle of a chunk.
    if let Ok(region) = region_data()
        && let Some(forest) = &region.forest
    {
        for entries in forest.palettes.values() {
            names.extend(entries.iter().map(|(id, _)| id.clone()));
        }
        names.extend(forest.default_groundcover.iter().map(|(id, _)| id.clone()));
        for biome in forest.biomes.values() {
            names.extend(biome.groundcover.iter().map(|(id, _)| id.clone()));
            for layer in &biome.components {
                names.extend(layer.types.iter().map(|(id, _)| id.clone()));
            }
            names.extend(biome.terrain_furniture.keys().cloned());
        }
    }
    names
        .into_iter()
        .enumerate()
        .map(|(number, name)| (name, u32::try_from(number).unwrap_or(0)))
        .collect()
}

/// **A generated world's building, drawn as a chunk you can look at**: one line per row, one character per square, the character standing for the square's terrain code.
///
/// This is the mapgen layer as a picture rather than a count. Walls, floors and doors should land where their rows and symbols say; a mostly blank grid is a loader that is not
/// resolving symbols, which is what the last four rounds of work were about.
#[must_use]
pub fn chunk_picture(made: &mut GeneratedWorld) -> Option<(String, Vec<String>)> {
    let house = made
        .tiles()
        .into_iter()
        .find(|((_, _), terrain)| terrain.contains("2storyModern") && terrain.contains("_1"))
        .map(|(at, _)| at)?;
    let (terrain, written) = build_chunk(made, house);
    let terrain = terrain?;
    if written.unwrap_or(0) == 0 {
        return None;
    }
    let mut rows = Vec::with_capacity(24);
    for y in 0..24 {
        let mut line = String::with_capacity(24);
        for x in 0..24 {
            let drawn = match cdda_sim::square::terrain_at(&made.world, (x, y, 0)) {
                Some(code) => char::from(b'a' + u8::try_from(code % 26).unwrap_or(0)),
                // A square with no terrain is a space: it is a different answer from a terrain whose code happens to be zero, and the difference is worth seeing.
                None => ' ',
            };
            line.push(drawn);
        }
        rows.push(line);
    }
    Some((terrain, rows))
}

/// **A world to play in that the game made itself**: a generated region, the chunk under one of its houses, and the square the player starts on.
///
/// This is the join the goal is about - the turn loop running on a world nobody drew by hand. `chunk_picture` finds the house and draws its chunk at the origin, so the chunk
/// covers `(0, 0)` to `(24, 24)` and the player starts in the middle of it.
#[must_use]
pub fn a_generated_world_to_play_in(seed: u32) -> Option<(bevy_ecs::prelude::World, (i32, i32))> {
    let mut made = generate_world(seed);
    let house = made
        .tiles()
        .into_iter()
        .find(|((_, _), terrain)| terrain.contains("2storyModern") && terrain.contains("_1"))
        .map(|(at, _)| at)?;
    // **One chunk, and it is the one under the player.** Each overmap tile is drawn at its own offset, so the house's chunk is the whole of what a window and a few steps
    // reach. The reference draws neighbours as the view moves (`map::load`, `map::shift`); this fixture drew all nine up front and paid **nine mapgens for one** - ten seconds
    // of every world, nineteen times over, for squares that no committed picture and no assertion ever looked at. `a_generated_world_is_playable` asks for the neighbourhood
    // itself, because that is the test about walking out of the house.
    // **The kinds of thing, before anything is drawn**: a mapgen that places loot names item kinds, and a world that has not read them drops every one - the same failure shape the
    // furniture codes and the move costs had. Installed before the chunks are drawn so the items land in the squares the mapgen wrote them to.
    // **A clock**, because a world without one is a world where every rule that reads a turn - the sun's altitude, a timed effect, the light a screenshot shows - gets zero. The
    // reference's calendar always exists; the generated world used to start without one, which is why every capture of it was a picture of midnight.
    cdda_sim::calendar::set_turn(&mut made.world, 0);
    // **The fields, before anything is drawn**: a mapgen's `add_fields` names a field, and a world that has never read them draws the ground under a fire.
    let _ = install_field_data(&mut made.world);
    // **The traps, before anything is drawn**: a mapgen writes a trap's **id** onto a square, and a world that has never read the traps can draw the floor but not what is on it - and
    // cannot trigger it either. The same silent shape as the kinds, the groups, the furniture codes and the move costs.
    let _ = install_traps(&mut made.world);
    let _ = install_item_data(&mut made.world);
    // **And what may be found where**: a mapgen's loot names an **item group**, not an item, and a world without the groups draws nothing from any of them - the same silent
    // failure the kinds, the furniture codes and the move costs each had.
    let _ = install_item_groups(&mut made.world);
    // **The dice, before anything is drawn**: a mapgen's loot, its monster spawns and its rotation are all rolls, and a world without a generator draws **none of them** - a house
    // with working groups and no dice reads as empty as a house with no groups, which is what the one item stack was.
    cdda_sim::turn::set_random(&mut made.world, cdda_core_types::rng::Rolls::new(seed));
    let drawn = draw_the_neighbourhood(&mut made.world, house);
    if drawn == 0 {
        return None;
    }
    // **The player stands in the house's own chunk**, which the chunk module draws at the tile's absolute origin - so the square is the middle of *that* chunk, not a fixed
    // coordinate. A fixed `(36, 36)` was right while the neighbourhood was always drawn at the world's origin, and wrong the moment drawing became tile-keyed.
    let side = cdda_sim::mapgen_chunks::CHUNK_SIDE;
    Some((
        made.world,
        (house.0 * side + side / 2, house.1 * side + side / 2),
    ))
}

/// **Draws the chunks of every overmap tile within one of `centre`**, answering how many drew something.
///
/// A tile with no mapgen - a field, a stretch of road - draws nothing and is left as the overmap's own default ground, which is the overmap's answer rather than an error. The
/// mapgens and their terrain codes are installed once for the whole neighbourhood: loading them nine times would read the data tree nine times.
#[must_use]
pub fn draw_the_neighbourhood(world: &mut bevy_ecs::prelude::World, centre: (i32, i32)) -> usize {
    cdda_sim::mapgen_update::set_mapgens(world, load_mapgens());
    cdda_sim::mapgen_update::set_terrain_codes(world, terrain_codes());
    // **What the codes cost to walk on**, without which the drawn world cannot be crossed, and the furniture table, without which nothing a mapgen furnishes is drawn.
    let (furniture_codes, furniture) = furniture_table();
    cdda_sim::mapgen_update::set_furniture_codes(world, furniture_codes);
    cdda_sim::singletons::set_prototypes(
        world,
        cdda_sim::Prototypes {
            terrain: terrain_prototypes(),
            furniture,
        },
    );
    // The player's square is the middle chunk's own centre, which is the square `a_generated_world_to_play_in` puts them on.
    let square = (
        centre.0 * cdda_sim::mapgen_chunks::CHUNK_SIDE,
        centre.1 * cdda_sim::mapgen_chunks::CHUNK_SIDE,
    );
    cdda_sim::mapgen_chunks::ensure_around(world, square, 0)
}

/// **Installs what a drawn square costs to walk on**, from the terrain data, so a chunk the mapgen writes is a place a creature can cross.
///
/// The mapgen writer sets a square's terrain **code**; the walk rule charges the code's `move_cost`, which it reads from the world's prototype table. A world with codes and no
/// prototypes is a world of squares nobody can walk on - `entering_cost` answers nothing, the step is refused, and it looks exactly like a wall. That is what a scripted walk found.
///
/// The table is built from the data's own numbers: `move_cost` for the price, `transparent` for the sight rule, and the symbol for a viewer that wants to draw it.
#[must_use]
pub fn terrain_prototypes() -> cdda_sim::terrain_table::TerrainTable {
    let mut table = cdda_sim::terrain_table::TerrainTable::default();
    let Some(root) = data_root() else {
        return table;
    };
    let Ok(data) = cdda_content::mapdata::load_paths(&[&root]) else {
        return table;
    };
    let codes = terrain_codes();
    for entry in &data {
        let Some(code) = codes.get(&entry.id).copied() else {
            continue;
        };
        table.insert_move_cost(code, entry.move_cost);
        table.insert(code, entry.transparent);
        // The symbol is the first of the four seasons, which is the same in every season the data does not vary; a viewer that wants the seasonal glyph reads the data itself.
        if let Some(ch) = entry
            .symbol
            .first()
            .and_then(|symbol| char::from_u32(u32::try_from(*symbol).unwrap_or(0)))
        {
            table.insert_symbol(code, ch);
        }
    }
    table
}

/// **What the player can see, as text**: a window of squares around a point, each drawn with its terrain's own symbol, and the player as `@`.
///
/// This is the smallest view the game can have and the one the goal asks for first - something a human can read to tell whether the world is right. It draws from the store: every
/// square's terrain code is read, the code's symbol comes from the prototype table the bridge installed, and a square with no terrain is left blank rather than invented.
#[must_use]
pub fn look(world: &mut bevy_ecs::prelude::World, at: (i32, i32), radius: i32) -> Vec<String> {
    // **What stands on each square**: a creature is drawn over the ground and the furniture, by its kind's own glyph. Built first because a square's most interesting
    // inhabitant is the one a viewer wants to see.
    let mut creatures: std::collections::BTreeMap<(i32, i32), char> =
        std::collections::BTreeMap::new();
    let mut standing = world.query::<(&cdda_sim::Position, &cdda_sim::creature::CreatureKind)>();
    let standing: Vec<((i32, i32), cdda_sim::MonsterKindId)> = standing
        .iter(world)
        .map(|(position, kind)| ((position.x, position.y), kind.0))
        .collect();
    for (at, kind) in standing {
        creatures.insert(at, cdda_sim::monster_registry::symbol_of(world, kind));
    }
    // **What lies on each square**: a stack is drawn by the glyph of what it holds, under the creatures and over the furniture.
    let mut lying: std::collections::BTreeMap<(i32, i32), char> = std::collections::BTreeMap::new();
    let mut stacks = world.query::<(&cdda_sim::Position, &cdda_sim::GroundItem)>();
    let stacks: Vec<((i32, i32), cdda_sim::ItemTypeId)> = stacks
        .iter(world)
        .map(|(position, item)| ((position.x, position.y), item.kind))
        .collect();
    for (at, kind) in stacks {
        if let Some(glyph) = cdda_sim::item_registry::glyph_of(world, kind) {
            // **The first stack on a square is the one drawn**, which is the reference's own rule for a pile: one glyph, not one per item.
            lying.entry(at).or_insert(glyph);
        }
    }
    // **The light is answered before anything is drawn**: the map's own light map (`cast_lights_with`) is what tells a viewer which squares are black, and a window drawn from a world
    // whose light was never cast is a window drawn in the dark and not saying so.
    cdda_sim::cast_lights_with(world);
    let prototypes = cdda_sim::singletons::prototypes(world);
    let symbols = prototypes.map(|prototypes| &prototypes.terrain);
    let furniture_symbols = prototypes.map(|prototypes| &prototypes.furniture);
    // **The light is answered once for the window, not once per square**: the map's light map lives on one entity, and asking the store for it inside the loop below was
    // a query per square - 289 of them for a radius of eight, which is where this function spent most of its time.
    let light = cdda_sim::singletons::light(world);
    // **The fields too**: the strongest field on a square is a question about the whole field set, and asking it per square made the window quadratic in the number of
    // fields. One pass builds the same answer, and a tie goes to the later entity exactly as the per-square scan did.
    let fields = strongest_fields(world);
    let mut rows = Vec::with_capacity(usize::try_from(radius * 2 + 1).unwrap_or(0));
    for dy in -radius..=radius {
        let mut line = String::new();
        for dx in -radius..=radius {
            let (x, y) = (at.0 + dx, at.1 + dy);
            if (x, y) == at {
                line.push('@');
                continue;
            }
            if let Some(creature) = creatures.get(&(x, y)) {
                line.push(*creature);
                continue;
            }
            if let Some(item) = lying.get(&(x, y)) {
                line.push(*item);
                continue;
            }
            // **A square nobody can see is not drawn**, which is the reference's `get_visibility` turning `DARK` into a background (`map.cpp:6836-6865`). The answer is the map's own
            // light: a square the light map calls `Dark` is a square you cannot see, whatever is standing on it. Only asked when the world **has** a light map, so a fixture that never
            // cast one still draws - a window drawn from a world with no light is a window drawn in the dark, and refusing to draw it would make every such test fail for the wrong reason.
            {
                // **A square the light map has never heard of is dark**, once the map has been built at all - the cast records only what it lights, so an entry that is missing is a
                // square nothing reaches. A world whose light was never cast (`rebuilds() == 0`) still draws, so a fixture does not have to know about light to use a window.
                if light.rebuilds() > 0 {
                    let brightest = light.at(x, y).map_or(0.0, |quarters| quarters.max());
                    if cdda_core_types::light::light_at(0.0, brightest)
                        == cdda_core_types::light::LitLevel::Dark
                    {
                        line.push(' ');
                        continue;
                    }
                }
            }
            // **A field is drawn over the trap and under the items** (`map::drawsq`), which is the reference's order for a square: ground, furniture, trap, field, items, creatures.
            if let Some(field) = fields.get(&(x, y, 0)).and_then(|(id, intensity)| {
                cdda_sim::field_registry::glyph_of(world, *id, *intensity)
            }) {
                line.push(field);
                continue;
            }
            // **A trap is drawn over the furniture it lies on** (`trap::sym`), which is the reference's order for a square: ground, furniture, trap, items, creatures.
            if let Some(trap) = cdda_sim::square::trap_at(world, (x, y, 0))
                .and_then(|id| cdda_sim::trap_registry::symbol_of(world, &id))
            {
                line.push(trap);
                continue;
            }
            // **A square the viewer cannot see is not drawn**, which is the reference's rule (`map::sees`): a wall is seen, the floor behind it is not.
            if !cdda_sim::sight::sees(world, (at.0, at.1, 0), (x, y, 0)) {
                line.push(' ');
                continue;
            }
            // **Furniture is drawn over the ground it stands on**, which is the order the reference draws a square: the terrain first, then what is on it.
            let drawn = cdda_sim::square::furniture_at(world, (x, y, 0))
                .and_then(|code| furniture_symbols.map(|table| table.symbol(code)))
                .or_else(|| {
                    cdda_sim::square::terrain_at(world, (x, y, 0))
                        .and_then(|code| symbols.map(|table| table.symbol(code)))
                });
            line.push(drawn.unwrap_or(' '));
        }
        rows.push(line);
    }
    rows
}

/// **What the viewer can tell about each square**, as the reference's own five levels: `B` bright, `L` lit, `l` low, `*` a glow with nothing in it, `.` dark or blank.
///
/// The text window draws characters, and a character has no shade: a room seen at noon and a room seen at midnight print the same `.`. This is the same window answered in **levels**
/// instead of glyphs, which is what `frame::Frame::levels` is for (`crates/sim/src/frame.rs`), and it is the picture the reference's dimmed tiles carry in colour.
#[must_use]
pub fn look_levels(
    world: &mut bevy_ecs::prelude::World,
    at: (i32, i32),
    radius: i32,
) -> Vec<String> {
    let turns = cdda_sim::calendar::of(world).map_or(0, |calendar| calendar.turn);
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let altitude = cdda_core_types::astronomy::sun_altitude_degrees(turns as f64) as f32;
    let ambient = cdda_core_types::light::sun_light_from_altitude(altitude);
    let senses = cdda_core_types::light::Senses {
        perception: 10.0,
        night_vision: 0.0,
        bird_eye: false,
        gnv: false,
        limb_night_vis: 1.0,
        enchantment_night_vis: 1.0,
    };
    let threshold = cdda_core_types::light::vision_threshold(ambient, &senses);
    // **The map is cast first**, the same order the character window uses: `frame` reads the light the rules have already put on the squares, and an uncast map is a dark one - which is
    // exactly what the first version of this printed, thirteen rows of dots at noon.
    cdda_sim::cast_lights_with(world);
    let frame = cdda_sim::frame::frame(world, at, radius, ambient, threshold);
    frame
        .levels()
        .lines()
        .map(std::string::ToString::to_string)
        .collect()
}

/// **The furniture the data carries**, as a code for each id and a symbol table for those codes.
///
/// The same shape as [`terrain_codes`] and [`terrain_prototypes`], and for the same reason: the mapgen writes a **code**, and a world without the table has furniture drawn into
/// nothing. Returned together so the codes a chunk is written with and the symbols a viewer reads can never disagree.
#[must_use]
pub fn furniture_table() -> (
    std::collections::BTreeMap<String, u32>,
    cdda_sim::terrain_table::TerrainTable,
) {
    let mut codes = std::collections::BTreeMap::new();
    let mut table = cdda_sim::terrain_table::TerrainTable::default();
    let Some(root) = data_root() else {
        return (codes, table);
    };
    let Ok(data) = cdda_content::mapdata::load_paths(&[&root]) else {
        return (codes, table);
    };
    // Sorted by id, so two runs of the same data hand out the same numbers - the property that makes a chunk comparable to itself.
    let mut furniture: Vec<&cdda_content::mapdata::MapData> = data
        .iter()
        .filter(|entry| entry.kind == cdda_content::mapdata::MapDataKind::Furniture)
        .collect();
    furniture.sort_by(|left, right| left.id.cmp(&right.id));
    for (number, entry) in furniture.iter().enumerate() {
        let Ok(code) = u32::try_from(number) else {
            continue;
        };
        codes.insert(entry.id.clone(), code);
        table.insert_move_cost(code, entry.move_cost);
        table.insert(code, entry.transparent);
        if let Some(ch) = entry
            .symbol
            .first()
            .and_then(|symbol| char::from_u32(u32::try_from(*symbol).unwrap_or(0)))
        {
            table.insert_symbol(code, ch);
        }
    }
    (codes, table)
}

/// **Installs the item groups the data carries**, so a mapgen's loot can be drawn from them.
///
/// Reference: `item_group::load` (`item_group.cpp`), whose groups are what every `place_loot` and `place_items` entry names. Returns how many were read, or nothing when the data is
/// not where the binary expects it.
pub fn install_item_groups(world: &mut bevy_ecs::prelude::World) -> Option<usize> {
    let root = data_root()?;
    let mut groups = std::collections::BTreeMap::new();
    for path in cdda_content::json_files_in_load_order(&root).ok()? {
        let Some(value) = cdda_content::read_json(&path) else {
            continue;
        };
        groups.extend(cdda_content::item_group_draw::load_definitions(&value));
    }
    let count = groups.len();
    cdda_sim::item_groups::set_groups(world, groups);
    Some(count)
}

/// **A scripted walk that keeps its pictures**: one turn banked, one step taken, one window drawn - the smallest playtest that shows a character moving through a world.
///
/// The order is the reference's own: a turn **gives** the avatar its moves (`game::do_turn`'s opening), and only then does the character spend them. Drawing after the step is what makes a
/// frame the state a player would see rather than the state they left.
#[must_use]
pub fn walk_with_views(
    world: &mut bevy_ecs::prelude::World,
    me: bevy_ecs::entity::Entity,
    direction: (i32, i32),
    turns: usize,
    radius: i32,
) -> Vec<((i32, i32), Vec<String>)> {
    let mut frames = Vec::with_capacity(turns);
    for _ in 0..turns {
        cdda_sim::turn::run_turn(world);
        let _ = cdda_sim::walk::walk(world, me, direction.0, direction.1);
        let at = world
            .get::<cdda_sim::Position>(me)
            .map_or((0, 0), |position| (position.x, position.y));
        frames.push((at, look(world, at, radius)));
    }
    frames
}

/// **Installs the traps the data carries**, so a square the mapgen trapped is a square that can be drawn and sprung.
///
/// Reference: `trap::load` (`trap.cpp`), whose `sym` a viewer draws and whose `on_enter` a step runs. Returns how many were read, or nothing where the data is not where the binary
/// expects it.
pub fn install_traps(world: &mut bevy_ecs::prelude::World) -> Option<usize> {
    let root = data_root()?;
    let traps = cdda_content::traps::load_paths(&[&root]).ok()?;
    let count = traps.len();
    cdda_sim::trap_registry::set_traps(world, &traps);
    Some(count)
}

/// **The strongest field on every square, in one pass.**
///
/// Reference: `map::field_at` picks the field with the highest **intensity** among those present (`field.cpp:36-46`), and the text window asks that question for every
/// square it draws. Asked per square it walked the whole field set once per square; asked once it walks it once, and a tie still goes to the later entity because the
/// comparison keeps what it has unless the new field is at least as strong.
#[must_use]
pub fn strongest_fields(
    world: &bevy_ecs::prelude::World,
) -> std::collections::BTreeMap<(i32, i32, i32), (cdda_core_types::field::FieldId, i32)> {
    let mut found: std::collections::BTreeMap<
        (i32, i32, i32),
        (cdda_core_types::field::FieldId, i32),
    > = std::collections::BTreeMap::new();
    let Some(mut query) = world.try_query::<(&cdda_sim::Position, &cdda_sim::Field)>() else {
        return found;
    };
    for (position, field) in query.iter(world) {
        let square = (position.x, position.y, position.z);
        let intensity = field.entry.intensity();
        let replace = found
            .get(&square)
            .is_none_or(|(_, strongest)| intensity >= *strongest);
        if replace {
            found.insert(square, (field.id, intensity));
        }
    }
    found
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod forest_region_tests {
    //! **The region's forest settings load from the real data**, which is what makes a forest tile generatable at all.

    #[test]
    fn the_region_data_carries_the_forest_settings() {
        let region = super::region_data().expect("the data tree is present");
        let forest = region.forest.expect("the region has forest settings");
        assert!(
            forest.biomes.contains_key("forest"),
            "plain woodland is a biome: {:?}",
            forest.biomes.keys().collect::<Vec<_>>()
        );
        assert_eq!(
            forest.biomes.len(),
            3,
            "the region's three forest biomes: {:?}",
            forest.biomes.keys().collect::<Vec<_>>()
        );
        assert!(
            forest.max_sparseness >= 3,
            "the densest forest is at least ordinary woodland: {}",
            forest.max_sparseness
        );
        assert!(!forest.palettes.is_empty(), "the palettes load beside it");
        assert!(
            !forest.default_groundcover.is_empty(),
            "the region has a default ground cover"
        );
    }

    /// **Every square of a drawn forest chunk has a terrain**, which is what the codes table is for: the picture showed a hole in
    /// the middle of a chunk while the table only knew the terrains a JSON mapgen names, and a forest names none of its own.
    #[test]
    fn a_forest_chunk_has_no_blank_square() {
        let picture = super::forest_picture(9).expect("seed nine has a forest tile");
        let terrain = picture.terrain.clone();
        let rows = picture.rows.clone();
        assert!(
            terrain.starts_with("forest"),
            "the tile is a forest: {terrain}"
        );
        assert_eq!(rows.len(), 24, "twenty-four rows");
        assert!(
            rows.iter().all(|row| row.chars().count() == 24),
            "twenty-four squares a row"
        );
        assert!(
            !rows.iter().any(|row| row.contains(' ')),
            "a square the terrain codes do not name: {rows:?}"
        );
        // **What it is made of**: every square counted, the ground cover on top, and the biome's layers actually drawing - a forest
        // with no tree or shrub in it is a feature pass that never fired.
        assert_eq!(
            picture
                .composition
                .iter()
                .map(|(_, count)| count)
                .sum::<usize>(),
            576,
            "every square is counted"
        );
        let top = picture.composition.first().expect("a chunk has terrain");
        assert!(
            top.0.starts_with("t_grass")
                || top.0.starts_with("t_dirt")
                || top.0.starts_with("t_forest"),
            "the most common terrain is the ground cover: {}",
            top.0
        );
        assert!(
            picture
                .composition
                .iter()
                .any(|(name, _)| name.starts_with("t_tree")
                    || name.starts_with("t_underbrush")
                    || name.starts_with("t_shrub")),
            "a forest grows something: {:?}",
            picture.composition
        );
        let kinds: std::collections::BTreeSet<char> =
            rows.iter().flat_map(|row| row.chars()).collect();
        assert!(
            kinds.len() >= 3,
            "a forest is more than one terrain: {kinds:?}"
        );
    }
}

/// A drawn forest chunk: its terrain, its rows of characters, and what it is made of.
pub struct ForestPicture {
    /// The overmap terrain the chunk was drawn for.
    pub terrain: String,
    /// One line per row, one character per square.
    pub rows: Vec<String>,
    /// How many squares each terrain holds, most common first.
    pub composition: Vec<(String, usize)>,
}

/// **A forest chunk from a generated world, drawn as a picture**: one line per row, one character per square.
///
/// This is the builtin generator at its own scale rather than an assertion's: twenty-four rows of terrain codes, the ground cover with its
/// trees standing in it. A chunk of one character is a generator that resolved no palette; a chunk of many is the forest the data describes.
#[must_use]
pub fn forest_picture(seed: u32) -> Option<ForestPicture> {
    let mut made = generate_world(seed);
    let tile = made
        .tiles()
        .into_iter()
        .find(|((_, _), terrain)| terrain.starts_with("forest"))
        .map(|(at, _)| at)?;
    let (terrain, written) = build_chunk(&mut made, tile);
    let terrain = terrain?;
    if written.unwrap_or(0) == 0 {
        return None;
    }
    let mut rows = Vec::with_capacity(24);
    // **What the chunk is made of**, by the loader's own names: a picture says the ground is varied, a count says what it is varied
    // with - and a forest whose trees are all one terrain is a palette that resolved to its first entry.
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for y in 0..24 {
        let mut line = String::with_capacity(24);
        for x in 0..24 {
            let drawn = match cdda_sim::square::terrain_at(&made.world, (x, y, 0)) {
                Some(code) => char::from(b'a' + u8::try_from(code % 26).unwrap_or(0)),
                None => ' ',
            };
            line.push(drawn);
            if let Some(name) = cdda_sim::square::terrain_id_at(&made.world, (x, y, 0)) {
                *counts.entry(name).or_insert(0) += 1;
            }
        }
        rows.push(line);
    }
    let mut composition: Vec<(String, usize)> = counts.into_iter().collect();
    composition.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    Some(ForestPicture {
        terrain,
        rows,
        composition,
    })
}

/// **The character modifiers**, so a rule that asks what a heavy coat does to a dodge asks the figure the data defines rather than a constant in the code.
///
/// Reference: `character_modifier` (`src/character_modifier.cpp:103-150`), loaded from `data/json/character_modifiers.json`. Read from the oracle's dump
/// (`corpus/character-modifiers.json`), because these are balance numbers: a mod may change them, and a transcribed copy would be a second answer that drifts.
pub fn install_character_modifiers(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = std::fs::read(root.join("character-modifiers.json")).ok()?;
    let value = cdda_json::parse(&text).ok()?;
    let modifiers = cdda_content::character_modifiers::load_dump(&value).ok()?;
    let count = modifiers.len();
    cdda_sim::character_modifiers::set_character_modifiers(world, &modifiers);
    Some(count)
}

/// **The mutation data**, so the turn can ask what a survivor's traits do without the caller carrying a table.
///
/// Reference: `mutation_branch` (`src/mutation.h:331-335`) as the enchantment cache reads it (`magic_enchantment.cpp:1396-1400`). Read from the oracle's dump
/// (`corpus/mutations.json`), which already carries each branch's `enchant_values` - the FLEET trait is `MOVECOST_FLATGROUND_MOD multiply -0.15`, and that one number is
/// the difference between a step costing 85 and 100.
pub fn install_mutations(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = std::fs::read(root.join("mutations.json")).ok()?;
    let value = cdda_json::parse(&text).ok()?;
    let (table, count) = cdda_content::mutations::from_dump(&value)?;
    let categories = std::fs::read(root.join("mutation-categories.json"))
        .ok()
        .and_then(|text| cdda_json::parse(&text).ok())
        .and_then(|value| cdda_content::mutations::categories_from_dump(&value))
        .map_or_else(
            cdda_content::mutations::Categories::default,
            |(table, _)| table,
        );
    cdda_sim::mutation_data::install(world, table, categories);
    Some(count)
}

/// **The movement modes**, so a step knows whether it is walked, run, crouched or crawled.
///
/// Reference: `move_mode` (`src/move_mode.h:35-110`) from `data/json/move_modes.json`. Four rows, and their numbers are balance: running halves the price of a
/// square and burns seven times the stamina, crouching doubles it and halves the noise.
pub fn install_move_modes(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = std::fs::read(root.join("move-modes.json")).ok()?;
    let value = cdda_json::parse(&text).ok()?;
    let modes = cdda_content::move_modes::load_dump(&value).ok()?;
    let count = modes.len();
    cdda_sim::move_modes::set_move_modes(world, &modes);
    Some(count)
}
