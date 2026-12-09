//! The headless game: a turn loop with no window, and a way to look at what it did.
//!
//! This is the QA and vibe-coding surface. It runs the same store and the same schedule the game
//! will, so a scenario can be played, dumped and diffed without a screen:
//!
//! ```text
//! cdda-cli play --turns 10 --seed 42      run ten turns and print what each one changed
//! cdda-cli store                          what the world holds, by kind
//! cdda-cli square 5 5 0                   everything standing on one square
//! cdda-cli index                          whether the index agrees with the store
//! ```
//!
//! A command that cannot be understood prints the usage and exits with status 2, so a script can
//! tell "you asked for something odd" from "the world is broken".

use bevy_ecs::prelude::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        usage();
        std::process::exit(2);
    };
    let rest: Vec<String> = args.collect();
    match command.as_str() {
        "play" => play(&rest[..]),
        "store" => {
            let mut world = World::new();
            load_demo_world(&mut world);
            print!("{}", cdda_sim::inspect::store_report(&world));
        }
        "square" => square(&rest[..]),
        "cast" => cast(&rest[..]),
        "craft" => craft(&rest[..]),
        "playtest" => playtest(&rest[..]),
        "shot" => shot(&rest[..]),
        "frames" => frames(&rest[..]),
        "digest" => digest(&rest[..]),
        "qa" => qa(),
        "index" => index(),
        "worldgen" => worldgen(&rest[..]),
        "worldmap" => worldmap(&rest[..]),
        "chunk" => chunk(&rest[..]),
        "forest" => forest(&rest[..]),
        "look" => look(&rest[..]),
        other => {
            eprintln!("unknown command `{other}`");
            usage();
            std::process::exit(2);
        }
    }
}

fn usage() {
    eprintln!(
        "cdda-cli — the headless game\n\
         \n\
         commands:\n\
         \x20 play [--turns N] [--seed S]   run turns and report what each one changed\n\
         \x20 cast --spell <id>               cast a spell at what is next to the avatar\n\
         \x20 store                          what the world holds, by kind\n\
         \x20 square X Y Z                   everything standing on one square\n\
         \x20 index                          whether the index agrees with the store\n\
         \x20 worldgen [--seed S]             make a world's towns and report what was made\n\
         \x20 worldmap FILE [--seed S]        draw that world's overmap as a PNG, one pixel a tile\n\
         \x20 shot FILE [--radius N]          draw the view around the fire and write it as a PNG\n\
         \x20 qa                             run every check and print the table"
    );
}

/// A world to run in: one submap of floor, which is the smallest thing that is a level.
/// A small room with a fire on its floor: four walls, a floor inside, and a paper-thin terrain table that knows which glyph each of the two codes is drawn with.
///
/// The glyphs are not decoration. A frame draws the terrain's **symbol** (`frame.rs`), and a world whose table has no symbols draws every square as a blank space - which is a picture of nothing at
/// all, and which every other such picture diffs equal to. The table also says which squares are indoors, because that is what the daylight pass reads to decide whether the sun reaches a square.
fn load_demo_world(world: &mut World) -> &mut World {
    const FLOOR: u32 = 1;
    const WALL: u32 = 2;
    let mut level = cdda_core_types::level::Level::new();
    for y in 0..12 {
        for x in 0..12 {
            let edge = x == 0 || y == 0 || x == 11 || y == 11;
            level.set_terrain(x, y, if edge { WALL } else { FLOOR }, 0);
        }
    }
    let mut terrain = cdda_sim::terrain_table::TerrainTable::default();
    terrain.insert_symbol(FLOOR, '.');
    terrain.insert_symbol(WALL, '#');
    terrain.insert(WALL, false);
    cdda_sim::singletons::set_prototypes(
        world,
        cdda_sim::Prototypes {
            terrain,
            furniture: cdda_sim::terrain_table::TerrainTable::default(),
        },
    );
    cdda_sim::load_level(world, &level);
    // **A game starts at eight in the morning.** The reference's scenario sets `_start_of_game_hour = 8` (`src/scenario.cpp:138`), and the world clock starts there, which is why a capture of a
    // fresh game is a daylight picture: at turn zero the sun is down and every square is dark.
    cdda_sim::calendar::set_turn(world, 8 * 60 * 60);
    // A floor that feeds and a fire on it, so a turn has something to do: an empty world takes turns
    // that change nothing, which is a poor way to see whether the loop is wired up.
    for y in 0..12 {
        for x in 0..12 {
            cdda_sim::fire_facts::set_fire_facts(
                world,
                (x, y, 0),
                cdda_sim::TerrainFacts {
                    flammable: true,
                    ..cdda_sim::TerrainFacts::default()
                },
            );
        }
    }
    let mut entry = cdda_core_types::field::FieldEntry::new(3, 1_000_000, false, true);
    entry.set_age(500);
    entry.set_intensity(2);
    world.spawn((
        cdda_sim::Field {
            id: cdda_sim::FIRE,
            entry,
            priority: 0,
        },
        cdda_sim::Position { x: 6, y: 6, z: 0 },
    ));
    cdda_sim::PositionIndex::rebuild(world);
    world
}

