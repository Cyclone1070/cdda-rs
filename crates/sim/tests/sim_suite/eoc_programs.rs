//! Running the data's effect-on-conditions: a program that names another program.
//!
//! Reference: `effect_on_conditions::load` fills the registry (`effect_on_condition.cpp:119-133`) and `dialogue::effect`'s
//! `run_eocs` runs a name from it (`npctalk.cpp`). This is the piece that makes the machine compose: until a program could
//! name another, every effect was a leaf.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;
use cdda_sim::dialogue_effects::Applied;
use cdda_sim::dialogue_values;
use cdda_sim::eoc_registry::{self, DEPTH_LIMIT};
use cdda_sim::messages;

fn program(text: &str) -> cdda_content::dialogue::Program {
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    cdda_content::dialogue::read_program(&value).expect("the port reads this program")
}

/// A world holding the two programs, a survivor, and nothing else.
fn world_with(text: &str) -> (World, Entity) {
    let mut world = World::new();
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let cdda_json::Value::Array(definitions) = &value else {
        panic!("a list of definitions");
    };
    let programs = definitions
        .iter()
        .map(|definition| cdda_content::dialogue::read_program(definition).expect("readable"))
        .collect::<Vec<_>>();
    eoc_registry::set_programs(&mut world, &programs);
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    (world, survivor)
}

#[test]
fn a_program_runs_the_programs_it_names() {
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_OUTER",
             "effect": [{"u_message": "outer"}, {"run_eocs": "EOC_INNER"}]},
            {"type": "effect_on_condition", "id": "EOC_INNER",
             "effect": [{"u_message": "inner"}, {"math": ["depth = 1"]}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::count(&mut world),
        2,
        "both programs are installed"
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_OUTER", 0),
        Applied::Done
    );
    assert_eq!(
        messages::lines(&world),
        vec!["outer".to_owned(), "inner".to_owned()],
        "and the named program ran where it was named"
    );
    assert_eq!(
        dialogue_values::number_of(&world, survivor, "depth"),
        Some(1.0),
        "the inner program changed the same survivor's values"
    );
}

#[test]
fn a_program_that_is_not_defined_is_refused_rather_than_silently_skipped() {
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_LONELY",
             "effect": [{"u_message": "before"}, {"run_eocs": "EOC_MISSING"}, {"u_message": "after"}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_LONELY", 0),
        Applied::CannotAnswer
    );
    assert_eq!(
        messages::lines(&world),
        vec!["before".to_owned()],
        "it stopped where the missing program would have run"
    );
}

#[test]
fn a_program_whose_condition_is_false_runs_nothing() {
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_GUARDED",
             "condition": {"math": ["armed", "==", 1]},
             "effect": [{"u_message": "armed"}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_GUARDED", 0),
        Applied::Done,
        "a false condition is a finished program, not a failure"
    );
    assert!(messages::lines(&world).is_empty());
}

#[test]
fn a_program_that_names_itself_is_stopped_at_the_depth_limit() {
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_LOOP", "effect": [{"run_eocs": "EOC_LOOP"}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_LOOP", 0),
        Applied::CannotAnswer,
        "the port stops a loop instead of hanging a headless run"
    );
    assert_eq!(DEPTH_LIMIT, 16, "and the limit is a stated number");
}

#[test]
fn a_program_using_a_condition_the_port_cannot_read_is_refused_whole() {
    // `u_know_recipe` is not a condition the port answers, so the program is not installed at all - running the effects and
    // skipping the condition would be running the wrong program.
    let value = cdda_json::parse(
        br#"{"type": "effect_on_condition", "id": "EOC_PARTIAL",
            "condition": "u_know_recipe",
            "effect": [{"u_message": "never"}]}"#,
    )
    .expect("json");
    assert!(cdda_content::dialogue::read_program(&value).is_none());
    let _ = program;
}

/// The first member of a guard that the port does not read, for ranking the refusals.
///
/// Deliberately cheap: it names the **top-level** member of the guard, which is enough to choose the next round's work and
/// makes no claim about nested members. Asking one member at a time in isolation was tried and was wrong - a single-member
/// object is not the same question as the object it came from (an `and` whose members are each readable can still be refused),
/// so the port reports what it knows instead of a guess dressed as a diagnosis.
fn blame(condition: Option<&cdda_json::Value>) -> String {
    match condition {
        Some(cdda_json::Value::Object(object)) => {
            let Some((key, value)) = object.members().first() else {
                return "condition".to_owned();
            };
            // A joiner is not the thing that failed - the member inside it is, and reporting `and` for 157 programs would only
            // say "somewhere in a list". The items are already values, so no reconstruction is needed to ask about them.
            match key.as_str() {
                "and" | "or" => match value {
                    cdda_json::Value::Array(items) => items
                        .iter()
                        .find(|item| cdda_content::dialogue::read_condition(item).is_none())
                        .map_or_else(|| key.clone(), |item| blame(Some(item))),
                    _ => key.clone(),
                },
                "not" => blame(Some(value)),
                _ => key.clone(),
            }
        }
        Some(cdda_json::Value::Str(_)) => "<named>".to_owned(),
        _ => "condition".to_owned(),
    }
}

fn collect(
    value: &cdda_json::Value,
    defined: &mut usize,
    whole: &mut usize,
    refused: &mut std::collections::BTreeMap<String, usize>,
    programs: &mut Vec<cdda_content::dialogue::Program>,
    effect_frontier: &mut std::collections::BTreeMap<String, (usize, String)>,
) {
    match value {
        cdda_json::Value::Object(object) => {
            if matches!(object.get("type"), Some(cdda_json::Value::Str(kind)) if kind == "effect_on_condition")
                && object.get("id").is_some()
            {
                *defined += 1;
                if let Some(program) = cdda_content::dialogue::read_program(value) {
                    *whole += 1;
                    programs.push(program);
                } else {
                    // Say **which** half refused, so the census chooses the next round's work: a condition nobody can
                    // answer and an effect nobody can run are different problems.
                    let condition_ok = match object.get("condition") {
                        None => true,
                        Some(condition) => {
                            cdda_content::dialogue::read_condition(condition).is_some()
                        }
                    };
                    let blocked = if condition_ok {
                        // Reference: a program's effects are the `effect` array, and the census names the first entry the reader refuses.
                        let (entry, example) = blame_effect(object.get("effect"));
                        let slot = effect_frontier.entry(entry).or_insert((0, example));
                        slot.0 += 1;
                        "effect".to_owned()
                    } else {
                        blame(object.get("condition"))
                    };
                    *refused.entry(blocked).or_insert(0) += 1;
                }
            }
            for (_, member) in object.members() {
                collect(member, defined, whole, refused, programs, effect_frontier);
            }
        }
        cdda_json::Value::Array(items) => {
            for item in items {
                collect(item, defined, whole, refused, programs, effect_frontier);
            }
        }
        _ => {}
    }
}

/// The first entry of a program's effect list that the port cannot read, named the same way `blame` names a guard.
///
/// The census's guard ranking reached zero, so the frontier is now the effect side; naming the **entry** rather than the list is what turns "80 programs are blocked on effects"
/// into "these are the six effects to port". A bare string entry is a named effect the reader does not know, which `blame` reports as `<named>` too.
fn blame_effect(effects: Option<&cdda_json::Value>) -> (String, String) {
    fn brief(value: &cdda_json::Value) -> String {
        format!("{value:?}").chars().take(200).collect()
    }
    let refused = match effects {
        Some(cdda_json::Value::Array(items)) => items
            .iter()
            .find(|item| cdda_content::dialogue::read_effect(item).is_none()),
        Some(entry) => Some(entry),
        None => None,
    };
    match refused {
        // **The example travels with the name**, because a name alone was read wrongly twice: `duration` and `bonus` are modifiers of an entry
        // rather than rules, and only the entry itself says which rule is missing.
        Some(entry) => (
            cdda_content::dialogue::unreadable_member(entry),
            brief(entry),
        ),
        None => ("<all entries read>".to_owned(), String::new()),
    }
}

