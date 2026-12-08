//! The game writes a world and reads it back, driven the way a player drives it.

#![allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]

use std::process::Command;

/// **`play --save`, then `play --load`**: the two flags are the whole promise that a session outlives its process, and a
/// unit test of `save_to_file` cannot see whether the binary ever calls it.
#[test]
fn save_and_load_the_game_writes_and_reads_its_own_world() {
    let path = std::env::temp_dir().join("cdda-cli-a-session.txt");
    let _ = std::fs::remove_file(&path);
    let saved = Command::new(env!("CARGO_BIN_EXE_cdda-cli"))
        .args(["play", "--turns", "1", "--save"])
        .arg(&path)
        .output()
        .expect("the game runs");
    assert!(saved.status.success(), "play failed: {saved:?}");
    let written = String::from_utf8_lossy(&saved.stdout);
    assert!(
        written.contains("the world is saved to"),
        "the save flag said nothing: {written}"
    );
    assert!(path.exists(), "the save flag wrote no file");

    let loaded = Command::new(env!("CARGO_BIN_EXE_cdda-cli"))
        .args(["play", "--turns", "0", "--load"])
        .arg(&path)
        .output()
        .expect("the game runs");
    assert!(loaded.status.success(), "load failed: {loaded:?}");
    let read = String::from_utf8_lossy(&loaded.stdout);
    assert!(
        read.contains("thing(s) from"),
        "the load flag said nothing: {read}"
    );
    assert!(
        !read.contains("loaded 0 thing(s)"),
        "the save came back empty: {read}"
    );
    let _ = std::fs::remove_file(&path);
}