fn play(args: &[String]) {
    let turns = number(args, "--turns").unwrap_or(10);
    let seed = number(args, "--seed").unwrap_or(1);
    // **A generated world when asked for**, a hand-made demo otherwise: the same turn loop either way, which is the point of having both.
    // **A loaded session is a session, not a demo with things added to it**: the save is read into a world of its own,
    // and the data goes in first because a field in the file is rebuilt from the field table - the loader refuses a save
    // full of fields it cannot give limits to rather than defaulting them.
    let mut world = if let Some(path) = value_after(args, "--load") {
        let mut loaded = World::new();
        let _ = cdda_cli::install_field_data(&mut loaded);
        let _ = cdda_cli::install_item_data(&mut loaded);
        let _ = cdda_cli::install_emit_data(&mut loaded);
        match cdda_sim::save::load_from_file(&mut loaded, std::path::Path::new(&path)) {
            Ok(count) => println!("loaded {count} thing(s) from {path}"),
            Err(error) => eprintln!("could not load {path}: {error}"),
        }
        loaded
    } else {
        worldgen_world(args, seed)
    };
    // **The hour is the player's**, because a scripted session at midnight is a session that can see nothing: the clock is part of what a playtest runs at.
    if let Some(hour) = number(args, "--hour") {
        cdda_sim::calendar::set_turn(&mut world, i64::from(hour.clamp(0, 23)) * 3_600);
        println!("the clock is set to {hour}:00");
    }
    let avatar = give_the_avatar_a_body(&mut world);
    match cdda_cli::install_item_data(&mut world) {
        Some(kinds) => println!("the store knows {kinds} kinds of thing"),
        None => println!("the store knows no things: the game data was not found"),
    }
    match cdda_cli::install_field_data(&mut world) {
        Some(fields) => println!("the store knows {fields} kinds of field"),
        None => println!("the store knows no fields: the game data was not found"),
    }
    if let Some(emits) = cdda_cli::install_emit_data(&mut world) {
        println!("the store knows {emits} kinds of emission");
    }
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(seed));
    cdda_sim::turn::set_scent_source(&mut world, (6, 6), 0);
    match &avatar {
        Some(body) => println!("the avatar has {body} parts of its body"),
        None => println!("the avatar has no body: the corpus did not describe one"),
    }
    let me = {
        let mut query = world.query_filtered::<Entity, With<cdda_sim::Player>>();
        query.iter(&world).next()
    };
    if let Some(me) = me {
        match cdda_cli::dress_the_avatar(&mut world, me) {
            Some(worn) => println!("the avatar wears {worn}"),
            None => println!("the avatar wears nothing: the game data was not found"),
        }
    }
    // **A scripted walk**, so the binary can show a player crossing tiles: `--walk east` steps east once per turn, with the same rule the game uses.
    let walk = args
        .iter()
        .position(|arg| arg == "--walk")
        .and_then(|at| args.get(at + 1))
        .map(|direction| match direction.as_str() {
            "north" => (0, -1),
            "south" => (0, 1),
            "east" => (1, 0),
            _ => (-1, 0),
        });
    // **The window, when asked for**: `--look` draws what the player sees at the end of every turn, which is the scripted playtest a person can read.
    let show = args.iter().any(|arg| arg == "--look");
    for turn in 1..=turns {
        let moved = match (walk, me) {
            (Some((dx, dy)), Some(me)) => {
                let outcome = cdda_sim::walk::walk(&mut world, me, dx, dy);
                if outcome != cdda_sim::creature::StepOutcome::Moved {
                    println!("turn {turn}: blocked ({outcome:?})");
                }
                outcome == cdda_sim::creature::StepOutcome::Moved
            }
            _ => false,
        };
        // **The neighbourhood follows the player in the schedule, not here**: `TurnStage::Map` draws the ring of chunks around the avatar as the turn begins, which is
        // `game::update_map`'s job. A second call in the binary would be a second answer to when the map grows.
        if show
            && let (Some(me), Some(at)) = (
                me,
                me.and_then(|me| world.get::<cdda_sim::Position>(me))
                    .map(|position| (position.x, position.y)),
            )
        {
            let _ = me;
            for row in cdda_cli::look(&mut world, at, 8) {
                println!("  {row}");
            }
        }
        let _ = moved;
        let before = cdda_sim::inspect::world_fingerprints(&world);
        cdda_sim::turn::run_turn(&mut world);
        let after = cdda_sim::inspect::world_fingerprints(&world);
        let changed = cdda_sim::inspect::squares_that_differ(&before, &after);
        println!(
            "turn {turn}: {} square(s) changed{}",
            changed.len(),
            if changed.is_empty() {
                String::new()
            } else {
                format!(", first at {changed:?}")
            }
        );
    }
    // **The session ends where it is written down**: without this a player world dies with the process, which is the one
    // thing a desktop game cannot do.
    if let Some(path) = value_after(args, "--save") {
        match cdda_sim::save::save_to_file(&mut world, std::path::Path::new(&path)) {
            Ok(()) => println!("the world is saved to {path}"),
            Err(error) => eprintln!("could not save {path}: {error}"),
        }
    }
}