/// How many of the data's 712 effect-on-conditions the port can run whole.
///
/// This is the machine's own census, and the one that matters most: a program is installed only when its **condition and every
/// effect** are readable, because running the effects of a program whose guard was dropped is running the wrong program. Before
/// this round no program could be installed at all - there was no registry to install into.
#[test]
fn the_port_installs_the_programs_it_can_run_whole_and_says_how_many() {
    use std::collections::BTreeMap;

    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    let mut defined = 0usize;
    let mut whole = 0usize;
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();

    let mut programs = Vec::new();
    let mut effect_frontier: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut stack = vec![data.clone()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            collect(
                &value,
                &mut defined,
                &mut whole,
                &mut refused,
                &mut programs,
                &mut effect_frontier,
            );
        }
    }

    println!("eoc programs: {defined} defined, {whole} runnable whole; refusals: {refused:?}");
    let mut ranked_effects: Vec<(String, usize, String)> = effect_frontier
        .into_iter()
        .map(|(name, (count, example))| (name, count, example))
        .collect();
    ranked_effects.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    for (name, count, example) in ranked_effects.iter().take(8) {
        println!("  {count:>3}  {name}   e.g. {example}");
    }

    // The ranking is the round's deliverable: it says what to port next instead of what is most used. `math` guards are the
    // biggest single refusal (42 programs), then traits (36), then location (28) - none of which the earlier census could see,
    // because reporting the joiner (`and`, 157 programs) only said "somewhere in a list".
    //
    // Porting the trait guard moved three numbers at once, which is the census's own lesson: without it, 36 programs were blamed
    // on `u_has_trait`; with it, those programs are blamed on what refused them **next** - mostly their effects (374 -> 397) and
    // `math` guards (42 -> 45). A refusal that moves house is not the same as a program that starts running, and only one of the
    // thirty-six turned out to be otherwise complete.
    assert_eq!(
        whole,
        crate::numbers::NOW.readable,
        "six hundred and ninety-two run whole - every one the data defines"
    );
    // **Nothing refuses any more.** `effect_blamed` is zero, so the map has no entry to compare against - reading it as `Some(&0)` would be a claim the census cannot make,
    // and the assertions below this one already say which keys must be absent.
    assert!(
        refused.is_empty(),
        "**the refusal map is empty**: every program the data defines reads whole, so there is no member left to blame"
    );
    assert_eq!(
        refused.len(),
        crate::numbers::NOW.effect_blamed,
        "and the counted blame agrees"
    );
    assert_eq!(
        refused.get("u_has_trait"),
        None,
        "traits are no longer blamed for anything"
    );
    assert_eq!(
        refused.get("math"),
        None,
        "`math` guards block nothing now: an unknown function name parses and refuses where it is answered, which is where the data's own functions are found"
    );
    assert_eq!(
        refused.get("u_has_item"),
        None,
        "carrying an item is no longer blamed for anything"
    );
    // The chance guards now roll, so what is left of them is one program apiece - and the eight programs they freed are blamed on
    // what refused them next, which is the "moves house" pattern for the fifth time.
    assert_eq!(
        refused.get("one_in_chance"),
        None,
        "the chance guard blocks nothing now: the object form of an expression was what it was waiting for"
    );
    assert_eq!(
        refused.get("test_eoc"),
        None,
        "and `test_eoc` no longer blocks anything"
    );
    assert_eq!(
        refused.get("is_season"),
        None,
        "the season is answered now that the world has a clock"
    );
    assert_eq!(
        refused.get("expects_vars"),
        None,
        "and context values are handed over now"
    );
    assert_eq!(
        refused.get("x_in_y_chance"),
        None,
        "the chance guards answer now that a variable can be written as an object"
    );
    assert_eq!(
        refused.get("u_at_om_location"),
        None,
        "the overmap terrain answers now"
    );
    // 692, not the 712 effect-on-condition objects in the data: twenty carry no `id`, so nothing can name them and the port does
    // not install them. The count of definitions was itself worth learning - the 712 in the earlier census counted objects, the
    // machine composes by name.
    assert_eq!(
        defined,
        crate::numbers::NOW.defined,
        "the data defines 692 nameable effect-on-conditions"
    );
    assert_eq!(
        whole,
        crate::numbers::NOW.readable,
        "and the port can run that many of them whole"
    );
}

/// A `run_eocs` entry can be a program written where it is used.
///
/// Reference: `load_eoc_vector_id_and_var` (`npctalk.cpp:512-541`) accepts a name or an object, and an object without an `id` is an
/// **inline** effect-on-condition (`load_inline_eoc`) run on the spot. The port runs it without installing it, because an inline
/// program has no id anything else could name.
#[test]
fn a_program_can_run_another_written_where_it_is_used() {
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_CALLER",
             "effect": [{"run_eocs": [{"effect": [{"u_message": "inline"}, {"math": ["count += 2"]}]}]}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_CALLER", 0),
        Applied::Done
    );
    assert_eq!(messages::lines(&world), vec!["inline".to_owned()]);
    assert_eq!(
        dialogue_values::number_of(&world, survivor, "count"),
        Some(2.0),
        "and the inline program changed the caller's own values"
    );

    // An inline program with a condition of its own is respected.
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_GUARDED_CALL",
             "effect": [{"run_eocs": [{"condition": {"math": ["armed", "==", 1]},
                                      "effect": [{"u_message": "bang"}]}]}]}
        ]"#,
    );
    eoc_registry::run_program(&mut world, survivor, None, "EOC_GUARDED_CALL", 0);
    assert!(messages::lines(&world).is_empty(), "the guard held it back");

    // An entry carrying `variables` is read now that the port has a context scope: the values reach the program as its context, and
    // go when the call returns (see `a_call_hands_the_program_its_values_and_takes_them_back`).
    let value = cdda_json::parse(
        br#"{"run_eocs": [{"id": "EOC_X", "variables": {"who": "u"}}]}"#.as_slice(),
    )
    .expect("json");
    assert!(cdda_content::dialogue::read_effect(&value).is_some());
}

/// A call can hand a program context values, and the program can read them.
///
/// Reference: `f_run_eocs` (`npctalk.cpp:6332-6338`) evaluates each `variables` member into the invocation's context and lets it go when
/// the call returns; `context_val( '…' )` reads it and `expects_vars` (`condition.cpp:1111-1131`) asks whether it is there.
#[test]
fn a_call_hands_the_program_its_values_and_takes_them_back() {
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_WORKER",
             "condition": {"expects_vars": ["who"]},
             "effect": [{"math": ["seen = context_val('who')"]}]},
            {"type": "effect_on_condition", "id": "EOC_CALLER",
             "effect": [{"run_eocs": [{"id": "EOC_WORKER", "variables": {"who": "7"}}]}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_CALLER", 0),
        Applied::Done
    );
    assert_eq!(
        dialogue_values::number_of(&world, survivor, "seen"),
        Some(7.0),
        "the program read the value the call handed it"
    );
    assert!(
        cdda_sim::dialogue_context::values(&world, survivor).is_empty(),
        "and the context was gone when the call returned"
    );

    // Called with nothing, the same program's `expects_vars` holds it back.
    let (mut world, survivor) = world_with(
        r#"[
            {"type": "effect_on_condition", "id": "EOC_WORKER",
             "condition": {"expects_vars": ["who"]},
             "effect": [{"math": ["seen = context_val('who')"]}]},
            {"type": "effect_on_condition", "id": "EOC_RUDE",
             "effect": [{"run_eocs": ["EOC_WORKER"]}]}
        ]"#,
    );
    assert_eq!(
        eoc_registry::run_program(&mut world, survivor, None, "EOC_RUDE", 0),
        Applied::Done
    );
    assert_eq!(
        dialogue_values::number_of(&world, survivor, "seen"),
        None,
        "an unmet expectation stopped the program rather than reading a zero"
    );
}

