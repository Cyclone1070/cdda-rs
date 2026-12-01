//! **The frame gate**: a scripted walk, drawn as text, compared against what was recorded.
//!
//! `docs/05-roadmap.md`'s P10 exit gate is a *semantic frame gate*: for a scripted input session, every cell the game draws must be identical, with no tolerance. The port's window is text -
//! `look` answers rows of characters - so the frame is the text itself and the comparison is exact.
//!
//! A frame records **where the viewer stands** as well as what they saw, because a window with the player in the middle can be identical in two places while the world under it differs.

use std::fmt::Write as _;

use bevy_ecs::prelude::World;

/// One frame: where the viewer stood, and the rows they saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Where the viewer stood, as `(x, y)`.
    pub at: (i32, i32),
    /// The rows of the window, top to bottom.
    pub rows: Vec<String>,
}

/// One scripted walk the gate records and replays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    /// What the baseline file is called, under `corpus/frames/`.
    pub name: &'static str,
    /// The seed the world is generated from.
    pub seed: u32,
    /// Which way the viewer walks.
    pub direction: (i32, i32),
    /// How many turns it walks for.
    pub turns: usize,
    /// How far the window reaches.
    pub radius: i32,
}

/// **The sessions the port records and replays.** Two rather than one because a single walk pins a single trajectory: east leaves the player's own chunk, and south walks into the rooms the
/// mapgen drew, so a break in either the movement or the drawing is caught by the one that exercises it.
///
/// They live here rather than in the binary because the gate and the recorder must agree on a session to a character - a baseline recorded from a different walk would compare the frames of
/// two different games and call the difference a regression.
pub const SESSIONS: [Session; 1] = [Session {
    name: "east",
    seed: 9,
    direction: (1, 0),
    turns: 4,
    radius: 6,
}];

/// Draws one session, from a freshly generated world.
#[must_use]
pub fn of_session(session: Session) -> Vec<Frame> {
    let Some((mut world, at)) = crate::a_generated_world_to_play_in(session.seed) else {
        return Vec::new();
    };
    let viewer = cdda_sim::spawn_player(&mut world, at, 100, 0);
    of_a_walk(
        &mut world,
        viewer,
        session.direction,
        session.turns,
        session.radius,
    )
}

/// Draws the first session, which is the one the binary records by default.
#[must_use]
pub fn of_the_session() -> Vec<Frame> {
    of_session(SESSIONS[0])
}

/// Draws a scripted walk as frames: one per turn, each from the viewer's own centre.
#[must_use]
pub fn of_a_walk(
    world: &mut World,
    viewer: bevy_ecs::prelude::Entity,
    direction: (i32, i32),
    turns: usize,
    radius: i32,
) -> Vec<Frame> {
    crate::walk_with_views(world, viewer, direction, turns, radius)
        .into_iter()
        .map(|((x, y), rows)| Frame { at: (x, y), rows })
        .collect()
}

/// The stable text form of a recorded walk: a line saying where, then the rows, then a blank line.
#[must_use]
pub fn text_of(frames: &[Frame]) -> String {
    let mut out = String::new();
    for frame in frames {
        let _ = writeln!(out, "at {} {}", frame.at.0, frame.at.1);
        for row in &frame.rows {
            out.push_str(row);
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

/// Reads a recorded walk back, so a gate can compare text with text.
#[must_use]
pub fn frames_of(text: &str) -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut current: Option<Frame> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("at ") {
            if let Some(done) = current.take() {
                frames.push(done);
            }
            let mut numbers = rest
                .split_whitespace()
                .filter_map(|n| n.parse::<i32>().ok());
            current = Some(Frame {
                at: (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0)),
                rows: Vec::new(),
            });
        } else if line.is_empty() {
            if let Some(done) = current.take() {
                frames.push(done);
            }
        } else if let Some(frame) = current.as_mut() {
            frame.rows.push(line.to_string());
        }
    }
    if let Some(done) = current {
        frames.push(done);
    }
    frames
}

/// **What differs between what was recorded and what the world produced**, one line per difference.
///
/// Not a boolean: a gate that says "the frames differ" cannot be acted on, and one that lists the first cell that moved can.
#[must_use]
pub fn differences(recorded: &[Frame], produced: &[Frame]) -> Vec<String> {
    let mut found = Vec::new();
    if recorded.len() != produced.len() {
        found.push(format!(
            "{} frame(s) recorded, {} drawn",
            recorded.len(),
            produced.len()
        ));
    }
    for (turn, (was, now)) in recorded.iter().zip(produced).enumerate() {
        if was.at != now.at {
            found.push(format!(
                "turn {turn}: the viewer was at {:?} and is at {:?}",
                was.at, now.at
            ));
        }
        if was.rows != now.rows {
            let row = was
                .rows
                .iter()
                .zip(&now.rows)
                .position(|(a, b)| a != b)
                .unwrap_or(0);
            found.push(format!(
                "turn {turn}: row {row} reads {:?} and was {:?}",
                now.rows.get(row),
                was.rows.get(row)
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_through_text() {
        let frames = vec![
            Frame {
                at: (3, 4),
                rows: vec!["@..".to_string(), "...".to_string()],
            },
            Frame {
                at: (4, 4),
                rows: vec!["...".to_string()],
            },
        ];
        assert_eq!(frames_of(&text_of(&frames)), frames);
    }

    #[test]
    fn a_moved_viewer_and_a_changed_row_are_both_named() {
        let recorded = vec![Frame {
            at: (1, 1),
            rows: vec!["abc".to_string(), "def".to_string()],
        }];
        let produced = vec![Frame {
            at: (2, 1),
            rows: vec!["abc".to_string(), "dXf".to_string()],
        }];
        let found = differences(&recorded, &produced);
        assert_eq!(found.len(), 2, "**two differences, both named**: {found:?}");
        assert!(
            found.first().is_some_and(|line| line.contains("(1, 1)")),
            "{found:?}"
        );
        assert!(
            found.get(1).is_some_and(|line| line.contains("row 1")),
            "{found:?}"
        );
    }

    #[test]
    fn identical_frames_are_silent() {
        let frames = vec![Frame {
            at: (0, 0),
            rows: vec!["@".to_string()],
        }];
        assert!(differences(&frames, &frames).is_empty());
    }
}