/// The text after a flag, when the flag is there.
fn value_after(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

/// **The world `play` runs in**: a generated region with the player standing in one of its houses, or the hand-made demo.
///
/// `--worldgen` is the switch, and the two worlds are not interchangeable fixtures: the demo exists to make a rule easy to see, and the generated one exists to prove the rules run
/// on a world the game built from the data.
fn worldgen_world(args: &[String], seed: u32) -> World {
    if args.iter().any(|arg| arg == "--worldgen") {
        match cdda_cli::a_generated_world_to_play_in(seed) {
            Some((mut world, at)) => {
                cdda_sim::spawn_player(&mut world, at, 100, 0);
                println!("a generated world, seed {seed}, the player at {at:?}");
                return world;
            }
            None => eprintln!("seed {seed} has no building to stand in; playing the demo"),
        }
    }
    let mut world = World::new();
    load_demo_world(&mut world);
    world
}

/// Puts the avatar in the demo world with the body the corpus describes.
///
/// The reference gives a character its anatomy once, at load (`anatomy::finalize`), and every later rule - which
/// part a blow lands on, what armour covers it - reads that. A port that only gave bodies to tests would have a game
/// where a person is an unarmoured point, so the demo world builds one from the same two corpus files the gates use.
///
/// Returns the number of parts, or nothing when the corpus is not where the binary expects it.
fn give_the_avatar_a_body(world: &mut World) -> Option<usize> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let anatomies_text = std::fs::read_to_string(root.join("anatomy-parts.json")).ok()?;
    let parts_text = std::fs::read_to_string(root.join("anatomy.json")).ok()?;
    let cdda_json::Value::Array(anatomies) = cdda_json::parse(anatomies_text.as_bytes()).ok()?
    else {
        return None;
    };
    let parts_document = cdda_json::parse(parts_text.as_bytes()).ok()?;
    let cdda_json::Value::Object(root_object) = parts_document else {
        return None;
    };
    let Some(cdda_json::Value::Array(parts)) = root_object.get("parts") else {
        return None;
    };
    let anatomies = cdda_content::anatomies::load_objects(&anatomies).ok()?;
    let parts = cdda_content::body_parts::load_objects(parts).ok()?;
    let body = cdda_sim::creature::body_named("human_anatomy", &anatomies, &parts)?;

    let avatar = cdda_sim::spawn_player(world, (0, 0), 80, 0);
    let count = body.parts.len();
    world.entity_mut(avatar).insert(body);
    Some(count)
}

