//! An item can be the dialogue's **other participant**, which is what `u_run_inv_eocs` and `transform_item` need.
//!
//! Reference: `f_run_inv_eocs` (`npctalk.cpp:2851-2930`) makes the item the dialogue's `beta`, and `f_transform_item` (`npctalk.cpp:6112-6131`) converts that item. The
//! data's own use is a phone that a computer turns back into a working phone, so the pair is one rule in two halves.

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use bevy_ecs::prelude::*;

/// A survivor holding one thing of each kind named.
fn a_survivor_with(world: &mut World, names: &[&str]) -> Vec<Entity> {
    // The registry the effects read: a locked phone, a phone, and a rock - the data's own three.
    let kinds = [
        cdda_sim::item_registry::Kind {
            id: "smart_phone_locked",
            volume_ml: 250,
            weight_g: 150,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: -2,
        },
        cdda_sim::item_registry::Kind {
            id: "smart_phone",
            volume_ml: 250,
            weight_g: 150,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: -2,
        },
        cdda_sim::item_registry::Kind {
            id: "rock",
            volume_ml: 250,
            weight_g: 500,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 0.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: -2,
        },
    ];
    cdda_sim::item_registry::set_item_types(world, &kinds);
    let speaker = cdda_sim::creature::spawn_creature(world, "the survivor", (0, 0, 0));
    let mut items = Vec::new();
    for name in names {
        let names_registry = cdda_sim::item_registry::snapshot(world);
        let Some(kind) = names_registry.id_of(name) else {
            continue;
        };
        let item = cdda_sim::drop_item(world, (0, 0), kind, 1);
        world.entity_mut(item).remove::<cdda_sim::Position>();
        world
            .entity_mut(item)
            .insert(cdda_sim::creature::Carried(speaker));
        items.push(item);
    }
    items
}

#[test]
fn a_program_runs_on_every_item_the_data_asks_for() {
    let mut world = World::new();
    let items = a_survivor_with(
        &mut world,
        &["smart_phone_locked", "smart_phone_locked", "rock"],
    );
    assert_eq!(items.len(), 3, "the three items are carried");

    // The data's own shape, from `computer_eocs.json`: turn every locked phone into a phone.
    let text = r#"{
        "u_run_inv_eocs": "all",
        "search_data": [ { "id": "smart_phone_locked" } ],
        "true_eocs": [ { "id": "EOC_RECOVER", "effect": [ { "transform_item": "smart_phone" } ] } ]
    }"#;
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let Some(effect) = cdda_content::dialogue::read_effect(&value) else {
        panic!("the port reads a program run over the inventory");
    };
    let speaker = world
        .get::<cdda_sim::creature::Carried>(items[0])
        .map(|carried| carried.0);
    let Some(speaker) = speaker else {
        panic!("the items know whose they are");
    };
    let applied = cdda_sim::dialogue_effects::run_effects(
        &mut world,
        speaker,
        None,
        std::slice::from_ref(&effect),
    );
    assert_eq!(
        applied,
        cdda_sim::dialogue_effects::Applied::Done,
        "the list runs"
    );

    // Both phones became phones, and the rock was never in the search.
    let names = cdda_sim::item_registry::snapshot(&mut world);
    let kinds: Vec<String> = items
        .iter()
        .filter_map(|item| world.get::<cdda_sim::GroundItem>(*item))
        .filter_map(|ground| names.name_of(ground.kind))
        .collect();
    assert_eq!(
        kinds,
        vec![
            "smart_phone".to_owned(),
            "smart_phone".to_owned(),
            "rock".to_owned()
        ],
        "and only the matching items were transformed"
    );
}

