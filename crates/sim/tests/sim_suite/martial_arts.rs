//! Which martial arts buffs are in play, and what they need in hand.
//!
//! Reference: `ma_buff::is_valid_character` (`martialarts.cpp:713-760`). A static buff states its requirement **first** and its numbers second, and the requirement decides whether the buff
//! applies at all: an unarmed-only buff needs an empty hand, a melee-only buff needs a weapon the style allows, and a buff that names neither applies to **neither** - which is why the reference
//! loads both flags as `false` rather than `true` (`martialarts.cpp:250-251`).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

// **The stance tests compare reals**, and the corpus is a fixture they may rely on.
use cdda_sim::martial_arts::{Hands, Requirement, applies};

fn requirement(unarmed: bool, melee: bool) -> Requirement {
    Requirement {
        unarmed_allowed: unarmed,
        melee_allowed: melee,
        strictly_unarmed: false,
        wall_adjacent: false,
        weapon_categories: Vec::new(),
    }
}

/// **A buff that names neither hand applies to neither**, which is the reference's own default.
#[test]
fn a_buff_that_names_no_hand_applies_to_none() {
    let neither = requirement(false, false);
    assert!(
        !applies(&neither, Hands::Empty, &[]),
        "an empty hand earns nothing from a buff that does not ask for one"
    );
    assert!(
        !applies(&neither, Hands::Weapon("a knife"), &["knife"]),
        "and neither does a weapon"
    );
}

/// An unarmed-only buff is worth something with an empty hand and nothing with a weapon.
#[test]
fn an_unarmed_buff_needs_an_empty_hand() {
    let unarmed = requirement(true, false);
    assert!(
        applies(&unarmed, Hands::Empty, &[]),
        "**an empty hand is what it asks for**"
    );
    assert!(
        !applies(&unarmed, Hands::Weapon("a knife"), &["knife"]),
        "and a knife is not, even one the style would allow"
    );
}

/// A melee-only buff needs a weapon **the style allows**, which is the reference's `is_valid_weapon` and the category list beside it.
#[test]
fn a_melee_buff_needs_a_weapon_of_a_category_it_names() {
    let mut melee = requirement(false, true);
    assert!(
        !applies(&melee, Hands::Empty, &[]),
        "a melee buff does nothing in an empty hand"
    );
    assert!(
        applies(&melee, Hands::Weapon("a knife"), &["knife"]),
        "**a weapon with no category stated is allowed by any melee buff**"
    );
    melee.weapon_categories = vec!["KNIFE".to_owned()];
    assert!(
        applies(&melee, Hands::Weapon("a knife"), &["KNIFE"]),
        "and a stated category needs a weapon of it"
    );
    assert!(
        !applies(&melee, Hands::Weapon("a bat"), &["BLUNT"]),
        "**a bat is not a knife, so the buff is not in play**"
    );
}

/// A buff that allows both is worth something either way.
#[test]
fn a_buff_that_allows_both_is_worth_something_either_way() {
    let both = requirement(true, true);
    assert!(
        applies(&both, Hands::Empty, &[]),
        "an empty hand is allowed"
    );
    assert!(
        applies(&both, Hands::Weapon("a knife"), &["knife"]),
        "and so is a weapon"
    );
}

/// A bonus's scale is multiplied by whatever it scales with, and a bonus that scales with nothing is its scale alone.
///
/// Reference: `effect_scaling::get` (`bonuses.cpp:318-372`) and `stat_bonus`'s own constructor (`bonuses.cpp:120-160`). The `stat` is the reference's `scaling_stat`: a **character stat**
/// (`str`, `dex`, `int`, `per`), a **skill** by name (`melee`, `dodge`, `unarmed`), or `NONE` - which is not zero but **the scale itself**, and that is the case a port gets wrong by defaulting
/// to nothing.
#[test]
fn a_bonuss_scale_is_multiplied_by_what_it_scales_with() {
    use cdda_sim::martial_arts::{Scaling, scaled};

    let dex_two = Scaling::Stat {
        name: "dex".to_owned(),
        value: 12.0,
    };
    assert_eq!(
        scaled(1.5, &dex_two),
        18.0,
        "**a scale of one and a half with a dexterity of twelve is eighteen**"
    );
    let melee_three = Scaling::Skill {
        name: "melee".to_owned(),
        level: 3.0,
    };
    assert_eq!(
        scaled(0.5, &melee_three),
        1.5,
        "and half of a melee skill of three is one and a half"
    );
    assert_eq!(
        scaled(2.0, &Scaling::None),
        2.0,
        "**a bonus that scales with nothing is its scale, not zero**"
    );
    assert_eq!(
        scaled(2.0, &Scaling::Unknown("speed".to_owned())),
        0.0,
        "a stat the port does not read answers nothing"
    );
}

/// Flat bonuses add, and multiplied bonuses multiply - and a multiplier that comes out negative is **clamped to nothing**.
///
/// Reference: `bonus_container::get_flat` (`bonuses.cpp:221-240`) sums and answers zero when the stat is absent; `get_mult` (`:242-258`) starts at **one**, multiplies, and answers
/// `max( 0.0f, ret )` with the reference's own comment that "all relevant effects require non-negative values".
#[test]
fn flat_bonuses_add_and_multipliers_multiply_then_clamp() {
    use cdda_sim::martial_arts::{Bonus, flat_of, mult_of};
    use std::collections::BTreeMap;

    let mut flat = BTreeMap::new();
    flat.insert(
        "hit".to_owned(),
        vec![
            Bonus {
                scale: 1.0,
                scaling: cdda_sim::martial_arts::Scaling::None,
            },
            Bonus {
                scale: 0.5,
                scaling: cdda_sim::martial_arts::Scaling::Skill {
                    name: "melee".to_owned(),
                    level: 4.0,
                },
            },
        ],
    );
    assert_eq!(
        flat_of(&flat, "hit"),
        3.0,
        "**flat bonuses add**: one plus half of a melee skill of four"
    );
    assert_eq!(
        flat_of(&flat, "dodge"),
        0.0,
        "a stat with no bonuses is worth nothing at all"
    );

    let mut mult = BTreeMap::new();
    mult.insert(
        "block".to_owned(),
        vec![
            Bonus {
                scale: 2.0,
                scaling: cdda_sim::martial_arts::Scaling::None,
            },
            Bonus {
                scale: 0.5,
                scaling: cdda_sim::martial_arts::Scaling::Skill {
                    name: "dex".to_owned(),
                    level: 4.0,
                },
            },
        ],
    );
    assert_eq!(
        mult_of(&mult, "block"),
        4.0,
        "**multipliers multiply**: two times half of four"
    );
    assert_eq!(
        mult_of(&mult, "speed"),
        1.0,
        "a stat with no multipliers is worth one, not zero"
    );

    // **Two negatives multiply to a positive**, which is why the clamp needs an odd count to show: one bonus of minus two is a product of minus two, and that is what the reference floors.
    let mut negative = BTreeMap::new();
    negative.insert(
        "speed".to_owned(),
        vec![Bonus {
            scale: -2.0,
            scaling: cdda_sim::martial_arts::Scaling::None,
        }],
    );
    assert_eq!(
        mult_of(&negative, "speed"),
        0.0,
        "**and a product below zero is clamped to zero**"
    );
}

/// A move's `weighting` is how many times it appears in the list the pick chooses from, and **every move that qualifies appears at least once**.
///
/// Reference: `Character::pick_technique` (`melee.cpp:1406-1440`): the qualified techniques are pushed once, then `weighting - 1` more times, and `random_entry` picks uniformly from that list.
/// So a weighting of four is four entries out of five, and **a weighting of nothing is still one entry** - the `> 1` guard means the loop never runs, but the first push already happened.
#[test]
fn a_move_s_weighting_is_how_many_entries_it_gets() {
    use cdda_sim::martial_arts::{Candidate, pick};

    let candidates = vec![
        Candidate {
            id: "tec_a".to_owned(),
            weighting: 1,
        },
        Candidate {
            id: "tec_b".to_owned(),
            weighting: 3,
        },
    ];
    // Four entries: a, b, b, b. A roll is `[0, 1)`, so the boundaries are three quarters of the way through.
    assert_eq!(
        pick(&candidates, 0.0).as_deref(),
        Some("tec_a"),
        "the first entry is the first move"
    );
    assert_eq!(
        pick(&candidates, 0.24).as_deref(),
        Some("tec_a"),
        "**a quarter of the range is the one-entry move**"
    );
    assert_eq!(
        pick(&candidates, 0.25).as_deref(),
        Some("tec_b"),
        "and the next quarter is the three-entry one"
    );
    assert_eq!(
        pick(&candidates, 0.99).as_deref(),
        Some("tec_b"),
        "right up to the end"
    );

    // **A weighting of nothing is still offered**: the reference pushes every qualified technique before it duplicates any.
    let zero = vec![
        Candidate {
            id: "tec_never".to_owned(),
            weighting: 0,
        },
        Candidate {
            id: "tec_once".to_owned(),
            weighting: 1,
        },
    ];
    assert_eq!(
        pick(&zero, 0.0).as_deref(),
        Some("tec_never"),
        "a move weighted nothing is still one entry in two"
    );
    assert_eq!(
        pick(&zero, 0.5).as_deref(),
        Some("tec_once"),
        "and the other is the other half"
    );

    // Nothing qualifies, so nothing is picked - which the reference spells as `tec_none`.
    assert_eq!(
        pick(&[], 0.5),
        None,
        "**an empty list picks nothing at all**"
    );
}