/// Casts a spell from the game's own data at whatever is nearest the avatar.
///
/// A QA verb rather than a rule: the rule is `cdda_sim::spellcasting`, and this exists so a spell can be exercised
/// from a terminal the way `play` exercises a turn.
fn cast(args: &[String]) {
    let spell = flag(args, "--spell").unwrap_or_else(|| "bio_taser_spell".to_owned());
    #[allow(clippy::cast_possible_wrap)]
    let level = flag(args, "--level")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(0);
    let mut world = World::new();
    load_demo_world(&mut world);
    let avatar = cdda_sim::spawn_player(&mut world, (6, 6), 80, 0);
    // **The pools are stated, not earned.** What fills a character's mana or its stored power - intelligence, level, the enchantments
    // and the bionics that generate it - is not ported, so a QA world says what it starts with rather than pretending a spell is free.
    world
        .entity_mut(avatar)
        .insert(cdda_sim::creature::Mana { cur: 200, max: 200 });
    world
        .entity_mut(avatar)
        .insert(cdda_sim::creature::BionicPower { joules: 200_000 });
    let torso = cdda_sim::hit_location::BodyPart {
        id: "torso".to_owned(),
        name: "torso".to_owned(),
        hit_size: 36.0,
        hit_difficulty: 1.0,
        upper: false,
        lower: false,
        ..Default::default()
    };
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(1));
    let zombie = cdda_sim::spawn_monster(&mut world, (7, 6), cdda_sim::MonsterKindId(0), 30);
    world
        .entity_mut(zombie)
        .insert(cdda_sim::creature::Body { parts: vec![torso] });
    match cdda_cli::cast_at_nearest(&mut world, avatar, &spell, level) {
        Some(said) => println!("{said}"),
        None => println!("no such spell, or nothing in reach"),
    }
}

fn craft(args: &[String]) {
    let recipe = args.first().cloned().unwrap_or_default();
    let turns = i32::try_from(number(args, "--turns").unwrap_or(1_000)).unwrap_or(i32::MAX);
    let mut world = World::new();
    load_demo_world(&mut world);
    cdda_cli::install_item_data(&mut world);
    cdda_cli::install_field_data(&mut world);
    cdda_cli::install_emit_data(&mut world);
    let me = {
        let mut query = world.query_filtered::<Entity, With<cdda_sim::Player>>();
        query.iter(&world).next()
    };
    match me.and_then(|me| cdda_cli::craft_a_recipe(&mut world, me, &recipe, turns)) {
        Some(line) => println!("{line}"),
        None => println!("no recipe named {recipe}, or no survivor to make it"),
    }
}

fn playtest(args: &[String]) {
    let Some(path) = args.first() else {
        eprintln!("playtest needs a file");
        std::process::exit(2);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cannot read `{path}`: {error}");
            std::process::exit(2);
        }
    };
    match cdda_cli::run(&text) {
        Ok(outcome) => {
            for line in &outcome.lines {
                println!("{line}");
            }
            for failure in &outcome.failures {
                println!("FAILED: {failure}");
            }
            println!(
                "{}\n",
                if outcome.passed() {
                    "the scenario passed"
                } else {
                    "the scenario failed"
                }
            );
            std::process::exit(i32::from(!outcome.passed()));
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}

fn qa() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut world = World::new();
    load_demo_world(&mut world);
    let checks = vec![
        cdda_cli::qa::corpus(&root.join("corpus")),
        cdda_cli::qa::scenarios(&root.join("scenarios")),
        cdda_cli::qa::screens(&root),
        cdda_cli::qa::oracle_sessions(),
        cdda_cli::qa::index_matches_the_store(&mut world),
        // **The drawn world**, which is the surface every round since 483 has been about: a seed's chunk drawn, walkable, furnished and seen through a sight rule.
        cdda_cli::qa::a_generated_world_holds_together(9),
        // **The frame gate**: the same walk, cell for cell, against what was recorded.
        cdda_cli::qa::frames(&root),
        // **The M2 gate's shape**: a seeded session, digested twice, and a non-vacuity clause.
        cdda_cli::qa::a_seeded_session_digests_the_same_twice(9, 3),
    ];
    print!("{}", cdda_cli::qa::report(&checks));
    let green = checks.iter().all(cdda_cli::qa::Check::green);
    println!(
        "\n{}",
        if green {
            "all checks green"
        } else {
            "something is not green"
        }
    );
    std::process::exit(i32::from(!green));
}