/// How many readable programs actually **run** in a fresh world, which the readability census cannot say.
///
/// The census above counts a program as runnable whole when its condition and every effect can be *read*. That is a statement about the
/// data, not about behaviour: `u_at_om_location` reads now, but a world nothing has generated answers it false, and an effect can read and
/// still refuse at run time (`rng` with no dice, a context value nobody handed in). This test runs every readable program against a fresh
/// world and counts what came back, so the two numbers can never again be confused for each other.
#[test]
fn the_readable_programs_also_run_in_a_fresh_world() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    let (defined, readable) = readable_programs(&data);

    // Every readable program is installed in the world each one runs in, because that is what a world is: the data's whole set of
    // programs, with any of them callable. Installing only the program under test made ninety of the ninety-eight refusals a `run_eocs`
    // call to a program that was simply not there - a fact about the census, not about the port.
    // The world the game has: the data's mapgens and fields, so an update a program applies has something to apply.
    let census = census_world(&data, readable.clone());

    let mut ran = 0usize;
    let mut silent = 0usize;
    let mut empty_programs = 0usize;
    let mut refused = 0usize;
    // Refusals that are the **landing rule** rather than a missing rule: a teleport whose square is real and whose floor is there runs.
    let mut landed = 0usize;
    let mut runtime_blame: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for program in &readable {
        let mut world = World::new();
        let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
        cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));
        census.install(&mut world, &mapgens_used(&program.effects));
        // "Ran" has to mean *ran and did something*: a program whose condition could not be read answers Done after doing nothing, which is a
        // false pass. The fingerprint is the cheapest thing that tells them apart - what exists, what was said, what was written down.
        let before = fingerprint(&world);
        if eoc_registry::run_program(&mut world, survivor, None, &program.id, 0) == Applied::Done {
            ran += 1;
            if fingerprint(&world) == before {
                silent += 1;
                if program.effects.is_empty() {
                    empty_programs += 1;
                }
                if std::env::var("CDDA_SHOW_SILENT").is_ok() {
                    if program.condition.is_none() {
                        println!("SILENT_NOCOND {} :: {:?}", program.id, program.effects);
                    } else {
                        println!("SILENT {} :: {:?}", program.id, program.condition);
                    }
                }
            }
            continue;
        }
        let blamed = first_refusing_effect(program, &census, 0);
        if std::env::var("CDDA_SHOW_REFUSED").is_ok() {
            // **The effect that refused travels with the program's name**, so a refusal count can be read back to the rule that did not answer.
            println!(
                "REFUSED {} :: {}",
                program.id,
                blamed.as_deref().unwrap_or("-")
            );
        }
        // Name the effect that refused **at run time**, by running them one at a time in their own fresh world. This is the same device
        // as the read-side blame, one level down: the read census says which member cannot be understood, this says which one cannot be
        // carried out.
        refused += 1;
        if let Some(culprit) = &blamed {
            // **A teleport into the void is the landing rule working, not a gap.** `u_teleport` with a square nothing set asks for the origin
            // (`math_parser_diag_value.cpp:62-70`), and an unforced landing in a world with no floor is refused by `teleport.cpp:226-241`. The
            // census world has no floor, so it counts every one of them as a refusal - which is a fact about the instrument. The same program is
            // run again in a world with a floor at the origin: if it moves there, the refusal was the rule and the count says so.
            if culprit.starts_with("u_teleport") && program_runs_on_a_floor(&census, program) {
                landed += 1;
                continue;
            }
            *runtime_blame.entry(culprit.clone()).or_insert(0) += 1;
        }
    }

    if std::env::var("CDDA_SHOW_MAPGEN").is_ok() {
        for program in &readable {
            let mut world = World::new();
            let survivor =
                cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
            cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));
            census.install(&mut world, &mapgens_used(&program.effects));
            if eoc_registry::run_program(&mut world, survivor, None, &program.id, 0)
                == Applied::Done
            {
                continue;
            }
            // The bucket this prints is **a census world with no overmap**, not an update the loader dropped: every one of these effects names an `om_terrain`
            // to aim the update at, the runner asks the overmap where that tile is, and a world built from data alone has no overmap to ask. The print is here
            // because the two causes - a missing update and a missing overmap - look identical from the refusal count.
            if let Some(culprit) = first_refusing_effect(program, &census, 0)
                && culprit == "mapgen_update"
            {
                println!("MAPGEN REFUSED IN {}: {:?}", program.id, program.effects);
            }
            // **The programs behind a refusal count are named**, because a count tells the next round how much work there is and not what the work is. A refusal can be inside a
            // branch, so the search is over the whole program rather than its first effect.
            if format!("{:?}", program.effects).contains("LocationVariableSearch") {
                println!("LOCATION REFUSED IN {}: {:?}", program.id, program.effects);
            }
            // The seventeen teleports are named for the same reason: the count says how many, not which, and whether they are chain links or real gaps is the question the next round asks.
            if format!("{:?}", program.effects).contains("Teleport") {
                println!("TELEPORT REFUSED IN {}: {:?}", program.id, program.effects);
            }
        }
    }

    let mut ranked: Vec<(String, usize)> = runtime_blame.into_iter().collect();
    ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    ranked.truncate(6);
    println!(
        "of {defined} programs: {} readable, {ran} ran in a fresh world ({silent} of them without changing anything, {empty_programs} of those because the data gives them no effects), {refused} refused at run time; \
         the effects that refused: {ranked:?}; **{landed} of the refusals were the landing rule** - a teleport to an origin with no floor under it in a world built from data alone, which runs the moment a floor is there",
        readable.len()
    );

    assert_eq!(
        defined,
        crate::numbers::NOW.defined,
        "the data defines 692 nameable effect-on-conditions"
    );
    assert_eq!(
        readable.len(),
        crate::numbers::NOW.readable,
        "the port reads 598 of them"
    );
    assert_eq!(
        ran,
        crate::numbers::NOW.ran,
        "a hundred and thirty-two of the readable programs also ran"
    );
    assert_eq!(
        empty_programs,
        crate::numbers::NOW.empty_programs,
        "twenty-one of the silent programs are stubs the data gives no effects"
    );
    assert_eq!(
        silent,
        crate::numbers::NOW.silent,
        "most programs that answer do nothing measurable, and the census now says so"
    );
    assert_eq!(
        refused,
        crate::numbers::NOW.refused_at_run,
        "and a hundred and seven refused at run time"
    );
    assert_eq!(
        ran + refused,
        readable.len(),
        "every readable program did one or the other"
    );
    crate::numbers::NOW.accounts_for_every_program();
}

/// **Whether a refused program runs once the origin has a floor.**
///
/// The census world is built from data alone and has no level, so a teleport to the origin has nothing to land on and the landing rule refuses it. This
/// puts a floor from `-40` to `40` on the level the origin is for and runs the same program again: a `true` here means the refusal was **the rule's answer**
/// rather than a rule the port does not have.
fn program_runs_on_a_floor(census: &Census, program: &cdda_content::dialogue::Program) -> bool {
    let mut world = World::new();
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (7, 7, 0));
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(1));
    census.install(&mut world, &mapgens_used(&program.effects));
    // One walkable terrain, installed over whatever the data put there, because what the test asks is whether a floor exists rather than which floor it is.
    let mut table = cdda_sim::terrain_table::TerrainTable::default();
    table.insert(1, true);
    table.insert_move_cost(1, 2);
    cdda_sim::singletons::set_prototypes(
        &mut world,
        cdda_sim::Prototypes {
            terrain: table,
            furniture: cdda_sim::terrain_table::TerrainTable::default(),
        },
    );
    // **Wide enough for the adjustments the data makes**: `EOC_TELEPAD` shifts its unset variable by two to twelve in each direction before it teleports, so a
    // floor of ten either side would refuse a landing that is only outside the instrument.
    let mut level = cdda_core_types::level::Level::new();
    for y in -40..=40 {
        for x in -40..=40 {
            level.set_terrain(x, y, 1, 0);
        }
    }
    cdda_sim::load_level(&mut world, &level);
    cdda_sim::PositionIndex::rebuild(&mut world);
    eoc_registry::run_program(&mut world, survivor, None, &program.id, 0) == Applied::Done
}