#[test]
fn a_manual_pick_with_no_answer_queued_refuses() {
    let mut world = World::new();
    let items = a_survivor_with(&mut world, &["rock"]);
    let Some(speaker) = world
        .get::<cdda_sim::creature::Carried>(items[0])
        .map(|carried| carried.0)
    else {
        panic!("the item knows whose it is");
    };
    let text = r#"{"u_run_inv_eocs": "manual_mult", "true_eocs": [ { "effect": [ { "u_message": "x" } ] } ]}"#;
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let Some(effect) = cdda_content::dialogue::read_effect(&value) else {
        panic!("the reader does not judge the mode");
    };
    let applied = cdda_sim::dialogue_effects::run_effects(
        &mut world,
        speaker,
        None,
        std::slice::from_ref(&effect),
    );
    assert_eq!(
        applied,
        cdda_sim::dialogue_effects::Applied::CannotAnswer,
        "a question nobody answered is a refusal, not a guess"
    );
}

/// **A manual pick acts on the item the chooser named**, which is what the reference's multi-select menu does (`npctalk.cpp:6793-6800`).
///
/// The answer is the index into the matches, and the program sees that item as its other participant - not the first match, and not every match.
#[test]
fn a_manual_pick_acts_on_the_item_the_chooser_named() {
    let mut world = World::new();
    let items = a_survivor_with(&mut world, &["rock", "rock", "rock"]);
    let Some(speaker) = world
        .get::<cdda_sim::creature::Carried>(items[0])
        .map(|carried| carried.0)
    else {
        panic!("the item knows whose it is");
    };
    // The second of the three matches.
    cdda_sim::choices::set_choices(&mut world, [1]);
    let text = r#"{"u_run_inv_eocs": "manual", "true_eocs": [ { "effect": [ { "u_message": "picked" } ] } ]}"#;
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let Some(effect) = cdda_content::dialogue::read_effect(&value) else {
        panic!("the reader reads the mode");
    };
    assert_eq!(
        cdda_sim::dialogue_effects::run_effects(
            &mut world,
            speaker,
            None,
            std::slice::from_ref(&effect)
        ),
        cdda_sim::dialogue_effects::Applied::Done,
        "the answer was queued, so the menu ran"
    );
    assert_eq!(
        cdda_sim::choices::queued(&world),
        0,
        "**and the answer was spent**, so the next menu asks a fresh question"
    );
    // **One item, not three**: the program ran once, so one line was said. Running on every match would say it three times, which is the mistake the
    // first version of this test could not see.
    assert_eq!(
        cdda_sim::messages::lines(&world)
            .iter()
            .filter(|line| line.as_str() == "picked")
            .count(),
        1,
        "the program ran on the one item the chooser named"
    );
}

/// A message can be a variable's text, and the data's fallback is what an unset one says.
///
/// Reference: `f_message` reads the member as a `translation_or_var` (`get_translation_or_var`, `condition.cpp:352-385`): an object names a **variable**, and a
/// `default` beside it is what to say when nobody set it. The text is worked out when the message is shown, so an effect earlier in the same list can set it.
#[test]
fn a_message_may_be_a_variable() {
    let mut world = World::new();
    let speaker = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));

    let text = r#"{"u_message": {"context_val": "success_message"}}"#;
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let Some(effect) = cdda_content::dialogue::read_effect(&value) else {
        panic!("the port reads a message held in a variable");
    };
    // Unset: there is nothing to say, and the effect refuses rather than announcing the variable's name.
    assert_eq!(
        cdda_sim::dialogue_effects::run_effects(
            &mut world,
            speaker,
            None,
            std::slice::from_ref(&effect)
        ),
        cdda_sim::dialogue_effects::Applied::CannotAnswer,
        "an unset variable says nothing"
    );

    // Set by an earlier effect in the same list, which is how the data uses it.
    // The port's `context_val` scope reads the speaker's own variables, which is where an earlier effect in the list would have written it.
    cdda_sim::dialogue_values::set(
        &mut world,
        speaker,
        "success_message",
        cdda_sim::dialogue_values::Value::Text("the lock clicks".to_owned()),
    );
    assert_eq!(
        cdda_sim::dialogue_effects::run_effects(
            &mut world,
            speaker,
            None,
            std::slice::from_ref(&effect)
        ),
        cdda_sim::dialogue_effects::Applied::Done,
        "and a set one speaks"
    );
    let lines = cdda_sim::messages::lines(&world);
    assert!(
        lines.iter().any(|line| line.contains("the lock clicks")),
        "with the variable's text: {lines:?}"
    );
}