/// **Prints one generated building as a chunk**, the mapgen layer's own picture.
fn chunk(args: &[String]) {
    let seed = number(args, "--seed").unwrap_or(9);
    let mut made = cdda_cli::generate_world(seed);
    match cdda_cli::chunk_picture(&mut made) {
        Some((terrain, rows)) => {
            println!("a `{terrain}` at 24 by 24, seed {seed}:");
            for row in &rows {
                println!("{row}");
            }
        }
        None => println!("seed {seed} has no building to draw"),
    }
}

/// **Draws a forest chunk from the real data**, one row of terrain codes per line.
fn forest(args: &[String]) {
    let seed = number(args, "--seed").unwrap_or(9);
    match cdda_cli::forest_picture(seed) {
        Some(picture) => {
            println!("a `{}` at 24 by 24, seed {seed}:", picture.terrain);
            for row in &picture.rows {
                println!("{row}");
            }
            println!("what it is made of:");
            for (name, count) in &picture.composition {
                println!("  {name} x{count}");
            }
        }
        None => println!("seed {seed} has no forest tile to draw"),
    }
}

/// **Shows the world around the player**, which is the binary's own idea of a screen.
fn look(args: &[String]) {
    let seed = number(args, "--seed").unwrap_or(9);
    let radius = i32::try_from(number(args, "--radius").unwrap_or(12)).unwrap_or(12);
    let Some((mut world, at)) = cdda_cli::a_generated_world_to_play_in(seed) else {
        println!("seed {seed} has no building to stand in");
        return;
    };
    // **The hour decides what can be told at all**, so a window is a window at a time: the same flag `play` takes, for the same reason.
    if let Some(hour) = number(args, "--hour") {
        cdda_sim::calendar::set_turn(&mut world, i64::from(hour.clamp(0, 23)) * 3_600);
    }
    let me = cdda_sim::spawn_player(&mut world, at, 100, 0);
    let here = world
        .get::<cdda_sim::Position>(me)
        .map_or(at, |position| (position.x, position.y));
    // **Two answers for the same window**: the characters the tile is drawn with, and the levels behind them. A character has no shade, so the second is the only text form of "seen and dim".
    let rows = if args.iter().any(|arg| arg == "--levels") {
        cdda_cli::look_levels(&mut world, here, radius)
    } else {
        cdda_cli::look(&mut world, here, radius)
    };
    for row in rows {
        println!("{row}");
    }
}