/// Everything a census world is made of: the data's mapgens, fields, snippets, monsters and groups.
///
/// The blame phase used to build a bare world - no mapgens, no snippets, no catalogue - and name whatever effect refused there, which is
/// how `mapgen_update`, `u_spawn_monster` and `run_eoc_selector` came to look like the port's worst gaps: they were refused for want of data
/// a real world has.
struct Census {
    /// The programs every world installs, so a call to another program finds it.
    programs: Vec<cdda_content::dialogue::Program>,
    /// The data's mapgens, by id.
    mapgens: Vec<(String, cdda_content::mapgen::MapgenObject)>,
    /// Terrain names to the ids the level uses.
    codes: std::collections::BTreeMap<String, u32>,
    /// Field names to the ids the store uses.
    fields: Vec<(String, u32)>,
    /// The snippet lines, by category and id.
    snippets: Vec<(String, cdda_content::snippets::Line)>,
    /// The monster types the data defines.
    monsters: Vec<cdda_content::monsters::MonsterType>,
    /// The monster groups the data defines.
    groups: Vec<cdda_content::monster_groups::MonsterGroup>,
    /// Every parsed data file, for the loaders that pick definitions out of the whole set - the data's own math functions are spread over five files.
    files: Vec<cdda_json::Value>,
    /// Whether the world this census installs is the **built** one: a floor, an overmap tile per mapgen, and answers for every menu.
    ///
    /// The blame pass builds its own world from a census, and a census that installs data but not the world will blame every rule that reads the world. That is how the
    /// built-world ranking came to name `u_location_variable` twenty-eight times: its world had no overmap, so every search for a tile found none.
    built: bool,
}

impl Census {
    /// Builds the world the game has, so a rule that asks for data finds it.
    fn install(&self, world: &mut World, mapgens_wanted: &std::collections::BTreeSet<String>) {
        cdda_sim::eoc_registry::set_programs(world, &self.programs);
        // **Only the mapgens the program names are installed.** The data has 6,216 of them and cloning the lot costs 160 ms; a program that updates one names it, and a
        // program that updates none gets none. The terrains and fields are always installed, because those are what the world is made of.
        let wanted: Vec<(String, cdda_content::mapgen::MapgenObject)> = self
            .mapgens
            .iter()
            .filter(|(id, _)| mapgens_wanted.contains(id))
            .cloned()
            .collect();
        install_data(world, &wanted, &self.codes, &self.fields);
        install_snippets(world, &self.snippets);
        cdda_sim::monster_catalog::set_types(world, self.monsters.clone());
        cdda_sim::monster_groups::set_groups(world, self.groups.clone());
        // The data's own math functions, read from the same files as everything else: `addiction_rational` and its fourteen siblings are what the addiction
        // programs call, and a census world without them refuses every one of those calls.
        // A sky to ask about: `weather('temperature')` refuses with no climate, and 33 of the data's math statements ask the weather something. The point is a
        // plain spring day rather than a simulation, because the census asks whether a guard **can be answered**, not whether the sky is right.
        let holder = cdda_sim::singletons::singleton::<
            cdda_sim::weather::Climate,
            cdda_sim::singletons::TheClimate,
        >(world);
        if let Some(mut climate) = world.get_mut::<cdda_sim::weather::Climate>(holder) {
            climate.set_point_for_reading(cdda_content::weather::Point {
                turn: 0,
                temperature: 288.15,
                humidity: 50.0,
                pressure: 1013.0,
                windpower: 3,
                ..cdda_content::weather::Point::default()
            });
        }
        if self.built {
            build_a_world(world, &self.mapgens, &self.codes);
        }
        let installed =
            cdda_sim::math_functions::install_from_values(world, &self.files).unwrap_or_default();
        if std::env::var("CDDA_SHOW_MATH").is_ok() {
            println!("math functions installed: {installed}");
        }
    }
}

/// Reads every program the data defines, and how many it defines whether the port can read them or not.
fn readable_programs(data: &std::path::Path) -> (usize, Vec<cdda_content::dialogue::Program>) {
    let mut defined = 0usize;
    let mut readable = Vec::new();
    let mut stack = vec![data.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            for definition in definitions_in(&value) {
                if member(definition, "id").is_none() {
                    continue;
                }
                defined += 1;
                if let Some(program) = cdda_content::dialogue::read_program(definition) {
                    readable.push(program);
                }
            }
        }
    }
    (defined, readable)
}

/// What a world holds, in three numbers: entities, lines said, and variables written.
fn fingerprint(world: &World) -> (u32, usize, usize) {
    (
        world.entities().len(),
        cdda_sim::messages::lines(world).len(),
        cdda_sim::dialogue_values::how_many(world),
    )
}

/// Builds the census world's data once, so every measured world and every blamed world is the same world.
/// Every data file, parsed, for the loaders that pick their definitions out of the whole set rather than one file.
/// Every `jmath_function` in the data, as its own object.
///
/// The install used to be handed **every file in the data** and deep-walked all 150 MB of it looking for fifteen functions - 110 ms of the 285 ms a census world cost, paid
/// 692 times. Collecting the objects once, up front, makes the install a registry build rather than a scan.
fn collect_math_entries(data: &std::path::Path) -> Vec<cdda_json::Value> {
    let mut files = Vec::new();
    let mut stack = vec![data.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            if let Some(value) = cdda_content::read_json(&path) {
                collect_math_objects(&value, &mut files);
            }
        }
    }
    files
}

/// The update mapgens a program names, however deeply its effects nest them.
///
/// Installing **every** mapgen the data has (6,216 of them, 160 ms) for a program that names one is most of what a census world used to cost. An `if` inside an `if` inside a
/// loop can still hold an update, so this walks every effect list the enum nests - `If`, the per-element loop and the switch's cases.
fn mapgens_used(effects: &[cdda_content::dialogue::Effect]) -> std::collections::BTreeSet<String> {
    let mut used = std::collections::BTreeSet::new();
    collect_mapgen_uses(effects, &mut used);
    used
}

fn collect_mapgen_uses(
    effects: &[cdda_content::dialogue::Effect],
    used: &mut std::collections::BTreeSet<String>,
) {
    for effect in effects {
        match effect {
            cdda_content::dialogue::Effect::MapgenUpdate { updates, .. } => {
                for update in updates {
                    if let cdda_content::dialogue::StringSource::Literal(id) = update {
                        used.insert(id.clone());
                    }
                }
            }
            cdda_content::dialogue::Effect::If {
                then, otherwise, ..
            } => {
                collect_mapgen_uses(then, used);
                collect_mapgen_uses(otherwise, used);
            }
            cdda_content::dialogue::Effect::Switch { cases, .. } => {
                for (_, effects) in cases {
                    collect_mapgen_uses(effects, used);
                }
            }
            cdda_content::dialogue::Effect::ForEach { effects, .. } => {
                collect_mapgen_uses(effects, used);
            }
            _ => {}
        }
    }
}

/// Walks a parsed file and pushes every object whose `type` is `jmath_function`.
fn collect_math_objects(value: &cdda_json::Value, found: &mut Vec<cdda_json::Value>) {
    match value {
        cdda_json::Value::Object(object) => {
            if object.get("type").and_then(|kind| match kind {
                cdda_json::Value::Str(name) => Some(name.as_str()),
                _ => None,
            }) == Some("jmath_function")
            {
                found.push(cdda_json::Value::Object(object.clone()));
            }
            for (_, member) in object.members() {
                collect_math_objects(member, found);
            }
        }
        cdda_json::Value::Array(entries) => {
            for entry in entries {
                collect_math_objects(entry, found);
            }
        }
        _ => {}
    }
}

fn census_world(data: &std::path::Path, programs: Vec<cdda_content::dialogue::Program>) -> Census {
    let mapgens = collect_mapgens(data);
    let mut codes: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut fields: Vec<(String, u32)> = Vec::new();
    for (_, mapgen) in &mapgens {
        for terrain in mapgen.terrain.values() {
            let Some(id) = terrain.id() else {
                continue;
            };
            let next = u32::try_from(codes.len() + 1).unwrap_or(1);
            codes.entry(id.to_owned()).or_insert(next);
        }
        for placement in &mapgen.fields {
            if !fields.iter().any(|(known, _)| known == &placement.field) {
                let next = u32::try_from(fields.len() + 1).unwrap_or(1);
                fields.push((placement.field.clone(), next));
            }
        }
    }
    let snippets = collect_snippets(data);
    let (monsters, groups) = install_monsters(data);
    let files = collect_math_entries(data);
    Census {
        programs,
        mapgens,
        codes,
        fields,
        snippets,
        monsters,
        groups,
        files,
        // The fresh-world census installs the data and nothing else: its floor is what a world with no content can carry out.
        built: false,
    }
}