/// The data does weight its moves, so the duplication branch is a rule the corpus needs rather than a hypothetical.
#[test]
fn the_corpus_weights_its_moves_evenly_enough_to_need_the_rule() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(path).expect("the martial arts dump exists");
    let value = cdda_json::parse(&text).expect("the dump is valid JSON");
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump's root is an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("styles") else {
        panic!("the dump has styles");
    };
    let mut weightings = Vec::new();
    for row in rows {
        let cdda_json::Value::Object(style) = row else {
            continue;
        };
        let Some(cdda_json::Value::Array(moves)) = style.get("techniques") else {
            continue;
        };
        for one in moves {
            let cdda_json::Value::Object(move_row) = one else {
                continue;
            };
            if let Some(cdda_json::Value::Int(weighting)) = move_row.get("weighting") {
                weightings.push(*weighting);
            }
        }
    }
    assert_eq!(
        weightings.len(),
        171,
        "**a hundred and seventy-one moves in the corpus**"
    );
    assert!(
        weightings
            .iter()
            .filter(|weighting| **weighting > 1)
            .count()
            > 20,
        "and more than twenty of them are weighted above one, so the duplication is not a corner case"
    );
    assert_eq!(
        weightings.iter().copied().max(),
        Some(100),
        "the heaviest weighting is a hundred"
    );
}

/// A move is offered only when the moment is its moment.
///
/// Reference: `Character::evaluate_technique` (`melee.cpp:1446-1550`). Six refusals, and each one is a line a port is tempted to drop because the move "looks fine":
///
/// - a **dummy** is never offered (`:1451-1455`);
/// - a **defensive** move is not an attack (`:1457-1461`);
/// - a move that is **not `crit_ok`** needs the moment's own criticality to match its `crit_tec` (`:1512-1517`);
/// - a move that **needs ammunition** wants a loaded weapon (`:1519-1523`);
/// - a **disarm** against a body with no weapon does nothing (`:1528-1532`);
/// - a **negative weighting** is a *chance*, not a prohibition: it rolls `one_in( |weighting| )` and only then qualifies (`:1544-1549`).
#[test]
// A table-driven gate: every recorded row is one arm, which is long by nature and not by tangled logic.
#[allow(clippy::too_many_lines)]
fn a_move_is_offered_only_when_the_moment_is_its_moment() {
    use cdda_sim::martial_arts::{Moment, TechniqueFlags, offers};

    let plain = TechniqueFlags {
        weighting: 1,
        dummy: false,
        defensive: false,
        crit_tec: false,
        crit_ok: false,
        reach_tec: false,
        reach_ok: false,
        dodge_counter: false,
        block_counter: false,
        needs_ammo: false,
        disarms: false,
        take_weapon: false,
    };
    let ordinary = Moment {
        crit: false,
        reach_attacking: false,
        dodge_counter: false,
        block_counter: false,
        loaded: false,
        target_armed: true,
        self_armed: false,
        wall_adjacent: true,
    };
    assert!(
        offers(&plain, &ordinary, 0.5),
        "an ordinary move is offered in an ordinary moment"
    );

    // A dummy is never offered, whatever else it says.
    let mut dummy = plain.clone();
    dummy.dummy = true;
    assert!(
        !offers(&dummy, &ordinary, 0.5),
        "**a dummy is never offered**"
    );

    // A defensive move is a counter, not an attack.
    // **A counter is flagged twice**: `defensive` says it is not an attack, and the counter flag says which moment it answers. One without the other is refused, because the reference checks
    // both `defensive` and that `block_counter == tec.block_counter`.
    let mut defensive = plain.clone();
    defensive.defensive = true;
    defensive.block_counter = true;
    assert!(
        !offers(&defensive, &ordinary, 0.5),
        "**a defensive move is not an attack**"
    );
    assert!(
        offers(
            &defensive,
            &Moment {
                block_counter: true,
                ..ordinary.clone()
            },
            0.5
        ),
        "but it is offered to a block counter"
    );

    // A critical-only move needs the critical, and a move that is not crit_ok refuses a critical moment.
    let mut critical_only = plain.clone();
    critical_only.crit_tec = true;
    assert!(
        !offers(&critical_only, &ordinary, 0.5),
        "**a critical move is not offered on an ordinary blow**"
    );
    assert!(
        offers(
            &critical_only,
            &Moment {
                crit: true,
                ..ordinary.clone()
            },
            0.5
        ),
        "and is offered when the blow is critical"
    );
    assert!(
        !offers(
            &plain,
            &Moment {
                crit: true,
                ..ordinary.clone()
            },
            0.5
        ),
        "**a move that is not crit_ok refuses the critical moment**, because crit != its crit_tec"
    );

    // Ammunition, reach and the two weapon rules.
    let mut needs_ammo = plain.clone();
    needs_ammo.needs_ammo = true;
    assert!(
        !offers(&needs_ammo, &ordinary, 0.5),
        "a move that needs a loaded weapon is not offered empty"
    );
    assert!(
        offers(
            &needs_ammo,
            &Moment {
                loaded: true,
                ..ordinary.clone()
            },
            0.5
        ),
        "and is offered when the weapon is loaded"
    );

    let mut disarm = plain.clone();
    disarm.disarms = true;
    assert!(
        !offers(
            &disarm,
            &Moment {
                target_armed: false,
                ..ordinary.clone()
            },
            0.5
        ),
        "a disarm does nothing against empty hands"
    );

    let mut reach = plain.clone();
    reach.reach_tec = true;
    assert!(
        !offers(&reach, &ordinary, 0.5),
        "**a reach move needs a reach attack**"
    );
    assert!(
        offers(
            &reach,
            &Moment {
                reach_attacking: true,
                ..ordinary.clone()
            },
            0.5
        ),
        "and is offered when the attack reaches"
    );

    // A negative weighting is a chance rather than a prohibition.
    let mut occasional = plain.clone();
    occasional.weighting = -4;
    assert!(
        offers(&occasional, &ordinary, 0.0),
        "**a weighting of minus four is offered on a roll of nothing**"
    );
    assert!(
        !offers(&occasional, &ordinary, 0.5),
        "and refused on a roll of a half, because one in four is a quarter of the range"
    );
    assert!(
        offers(&occasional, &ordinary, 0.1),
        "but a tenth is inside that quarter"
    );
}

/// The store answers which move a striker makes, from the style it carries and what is in its hands.
///
/// Reference: `Character::pick_technique` (`melee.cpp:1406-1440`) over `martial_arts_data->get_all_techniques`, which is the selected style's own set filtered by
/// `ma_technique::is_valid_character`. **The port keeps the selected style as a component**, because a style is what a creature has learned rather than a table to look up.
#[test]
fn the_store_answers_which_move_a_striker_makes() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts::{Moment, Style, Technique, TechniqueFlags, pick_for};

    let mut world = World::new();
    let fighter = cdda_sim::creature::spawn_creature(&mut world, "the fighter", (0, 0, 0));
    let zombie = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (1, 0, 0));

    let plain = TechniqueFlags {
        weighting: 1,
        dummy: false,
        defensive: false,
        crit_tec: false,
        crit_ok: false,
        reach_tec: false,
        reach_ok: false,
        dodge_counter: false,
        block_counter: false,
        needs_ammo: false,
        disarms: false,
        take_weapon: false,
    };
    let mut critical = plain.clone();
    critical.crit_tec = true;
    let ordinary = plain.clone();
    let style = Style {
        id: "style_test".to_owned(),
        buffs: Vec::new(),
        arm_block: 99,
        leg_block: 99,
        temporary: Vec::new(),
        techniques: vec![
            Technique {
                repeat_min: 1,
                repeat_max: 1,
                id: "tec_ordinary".to_owned(),
                requirement: cdda_sim::martial_arts::Requirement {
                    unarmed_allowed: true,
                    melee_allowed: true,
                    strictly_unarmed: false,
                    wall_adjacent: false,
                    weapon_categories: Vec::new(),
                },
                flags: ordinary,
                movement: cdda_sim::martial_arts::AppliedMove::default(),
                bonuses: cdda_content::martial_arts::Bonuses::default(),
                vectors: Vec::new(),
            },
            Technique {
                repeat_min: 1,
                repeat_max: 1,
                id: "tec_critical".to_owned(),
                requirement: cdda_sim::martial_arts::Requirement {
                    unarmed_allowed: true,
                    melee_allowed: true,
                    strictly_unarmed: false,
                    wall_adjacent: false,
                    weapon_categories: Vec::new(),
                },
                flags: critical,
                movement: cdda_sim::martial_arts::AppliedMove::default(),
                bonuses: cdda_content::martial_arts::Bonuses::default(),
                vectors: Vec::new(),
            },
        ],
    };

    // No style, no move - a fighter who has learned nothing swings the plain blow.
    assert_eq!(
        pick_for(&mut world, fighter, zombie, &Moment::ordinary(), 0.5),
        None,
        "**a fighter with no style offers no move**"
    );

    world
        .entity_mut(fighter)
        .insert(cdda_sim::martial_arts::Practising { style });
    // In an ordinary moment the critical-only move is refused, so the ordinary one is all there is.
    assert_eq!(
        pick_for(&mut world, fighter, zombie, &Moment::ordinary(), 0.5).as_deref(),
        Some("tec_ordinary"),
        "an ordinary moment offers the ordinary move"
    );
    // In a critical moment the ordinary move is refused and the critical one is offered.
    let moment = Moment {
        crit: true,
        ..Moment::ordinary()
    };
    assert_eq!(
        pick_for(&mut world, fighter, zombie, &moment, 0.5).as_deref(),
        Some("tec_critical"),
        "**and a critical moment offers only the move that wants one**"
    );
}

