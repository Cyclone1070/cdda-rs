//! **The half of a style the port could not see**: the buffs that fire on an event and last a while, and the numbers a move itself carries.
//!
//! Reference: `martialart::onhit_buffs` and its nine siblings (`martialarts.h:418-427`), each a `ma_buff` with a `buff_duration` and a `max_stacks` (`:310-315`), and `ma_technique::bonuses`
//! (`:225`), which is the container that lets a move sharpen its own blow. The dump that carried only static buffs and requirements answered none of this.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

fn styles() -> Vec<cdda_content::martial_arts::Style> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/martial-arts/martial-arts.json");
    let text = std::fs::read(&path).expect("the martial arts dump");
    let value = cdda_json::parse(&text).expect("valid json");
    let cdda_json::Value::Object(root) = &value else {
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

/// **Seventy buffs fire on an event and last a stated number of turns**, and the count proves the ten lists were read rather than the one.
#[test]
fn the_temporary_buffs_are_the_data() {
    let all = styles();
    let total: usize = all.iter().map(|style| style.temporary.len()).sum();
    assert_eq!(total, 70, "**seventy temporary buffs in the pin**");
    let karate = all
        .iter()
        .find(|style| style.id == "style_karate")
        .expect("karate");
    let onhit = karate
        .temporary
        .iter()
        .find(|(event, _)| event == "onhit")
        .map(|(_, buff)| buff)
        .expect("**karate leaves a buff on a hit**");
    assert_eq!(onhit.id, "buff_karate_onhit");
    assert_eq!(onhit.duration, 2, "**which lasts two turns**");
    assert_eq!(onhit.max_stacks, 1, "**and stacks once**");
    let snake = all
        .iter()
        .find(|style| style.id == "style_snake")
        .expect("the snake");
    let stacks = snake
        .temporary
        .iter()
        .find(|(event, _)| event == "onhit")
        .map(|(_, buff)| buff.max_stacks)
        .expect("**and the snake's**");
    assert_eq!(
        stacks, 4,
        "**the snake stacks four times where karate stacks once**"
    );
}

/// **A move carries its own numbers**: bojutsu's front strike multiplies bash by 1.4, and 120 of the 171 moves state something.
#[test]
fn a_move_carries_its_own_damage() {
    let all = styles();
    let moves: usize = all.iter().map(|style| style.techniques.len()).sum();
    assert_eq!(moves, 171, "**a hundred and seventy-one moves**");
    let with_numbers = all
        .iter()
        .flat_map(|style| style.techniques.iter())
        .filter(|technique| !technique.requirement.bonuses.mult.is_empty())
        .count();
    assert!(
        with_numbers > 100,
        "**a hundred and twenty of them state a multiplier, and this counted {with_numbers}**"
    );
    let bojutsu = all
        .iter()
        .find(|style| style.id == "style_bojutsu")
        .expect("bojutsu");
    let front = bojutsu
        .techniques
        .iter()
        .find(|technique| technique.id == "tec_bojutsu_frontstrike")
        .expect("the front strike");
    let bash = front
        .requirement
        .bonuses
        .mult
        .iter()
        .find(|bonus| bonus.stat == "damage" && bonus.damage_type == "bash")
        .expect("**it multiplies bash**");
    assert!(
        (bash.scale - 1.4).abs() < 0.001,
        "**by four tenths, and this read {}**",
        bash.scale
    );
}