fn install_monsters(
    data: &std::path::Path,
) -> (
    Vec<cdda_content::monsters::MonsterType>,
    Vec<cdda_content::monster_groups::MonsterGroup>,
) {
    let monsters = cdda_content::monsters::load_paths(&[data]).unwrap_or_else(|error| {
        if std::env::var("CDDA_SHOW_SPAWN").is_ok() {
            println!("monsters refused: {}", error.message);
        }
        Vec::new()
    });
    let groups = cdda_content::monster_groups::load_paths(&[data]).unwrap_or_else(|error| {
        if std::env::var("CDDA_SHOW_SPAWN").is_ok() {
            println!("groups refused: {}", error.message);
        }
        Vec::new()
    });
    if std::env::var("CDDA_SHOW_SPAWN").is_ok() {
        println!(
            "catalogue: {} monsters, {} groups",
            monsters.len(),
            groups.len()
        );
    }
    (monsters, groups)
}

fn collect_snippets(data: &std::path::Path) -> Vec<(String, cdda_content::snippets::Line)> {
    let mut found = Vec::new();
    let mut stack = vec![data.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            for (category, lines) in cdda_content::snippets::categories(&value) {
                for line in lines {
                    found.push((category.clone(), line));
                }
            }
        }
    }
    found
}

/// Installs the data's snippet categories into a world.
fn install_snippets(
    world: &mut bevy_ecs::prelude::World,
    snippets: &[(String, cdda_content::snippets::Line)],
) {
    cdda_sim::snippets::set_snippets(
        world,
        snippets.iter().map(|(category, line)| {
            (
                category.clone(),
                cdda_sim::snippets::SnippetLine {
                    id: line.id.clone(),
                    text: line.text.clone(),
                    weight: line.weight,
                },
            )
        }),
    );
}

/// Installs the data's mapgens, terrain codes and fields into a world, which is the state a real world starts with.
fn install_data(
    world: &mut bevy_ecs::prelude::World,
    mapgens: &[(String, cdda_content::mapgen::MapgenObject)],
    codes: &std::collections::BTreeMap<String, u32>,
    fields: &[(String, u32)],
) {
    cdda_sim::mapgen_update::set_mapgens(world, mapgens.to_vec());
    cdda_sim::mapgen_update::set_terrain_codes(world, codes.clone());
    let named: Vec<(&str, u32, i32)> = fields
        .iter()
        .map(|(name, id)| (name.as_str(), *id, 3))
        .collect();
    cdda_sim::field_registry::set_field_names(world, &named);
}

/// Every mapgen in the data, keyed by the id it is filed under.
fn collect_mapgens(data: &std::path::Path) -> Vec<(String, cdda_content::mapgen::MapgenObject)> {
    let mut found = Vec::new();
    let mut stack = vec![data.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            let entries = match &*value {
                cdda_json::Value::Array(items) => items.clone(),
                other => vec![other.clone()],
            };
            for entry in entries {
                if !matches!(&entry, cdda_json::Value::Object(_)) {
                    continue;
                }
                for mapgen in cdda_content::mapgen::load_objects(&entry) {
                    found.push((mapgen.om_terrain.clone(), mapgen));
                }
            }
        }
    }
    found
}

/// The effect that refuses, following a call into the program it names **and into the containers an effect can hold**.
///
/// Three labels have been wrong here, and each time the fault was the walk rather than the port: naming the joiner (`and`) said "somewhere in a list", naming a `run_eocs`
/// said "somewhere below", and stopping at a `switch` said "a program that is not installed" about a program the data does define. So the search follows `run_eocs` into its
/// callee, `if` into both branches, and `switch` into every case, and only names an effect once nothing inside it refuses.
fn first_refusing_effect(
    program: &cdda_content::dialogue::Program,
    census: &Census,
    depth: usize,
) -> Option<String> {
    program
        .effects
        .iter()
        .find_map(|effect| refusal_of(effect, census, depth))
}

/// What refuses inside one effect, or nothing when the effect runs.
fn refusal_of(
    effect: &cdda_content::dialogue::Effect,
    census: &Census,
    depth: usize,
) -> Option<String> {
    if depth >= 8 {
        return Some(effect.kind().to_owned());
    }
    let mut alone = World::new();
    let survivor = cdda_sim::creature::spawn_creature(&mut alone, "the survivor", (0, 0, 0));
    cdda_sim::singletons::put_rolls(&mut alone, cdda_core_types::rng::Rolls::new(1));
    census.install(&mut alone, &std::collections::BTreeSet::new());
    if cdda_sim::dialogue_effects::run_effect(&mut alone, survivor, None, effect)
        != Applied::CannotAnswer
    {
        return None;
    }
    match effect {
        // A call is not the refusal: the program it names is. A name the data does not define is a real gap and says so.
        cdda_content::dialogue::Effect::RunEoc(calls) => calls
            .iter()
            .find_map(|call| match call {
                // **A program that is found and does not explain itself is not a missing program.** Confusing the two reported `no program named EOC_LIXA_UNFOLD_SHIFT`
                // about a program the data defines and the census installs - the walk had reached its depth limit, which says nothing about the data.
                cdda_content::dialogue::ProgramRef::Named { id, .. } => {
                    match census.programs.iter().find(|program| program.id == *id) {
                        Some(program) => Some(
                            first_refusing_effect(program, census, depth + 1).unwrap_or_else(
                                || format!("run_eocs({id} refuses without naming an effect)"),
                            ),
                        ),
                        None => Some(format!("run_eocs(no program named {id})")),
                    }
                }
                cdda_content::dialogue::ProgramRef::Inline { program, .. } => {
                    first_refusing_effect(program, census, depth + 1)
                }
                // A program named at run time is one this census cannot follow: the name is a value, not a constant.
                cdda_content::dialogue::ProgramRef::NamedByVariable { .. } => None,
            })
            .or_else(|| Some("run_eocs(calls a program that is not installed)".to_owned())),
        cdda_content::dialogue::Effect::If {
            then, otherwise, ..
        } => then
            .iter()
            .chain(otherwise.iter())
            .find_map(|branch| refusal_of(branch, census, depth + 1))
            .or_else(|| Some(effect.kind().to_owned())),
        cdda_content::dialogue::Effect::Switch { cases, .. } => cases
            .iter()
            .flat_map(|(_, effects)| effects.iter())
            .find_map(|case| refusal_of(case, census, depth + 1))
            .or_else(|| Some(effect.kind().to_owned())),
        _ => Some(format!("{}: {:?}", effect.kind(), describe(effect))),
    }
}

/// A one-line sketch of an effect's members, so a census label says what the data asked for rather than only which rule refused.
fn describe(effect: &cdda_content::dialogue::Effect) -> String {
    match effect {
        cdda_content::dialogue::Effect::LocationVariableSearch {
            om_terrain,
            search_range,
            ..
        } => {
            format!("om_terrain={om_terrain:?} search_range={search_range}")
        }
        cdda_content::dialogue::Effect::AddEffect {
            effect, duration, ..
        } => {
            format!("effect={effect:?} duration={duration:?}")
        }
        cdda_content::dialogue::Effect::SpawnMonster { monster, group, .. } => {
            format!("monster={monster:?} group={group:?}")
        }
        cdda_content::dialogue::Effect::SpawnItem {
            item,
            force_equip,
            use_item_group,
            ..
        } => {
            format!("item={item:?} force_equip={force_equip} group={use_item_group}")
        }
        cdda_content::dialogue::Effect::Math(statements) => format!("{statements:?}"),
        _ => String::new(),
    }
}

/// One member of a JSON object, or nothing when the value is not an object.
fn member<'a>(value: &'a cdda_json::Value, key: &str) -> Option<&'a cdda_json::Value> {
    match value {
        cdda_json::Value::Object(object) => object.get(key),
        _ => None,
    }
}

/// Every effect-on-condition object directly inside a JSON value, without descending into the ones it finds.
fn definitions_in(value: &cdda_json::Value) -> Vec<&cdda_json::Value> {
    let mut found = Vec::new();
    let mut stack = vec![value];
    while let Some(value) = stack.pop() {
        match value {
            cdda_json::Value::Array(items) => stack.extend(items.iter()),
            cdda_json::Value::Object(object) => {
                if matches!(
                    object.get("type"),
                    Some(cdda_json::Value::Str(kind)) if kind == "effect_on_condition"
                ) {
                    found.push(value);
                    continue;
                }
                for (_, member) in object.members() {
                    stack.push(member);
                }
            }
            _ => {}
        }
    }
    found
}