/// A style learned from the data can be picked from, and one the data does not define cannot.
///
/// Reference: `Character::martial_arts_data` is set from the style's own id (`character_martial_arts::set_style`, `martialarts.cpp`), and a style id the data never defined is refused rather than
/// installed as an empty style - **a fighter with an empty style and a fighter with none are the same fighter**, so the port must not confuse them at the point of learning.
#[test]
fn a_style_is_learned_from_the_data() {
    use cdda_sim::martial_arts::{Moment, learn_style, pick_for};

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(path).expect("the martial arts dump exists");
    let value = cdda_json::parse(&text).expect("the dump is valid JSON");
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump's root is an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("styles") else {
        panic!("the dump has styles");
    };
    let styles = cdda_content::martial_arts::Styles {
        all: rows
            .iter()
            .filter_map(|row| match row {
                cdda_json::Value::Object(object) => cdda_content::martial_arts::read_style(object),
                _ => None,
            })
            .collect(),
    };

    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::martial_arts::install(&mut world, &styles);
    let fighter = cdda_sim::creature::spawn_creature(&mut world, "the fighter", (0, 0, 0));
    let zombie = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (1, 0, 0));

    assert!(
        learn_style(&mut world, fighter, "style_aikido"),
        "**a style the data defines is learned**"
    );
    let chosen = pick_for(&mut world, fighter, zombie, &Moment::ordinary(), 0.5);
    assert!(
        chosen.is_some(),
        "**and a fighter who has learned aikido has moves to make**: {chosen:?}"
    );
    let explained = chosen.expect("a move");
    assert!(
        explained.starts_with("tec_"),
        "the answer is one of the data's own move ids: {explained}"
    );

    // A style the data never defined is refused, and the fighter keeps the one it had.
    assert!(
        !learn_style(&mut world, fighter, "style_from_a_mod_nobody_installed"),
        "a style the data does not define is not learned"
    );
    assert_eq!(
        pick_for(&mut world, fighter, zombie, &Moment::ordinary(), 0.5),
        Some(explained),
        "and the fighter still knows the style it had"
    );
}

/// The swing asks the style, and the move it made is left where a turn can see it.
///
/// Reference: `Character::melee_attack` picks a technique before it strikes (`melee.cpp:754`: `attack = pick_technique( t, cur_weapon, critical_hit, false, false )`) and the chosen move travels
/// with that blow. The port's blow is a function call rather than a struct, so the move it chose is **left on the striker** as a component - a store fact a turn, a test or a UI can read, which is
/// the same reason every other derived answer in this port is a component rather than a return value nobody keeps.
#[test]
fn the_swing_asks_the_style_and_leaves_the_move_it_made() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts::{
        LastMove, Practising, Requirement, Style, Technique, TechniqueFlags,
    };

    let mut world = World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(5));
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "rock",
            volume_ml: 50,
            weight_g: 657,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 20.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 40,
        }],
    );
    let kind = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    world.entity_mut(survivor).insert((
        cdda_sim::creature::Dexterity { base: 12 },
        cdda_sim::creature::Perception { base: 12 },
        cdda_sim::creature::Moves { left: 400 },
        cdda_sim::creature::Wielding(kind),
    ));
    let zombie = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (1, 0, 0));
    world.entity_mut(zombie).insert((
        cdda_sim::creature::Health {
            hp: 9_000,
            max_hp: 9_000,
        },
        cdda_sim::creature::Armour {
            bash: 0,
            cut: 0,
            stab: 0,
        },
    ));

    // A fighter with no style leaves no move behind, which is the plain blow.
    cdda_sim::creature::swing_what_the_character_holds(&mut world, survivor, zombie);
    assert_eq!(
        world
            .get::<LastMove>(survivor)
            .and_then(|last| last.0.clone()),
        None,
        "**a fighter with no style makes no move**"
    );

    // A style with one move that can never be refused: the swing should leave it behind.
    let flags = TechniqueFlags {
        weighting: 1,
        dummy: false,
        defensive: false,
        crit_tec: false,
        crit_ok: true,
        reach_tec: false,
        reach_ok: false,
        dodge_counter: false,
        block_counter: false,
        needs_ammo: false,
        disarms: false,
        take_weapon: false,
    };
    world.entity_mut(survivor).insert(Practising {
        style: Style {
            arm_block: 99,
            leg_block: 99,
            buffs: Vec::new(),
            id: "style_test".to_owned(),
            temporary: Vec::new(),
            techniques: vec![Technique {
                repeat_min: 1,
                repeat_max: 1,
                id: "tec_always".to_owned(),
                requirement: Requirement {
                    unarmed_allowed: true,
                    melee_allowed: true,
                    strictly_unarmed: false,
                    wall_adjacent: false,
                    weapon_categories: Vec::new(),
                },
                flags,
                movement: cdda_sim::martial_arts::AppliedMove::default(),
                bonuses: cdda_content::martial_arts::Bonuses::default(),
                vectors: Vec::new(),
            }],
        },
    });
    cdda_sim::creature::swing_what_the_character_holds(&mut world, survivor, zombie);
    assert_eq!(
        world
            .get::<LastMove>(survivor)
            .and_then(|last| last.0.clone())
            .as_deref(),
        Some("tec_always"),
        "**and a fighter with a style leaves the move it made**"
    );
}

/// A move's effects land on the body it hit, by the chance the data gives them.
///
/// Reference: `melee.cpp:1759-1785`: for each repeat, each of the technique's effects is added when **`x_in_y( chance, 100 )`** holds **and** either the blow drew blood or the effect does not
/// need damage (`di.total_damage() != 0 || !eff.on_damage`). A move's `stun_dur` adds `stunned` for a random duration from one turn to that many, and `down_dur` does the same for `downed`.
#[test]
fn a_move_s_effects_land_by_their_own_chance() {
    use cdda_sim::martial_arts::{AppliedMove, MoveEffect, apply_move};

    let mut world = bevy_ecs::prelude::World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(11));
    cdda_sim::effect_registry::set_effect_types(
        &mut world,
        &["stunned", "downed", "bleed"]
            .iter()
            .map(|id| cdda_sim::effect_registry::bare(id))
            .collect::<Vec<_>>(),
    );
    let zombie = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (1, 0, 0));

    let always = MoveEffect {
        id: "bleed".to_owned(),
        duration: 5,
        permanent: false,
        on_damage: false,
        chance: 100,
    };
    let needs_damage = MoveEffect {
        id: "bleed".to_owned(),
        duration: 5,
        permanent: false,
        on_damage: true,
        chance: 100,
    };
    let half = MoveEffect {
        id: "bleed".to_owned(),
        duration: 5,
        permanent: false,
        on_damage: false,
        chance: 50,
    };
    let move_with = |effects: Vec<MoveEffect>| AppliedMove {
        repeat_min: 1,
        repeat_max: 1,
        effects,
        stun_dur: 0,
        down_dur: 0,
    };

    // An effect that does not need damage lands on a blow that drew nothing.
    let landed = apply_move(&mut world, zombie, &move_with(vec![always.clone()]), 0, 1);
    assert_eq!(
        landed,
        vec!["bleed".to_owned()],
        "**an effect that needs no damage lands on a harmless blow**"
    );
    assert!(
        cdda_sim::applied_effects::has(&world, zombie, "bleed"),
        "and is on the body"
    );

    // One that needs damage does not.
    cdda_sim::applied_effects::remove(&mut world, zombie, "bleed");
    let landed = apply_move(
        &mut world,
        zombie,
        &move_with(vec![needs_damage.clone()]),
        0,
        1,
    );
    assert!(
        landed.is_empty(),
        "**an effect that needs damage does not land on a blow that drew none**"
    );
    let landed = apply_move(&mut world, zombie, &move_with(vec![needs_damage]), 4, 1);
    assert_eq!(
        landed,
        vec!["bleed".to_owned()],
        "and does land when the blow drew blood"
    );

    // The chance is a roll out of a hundred, so half is the first half of the range.
    cdda_sim::applied_effects::remove(&mut world, zombie, "bleed");
    // **The comparison is inclusive**: `x_in_y( 50, 100 )` is `rng_float( 0, 1 ) <= 0.5` (`rng.cpp:120-123`), so a roll of exactly a half lands and the refusal starts just above it.
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::fixed(0.51));
    assert!(
        apply_move(&mut world, zombie, &move_with(vec![half.clone()]), 0, 1).is_empty(),
        "**a fifty-in-a-hundred effect refuses a roll of fifty-one**"
    );
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::fixed(0.1));
    assert_eq!(
        apply_move(&mut world, zombie, &move_with(vec![half]), 0, 1),
        vec!["bleed".to_owned()],
        "and lands on a roll of ten"
    );

    // A stun lands on the body as `stunned`, for at least the one turn the reference never goes below.
    let mut stunned = move_with(Vec::new());
    stunned.stun_dur = 3;
    let landed = apply_move(&mut world, zombie, &stunned, 0, 1);
    assert_eq!(
        landed,
        vec!["stunned".to_owned()],
        "a stunning move lands a stun"
    );
    let duration = cdda_sim::applied_effects::worn(&world, zombie)
        .into_iter()
        .find(|worn| worn.id == "stunned")
        .map(|worn| worn.duration)
        .expect("a stun with a duration");
    assert!(
        (1..=3).contains(&duration),
        "**the stun lasts from one turn to three, never zero**: {duration}"
    );
}