fn shot(args: &[String]) {
    let Some(path) = args.first() else {
        eprintln!("shot needs a file to write");
        std::process::exit(2);
    };
    let rest = args.get(1..).unwrap_or(&[]);
    let radius = number(rest, "--radius").unwrap_or(15);
    let radius = i32::try_from(radius).unwrap_or(15);
    // **A generated world when asked for**: the same capture either way, which is the point of having both - the demo world is hand-built and the generated one came out of the mapgen.
    let (mut world, where_) = if rest.iter().any(|arg| arg == "--worldgen") {
        let seed = number(rest, "--seed").unwrap_or(9);
        let Some((mut world, at)) = cdda_cli::a_generated_world_to_play_in(seed) else {
            eprintln!("seed {seed} has no building to draw");
            std::process::exit(2);
        };
        let _ = cdda_sim::spawn_player(&mut world, at, 100, 0);
        (world, at)
    } else {
        let mut world = World::new();
        load_demo_world(&mut world);
        (world, (6, 6))
    };
    // **The hour is the viewer's choice**, because a screenshot at the start of a day is a screenshot of midnight: the clock is part of what the picture shows.
    if let Some(hour) = number(rest, "--hour") {
        cdda_sim::calendar::set_turn(&mut world, i64::from(hour.clamp(0, 23)) * 3_600);
    }
    cdda_sim::turn::run_turn(&mut world);
    // **A window picture when one is asked for**: `--window` draws the rows a person reads, which is what a screenshot of this game is, rather than the light map's opinion of them.
    let capture = if rest.iter().any(|arg| arg == "--window") {
        let rows = cdda_cli::look(&mut world, where_, radius);
        let cells = u32::try_from(rows.iter().map(String::len).max().unwrap_or(0)).unwrap_or(0);
        let drawn = u32::try_from(
            rows.iter()
                .flat_map(|row| row.chars())
                .filter(|glyph| *glyph != ' ')
                .count(),
        )
        .unwrap_or(0);
        cdda_cli::capture::Capture {
            image: cdda_cli::capture::draw_rows(&rows),
            squares_across: cells,
            lit_squares: drawn,
        }
    } else {
        cdda_cli::capture::draw(&mut world, where_, radius)
    };
    if let Err(error) = std::fs::write(path, capture.image.png()) {
        eprintln!("cannot write `{path}`: {error}");
        std::process::exit(2);
    }
    let light = cdda_sim::singletons::light(&world);
    let clock = cdda_sim::calendar::of(&world).map_or_else(
        || " with no clock".to_string(),
        |calendar| {
            #[allow(clippy::cast_precision_loss)]
            let hours = calendar.turn as f64 / 3_600.0;
            format!(", at turn {} ({hours:.1} h in)", calendar.turn)
        },
    );
    println!(
        "wrote {path}: {} by {} pixels, {} squares across, {} of them lit, light map: {} square(s), {} rebuild(s){clock}",
        capture.image.width,
        capture.image.height,
        capture.squares_across,
        capture.lit_squares,
        light.lit_squares(),
        light.rebuilds(),
    );
}

/// **Records or checks the scripted walk's frames**, the P10 semantic frame gate by hand.
fn frames(args: &[String]) {
    let chosen = args
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .and_then(|name| {
            cdda_cli::frames::SESSIONS
                .iter()
                .find(|s| s.name == name)
                .copied()
        })
        .unwrap_or(cdda_cli::frames::SESSIONS[0]);
    let text = cdda_cli::frames::text_of(&cdda_cli::frames::of_session(chosen));
    if args.iter().any(|arg| arg == "--record") {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus/frames")
            .join(format!("{}.txt", chosen.name));
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&path, &text) {
            Ok(()) => println!(
                "recorded {} frame(s) at {}",
                text.lines().filter(|l| l.starts_with("at ")).count(),
                path.display()
            ),
            Err(error) => {
                eprintln!("cannot write `{}`: {error}", path.display());
                std::process::exit(2);
            }
        }
        return;
    }
    print!("{text}");
}

/// **One line per turn, saying whether the world's state hashed the same**, which is the M2 gate by hand.
fn digest(args: &[String]) {
    let seed = number(args, "--seed").unwrap_or(9);
    let turns = number(args, "--turns").unwrap_or(3);
    let Some((mut world, at)) = cdda_cli::a_generated_world_to_play_in(seed) else {
        eprintln!("seed {seed} has no building to draw");
        std::process::exit(2);
    };
    let _ = cdda_sim::spawn_player(&mut world, at, 100, 0);
    println!("seed {seed}, {turns} turn(s):");
    println!("turn {}", cdda_sim::inspect::world_digest(&world));
    for turn in 1..=turns {
        cdda_sim::turn::run_turn(&mut world);
        println!(
            "{turn:>4} {:#018x}",
            cdda_sim::inspect::world_digest(&world)
        );
    }
}

fn square(args: &[String]) {
    let mut numbers = args.iter().filter_map(|arg| arg.parse::<i32>().ok());
    let (Some(x), Some(y), z) = (numbers.next(), numbers.next(), numbers.next().unwrap_or(0))
    else {
        eprintln!("square needs X and Y, and takes Z");
        std::process::exit(2);
    };
    let mut world = World::new();
    load_demo_world(&mut world);
    print!("{}", cdda_sim::inspect::square_report(&world, (x, y, z)));
}