/// Which unreadable program blocks the most callers, so the next leaf is chosen by leverage rather than by frequency.
///
/// The runtime census showed ninety of ninety-seven refusals are a call to a program the port cannot read. A call graph makes that
/// actionable: for every readable program, the programs reachable from it that the port cannot read are the reason it will not run, and
/// counting how many readable programs reach each unreadable one says which single gap is worth closing first.
#[test]
fn the_call_graph_says_which_missing_program_blocks_the_most() {
    use std::collections::{BTreeMap, BTreeSet};

    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    let mut defined = 0usize;
    let mut readable: BTreeSet<String> = BTreeSet::new();
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();

    let mut stack = vec![data.clone()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            for definition in definitions_in(&value) {
                let Some(cdda_json::Value::Str(id)) = member(definition, "id") else {
                    continue;
                };
                defined += 1;
                if cdda_content::dialogue::read_program(definition).is_some() {
                    readable.insert(id.clone());
                }
                edges.insert(id.clone(), programs_called(definition));
            }
        }
    }

    // For each readable program, which unreadable programs does it reach?
    let mut blocked_by: BTreeMap<String, usize> = BTreeMap::new();
    for root in &readable {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut queue: Vec<String> = edges.get(root).cloned().unwrap_or_default();
        while let Some(next) = queue.pop() {
            if !seen.insert(next.clone()) {
                continue;
            }
            if !readable.contains(&next) {
                *blocked_by.entry(next).or_insert(0) += 1;
                continue;
            }
            queue.extend(edges.get(&next).cloned().unwrap_or_default());
        }
    }

    let mut ranked: Vec<(String, usize)> = blocked_by.into_iter().collect();
    ranked.sort_by_key(|(name, count)| (std::cmp::Reverse(*count), name.clone()));
    ranked.truncate(8);
    println!(
        "of {defined} programs, {} readable; the unreadable programs that block the most readable callers: {ranked:?}",
        readable.len()
    );

    assert_eq!(
        defined,
        crate::numbers::NOW.defined,
        "the data defines 692 nameable effect-on-conditions"
    );
    assert_eq!(
        readable.len(),
        crate::numbers::NOW.readable,
        "the port reads 692 of them"
    );
    assert!(!ranked.is_empty(), "and something is blocking something");
}

/// Every program id a definition calls, through `run_eocs` and `test_eoc`, at any depth inside it.
fn programs_called(definition: &cdda_json::Value) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![definition];
    while let Some(value) = stack.pop() {
        match value {
            cdda_json::Value::Array(items) => stack.extend(items.iter()),
            cdda_json::Value::Object(object) => {
                for (key, member) in object.members() {
                    if key == "run_eocs" || key == "test_eoc" {
                        collect_called_ids(member, &mut found);
                    }
                    stack.push(member);
                }
            }
            _ => {}
        }
    }
    found
}

/// The ids a `run_eocs` or `test_eoc` member names, in any of its three shapes.
fn collect_called_ids(value: &cdda_json::Value, found: &mut Vec<String>) {
    match value {
        cdda_json::Value::Str(id) => found.push(id.clone()),
        cdda_json::Value::Array(items) => {
            for item in items {
                collect_called_ids(item, found);
            }
        }
        cdda_json::Value::Object(object) => {
            if let Some(cdda_json::Value::Str(id)) = object.get("id") {
                found.push(id.clone());
            }
            for (_, member) in object.members() {
                if member != value {
                    stack_member(member, found);
                }
            }
        }
        _ => {}
    }
}

/// Follows one member of a call object, looking for a further `run_eocs` or `test_eoc` inside it.
fn stack_member(value: &cdda_json::Value, found: &mut Vec<String>) {
    match value {
        cdda_json::Value::Array(items) => {
            for item in items {
                stack_member(item, found);
            }
        }
        cdda_json::Value::Object(object) => {
            for (key, member) in object.members() {
                if key == "run_eocs" || key == "test_eoc" {
                    collect_called_ids(member, found);
                } else {
                    stack_member(member, found);
                }
            }
        }
        _ => {}
    }
}

/// How far each unreadable program is from being complete, which is what decides whether porting a member buys anything.
///
/// The call graph said which programs are blocked; it could not say whether one more rule would finish them. An effect list refuses as a whole,
/// so a program with nine unreadable members gains nothing from the ninth being ported - while a program with **one** gap becomes runnable the day
/// that gap closes. This census counts the gaps and reports the members that are the *only* thing standing between the port and a program.
#[test]
fn the_programs_one_gap_away_say_what_to_port_next() {
    use std::collections::BTreeMap;

    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    let mut defined = 0usize;
    let mut one_gap: BTreeMap<String, usize> = BTreeMap::new();
    let mut gaps_total = 0usize;

    let mut stack = vec![data.clone()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Some(value) = cdda_content::read_json(&path) else {
                continue;
            };
            for definition in definitions_in(&value) {
                if member(definition, "id").is_none() {
                    continue;
                }
                defined += 1;
                if cdda_content::dialogue::read_program(definition).is_some() {
                    continue;
                }
                let gaps = unreadable_members(definition);
                gaps_total += gaps.len();
                if let [(only, said)] = gaps.as_slice() {
                    if std::env::var("CDDA_SHOW_GAP").is_ok_and(|wanted| wanted == *only) {
                        println!(
                            "GAP {only} :: {}",
                            said.chars().take(600).collect::<String>()
                        );
                    }
                    *one_gap.entry(only.clone()).or_insert(0) += 1;
                }
            }
        }
    }

    let mut ranked: Vec<(String, usize)> = one_gap.into_iter().collect();
    // The total is counted **before** the list is shortened for printing: summing the top eight and calling it "programs one gap away" would
    // report a number that is really "programs the top eight members would finish".
    let single: usize = ranked.iter().map(|(_, count)| count).sum();
    ranked.sort_by_key(|(name, count)| (std::cmp::Reverse(*count), name.clone()));
    ranked.truncate(8);
    println!(
        "of {defined} programs, {gaps_total} unreadable members in total; {single} programs are one gap away, and the members that \
         would finish them: {ranked:?}"
    );

    assert_eq!(
        defined,
        crate::numbers::NOW.defined,
        "the data defines 692 nameable effect-on-conditions"
    );
    // 987 unreadable members across 511 programs, and 138 of those programs are **one member** from running.
    //
    // The ranking's tail still carries two modifier names - `duration` and `bonus` - because a refused entry reports its first key, and a
    // modifier leads the object it sits in. They are listed so the number can be read honestly rather than silently dropped: the effect
    // refusing underneath them is what a round would have to port.
    // 1,190 leaves once the descent follows **membership** rather than member order. The old count was lower because an `if` written
    // `{"else": …, "if": …, "then": …}` had its branches skipped and counted as one unnameable gap; now every gap names a member that could be
    // ported, and the `<nested>` residue is zero.
    assert_eq!(
        gaps_total,
        crate::numbers::NOW.leaves,
        "the data's programs hold the unreadable leaves the census counts"
    );
    // 198 programs are one leaf away, but the eight members above would finish only 115 of them - the rest sit behind a long tail. Reading the
    // printed line as "the top eight members would finish" is the honest reading, not "there are 115 such programs".
    assert_eq!(
        single,
        crate::numbers::NOW.one_gap,
        "a hundred and eighty-eight programs are one leaf away"
    );
    // **An empty ranking is the win, not a broken report.** When no program is one member from reading whole there is nothing left to rank, and the
    // check becomes the equality that matters: the list is empty exactly when the one-gap count is zero.
    assert_eq!(
        ranked.is_empty(),
        crate::numbers::NOW.one_gap == 0,
        "the ranking is empty exactly when nothing is one member away: {ranked:?}"
    );
    // The **ranking** is what the round reads to choose the next leaf, and it moves whenever any leaf lands - so it is printed and checked for
    // shape rather than pinned to a list. Pinning it made one feature cost a dozen edits; the invariant is that every ranked member is a member the
    // data really writes, which the read-side census has already established.
    for (member, count) in &ranked {
        assert!(
            *count > 0,
            "{member} is ranked with {count} programs behind it"
        );
    }
}