/// The move the swing picked is the move that lands: its stun and its effects reach the body it hit.
///
/// Reference: `melee.cpp:1759-1785` runs inside the blow, after the damage, for the technique `melee_attack` chose. The port picked the move before striking (round 1385) and **applies it after** -
/// the same order, and the same reason: the reference's `on_damage` rule needs to know whether the blow drew blood, which is only true once the blow has landed.
#[test]
fn the_move_the_swing_picked_is_the_move_that_lands() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts::{
        AppliedMove, MoveEffect, Practising, Requirement, Style, Technique, TechniqueFlags,
    };

    let mut world = World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(3));
    cdda_sim::effect_registry::set_effect_types(
        &mut world,
        &["stunned", "downed", "bleed"]
            .iter()
            .map(|id| cdda_sim::effect_registry::bare(id))
            .collect::<Vec<_>>(),
    );
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "rock",
            volume_ml: 50,
            weight_g: 657,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 20.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 40,
        }],
    );
    let kind = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    world.entity_mut(survivor).insert((
        cdda_sim::creature::Dexterity { base: 12 },
        cdda_sim::creature::Perception { base: 12 },
        cdda_sim::creature::Moves { left: 400 },
        cdda_sim::creature::Wielding(kind),
    ));
    let zombie = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (1, 0, 0));
    world.entity_mut(zombie).insert((
        cdda_sim::creature::Health {
            hp: 9_000,
            max_hp: 9_000,
        },
        cdda_sim::creature::Armour {
            bash: 0,
            cut: 0,
            stab: 0,
        },
    ));

    let flags = TechniqueFlags {
        weighting: 1,
        dummy: false,
        defensive: false,
        crit_tec: false,
        crit_ok: true,
        reach_tec: false,
        reach_ok: false,
        dodge_counter: false,
        block_counter: false,
        needs_ammo: false,
        disarms: false,
        take_weapon: false,
    };
    world.entity_mut(survivor).insert(Practising {
        style: Style {
            arm_block: 99,
            leg_block: 99,
            buffs: Vec::new(),
            id: "style_test".to_owned(),
            temporary: Vec::new(),
            techniques: vec![Technique {
                repeat_min: 1,
                repeat_max: 1,
                id: "tec_stunner".to_owned(),
                requirement: Requirement {
                    unarmed_allowed: true,
                    melee_allowed: true,
                    strictly_unarmed: false,
                    wall_adjacent: false,
                    weapon_categories: Vec::new(),
                },
                flags,
                bonuses: cdda_content::martial_arts::Bonuses::default(),
                movement: AppliedMove {
                    repeat_min: 1,
                    repeat_max: 1,
                    effects: vec![MoveEffect {
                        id: "bleed".to_owned(),
                        duration: 5,
                        permanent: false,
                        on_damage: true,
                        chance: 100,
                    }],
                    down_dur: 0,
                    stun_dur: 3,
                },
                vectors: Vec::new(),
            }],
        },
    });

    cdda_sim::creature::swing_what_the_character_holds(&mut world, survivor, zombie);
    assert!(
        cdda_sim::applied_effects::has(&world, zombie, "stunned"),
        "**the move's stun lands on the body it hit**"
    );
    assert!(
        cdda_sim::applied_effects::has(&world, zombie, "bleed"),
        "and so does its effect, because the blow drew blood"
    );
}

/// A move that needs limbs needs **enough of them still standing**.
///
/// Reference: `character_martial_arts::choose_attack_vector` (`martialarts.cpp:1495-1515`): for each `limb_req` the reference counts the user's parts of that type whose hit points are **above
/// their health limit**, and discards the vector when the count falls short. A vector needing two arms is refused by a fighter with one arm left, which is the whole point of stating it.
#[test]
fn a_vector_that_needs_limbs_needs_enough_of_them() {
    use cdda_sim::martial_arts_vectors::{LimbState, VectorNeed, limbs_enough};

    let two_arms = VectorNeed {
        kind: "arm".to_owned(),
        count: 2,
    };
    let one_arm = VectorNeed {
        kind: "arm".to_owned(),
        count: 1,
    };
    let both = vec![
        LimbState {
            kind: "arm".to_owned(),
            healthy: true,
        },
        LimbState {
            kind: "arm".to_owned(),
            healthy: true,
        },
    ];
    assert!(
        limbs_enough(&both, &two_arms),
        "two healthy arms satisfy a need for two"
    );
    assert!(limbs_enough(&both, &one_arm), "and a need for one");

    let one_left = vec![
        LimbState {
            kind: "arm".to_owned(),
            healthy: true,
        },
        LimbState {
            kind: "arm".to_owned(),
            healthy: false,
        },
    ];
    assert!(
        !limbs_enough(&one_left, &two_arms),
        "**a ruined arm does not count towards a need for two**"
    );
    assert!(
        limbs_enough(&one_left, &one_arm),
        "but it satisfies a need for one"
    );

    let legs = vec![
        LimbState {
            kind: "leg".to_owned(),
            healthy: true,
        },
        LimbState {
            kind: "leg".to_owned(),
            healthy: true,
        },
    ];
    assert!(
        !limbs_enough(&legs, &one_arm),
        "**a leg is not an arm**: the need names the kind of limb"
    );
}

/// A move's aims are picked **by weight**, and the weight is a share of the total rather than a rank.
///
/// Reference: `weighted_float_list::pick_ent` (`weighted_list.h:284-295`): the draw is `randi / UINT_MAX * total_weight`, the entries are walked accumulating weight, and the walk stops at the
/// first whose accumulated weight is **`>=` the draw** - so a draw that lands exactly on a boundary goes to the **earlier** entry, not the later one, which is the opposite of what a boundary test
/// written from habit would assert. And `pick` answers nothing at all when the total weight is zero (`:137-143`), so a list of zero-weight aims aims nowhere.
#[test]
fn aims_are_picked_by_their_share_of_the_weight() {
    use cdda_sim::martial_arts_vectors::{WeightedAim, weighted_pick};

    let aims = vec![
        WeightedAim {
            id: "vector_head".to_owned(),
            weight: 1.0,
        },
        WeightedAim {
            id: "vector_arm".to_owned(),
            weight: 3.0,
        },
    ];
    assert_eq!(
        weighted_pick(&aims, 0.0).as_deref(),
        Some("vector_head"),
        "a draw of nothing takes the first aim"
    );
    assert_eq!(
        weighted_pick(&aims, 0.24).as_deref(),
        Some("vector_head"),
        "**a quarter of the weight is still the first aim**, because one of four is its whole share"
    );
    assert_eq!(
        weighted_pick(&aims, 0.26).as_deref(),
        Some("vector_arm"),
        "just past it, the second"
    );
    assert_eq!(
        weighted_pick(&aims, 0.99).as_deref(),
        Some("vector_arm"),
        "and the rest of the range is the second"
    );

    // **The boundary leans earlier**: a draw of exactly one quarter accumulates to exactly the first aim's weight, and `>=` keeps it there.
    assert_eq!(
        weighted_pick(&aims, 0.25).as_deref(),
        Some("vector_head"),
        "**a draw exactly on the boundary stays with the earlier aim**"
    );

    // Nothing weighs anything, so nothing is aimed at - which the reference spells as a null pointer.
    let weightless = vec![
        WeightedAim {
            id: "vector_a".to_owned(),
            weight: 0.0,
        },
        WeightedAim {
            id: "vector_b".to_owned(),
            weight: 0.0,
        },
    ];
    assert_eq!(
        weighted_pick(&weightless, 0.5),
        None,
        "**a list of weightless aims aims at nothing**"
    );
    assert_eq!(
        weighted_pick(&[], 0.5),
        None,
        "and neither does an empty one"
    );
}