/// A trait can be named by a variable, which is how the data adds whichever trait an earlier effect decided on.
///
/// Reference: `f_add_trait` (`npctalk.cpp:3498-3508`) reads the member as `get_str_or_var( ..., true )`, so `{"u_add_trait": {"context_val": "trait_id"}}` is a
/// trait the dialogue holds - and the `variant` beside it is the cosmetic choice `set_mutation( trait, variant )` keeps.
#[test]
fn a_trait_may_be_named_by_a_variable() {
    let mut world = World::new();
    let speaker = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    // The store's own trait list is what `add_trait` checks against, so the test gives it one.
    let mut mutations = cdda_content::mutations::Mutations::default();
    cdda_sim::mutation_data::install(
        &mut world,
        mutations_from(&["WINGS_INSECT_active"]),
        cdda_content::mutations::Categories::default(),
    );
    let _ = &mut mutations;

    let text = r#"{"u_add_trait": {"context_val": "trait_id"}, "variant": "black"}"#;
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let Some(effect) = cdda_content::dialogue::read_effect(&value) else {
        panic!("the port reads a trait named by a variable");
    };
    cdda_sim::dialogue_values::set(
        &mut world,
        speaker,
        "trait_id",
        cdda_sim::dialogue_values::Value::Text("WINGS_INSECT_active".to_owned()),
    );
    assert_eq!(
        cdda_sim::dialogue_effects::run_effects(
            &mut world,
            speaker,
            None,
            std::slice::from_ref(&effect)
        ),
        cdda_sim::dialogue_effects::Applied::Done,
        "and the effect runs"
    );
    assert!(
        cdda_sim::traits::has_trait(&world, speaker, "WINGS_INSECT_active"),
        "with the trait the variable named"
    );
}

