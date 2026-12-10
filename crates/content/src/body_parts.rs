//! The body's parts and the numbers a blow's landing place is chosen from.
//!
//! Reference: `body_part_type` (`src/bodypart.h`), whose `hit_size` and `hit_difficulty` are what
//! `anatomy::select_body_part` weighs, and whose `LIMB_UPPER` / `LIMB_LOWER` flags decide what a short attacker
//! can reach. The port keeps the numbers and the two flags and nothing else: a part is not an entity, it is a
//! name a blow can land on.

/// One kind of body part, as the game states it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the reference's part carries four independent flags, and naming them is what keeps `upper` from being read where `vital` is meant"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPartType {
    /// Its id, which is what an anatomy lists.
    pub id: String,
    /// Its name as a message would print it.
    pub name: String,
    /// How big a target it is.
    pub hit_size: f32,
    /// How much a better attack roll favours it.
    pub hit_difficulty: f32,
    /// Whether it is high enough that a short attacker cannot reach it.
    pub upper: bool,
    /// Whether it is low enough that a short attacker finds it easier.
    pub lower: bool,
    /// What it contributes to each limb score, as `( score, value, max )` - the data's `limb_scores` (`bodypart.cpp:424-434`), whose third figure defaults to the second.
    pub limb_scores: Vec<(String, f32, f32)>,
    /// Which limb types it belongs to and how much of the body's weight of each it is, from the data's `limb_types` or its plain `limb_type` at a weight of one
    /// (`bodypart.cpp:331-358`).
    pub limb_types: Vec<(String, f32)>,
    /// The type it is mostly, which the reference caches from the heaviest weight (`bodypart.cpp:359-370`).
    pub primary_limb_type: Option<String>,
    /// How much health it has, from the data's `base_hp` (`bodypart.h:291`). **The wound adjustment scales a part's scores by this**, so a part with no figure would have no way to say
    /// how hurt it is - which is why the dump carries it.
    pub base_hp: i32,
    /// The hit points below which the part stops counting towards a move's needs (`health_limit`, `bodypart.h:272`), which loads as **one** when the data says nothing
    /// (`bodypart.cpp:414`).
    pub health_limit: i32,
    /// The encumbrance at which the part stops contributing its scores (`encumbrance_limit`, `bodypart.h:270`).
    pub encumbrance_limit: i32,
    /// **How much encumbrance the part takes before its scores start to fall** (`encumbrance_threshold`, `bodypart.h:268`), which `bodypart::encumb_adjusted_limb_value`
    /// (`bodypart.cpp:978-990`) subtracts before it scales: a torso takes six, a head ten, and a limb with a threshold of zero is hurt by the first point.
    pub encumbrance_threshold: i32,
    /// **Whether losing this part loses the body** (`is_vital`, `bodypart.h:329`). Absent in the data means `false`, and the dump states the computed answer.
    pub vital: bool,
    /// **How fast the part mends** (`mend_rate`, `bodypart.h:294`), which is **one** when the data says nothing (`bodypart.cpp:315`). A prosthetic leg states zero: a machine does not mend.
    pub mend_rate: f32,
    /// Whether the part waives the splint requirement (`MEND_LIMB`, `suffer.cpp:1879-1884`).
    pub mend_limb: bool,
}

impl Default for BodyPartType {
    /// **The defaults the data states when it says nothing** - and `mend_rate` is the one that matters: a part that states no rate mends at **one** (`bodypart.cpp:315`), so a derived `Default`
    /// giving zero would make every part built without one a part that never mends. That is the "absence read as zero" trap, closed in the type rather than in the loader.
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            hit_size: 0.0,
            hit_difficulty: 0.0,
            upper: false,
            lower: false,
            limb_scores: Vec::new(),
            limb_types: Vec::new(),
            primary_limb_type: None,
            base_hp: 0,
            health_limit: 0,
            encumbrance_limit: 0,
            encumbrance_threshold: 0,
            vital: false,
            mend_rate: 1.0,
            mend_limb: false,
        }
    }
}