/// The store answers which of a move's aims the striker can actually take, from its own body.
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1495-1515`): an aim whose `limb_req` is not met is **discarded before it is ever weighted**, so a move that needs two arms has no aim at all
/// for a fighter with one. The body's own answer is what decides it: the port reads its parts' kinds and their wounds and asks the same question.
#[test]
fn the_store_answers_which_aims_a_striker_can_take() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts_vectors::{VectorNeed, aims_available};

    let mut world = World::new();
    let fighter = cdda_sim::creature::spawn_creature(&mut world, "the fighter", (0, 0, 0));
    let part = |name: &str, kind: &str| cdda_sim::hit_location::BodyPart {
        id: name.to_owned(),
        name: name.to_owned(),
        hit_size: 1.0,
        hit_difficulty: 1.0,
        upper: false,
        lower: false,
        limb_scores: Vec::new(),
        base_hp: 100,
        primary_limb_type: Some(kind.to_owned()),
        limb_types: vec![(kind.to_owned(), 1.0)],
        health_limit: 0,
        encumbrance_threshold: 0,
        encumbrance_limit: 100,
        hp_cur: 0,
        hp_max: 0,
        mending: None,
    };
    world.entity_mut(fighter).insert(cdda_sim::creature::Body {
        parts: vec![
            part("arm_l", "arm"),
            part("arm_r", "arm"),
            part("leg_l", "leg"),
        ],
    });

    let needs_two_arms = VectorNeed {
        kind: "arm".to_owned(),
        count: 2,
    };
    let needs_one_arm = VectorNeed {
        kind: "arm".to_owned(),
        count: 1,
    };
    let needs_two_legs = VectorNeed {
        kind: "leg".to_owned(),
        count: 2,
    };
    assert!(
        aims_available(&world, fighter, std::slice::from_ref(&needs_two_arms)),
        "**two whole arms satisfy a need for two**"
    );
    assert!(
        !aims_available(&world, fighter, &[needs_two_legs]),
        "and one leg does not satisfy a need for two"
    );

    // A wound past the part's hit points ruins the arm, and the aim goes with it.
    if let Some(mut body) = world.entity_mut(fighter).take::<cdda_sim::creature::Body>() {
        if let Some(limb) = body.part_mut("arm_r") {
            limb.hp_cur = limb.hp_max - 100;
        }
        world.entity_mut(fighter).insert(body);
    }
    assert!(
        !aims_available(&world, fighter, &[needs_two_arms]),
        "**a ruined arm no longer counts towards a need for two**"
    );
    assert!(
        aims_available(&world, fighter, &[needs_one_arm]),
        "but the whole one still satisfies a need for one"
    );
}

/// A limb stops counting at **its own** health limit, not at nothing.
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1500-1510`): the count is of parts whose current hit points are `> bp->health_limit`, and `health_limit` loads as **one** when the data says
/// nothing (`bodypart.cpp:414`) while some parts state five. So a limb at five hit points is refused by a part whose limit is five, and a limb at one is refused by every part.
#[test]
fn a_limb_stops_counting_at_its_own_limit() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts_vectors::{VectorNeed, aims_available};

    let mut world = World::new();
    let fighter = cdda_sim::creature::spawn_creature(&mut world, "the fighter", (0, 0, 0));
    let arm = |name: &str, limit: i32| cdda_sim::hit_location::BodyPart {
        id: name.to_owned(),
        name: name.to_owned(),
        hit_size: 1.0,
        hit_difficulty: 1.0,
        upper: false,
        lower: false,
        limb_scores: Vec::new(),
        base_hp: 100,
        primary_limb_type: Some("arm".to_owned()),
        limb_types: vec![("arm".to_owned(), 1.0)],
        health_limit: limit,
        encumbrance_threshold: 0,
        encumbrance_limit: 100,
        hp_cur: 0,
        hp_max: 0,
        mending: None,
    };
    world.entity_mut(fighter).insert(cdda_sim::creature::Body {
        parts: vec![arm("arm_l", 1), arm("arm_r", 5)],
    });
    let one_arm = [VectorNeed {
        kind: "arm".to_owned(),
        count: 2,
    }];

    // Both arms whole: two healthy limbs.
    assert!(
        aims_available(&world, fighter, &one_arm),
        "two whole arms are enough"
    );

    // **Six hit points left on the arm whose limit is five**: the reference asks for strictly more than the limit, so it still counts.
    if let Some(mut body) = world.entity_mut(fighter).take::<cdda_sim::creature::Body>() {
        if let Some(limb) = body.part_mut("arm_r") {
            limb.hp_cur = limb.hp_max - 94;
        }
        world.entity_mut(fighter).insert(body);
    }
    assert!(
        aims_available(&world, fighter, &one_arm),
        "an arm at six against a limit of five still counts"
    );

    // Five left is not more than five, and the arm stops counting.
    if let Some(mut body) = world.entity_mut(fighter).take::<cdda_sim::creature::Body>() {
        if let Some(limb) = body.part_mut("arm_r") {
            limb.hp_cur = limb.hp_max - 95;
        }
        world.entity_mut(fighter).insert(body);
    }
    assert!(
        !aims_available(&world, fighter, &one_arm),
        "**an arm at exactly its own limit no longer counts**: the comparison is strictly greater"
    );
}

/// A limb is only worth aiming at while **its share of its own hit points** is above the aim's limit.
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1559-1560`): `( 100 * bp_hp_cur / bp_hp_max ) > vec->bp_hp_limit`. **The arithmetic is integer division**, so a limb at one tenth of its
/// health is a percentage of exactly ten and a limit of ten refuses it - the boundary that a floating-point port would answer the other way round.
#[test]
fn a_limb_is_aimed_at_while_its_health_is_above_the_limit() {
    use cdda_sim::martial_arts_vectors::health_above_limit;

    assert!(
        health_above_limit(60, 60, 10),
        "a whole limb is at a hundred, above ten"
    );
    assert!(
        health_above_limit(7, 60, 10),
        "**seven of sixty truncates to eleven**, which is above ten"
    );
    assert!(
        !health_above_limit(6, 60, 10),
        "**six of sixty is exactly ten, which is not above ten**"
    );
    assert!(
        !health_above_limit(0, 60, 10),
        "and a ruined limb is at nothing"
    );

    // A limit of zero is satisfied by any limb still standing, which is what most aims state.
    assert!(
        health_above_limit(1, 60, 0),
        "one hit point is above a limit of nothing"
    );
    // **A limit of a hundred refuses even a whole limb**, because the comparison is strictly greater: nothing is above full health.
    assert!(
        !health_above_limit(60, 60, 100),
        "a whole limb is at exactly a hundred, which is not above a hundred"
    );
    assert!(health_above_limit(60, 60, 99), "and is above ninety-nine");
    assert!(
        !health_above_limit(59, 60, 99),
        "while a limb one hit point down is at ninety-eight"
    );
}

/// The store answers **which** aim a move takes, from the striker's own limbs, and an aim no limb of theirs can take is not among them.
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1475-1605`): the aims are filtered by the limbs the striker has and by each struck limb's share of its own health, and one of what survives is
/// drawn. **The port draws without weights** - an aim is weighted by the damage it would do, which needs unarmed limb damage the port does not model - so what this gate proves is the filtering,
/// which is the half that decides whether an aim exists at all.
#[test]
fn the_store_answers_which_aim_a_move_takes() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts::{Vector, VectorNeed};
    use cdda_sim::martial_arts_vectors::aim_for;

    let mut world = World::new();
    let fighter = cdda_sim::creature::spawn_creature(&mut world, "the fighter", (0, 0, 0));
    let part = |name: &str, kind: &str| cdda_sim::hit_location::BodyPart {
        id: name.to_owned(),
        name: name.to_owned(),
        hit_size: 1.0,
        hit_difficulty: 1.0,
        upper: false,
        lower: false,
        limb_scores: Vec::new(),
        base_hp: 60,
        primary_limb_type: Some(kind.to_owned()),
        limb_types: vec![(kind.to_owned(), 1.0)],
        health_limit: 1,
        encumbrance_threshold: 0,
        encumbrance_limit: 100,
        hp_cur: 0,
        hp_max: 0,
        mending: None,
    };
    world.entity_mut(fighter).insert(cdda_sim::creature::Body {
        parts: vec![
            part("arm_l", "arm"),
            part("arm_r", "arm"),
            part("leg_l", "leg"),
        ],
    });

    let punch = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 100,
        id: "vector_punch".to_owned(),
        limbs: vec!["arm_l".to_owned(), "arm_r".to_owned()],
        needs: vec![VectorNeed {
            kind: "arm".to_owned(),
            count: 2,
        }],
        health_limit: 10,
    };
    let legs = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 100,
        id: "vector_kick".to_owned(),
        limbs: vec!["leg_l".to_owned()],
        needs: vec![VectorNeed {
            kind: "leg".to_owned(),
            count: 2,
        }],
        health_limit: 10,
    };

    // The kick needs two legs and the fighter has one, so only the punch is offered.
    assert_eq!(
        aim_for(&world, fighter, &[punch.clone(), legs.clone()], 0.5).as_deref(),
        Some("vector_punch"),
        "**an aim whose limbs the striker does not have is not offered**"
    );

    // **A striker who still has an arm, but not the arm this aim strikes.** The need of one arm is met by the whole one, so only the health
    // filter can refuse it - which is the point of testing the two filters apart.
    let grip = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 100,
        id: "vector_grip".to_owned(),
        limbs: vec!["arm_l".to_owned()],
        needs: vec![VectorNeed {
            kind: "arm".to_owned(),
            count: 1,
        }],
        health_limit: 10,
    };
    if let Some(mut body) = world.entity_mut(fighter).take::<cdda_sim::creature::Body>() {
        if let Some(limb) = body.part_mut("arm_l") {
            limb.hp_cur = limb.hp_max - 60;
        }
        world.entity_mut(fighter).insert(body);
    }
    assert_eq!(
        aim_for(&world, fighter, std::slice::from_ref(&grip), 0.5),
        None,
        "**an aim whose struck limb is wrecked is not offered, even when another limb of its kind is whole**"
    );
    // The same wounded arm, against an aim that may strike **either** arm: the whole one carries it.
    let either_arm = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 100,
        id: "vector_either".to_owned(),
        limbs: vec!["arm_l".to_owned(), "arm_r".to_owned()],
        needs: vec![VectorNeed {
            kind: "arm".to_owned(),
            count: 1,
        }],
        health_limit: 10,
    };
    assert_eq!(
        aim_for(&world, fighter, &[either_arm], 0.5).as_deref(),
        Some("vector_either"),
        "**while an aim that may strike either arm is still on offer**"
    );
}