/// A mutation table holding just the ids named, built through the dump the loader reads.
fn mutations_from(ids: &[&str]) -> cdda_content::mutations::Mutations {
    let branches: Vec<String> = ids
        .iter()
        .map(|id| format!(r#"{{"id": "{id}", "valid": true}}"#))
        .collect();
    let text = format!(r#"{{"mutations": [{}]}}"#, branches.join(","));
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let (table, _) = cdda_content::mutations::from_dump(&value).expect("the table reads");
    table
}

/// **`npc_run_inv_eocs` is the same rule aimed at the other creature.**
///
/// Reference: `f_run_inv_eocs` (`npctalk.cpp:6760-6805`) is registered twice, once for each member name, and the member decides **whose** items are searched. The port read
/// only `u_run_inv_eocs` until the beggar programs showed the other half: their whole effect refused, and the census blamed `false_eocs` because that was the member it reached.
#[test]
fn the_npc_member_searches_the_listeners_items() {
    let mut world = World::new();
    // The speaker holds nothing; the listener holds the rock. A search of the speaker's pack finds nothing, a search of the listener's finds the rock.
    let speaker = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let listener = cdda_sim::creature::spawn_creature(&mut world, "the beggar", (1, 0, 0));
    let rock = cdda_sim::item_registry::id_of(&mut world, "rock");
    let rock = if let Some(kind) = rock {
        kind
    } else {
        cdda_sim::item_registry::set_item_types(
            &mut world,
            &[cdda_sim::item_registry::Kind {
                id: "rock",
                volume_ml: 250,
                weight_g: 500,
                pockets: &[],
                thrown_damage: 0.0,
                melee_bash: 0.0,
                melee_cut: 0.0,
                melee_stab: 0.0,
                to_hit: -2,
            }],
        );
        cdda_sim::item_registry::id_of(&mut world, "rock").expect("just registered")
    };
    let carried = cdda_sim::drop_item(&mut world, (1, 0), rock, 1);
    world.entity_mut(carried).remove::<cdda_sim::Position>();
    world
        .entity_mut(carried)
        .insert(cdda_sim::creature::Carried(listener));

    let text = r#"{
        "npc_run_inv_eocs": "all",
        "search_data": [ { "id": "rock" } ],
        "true_eocs": [ { "id": "EOC_BLESS", "effect": [ { "u_message": "the beggar has a rock" } ] } ]
    }"#;
    let value = cdda_json::parse(text.as_bytes()).expect("json");
    let Some(effect) = cdda_content::dialogue::read_effect(&value) else {
        panic!("**the port reads the npc form**, which it did not before this round");
    };
    let applied = cdda_sim::dialogue_effects::run_effects(
        &mut world,
        speaker,
        Some(listener),
        std::slice::from_ref(&effect),
    );
    assert_eq!(
        applied,
        cdda_sim::dialogue_effects::Applied::Done,
        "the effect runs on the listener"
    );
    assert!(
        cdda_sim::messages::lines(&world)
            .iter()
            .any(|line| line.contains("the beggar has a rock")),
        "**and the program ran on the listener's rock**: {:?}",
        cdda_sim::messages::lines(&world)
    );

    // The same member with no listener to search finds nothing at all, which is what separates it from the avatar's own pack.
    let mut other = World::new();
    let alone = cdda_sim::creature::spawn_creature(&mut other, "the survivor", (0, 0, 0));
    let applied = cdda_sim::dialogue_effects::run_effects(
        &mut other,
        alone,
        None,
        std::slice::from_ref(&effect),
    );
    // **The member names the listener, so a dialogue with no listener has nothing to search** - and the port answers that it cannot rather than quietly searching the
    // speaker's pack, which would be the wrong creature's items.
    assert_eq!(
        applied,
        cdda_sim::dialogue_effects::Applied::CannotAnswer,
        "with nobody to search, the effect cannot answer"
    );
    assert!(
        !cdda_sim::messages::lines(&other)
            .iter()
            .any(|line| line.contains("the beggar has a rock")),
        "**but nothing ran**, because the speaker's pack is not what the member names"
    );
}

/// **The false branch belongs to the dialogue, and it runs exactly when nothing matched.**
///
/// Reference: `run_item_eocs` (`npctalk.cpp:3372-3414`) answers `run_eoc_vector( false_eocs, d )` in every mode when nothing matched - once, on the dialogue, because there is no
/// item to hand the program as its beta. The port read `true_eocs` only, so a program's "there was nothing" branch never ran at all.
#[test]
fn a_search_that_matches_nothing_runs_the_false_branch_once() {
    fn run_on(names: &[&str]) -> Vec<String> {
        let mut world = World::new();
        let items = a_survivor_with(&mut world, names);
        let Some(speaker) = items
            .first()
            .and_then(|item| world.get::<cdda_sim::creature::Carried>(*item))
            .map(|carried| carried.0)
        else {
            // No items at all: the fixture still needs a speaker to run the dialogue from.
            let speaker = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
            let text = r#"{
                "u_run_inv_eocs": "all",
                "search_data": [ { "id": "smart_phone_locked" } ],
                "true_eocs": [ { "id": "EOC_GOT", "effect": [ { "u_message": "found one" } ] } ],
                "false_eocs": [ { "id": "EOC_NONE", "effect": [ { "u_message": "found none" } ] } ]
            }"#;
            let value = cdda_json::parse(text.as_bytes()).expect("json");
            let effect =
                cdda_content::dialogue::read_effect(&value).expect("the port reads both branches");
            cdda_sim::dialogue_effects::run_effects(
                &mut world,
                speaker,
                None,
                std::slice::from_ref(&effect),
            );
            return cdda_sim::messages::lines(&world);
        };
        let text = r#"{
            "u_run_inv_eocs": "all",
            "search_data": [ { "id": "smart_phone_locked" } ],
            "true_eocs": [ { "id": "EOC_GOT", "effect": [ { "u_message": "found one" } ] } ],
            "false_eocs": [ { "id": "EOC_NONE", "effect": [ { "u_message": "found none" } ] } ]
        }"#;
        let value = cdda_json::parse(text.as_bytes()).expect("json");
        let effect =
            cdda_content::dialogue::read_effect(&value).expect("the port reads both branches");
        cdda_sim::dialogue_effects::run_effects(
            &mut world,
            speaker,
            None,
            std::slice::from_ref(&effect),
        );
        cdda_sim::messages::lines(&world)
    }

    let found = run_on(&["smart_phone_locked"]);
    assert!(
        found.iter().any(|line| line.contains("found one")),
        "**a match runs the true branch**: {found:?}"
    );
    assert!(
        !found.iter().any(|line| line.contains("found none")),
        "and the false branch stays quiet"
    );

    let none = run_on(&["rock"]);
    assert!(
        none.iter().any(|line| line.contains("found none")),
        "**a search that matches nothing runs the false branch**: {none:?}"
    );
    assert!(
        !none.iter().any(|line| line.contains("found one")),
        "and the true branch does not run"
    );
}

