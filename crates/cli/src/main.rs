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
        "qa" => qa(),
        "index" => index(),
        "worldgen" => worldgen(&rest[..]),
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
    let mut world = World::new();
    load_demo_world(&mut world);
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
    for turn in 1..=turns {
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

fn shot(args: &[String]) {
    let Some(path) = args.first() else {
        eprintln!("shot needs a file to write");
        std::process::exit(2);
    };
    let radius = number(args.get(1..).unwrap_or(&[]), "--radius").unwrap_or(15);
    let mut world = World::new();
    load_demo_world(&mut world);
    let radius = i32::try_from(radius).unwrap_or(15);
    cdda_sim::turn::run_turn(&mut world);
    let capture = cdda_cli::capture::draw(&mut world, (6, 6), radius);
    if let Err(error) = std::fs::write(path, capture.image.png()) {
        eprintln!("cannot write `{path}`: {error}");
        std::process::exit(2);
    }
    println!(
        "wrote {path}: {} by {} pixels, {} squares across, {} of them lit",
        capture.image.width, capture.image.height, capture.squares_across, capture.lit_squares
    );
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
    let mut world = World::new();
    cdda_sim::turn::set_random(&mut world, cdda_core_types::rng::Rolls::new(seed));
    // **The region's own data, when it can be found.** With no data tree the towns are streets; with it they have buildings, because the specials, the locations they may stand on,
    // the road they hang from and the region's city settings all come from the same walk - the one the loaders were written for.
    let region = region_data();
    if let Err(reason) = &region {
        eprintln!("region: {reason}");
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
    let tiles = cdda_sim::overmap::tiles(&world);
    match &region {
        Ok(region) => println!(
            "region: {} special(s), {} location(s), {} place(s), road `{}`",
            region.specials.len(),
            region.locations.len(),
            region.places.len(),
            region.connection.id
        ),
        Err(_) => println!("region: no use, so the towns have streets and no buildings"),
    }
    println!(
        "seed {seed}: {} town(s), {} squares written, {} on the overmap",
        generated.cities.len(),
        generated.tiles,
        tiles.len()
    );
    for city in &generated.cities {
        println!("  town at {:?} of size {}", city.centre, city.size);
    }
    println!("digest {}", digest_of(&tiles));
}

/// A short, stable number for a terrain map: what a script compares to tell two worlds apart without comparing every square.
///
/// The digest lives in the library ([`cdda_cli::digest_of`]) so a test can hold it to the same value the command prints - a command that printed one thing and a test that checked
/// another would be the same duplication the rest of this round is undoing.
fn digest_of(tiles: &[((i32, i32), String)]) -> u64 {
    cdda_cli::digest_of(tiles)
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
    })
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