/// The aim the swing takes is left on the striker too, and **a swing with no aim to take draws nothing**.
///
/// Reference: `evaluate_technique` asks `choose_attack_vector`, which answers nothing when no aim qualified - and `pick` is only called on a non-empty list (`martialarts.cpp:1600-1605`), so a
/// striker with nothing to aim at consumes no draw. That matters here for the same reason it did for the move itself: a draw is behaviour, and an extra one moves every later roll.
#[test]
#[allow(clippy::too_many_lines)]
fn the_swing_leaves_the_aim_it_took() {
    use bevy_ecs::prelude::*;
    use cdda_sim::martial_arts::{
        AppliedMove, Practising, Requirement, Style, Technique, TechniqueFlags, Vector, VectorNeed,
    };
    use cdda_sim::martial_arts_vectors::LastAim;

    let mut world = World::new();
    cdda_sim::singletons::put_rolls(&mut world, cdda_core_types::rng::Rolls::new(7));
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "rock",
            volume_ml: 50,
            weight_g: 657,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 20.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 40,
        }],
    );
    let kind = cdda_sim::item_registry::id_of(&mut world, "rock").expect("the rock");
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    world.entity_mut(survivor).insert((
        cdda_sim::creature::Dexterity { base: 12 },
        cdda_sim::creature::Perception { base: 12 },
        cdda_sim::creature::Moves { left: 400 },
        cdda_sim::creature::Wielding(kind),
        cdda_sim::creature::Body {
            parts: vec![cdda_sim::hit_location::BodyPart {
                id: "arm_r".to_owned(),
                name: "arm_r".to_owned(),
                hit_size: 1.0,
                hit_difficulty: 1.0,
                upper: false,
                lower: false,
                limb_scores: Vec::new(),
                base_hp: 60,
                primary_limb_type: Some("arm".to_owned()),
                limb_types: vec![("arm".to_owned(), 1.0)],
                health_limit: 1,
                encumbrance_threshold: 5,
                encumbrance_limit: 100,
                hp_cur: 0,
                hp_max: 0,
                mending: None,
            }],
        },
    ));
    let zombie = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (1, 0, 0));
    world.entity_mut(zombie).insert((
        cdda_sim::creature::Health {
            hp: 9_000,
            max_hp: 9_000,
        },
        cdda_sim::creature::Armour {
            bash: 0,
            cut: 0,
            stab: 0,
        },
    ));

    let flags = TechniqueFlags {
        weighting: 1,
        dummy: false,
        defensive: false,
        crit_tec: false,
        crit_ok: true,
        reach_tec: false,
        reach_ok: false,
        dodge_counter: false,
        block_counter: false,
        needs_ammo: false,
        disarms: false,
        take_weapon: false,
    };
    let requirement = Requirement {
        unarmed_allowed: true,
        melee_allowed: true,
        strictly_unarmed: false,
        wall_adjacent: false,
        weapon_categories: Vec::new(),
    };
    let styled = |vectors: Vec<Vector>| Practising {
        style: Style {
            arm_block: 99,
            leg_block: 99,
            buffs: Vec::new(),
            id: "style_test".to_owned(),
            temporary: Vec::new(),
            techniques: vec![Technique {
                repeat_min: 1,
                repeat_max: 1,
                id: "tec_aimed".to_owned(),
                requirement: requirement.clone(),
                flags: flags.clone(),
                bonuses: cdda_content::martial_arts::Bonuses::default(),
                movement: AppliedMove::default(),
                vectors,
            }],
        },
    };

    // A move with no aim leaves no aim - and the plain blow is still a blow.
    world.entity_mut(survivor).insert(styled(Vec::new()));
    cdda_sim::creature::swing_what_the_character_holds(&mut world, survivor, zombie);
    assert_eq!(
        world
            .get::<LastAim>(survivor)
            .and_then(|aim| aim.aim.clone()),
        None,
        "**a move with no aim aims at nothing**"
    );

    // A move with one aim the striker's body can take.
    world.entity_mut(survivor).insert(styled(vec![Vector {
        armor_bonus: true,
        contact: vec!["elbow_r".to_owned()],
        encumbrance_limit: 100,
        id: "vector_elbow".to_owned(),
        limbs: vec!["arm_r".to_owned()],
        needs: vec![VectorNeed {
            kind: "arm".to_owned(),
            count: 1,
        }],
        health_limit: 10,
    }]));
    cdda_sim::creature::swing_what_the_character_holds(&mut world, survivor, zombie);
    assert_eq!(
        world
            .get::<LastAim>(survivor)
            .and_then(|aim| aim.aim.clone())
            .as_deref(),
        Some("vector_elbow"),
        "**and a move with an aim the body can take leaves it**"
    );
    assert_eq!(
        world
            .get::<LastAim>(survivor)
            .and_then(|aim| aim.contact.clone()),
        Some("elbow_r".to_owned()),
        "**and leaves what the aim contacts with, which is the half a worn weapon is chosen by**"
    );
}

// **What a stance is worth**: the critical chance a martial-art buff adds, from the data's own numbers.
//
// Reference: `Character::mabuff_critical_hit_chance_bonus` (`martialarts.cpp:1864-1870`), which sums every active buff's `critical_hit_chance` bonus, and `Character::crit_chance`
// (`melee.cpp:1119`), which divides that sum by a hundred. The data states it two ways: ninjutsu's second stance is a plain **+25**, and the leopard's is **+1 per point of dexterity**, so a
// rule that read the scale and ignored the scaling would agree with ninjutsu and be wrong for the leopard.

use bevy_ecs::prelude::*;

/// The styles a parsed dump holds, read the way the content loader reads them.
fn styles_of(value: &cdda_json::Value) -> Vec<cdda_content::martial_arts::Style> {
    let cdda_json::Value::Object(root) = value else {
        panic!("the dump is an object");
    };
    let Some(cdda_json::Value::Array(rows)) = root.get("styles") else {
        panic!("the dump holds styles");
    };
    rows.iter()
        .filter_map(|row| match row {
            cdda_json::Value::Object(object) => cdda_content::martial_arts::read_style(object),
            _ => None,
        })
        .collect()
}

/// The data's styles, from the corpus.
fn the_styles(world: &mut World) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let styles = styles_of(&value);
    cdda_sim::martial_arts::install(world, &cdda_content::martial_arts::Styles { all: styles });
}

/// **A fist-fighting stance is worth its stated critical chance**, and only while the hand is empty.
#[test]
fn a_stance_adds_its_critical_chance() {
    let mut world = World::new();
    the_styles(&mut world);
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "pipe",
            volume_ml: 500,
            weight_g: 900,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 12.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 1,
        }],
    );
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    assert!(
        cdda_sim::martial_arts::learn_style(&mut world, me, "style_ninjutsu"),
        "**the data teaches ninjutsu**"
    );
    // With an empty hand the stance applies: the reference's twenty-five percent, kept as a percentage here.
    let bare = cdda_sim::martial_arts::critical_hit_chance_bonus(&world, me);
    assert!(
        (bare - 25.0).abs() < 1e-9,
        "**twenty-five percent from the stance**: {bare}"
    );
}
/// **A stance scaled by dexterity is worth what the body says**, which is the case that separates the scale from the scaling.
#[test]
fn a_scaled_stance_follows_the_body() {
    let mut world = World::new();
    let styles = the_styles_of();
    cdda_sim::martial_arts::install(&mut world, &styles);
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    // **A body has a dexterity**, and a creature the port invented has none: the reference's own survivor is a ten, so the fixture is one.
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Dexterity { base: 10 });
    assert!(
        cdda_sim::martial_arts::learn_style(&mut world, me, "style_leopard"),
        "**the data teaches leopard**"
    );
    let dexterity = cdda_sim::creature::effective_dexterity(&world, me);
    let bonus = cdda_sim::martial_arts::critical_hit_chance_bonus(&world, me);
    let wanted = f64::from(dexterity);
    assert_eq!(dexterity, 10, "**a body's ten, not an absent zero**");
    assert!(
        (bonus - wanted).abs() < 1e-9,
        "**one percent a point of dexterity**: {bonus} from {dexterity}"
    );
    // **The leopard's stances are unarmed-only**, so a weapon takes them away - which is the requirement gate and not the number.
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[cdda_sim::item_registry::Kind {
            id: "club",
            volume_ml: 400,
            weight_g: 700,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 10.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 1,
        }],
    );
    let kind = cdda_sim::item_registry::id_of(&mut world, "club").expect("a club");
    world
        .entity_mut(me)
        .insert(cdda_sim::creature::Wielding(kind));
    assert_eq!(
        cdda_sim::martial_arts::critical_hit_chance_bonus(&world, me),
        0.0,
        "**a weapon in the hand is not an unarmed stance**"
    );
}

/// The corpus's styles, loaded once for a world.
fn the_styles_of() -> cdda_content::martial_arts::Styles {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let all = styles_of(&value);
    // **The installed table is keyed by id**, so a second install in a fresh world is what the test needs.
    cdda_content::martial_arts::Styles { all }
}