/// Reads one prototype.
///
/// Reference: `body_part_type::load` (`bodypart.cpp`), which reads `id`, `name`, `hit_size`,
/// `hit_difficulty` and the part's flags.
///
/// # Errors
/// Returns the id when a prototype states no `id`.
/// The casts are the data's own precision: the dump writes `float`s and `int`s, and a body part's figures are `f32` in the reference.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn read_prototype(
    object: &cdda_json::Object,
) -> Result<BodyPartType, crate::generated::LoadError> {
    let Some(id) = object.get("id").and_then(|value| match value {
        cdda_json::Value::Str(text) => Some(text.clone()),
        _ => None,
    }) else {
        return Err(crate::generated::LoadError {
            message: "a body part with no id".to_owned(),
        });
    };
    let name = match object.get("name") {
        Some(cdda_json::Value::Str(text)) => text.clone(),
        _ => id.clone(),
    };
    // The reference keeps these as `float`; a body part's size and difficulty are small numbers, and the
    // narrowing is the data's own precision rather than a loss the port is choosing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let number = |member: &str| -> f32 {
        match object.get(member) {
            Some(cdda_json::Value::Float(found)) => *found as f32,
            Some(cdda_json::Value::Int(found)) => *found as f32,
            _ => 0.0,
        }
    };
    // The two flags are read as the dump states them - `upper` and `lower` booleans - rather than as the
    // `LIMB_UPPER`/`LIMB_LOWER` entries the game's own JSON carries. The dump writes the answer the reference
    // computed from those flags, which is the fact the rule needs and the one the port can be held to.
    let flag =
        |member: &str| -> bool { matches!(object.get(member), Some(cdda_json::Value::Bool(true))) };
    // Reference: `limb_scores` is `[ id, score, max? ]` with the max defaulting to the score (`bodypart.cpp:424-434`). The dump the port reads states the same shape, so the loader keeps
    // the three figures rather than reducing them to one.
    let mut limb_scores = Vec::new();
    if let Some(cdda_json::Value::Array(entries)) = object.get("limb_scores") {
        for entry in entries {
            let cdda_json::Value::Array(pair) = entry else {
                continue;
            };
            let Some(cdda_json::Value::Str(score)) = pair.first() else {
                continue;
            };
            let value = match pair.get(1) {
                Some(cdda_json::Value::Float(found)) => *found as f32,
                Some(cdda_json::Value::Int(found)) => *found as f32,
                _ => continue,
            };
            let max = match pair.get(2) {
                Some(cdda_json::Value::Float(found)) => *found as f32,
                Some(cdda_json::Value::Int(found)) => *found as f32,
                _ => value,
            };
            limb_scores.push((score.clone(), value, max));
        }
    }
    // Reference: `limb_types` is a list of names or `[ name, weight ]` pairs, and a part that states none belongs to its plain `limb_type` at a weight of one (`bodypart.cpp:331-358`).
    let mut limb_types: Vec<(String, f32)> = Vec::new();
    match object.get("limb_types") {
        Some(cdda_json::Value::Array(entries)) => {
            for entry in entries {
                match entry {
                    cdda_json::Value::Str(kind) => limb_types.push((kind.clone(), 1.0)),
                    cdda_json::Value::Array(pair) => {
                        let Some(cdda_json::Value::Str(kind)) = pair.first() else {
                            continue;
                        };
                        let weight = match pair.get(1) {
                            Some(cdda_json::Value::Float(found)) => *found as f32,
                            Some(cdda_json::Value::Int(found)) => *found as f32,
                            _ => 1.0,
                        };
                        limb_types.push((kind.clone(), weight));
                    }
                    _ => {}
                }
            }
        }
        _ => {
            if let Some(cdda_json::Value::Str(kind)) = object.get("limb_type") {
                limb_types.push((kind.clone(), 1.0));
            }
        }
    }
    let primary_limb_type = limb_types
        .iter()
        .max_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(kind, _)| kind.clone());
    let limited = |name: &str, fallback: i32| match object.get(name) {
        Some(cdda_json::Value::Int(found)) => i32::try_from(*found).unwrap_or(fallback),
        _ => fallback,
    };
    let health_limit = limited("health_limit", 1);
    let encumbrance_limit = limited("encumbrance_limit", 0);
    let encumbrance_threshold = limited("encumbrance_threshold", 0);
    let whole = match object.get("base_hp") {
        Some(cdda_json::Value::Int(found)) => i32::try_from(*found).unwrap_or(0),
        _ => 0,
    };
    // **The three figures the health rules ask for** (`bodypart.h:294`, `:329`; `MEND_LIMB` in the flags). A part that states no `mend_rate` mends at **one**, which is the reference's own
    // default in the struct rather than a figure the port invents.
    let mend_rate = match object.get("mend_rate") {
        Some(cdda_json::Value::Float(found)) => *found as f32,
        Some(cdda_json::Value::Int(found)) => *found as f32,
        _ => 1.0,
    };
    let vital = flag("vital");
    let mend_limb = flag("mend_limb");
    Ok(BodyPartType {
        name,
        hit_size: number("hit_size"),
        hit_difficulty: number("hit_difficulty"),
        upper: flag("upper"),
        lower: flag("lower"),
        limb_scores,
        limb_types,
        primary_limb_type,
        base_hp: whole,
        health_limit,
        encumbrance_limit,
        encumbrance_threshold,
        vital,
        mend_rate,
        mend_limb,
        id,
    })
}

/// Reads a list of prototypes, in the order the file states them.
///
/// # Errors
/// Returns the first prototype that could not be read.
pub fn load_objects(
    prototypes: &[cdda_json::Value],
) -> Result<Vec<BodyPartType>, crate::generated::LoadError> {
    let mut out = Vec::new();
    for value in prototypes {
        if let cdda_json::Value::Object(object) = value {
            out.push(read_prototype(object)?);
        }
    }
    Ok(out)
}
