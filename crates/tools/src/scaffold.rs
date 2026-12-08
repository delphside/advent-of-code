//! Creates a day's crate from the standard layout (README.md, "Solving a day").
//! Writes nothing over an existing crate.

use std::fs;
use std::path::Path;

use crate::Day;

pub fn day(day: &Day) -> Result<(), String> {
    let dir = day.crate_dir();
    if dir.exists() {
        println!("crate: already at {}", dir.display());
        return Ok(());
    }
    let library = day.crate_name();
    write(&dir.join("Cargo.toml"), &cargo_toml(&day.package()))?;
    write(&dir.join("src/main.rs"), &main_rs(&library))?;
    write(&dir.join("src/lib.rs"), LIB_RS)?;
    write(&dir.join("data/answers.toml"), ANSWERS_TOML)?;
    println!(
        "crate: created {} (package {}); paste each example into data/example-N.txt",
        dir.display(),
        day.package()
    );
    Ok(())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn cargo_toml(package: &str) -> String {
    format!(
        r#"[package]
name = "{package}"
version = "0.1.0"
edition.workspace = true

[dependencies]
aoc.workspace = true
srm-utils.workspace = true

[lints]
workspace = true
"#
    )
}

fn main_rs(library: &str) -> String {
    format!("aoc::main!({library}::part1, {library}::part2);\n")
}

const LIB_RS: &str = r#"use aoc::Answer;

pub fn part1(input: &str) -> Answer {
    let _ = input;
    Answer::unsolved()
}

pub fn part2(input: &str) -> Answer {
    let _ = input;
    Answer::unsolved()
}

aoc::tests!(part1, part2);
"#;

const ANSWERS_TOML: &str = r#"# Expected answers, checked by every run and by `cargo test`.
# A section per source: [example-1], [example-2], ..., and [input].
# Keys part1 and part2; a value is text or a whole number.
"#;