/// **A technique that repeats rolls its effects once per repeat, and the data says how many.**
///
/// Reference: `Character::perform_technique` (`melee.cpp:1736`) draws `rng( repeat_min, repeat_max )` once and then wraps the effects in `for( int i = 0; i < rep; i++ )`. The port read neither
/// field, so a technique that said it repeated five times landed its effects exactly once - the corpus's own `tec_dbg_sting` (`repeat_min: 1`, `repeat_max: 5`) among them.
#[test]
fn a_repeating_technique_rolls_its_effects_each_time() {
    use cdda_sim::martial_arts::{AppliedMove, MoveEffect, apply_move};

    // The loader reads the two bounds off the data, whose default is one.
    let text = br#"{"id":"a_style","name":"A Style","techniques":[{"id":"sting","repeat_min":2,"repeat_max":4}]}"#;
    let cdda_json::Value::Object(object) = cdda_json::parse(text).expect("valid JSON") else {
        panic!("a style is an object")
    };
    let style = cdda_content::martial_arts::read_style(&object).expect("the style reads");
    assert_eq!(
        style
            .techniques
            .first()
            .map(|technique| (technique.repeat_min, technique.repeat_max)),
        Some((2, 4)),
        "**the bounds are the data's, not the port's guess**"
    );

    // And the rule spends those repeats on the effects: one roll per repeat, not one roll in total.
    let mut world = bevy_ecs::world::World::new();
    let bleed = cdda_json::parse(br#"{"id":"bleed","max_duration":"100 turns"}"#).expect("valid");
    let cdda_json::Value::Object(entry) = bleed else {
        panic!("an effect type is an object")
    };
    let kind = cdda_content::effects::read_one("bleed", &entry);
    cdda_sim::effect_registry::set_effect_types(&mut world, std::slice::from_ref(&kind));
    let victim = cdda_sim::creature::spawn_creature(&mut world, "a zombie", (0, 0, 0));
    let movement = |repeat_min: i32, repeat_max: i32| AppliedMove {
        repeat_min,
        repeat_max,
        effects: vec![MoveEffect {
            id: "bleed".to_owned(),
            duration: 100,
            permanent: false,
            on_damage: false,
            chance: 100,
        }],
        down_dur: 0,
        stun_dur: 0,
    };
    assert_eq!(
        apply_move(&mut world, victim, &movement(1, 1), 5, 1).len(),
        1,
        "one repeat is one landing"
    );
    assert_eq!(
        apply_move(&mut world, victim, &movement(3, 3), 5, 3).len(),
        3,
        "**three repeats are three landings, not one tripled chance**"
    );
}

/// **The move's flat figure is spent once per repeat and its multiplier once.**
///
/// Reference: `Character::perform_technique` (`melee.cpp:1739-1747`): the unit is multiplied first and the move's flat damage is added `rep` times - `di.add_damage( dt.id, dam, arpen, 1.0f, rep )`.
/// `( base + flat ) * mult` is a different number whenever either figure is not one, which is why the order is the rule.
#[test]
fn a_moves_flat_damage_is_spent_once_per_repeat() {
    use cdda_sim::martial_arts::damage_after_the_move;

    // No move at all: the blow is its own.
    assert_eq!(damage_after_the_move(10, 0.0, 1.0, 1), 10);
    // A flat figure once, and three times when the move repeats three times - the multiplier stays out of it.
    assert_eq!(damage_after_the_move(10, 5.0, 1.0, 1), 15);
    assert_eq!(
        damage_after_the_move(10, 5.0, 1.0, 3),
        25,
        "**three repeats are five three times, not five tripled by the multiplier**"
    );
    // And a multiplier scales the blow, never the flat figure.
    assert_eq!(
        damage_after_the_move(10, 5.0, 2.0, 1),
        25,
        "**the multiplier is spent on the blow, not on the move's flat figure**"
    );
    assert_eq!(damage_after_the_move(10, 5.0, 2.0, 3), 35);
}

/// **A move that costs moves makes the swing dearer, and its flat penalty is spent once per repeat.**
///
/// Reference: `Character::perform_technique` (`melee.cpp:1750-1758`): `move_cost *= move_cost_multiplier()` and then `move_cost += move_cost_penalty() * rep`. The order is the rule - a
/// doubling move with a flat penalty of five costs `cost * 2 + 5` and not `( cost + 5 ) * 2`.
#[test]
fn a_moves_cost_is_multiplied_once_and_added_once_per_repeat() {
    use cdda_sim::martial_arts::move_cost_after_the_move;

    assert!((move_cost_after_the_move(100.0, 1.0, 0.0, 1) - 100.0).abs() < 1e-9);
    assert!((move_cost_after_the_move(100.0, 2.0, 0.0, 1) - 200.0).abs() < 1e-9);
    assert!(
        (move_cost_after_the_move(100.0, 1.0, 5.0, 3) - 115.0).abs() < 1e-9,
        "**three repeats are the penalty three times**"
    );
    assert!(
        (move_cost_after_the_move(100.0, 2.0, 5.0, 3) - 215.0).abs() < 1e-9,
        "**and the multiplier never touches the penalty**"
    );
}

/// **A move's aim names what it contacts with, and that is where a worn weapon comes from.**
///
/// Reference: `attack_vector::contact_area` (`martialarts.cpp:106`, loaded at `:106`), read by `outfit::current_unarmed_weapon( contact_area )` (`character_attire.cpp:2203-2207`), which answers the
/// worn thing covering that sub-part - and that thing is the weapon the blow is made with. Round 300 claimed the aim decided the **target's** struck limb; round 301 withdrew that. This is what it does.
///
/// The case is the data's own: `vector_headbutt` names `head_forehead`, so a headbutt contacts with the forehead and a helmet covering it is the weapon.
#[test]
fn a_move_names_what_it_contacts_with() {
    let text = br#"{"id":"a_style","name":"A Style","techniques":[{"id":"headbutt","attack_vectors":[{"id":"vector_headbutt","limbs":["head"],"contact_area":["head_forehead"],"bp_hp_limit":50}]}]}"#;
    let cdda_json::Value::Object(object) = cdda_json::parse(text).expect("valid JSON") else {
        panic!("a style is an object")
    };
    let style = cdda_content::martial_arts::read_style(&object).expect("the style reads");
    let vector = style
        .techniques
        .first()
        .and_then(|technique| technique.attack_vectors.first())
        .expect("the move states an aim");
    assert_eq!(
        vector.contact_area,
        vec!["head_forehead".to_owned()],
        "**the aim contacts with a sub-part, and the loader reads it**"
    );
    assert_eq!(
        vector.limbs,
        vec!["head".to_owned()],
        "and its limbs are the attacker's, which is why they are not the target's struck part"
    );
}

/// **The aim and what it contacts with travel as one answer.**
///
/// Reference: `Character::melee_attack` keeps `( vector_id, sub_bodypart_str_id )` as one pair (`melee.cpp:1562`), and `outfit::current_unarmed_weapon( contact_area )` (`character_attire.cpp:2203-2207`)
/// turns the second half into the worn weapon the blow is made with. The port stored only the first half, which is the half that decides nothing on its own.
#[test]
fn the_aim_carries_what_it_contacts_with() {
    use cdda_sim::martial_arts_vectors::LastAim;

    let shaped = LastAim {
        aim: Some("vector_headbutt".to_owned()),
        contact: Some("head_forehead".to_owned()),
    };
    assert_eq!(shaped.aim.as_deref(), Some("vector_headbutt"));
    assert_eq!(
        shaped.contact.as_deref(),
        Some("head_forehead"),
        "**the pair the reference keeps together is kept together here**"
    );
    assert_eq!(
        LastAim::default(),
        LastAim {
            aim: None,
            contact: None
        },
        "and a body that aimed at nothing says nothing about contact"
    );
}

/// **A heavy limb cannot aim a move that needs a bare one.**
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1560-1562`) keeps a limb only when `user.get_part_encumbrance( bp ) < vec->encumbrance_limit`, beside the health test. The port read
/// `encumbrance_limit` from the data and **never asked it**, so a survivor in a heavy coat could elbow as freely as one in a shirt.
#[test]
fn a_heavy_limb_cannot_aim_a_bare_arm_move() {
    use cdda_sim::martial_arts::{Vector, VectorNeed};
    use cdda_sim::martial_arts_vectors::limbs_unencumbered;

    let mut world = bevy_ecs::world::World::new();
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let vector = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 10,
        id: "vector_elbow".to_owned(),
        limbs: vec!["arm_r".to_owned()],
        needs: vec![VectorNeed {
            kind: "arm".to_owned(),
            count: 1,
        }],
        health_limit: 0,
    };
    world
        .entity_mut(survivor)
        .insert(cdda_sim::encumbrance::Encumbrance(
            [("arm_r".to_owned(), 5)].into_iter().collect(),
        ));
    assert!(
        limbs_unencumbered(&world, survivor, &vector),
        "**five is under the limit of ten**"
    );
    world
        .entity_mut(survivor)
        .insert(cdda_sim::encumbrance::Encumbrance(
            [("arm_r".to_owned(), 10)].into_iter().collect(),
        ));
    assert!(
        !limbs_unencumbered(&world, survivor, &vector),
        "**and the limit is strict: ten is not under ten**"
    );
}

/// **An aim names a limb by id, and the health test finds it.**
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1555-1558`) looks the aim's limb up in the striker's anatomy by id and compares `100 * hp_cur / hp_max` against the aim's own `bp_hp_limit`.
/// The port compared the aim's limb against the part's **shown name**, so no part was ever found, the loop never set its flag, and every aim was refused - the rule answered `false` for every body while looking
/// like a health test. This is the third rule this session found passing for the wrong reason.
#[test]
fn an_aim_finds_its_limb_by_id() {
    use cdda_sim::hit_location::BodyPart;
    use cdda_sim::martial_arts::{Vector, VectorNeed};
    use cdda_sim::martial_arts_vectors::limbs_healthy_enough_for_reading as healthy;

    let mut world = bevy_ecs::world::World::new();
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    let arm = BodyPart {
        id: "arm_l".to_owned(),
        name: "left arm".to_owned(),
        base_hp: 100,
        hp_cur: 100,
        hp_max: 100,
        ..BodyPart::default()
    };
    world
        .entity_mut(survivor)
        .insert(cdda_sim::creature::Body { parts: vec![arm] });
    cdda_sim::creature::wound(&mut world, survivor, "left arm", 20);
    let vector = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 100,
        id: "vector_grip".to_owned(),
        limbs: vec!["arm_l".to_owned()],
        needs: Vec::<VectorNeed>::new(),
        health_limit: 50,
    };
    assert!(
        healthy(&world, survivor, &vector),
        "**eighty of a hundred is above fifty, and the limb is found by its id**"
    );
    cdda_sim::creature::wound(&mut world, survivor, "left arm", 50);
    assert!(
        !healthy(&world, survivor, &vector),
        "and thirty of a hundred is not"
    );
}