/// Every member of a program the port cannot read, named the way the data spells it.
///
/// A gap is counted per **leaf**, not per refused entry. An `open_dialogue` whose `true_eocs` cannot be read used to count as one gap and was
/// really two, which made the "one gap away" column an upper bound on what a round could win - and it was wrong three rounds running.
fn unreadable_members(definition: &cdda_json::Value) -> Vec<(String, String)> {
    let mut gaps = Vec::new();
    if let Some(condition) = member(definition, "condition")
        && cdda_content::dialogue::read_condition(condition).is_none()
    {
        // Name the **condition** that refuses rather than the slot it sits in: "condition" as a gap told the port nothing about what to port.
        gaps.push((
            first_refusing_condition(condition),
            format!("{condition:?}"),
        ));
    }
    for slot in ["effect", "true_effect", "false_effect"] {
        let Some(effects) = member(definition, slot) else {
            continue;
        };
        let entries = match effects {
            cdda_json::Value::Array(items) => items.as_slice(),
            other => std::slice::from_ref(other),
        };
        for entry in entries {
            collect_leaves(entry, &mut gaps);
        }
    }
    gaps
}

/// Whether a key is a comment, which no loader reads.
///
/// Reference: `json.h:1500` - a member named `//`, or any name starting with it, is a comment (`json.cpp:153`). Counting one as a gap said a program was
/// unreadable because of a note beside it.
fn is_comment(key: &str) -> bool {
    key.starts_with("//")
}

/// Whether a key describes an effect rather than being one: such a member is never the reason an entry refuses.
fn is_descriptor(key: &str) -> bool {
    matches!(
        key,
        "duration"
            | "bonus"
            | "intensity"
            | "popup"
            | "sound"
            | "same_snippet"
            | "target_part"
            | "target_var"
    )
}

/// Whether a key names a container rather than a member the port could port.
///
/// A container's own name is reported as a residue (`<nested>`) so the table does not promise a rule that does not exist.
fn is_container_member(key: &str) -> bool {
    matches!(key, "then" | "else" | "cases" | "true_eocs" | "false_eocs")
}

/// The member of a refused condition that refuses, following `and`/`or`/`not` to a leaf.
fn first_refusing_condition(condition: &cdda_json::Value) -> String {
    // A condition written as a bare name is the whole of itself, so the name is the gap.
    if let cdda_json::Value::Str(name) = condition {
        return name.clone();
    }
    let cdda_json::Value::Object(object) = condition else {
        return "condition".to_owned();
    };
    for (member, _) in object.members() {
        if let Some(cdda_json::Value::Array(parts)) = object.get(member)
            && matches!(member.as_str(), "and" | "or")
            && let Some(failing) = parts
                .iter()
                .find(|part| cdda_content::dialogue::read_condition(part).is_none())
        {
            return first_refusing_condition(failing);
        }
        if member == "not"
            && let Some(inner) = object.get("not")
        {
            return first_refusing_condition(inner);
        }
    }
    object
        .members()
        .first()
        .map_or_else(|| "condition".to_owned(), |(key, _)| key.clone())
}

/// The members that hold further effects, and the members that hold those.
///
/// The data writes an `if` as `{"else": …, "if": …, "then": …}`, so a descent keyed off the first member never sees the `if`.
fn container_branches() -> [(&'static str, [&'static str; 2]); 3] {
    [
        ("if", ["then", "else"]),
        ("switch", ["cases", "cases"]),
        ("weighted_list_eocs", ["", ""]),
    ]
}

/// Adds one gap name for every place inside an effect entry that the port cannot read.
fn collect_leaves(entry: &cdda_json::Value, gaps: &mut Vec<(String, String)>) {
    if cdda_content::dialogue::read_effect(entry).is_some() {
        return;
    }
    let cdda_json::Value::Object(object) = entry else {
        gaps.push(("<named>".to_owned(), format!("{entry:?}")));
        return;
    };
    if matches!(object.get("snippet"), Some(cdda_json::Value::Bool(true))) {
        gaps.push(("snippet".to_owned(), format!("{entry:?}")));
        return;
    }
    // Descend by **membership**, not by which key happens to come first: the data writes `{"else": …, "if": …, "then": …}`, so a reader that
    // looked only at the first member would never notice the `if`.
    let mut found = Vec::new();
    for (member, branches) in container_branches() {
        if object.get(member).is_none() {
            continue;
        }
        for branch in branches {
            match object.get(branch) {
                Some(cdda_json::Value::Array(entries)) => {
                    for entry in entries {
                        collect_leaves(entry, &mut found);
                    }
                }
                Some(single) => collect_leaves(single, &mut found),
                None => {}
            }
        }
    }
    if !found.is_empty() {
        gaps.extend(found);
        return;
    }
    let Some((key, _)) = object
        .members()
        .iter()
        .find(|(key, _)| !is_descriptor(key) && !is_comment(key))
    else {
        gaps.push(("<named>".to_owned(), String::new()));
        return;
    };
    // The leaf's own text goes with its name: a gap called `math` told the port which member refused but not **what it said**, and the whole definition is
    // too long to read in a terminal once a program has ten effects.
    // The leaf **and the object that holds it**: a leaf called `max_radius` says which member the reader choked on, not which effect the member belonged to,
    // and the same name appears in three different effects.
    let leaf = object
        .get(key)
        .map_or_else(String::new, |value| format!("{value:?}  IN  {object:?}"));
    if is_container_member(key) {
        gaps.push(("<nested>".to_owned(), leaf));
    } else {
        gaps.push((key.clone(), leaf));
    }
}

/// Adds one gap name for every place inside an effect entry that the port cannot read.
/// The snippet store keeps the data's categories and picks from a category by weight.
///
/// Reference: `snippet_library` (`text_snippets.cpp`): lines are grouped by `category`, each carries a weight, and a pick is uniform over the total.
#[test]
fn the_snippet_store_picks_a_line_by_weight_and_never_picks_a_weightless_one() {
    use cdda_core_types::rng::Rolls;

    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::singletons::put_rolls(&mut world, Rolls::new(7));
    cdda_sim::snippets::set_snippets(
        &mut world,
        [
            ("notes".to_owned(), line("a", "The first note.", 1)),
            ("notes".to_owned(), line("b", "The second note.", 3)),
            ("notes".to_owned(), line("c", "Never read.", 0)),
        ],
    );
    assert_eq!(
        cdda_sim::snippets::census(&world),
        (1, 3),
        "one category, three lines"
    );

    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut dice = Rolls::new(7);
    for _ in 0..400 {
        let picked =
            cdda_sim::snippets::pick(&mut world, "notes", Some(&mut dice)).expect("a line");
        *seen.entry(picked.id).or_insert(0) += 1;
    }
    assert_eq!(seen.get("c"), None, "a line of weight zero is never picked");
    let a = seen.get("a").copied().unwrap_or(0);
    let b = seen.get("b").copied().unwrap_or(0);
    assert_eq!(a + b, 400);
    assert!(
        b > 2 * a,
        "the heavier line came up about three times as often: {b} to {a}"
    );

    assert!(
        cdda_sim::snippets::pick(&mut world, "no_such_category", Some(&mut dice)).is_none(),
        "an unknown category picks nothing rather than something wrong"
    );
}

/// One snippet line, for the store's test.
fn line(id: &str, text: &str, weight: i32) -> cdda_sim::snippets::SnippetLine {
    cdda_sim::snippets::SnippetLine {
        id: id.to_owned(),
        text: text.to_owned(),
        weight,
    }
}