fn index() {
    let mut world = World::new();
    load_demo_world(&mut world);
    let positioned: Vec<(Entity, (i32, i32, i32))> = world
        .query::<(Entity, &cdda_sim::Position)>()
        .iter(&world)
        .map(|(entity, position)| (entity, (position.x, position.y, position.z)))
        .collect();
    let mut missing = 0;
    for (entity, square) in &positioned {
        if !cdda_sim::singletons::index(&world).is_some_and(|index| {
            index
                .at_level(square.0, square.1, square.2)
                .contains(entity)
        }) {
            missing += 1;
        }
    }
    println!(
        "{} positioned thing(s), {missing} of them not found where they stand",
        positioned.len()
    );
    std::process::exit(i32::from(missing != 0));
}

/// Reads `--name value` from a command line, answering `None` when it is absent or unreadable.
/// The word after a flag, if the flag is there.
fn flag(args: &[String], name: &str) -> Option<String> {
    let mut found = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == name {
            found = rest.next().cloned();
        }
    }
    found
}

fn number(args: &[String], name: &str) -> Option<u32> {
    let mut found = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == name {
            found = rest.next().and_then(|value| value.parse().ok());
        }
    }
    found
}

/// **Makes a world's towns and reports what was made.**
///
/// This is the port's first honest answer to "generate a world": `overmap_generation::generate_towns` places cities, grows each into a cross of streets with buildings beside them, and
/// fills the holes the streets enclose. It runs with no content loaded, so the region's specials are empty and the town is streets only - which is exactly what makes the command
/// useful: it answers "did the generation run", and a caller that adds the region's data afterwards gets the towns' buildings for free.
///
/// The digest is the point of it. Two runs with one seed print the same digest; a run with another seed does not. `--seed` defaults to 0, so the command is reproducible by default
/// rather than by luck.
fn worldgen(args: &[String]) {
    let seed = args
        .windows(2)
        .find(|pair| pair.first().is_some_and(|flag| flag == "--seed"))
        .and_then(|pair| pair.get(1))
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    let made = cdda_cli::generate_world(seed);
    match &made.region_trouble {
        Some(reason) => {
            println!("region: no use ({reason}), so the towns have streets and no buildings");
        }
        None => println!(
            "region: {} special(s), {} location(s)",
            made.region_specials, made.region_locations
        ),
    }
    let tiles = made.tiles();
    println!(
        "seed {seed}: {} town(s), {} squares written, {} on the overmap, {} forest",
        made.generated.cities.len(),
        made.generated.tiles,
        tiles.len(),
        made.forests()
    );
    for city in &made.generated.cities {
        println!("  town at {:?} of size {}", city.centre, city.size);
    }
    let placed: i32 = made
        .generated
        .specials
        .iter()
        .map(|candidate| candidate.instances)
        .sum();
    // **What the towns actually contain**, by kind: a world whose towns are streets alone would print zeroes here, and that is worth seeing in the report rather than inferring from a
    // digest.
    let mut kinds: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for ((_, _), terrain) in &tiles {
        let kind = if terrain.starts_with("road") {
            "road"
        } else if terrain.starts_with("forest") {
            "forest"
        } else if terrain.starts_with("house_") {
            "building"
        } else {
            "other"
        };
        *kinds.entry(kind).or_default() += 1;
    }
    println!("specials placed: {placed}");
    for (kind, count) in &kinds {
        println!("  {kind}: {count}");
    }
    println!("digest {}", made.digest());
}

/// **Draws a generated world's overmap as a PNG**, so a world can be looked at instead of counted.
///
/// One pixel per overmap tile, at 180 by 180 - small enough to open and large enough to see the shape of the forests and the towns in it. It is the same world `worldgen` reports, from
/// the same seed, so the picture and the numbers cannot disagree.
fn worldmap(args: &[String]) {
    let Some(path) = args.first() else {
        eprintln!("worldmap needs a file to write");
        std::process::exit(2);
    };
    let seed = args
        .windows(2)
        .find(|pair| pair.first().is_some_and(|flag| flag == "--seed"))
        .and_then(|pair| pair.get(1))
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    let made = cdda_cli::generate_world(seed);
    let image = cdda_cli::overmap_image(&made);
    if let Err(error) = std::fs::write(path, image.png()) {
        eprintln!("cannot write `{path}`: {error}");
        std::process::exit(1);
    }
    println!(
        "seed {seed}: {} town(s), {} forest squares, digest {} - written to {path}",
        made.generated.cities.len(),
        made.forests(),
        made.digest()
    );
}