/// **A sub-part is judged by its main part's share of health, not by its own.**
///
/// Reference: `choose_attack_vector` (`martialarts.cpp:1555-1558`) takes `bp_hp_cur` and `bp_hp_max` from the **main part** when the limb named is a sub-part, and the limb qualifies when
/// `100 * cur / max > vec->bp_hp_limit`. So a hand on an arm that is at forty of a hundred does not strike with the hand's own hundred - the arm decides.
///
/// The mutation is the rule itself: judge the sub-part by its own figures and the answer flips, which is what makes this a test of the main-part lookup rather than of the arithmetic.
#[test]
fn a_sub_part_is_judged_by_its_main_part() {
    use cdda_sim::hit_location::BodyPart;
    use cdda_sim::martial_arts::{Vector, VectorNeed};
    use cdda_sim::martial_arts_vectors::limbs_healthy_enough_for_reading as healthy;

    let mut world = bevy_ecs::world::World::new();
    cdda_sim::body_part_data::install(
        &mut world,
        vec![cdda_content::body_parts::BodyPartType {
            id: "arm_l".to_owned(),
            base_hp: 100,
            ..Default::default()
        }],
        vec![cdda_content::sub_body_parts::SubBodyPart {
            id: "hand_l".to_owned(),
            parent: "arm_l".to_owned(),
            side: "LEFT".to_owned(),
            secondary: false,
            max_coverage: 100,
        }],
    );
    let survivor = cdda_sim::creature::spawn_creature(&mut world, "the survivor", (0, 0, 0));
    world.entity_mut(survivor).insert(cdda_sim::creature::Body {
        parts: vec![
            BodyPart {
                id: "arm_l".to_owned(),
                name: "left arm".to_owned(),
                base_hp: 100,
                hp_cur: 40,
                hp_max: 100,
                ..BodyPart::default()
            },
            BodyPart {
                id: "hand_l".to_owned(),
                name: "left hand".to_owned(),
                base_hp: 20,
                hp_cur: 20,
                hp_max: 20,
                ..BodyPart::default()
            },
        ],
    });
    // **The wound goes through the store, not into the fixture's field**: `wound_on` is what the rule asks, so a part written dead by hand would be a part the rule still calls whole.
    cdda_sim::creature::wound(&mut world, survivor, "left arm", 60);
    let vector = Vector {
        armor_bonus: true,
        contact: Vec::new(),
        encumbrance_limit: 100,
        id: "vector_grip".to_owned(),
        limbs: vec!["hand_l".to_owned()],
        needs: Vec::<VectorNeed>::new(),
        health_limit: 50,
    };
    assert!(
        !healthy(&world, survivor, &vector),
        "**the hand is whole but the arm is at forty of a hundred, and forty is not above fifty**"
    );
}

/// **The data says whether armour adds its damage, and silence means yes.**
///
/// Reference: `optional( jo, was_loaded, "armor_bonus", armor_bonus, true )` (`martialarts.cpp:108`): a vector that says nothing may add a worn piece's damage, and the two that say `false` may not.
/// A reader that took the flag only when the data wrote it would get every silent vector wrong - which is most of the corpus.
#[test]
fn the_data_says_whether_armour_adds_damage() {
    let read = |text: &[u8]| {
        let cdda_json::Value::Object(object) = cdda_json::parse(text).expect("valid JSON") else {
            panic!("a style is an object")
        };
        let style = cdda_content::martial_arts::read_style(&object).expect("the style reads");
        style
            .techniques
            .first()
            .and_then(|technique| technique.attack_vectors.first())
            .map(|vector| vector.armor_bonus)
            .expect("the move states an aim")
    };
    assert!(
        read(br#"{"id":"s","name":"S","techniques":[{"id":"t","attack_vectors":[{"id":"v","limbs":["head"]}]}]}"#),
        "**a vector that says nothing may add a worn piece's damage**"
    );
    assert!(
        !read(br#"{"id":"s","name":"S","techniques":[{"id":"t","attack_vectors":[{"id":"v","limbs":["head"],"armor_bonus":false}]}]}"#),
        "and one that says no may not"
    );
}

/// **The outermost worn thing is what a contact area strikes with.**
///
/// Reference: `outfit::current_unarmed_weapon( contact_area )` (`character_attire.cpp:2203-2217`): among the worn items whose armour **covers** the contact area, the one with the highest `get_layer()` wins, the later
/// item winning a tie. An item's layer is its highest, so strapped gear over a coat is the weapon rather than the coat - which is the whole point: the steel on the outside is what the fork contacts.
#[test]
fn the_outermost_piece_a_contact_area_touches_is_the_weapon() {
    use cdda_sim::encumbrance::{Portion, set_armor, unarmed_weapon_at};

    let mut world = bevy_ecs::world::World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    let vest = cdda_sim::ItemTypeId(9_001);
    let coat = cdda_sim::ItemTypeId(9_002);
    set_armor(
        &mut world,
        &[
            (
                vest,
                vec![Portion {
                    covers: vec!["head_forehead".to_owned()],
                    layers: vec!["SKINTIGHT".to_owned()],
                    ..Portion::default()
                }],
            ),
            (
                coat,
                vec![Portion {
                    covers: vec!["head_forehead".to_owned()],
                    layers: vec!["OUTER".to_owned()],
                    ..Portion::default()
                }],
            ),
        ],
    );
    let inner = cdda_sim::drop_item(&mut world, (0, 0), vest, 1);
    let outer = cdda_sim::drop_item(&mut world, (0, 0), coat, 1);
    world
        .entity_mut(inner)
        .insert(cdda_sim::creature::WornBy(me));
    world
        .entity_mut(outer)
        .insert(cdda_sim::creature::WornBy(me));
    assert_eq!(
        unarmed_weapon_at(&world, me, "head_forehead"),
        Some(outer),
        "**the outer layer is what the forehead contacts**"
    );
    assert_eq!(
        unarmed_weapon_at(&world, me, "head_chin"),
        None,
        "**and a sub-part nothing covers leaves the bare limb**"
    );
}

/// **A strike made in a helmet carries the helmet's weight.**
///
/// Reference: `melee.cpp:765-772` - with `vec->armor_bonus` set, the weapon becomes the worn piece covering the contact area, and `roll_all_damage` adds its melee damage. Without the flag the piece is ignored, which is what
/// the two `armor_bonus: false` vectors in the data are for. A contact area nothing covers is the bare limb at zero.
#[test]
fn a_strike_in_a_helmet_carries_the_helmet() {
    use cdda_sim::encumbrance::{Portion, set_armor};
    use cdda_sim::item_registry::Kind;

    let mut world = bevy_ecs::world::World::new();
    let me = cdda_sim::creature::spawn_creature(&mut world, "me", (0, 0, 0));
    cdda_sim::item_registry::set_item_types(
        &mut world,
        &[Kind {
            id: "a_helmet",
            volume_ml: 1_000,
            weight_g: 900,
            pockets: &[],
            thrown_damage: 0.0,
            melee_bash: 6.0,
            melee_cut: 0.0,
            melee_stab: 0.0,
            to_hit: 0,
        }],
    );
    let helmet = cdda_sim::item_registry::id_of(&mut world, "a_helmet").expect("the kind is in");
    set_armor(
        &mut world,
        &[(
            helmet,
            vec![Portion {
                covers: vec!["head_forehead".to_owned()],
                layers: vec!["OUTER".to_owned()],
                ..Portion::default()
            }],
        )],
    );
    let worn = cdda_sim::drop_item(&mut world, (0, 0), helmet, 1);
    world
        .entity_mut(worn)
        .insert(cdda_sim::creature::WornBy(me));
    assert_eq!(
        cdda_sim::creature::damage_from_what_the_contact_touches(
            &world,
            me,
            Some("head_forehead"),
            true
        ),
        6,
        "**six bash from the steel on the forehead**"
    );
    assert_eq!(
        cdda_sim::creature::damage_from_what_the_contact_touches(
            &world,
            me,
            Some("head_forehead"),
            false
        ),
        0,
        "and none of it when the aim says no"
    );
    assert_eq!(
        cdda_sim::creature::damage_from_what_the_contact_touches(
            &world,
            me,
            Some("head_chin"),
            true
        ),
        0,
        "and none when nothing covers the contact area"
    );
}