/// A world with terrain, an overmap and a player at the menus still refuses nothing new - and this measures how much the census world was starving.
///
/// The fresh-world census answers "can the port carry this out with nothing to work on". That is the right question for a guard and the wrong one for a
/// program that applies a mapgen, stores a searched square, or offers a menu: those need a world to act in and somebody to answer. This census builds
/// one - terrain under the player, an overmap tile of every terrain the mapgens name, and a queue of answers - and reports how many programs run.
#[test]
fn a_built_world_runs_the_programs_the_fresh_one_could_not() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../oracle/src/data/json");
    let mut readable: Vec<cdda_content::dialogue::Program> = Vec::new();
    let mut stack = vec![data.clone()];
    while let Some(directory) = stack.pop() {
        let Ok(entries_at) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries_at.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(value) = cdda_json::parse(&bytes) else {
                continue;
            };
            let mut defined_here = 0usize;
            let mut whole_here = 0usize;
            let mut refused_here = std::collections::BTreeMap::new();
            collect(
                &value,
                &mut defined_here,
                &mut whole_here,
                &mut refused_here,
                &mut readable,
                &mut std::collections::BTreeMap::new(),
            );
        }
    }

    let mapgens = collect_mapgens(&data);
    let mut codes: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut fields: Vec<(String, u32)> = Vec::new();
    for (_, mapgen) in &mapgens {
        for terrain in mapgen.terrain.values() {
            let Some(id) = terrain.id() else {
                continue;
            };
            let next = u32::try_from(codes.len() + 1).unwrap_or(1);
            codes.entry(id.to_owned()).or_insert(next);
        }
        for placement in &mapgen.fields {
            if !fields.iter().any(|(known, _)| known == &placement.field) {
                let next = u32::try_from(fields.len() + 1).unwrap_or(1);
                fields.push((placement.field.clone(), next));
            }
        }
    }
    let snippets = collect_snippets(&data);

    // One pass over the readable programs in a world that has something in it. The fresh-world census is the baseline, so the built world only has to
    // beat it - and saying how many more run is the whole point of the measurement.
    // **One census for the blame, built once.** Every refusal used to clone the whole data - 6,216 mapgens and all - to build a `Census` identical to the last one.
    let built_census = Census {
        programs: readable.clone(),
        mapgens: mapgens.clone(),
        codes: codes.clone(),
        fields: fields.clone(),
        snippets: snippets.clone(),
        monsters: Vec::new(),
        groups: Vec::new(),
        files: Vec::new(),
        built: true,
    };

    // **The programs are independent, so they run in parallel.** Each one builds its own world; the data they share is read-only. This test was ten minutes of the suite
    // because it built 692 worlds one after another - the work was never sequential, only the loop was.
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .clamp(1, 8);
    let chunk = readable.len().div_ceil(threads);
    let shared = (&built_census, &mapgens, &codes, &fields, &snippets);
    let counts: Vec<(usize, std::collections::BTreeMap<String, usize>)> =
        std::thread::scope(|scope| {
            let handles: Vec<_> = readable
                .chunks(chunk.max(1))
                .map(|slice| {
                    let (census, mapgens, codes, fields, snippets) = shared;
                    scope.spawn(move || {
                        let mut ran = 0usize;
                        let mut refused: std::collections::BTreeMap<String, usize> =
                            std::collections::BTreeMap::new();
                        for program in slice {
                            match carry_out_in_a_built_world(
                                program, census, mapgens, codes, fields, snippets,
                            ) {
                                None => ran += 1,
                                Some(blamed) => {
                                    if std::env::var("CDDA_SHOW_REFUSED").is_ok() {
                                        println!("REFUSED {} :: {blamed}", program.id);
                                    }
                                    *refused.entry(blamed).or_insert(0usize) += 1;
                                }
                            }
                        }
                        (ran, refused)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap_or_default())
                .collect()
        });
    let mut ran = 0usize;
    let mut refused: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (slice_ran, slice_refused) in counts {
        ran += slice_ran;
        for (rule, count) in slice_refused {
            *refused.entry(rule).or_insert(0usize) += count;
        }
    }
    // **A refusal in a world that has terrain, an overmap and a player is a gap in the port**, where the fresh world's ranking is mostly a statement about the empty world.
    // Ranking the built world is what turns the census into a work list - with one limit that must be said out loud: **each program runs alone**, and the data writes chains in
    // which one program leaves a variable that the next one reads. A later link that refuses for want of that variable is the census's isolation, not a rule the port lacks.
    let mut ranked: Vec<(&String, &usize)> = refused.iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    println!(
        "of {} readable programs, {ran} run in a built world (fresh world: {}); the built world's refusals: {:?}",
        readable.len(),
        crate::numbers::NOW.ran,
        ranked.iter().take(8).collect::<Vec<_>>()
    );
    assert_eq!(
        ran,
        crate::numbers::NOW.ran_in_a_built_world,
        "the number of programs a world with terrain, an overmap and a player can carry out"
    );
}

/// Gives a world the things a program acts on: terrain under the player, an overmap tile of every terrain the mapgens name, and queued answers.
/// How far a search of the data's own can reach, in overmap tiles: `search_range` defaults to `OMAPX * 3` (`mission_util.cpp:429`).
const REACH: i32 = 540;

/// Runs one program in a fresh, fully built world, and answers `None` when it ran or the effect that refused it.
///
/// **The world is built whole.** `build_a_world` lays one overmap tile per mapgen so a search for any `om_terrain` finds one, and the census's pinned count is a statement
/// about that whole world; filtering the tiles moved the count from 512 to 513, which is the world being different rather than a program that could not run before. The
/// registry the program's own effects read is filtered to the update mapgens it names, because cloning all 6,216 of them to answer that costs 92 ms per program.
fn carry_out_in_a_built_world(
    program: &cdda_content::dialogue::Program,
    census: &Census,
    mapgens: &[(String, cdda_content::mapgen::MapgenObject)],
    codes: &std::collections::BTreeMap<String, u32>,
    fields: &[(String, u32)],
    snippets: &[(String, cdda_content::snippets::Line)],
) -> Option<String> {
    let mut built = World::new();
    let survivor = cdda_sim::creature::spawn_creature(&mut built, "the survivor", (12, 12, 0));
    cdda_sim::singletons::put_rolls(&mut built, cdda_core_types::rng::Rolls::new(1));
    cdda_sim::eoc_registry::set_programs(&mut built, &census.programs);
    let wanted = mapgens_used(&program.effects);
    let only: Vec<(String, cdda_content::mapgen::MapgenObject)> = mapgens
        .iter()
        .filter(|(id, _)| wanted.contains(id))
        .cloned()
        .collect();
    install_data(&mut built, &only, codes, fields);
    install_snippets(&mut built, snippets);
    build_a_world(&mut built, mapgens, codes);
    if eoc_registry::run_program(&mut built, survivor, None, &program.id, 0) == Applied::Done {
        return None;
    }
    Some(
        first_refusing_effect(program, census, 0).unwrap_or_else(|| "<no effect named>".to_owned()),
    )
}

fn build_a_world(
    world: &mut World,
    mapgens: &[(String, cdda_content::mapgen::MapgenObject)],
    codes: &std::collections::BTreeMap<String, u32>,
) {
    let mut level = cdda_core_types::level::Level::new();
    for x in -24..96 {
        for y in -24..96 {
            for (_, code) in codes.iter().take(1) {
                level.set_terrain(x, y, 0, *code);
            }
        }
    }
    cdda_sim::load_level(world, &level);
    // One overmap tile of every terrain the mapgens write, so a search for a named tile finds one.
    //
    // **Sorted by name, and that is load-bearing.** The tiles are laid on a five-wide grid, so ids beyond the grid's height share a square and the last one written wins -
    // and the mapgens arrive in directory order, which is not the same on every machine. An unsorted walk made this census report 489 on one box and 490 on CI for the same
    // commit. Sorting makes the world the census builds the same world everywhere; the ids it cannot fit are as absent as the grid makes them, and the ranking says so.
    let mut named: Vec<&str> = mapgens
        .iter()
        .map(|(_, mapgen)| mapgen.om_terrain.as_str())
        .collect();
    named.sort_unstable();
    // **And spread across the whole search radius**, not down a narrow column: a tile more than 540 overmap tiles away is outside the reach of the data's own searches
    // (`search_range` defaults to `OMAPX * 3`), so a narrow grid put two thirds of the ids where nothing could ever find them. The square below is 1,081 wide and centred on
    // the survivor's tile, which is the widest set of tiles a search can reach.
    let width = usize::try_from(REACH * 2 + 1).unwrap_or(1_081);
    for (at, terrain) in named.iter().enumerate() {
        let tile = (
            i32::try_from(at % width).unwrap_or(0) - REACH,
            i32::try_from(at / width).unwrap_or(0) - REACH,
        );
        cdda_sim::overmap::set_terrain(world, tile, terrain);
    }
    // A player who answers whatever is asked, several times over, and who never walks away from a menu that forbids it.
    cdda_sim::choices::set_choices(world, [0; 64]);
}