/// **The entries are alternatives, and an entry may be a condition.**
///
/// Reference: `run_item_eocs` (`npctalk.cpp:3341-3348`) starts `true_tgt = data.empty()` and **breaks on the first entry that matches**, so two entries mean "a rock *or*
/// whatever is in my hand". The port kept one id list beside two flags and applied the flags to every item, which is a different question - and it had no way to read an entry
/// whose member is a `condition` (`item_search_data::check`, `:430-435`, asked with the item as the dialogue's beta).
#[test]
fn entries_are_alternatives_and_one_may_be_a_condition() {
    fn messages(search_data: &str, names: &[&str]) -> Vec<String> {
        let mut world = World::new();
        let items = a_survivor_with(&mut world, names);
        let existing = items
            .first()
            .and_then(|item| world.get::<cdda_sim::creature::Carried>(*item))
            .map(|carried| carried.0);
        let speaker = existing.unwrap_or_else(|| {
            cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0))
        });
        let text = format!(
            r#"{{ "u_run_inv_eocs": "all", "search_data": {search_data},
                "true_eocs": [ {{ "id": "EOC_YES", "effect": [ {{ "u_message": "matched" }} ] }} ],
                "false_eocs": [ {{ "id": "EOC_NO", "effect": [ {{ "u_message": "no match" }} ] }} ] }}"#
        );
        let value = cdda_json::parse(text.as_bytes()).expect("json");
        let effect = cdda_content::dialogue::read_effect(&value).expect("the filter is readable");
        cdda_sim::dialogue_effects::run_effects(
            &mut world,
            speaker,
            None,
            std::slice::from_ref(&effect),
        );
        cdda_sim::messages::lines(&world)
    }

    // The rock is carried but **not wielded**, so a port that ANDed the entries would find nothing.
    // **The entry that matches is the second one**, so a reader that stopped at the first would answer nothing.
    let either = messages(
        r#"[ { "wielded_only": true }, { "id": "rock" } ]"#,
        &["rock"],
    );
    assert!(
        either.iter().any(|line| line.contains("matched")),
        "**the rock passes the first entry alone**: {either:?}"
    );

    // A condition that is false leaves the item out, and the false branch answers instead.
    let refused = messages(
        r#"[ { "condition": { "math": [ "1 == 2" ] } } ]"#,
        &["rock"],
    );
    assert!(
        refused.iter().any(|line| line.contains("no match")),
        "**a condition that does not hold excludes the item**: {refused:?}"
    );

    let allowed = messages(
        r#"[ { "condition": { "math": [ "1 == 1" ] } } ]"#,
        &["rock"],
    );
    assert!(
        allowed.iter().any(|line| line.contains("matched")),
        "and one that holds keeps it: {allowed:?}"
    );
}
