//! `./aoc utils`: which utils each day builds against (README.md, "The utils
//! crate").
//!
//! Every day uses the pinned commit in the root `Cargo.toml` unless it has been
//! switched to the `utils/` submodule's working copy with `local`. `pin` moves
//! the pin to the submodule's commit and switches every day back.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Day, root};

/// A day's dependency line when it uses the pin.
const PINNED: &str = "srm-utils.workspace = true";
/// A day's dependency line when it uses the submodule's working copy.
const LOCAL: &str = r#"srm-utils = { path = "../../utils" }"#;

pub fn status() -> Result<(), String> {
    let root = root();
    println!("pin:     {}", pinned_rev(&read(&root.join("Cargo.toml"))?)?);
    match submodule_head(&root) {
        Ok(head) => {
            let dirty = if submodule_dirty(&root)? {
                ", with uncommitted changes"
            } else {
                ""
            };
            println!("utils/:  {head}{dirty}");
        }
        Err(e) => println!("utils/:  {e}"),
    }
    let local: Vec<String> = day_manifests(&root)?
        .into_iter()
        .filter(|path| read(path).is_ok_and(|text| is_local(&text)))
        .map(|path| shown(&root, path.parent().unwrap_or(&path)))
        .collect();
    if local.is_empty() {
        println!("local:   none; every day uses the pin");
    } else {
        println!("local:   {}", local.join(", "));
    }
    Ok(())
}

/// Switches one day to the submodule's working copy.
pub fn local(day: &Day) -> Result<(), String> {
    let root = root();
    if !root.join("utils/Cargo.toml").exists() {
        return Err("utils/ is empty: run `git submodule update --init` first".into());
    }
    let manifest = day.crate_dir().join("Cargo.toml");
    if !manifest.exists() {
        return Err(format!(
            "no crate at {}: run `./aoc start {}` first",
            shown(&root, &day.crate_dir()),
            day.day
        ));
    }
    let text = read(&manifest)?;
    if is_local(&text) {
        println!("{} already uses utils/", shown(&root, &day.crate_dir()));
        return Ok(());
    }
    write(&manifest, &switch(&text, PINNED, LOCAL)?)?;
    println!(
        "{} now uses utils/; other days stay on the pin",
        shown(&root, &day.crate_dir())
    );
    Ok(())
}

/// Moves the pin to the submodule's commit and switches every day back to it.
pub fn pin() -> Result<(), String> {
    let root = root();
    let head = submodule_head(&root)?;
    if submodule_dirty(&root)? {
        return Err("utils/ has uncommitted changes: commit them, push, then pin".into());
    }
    // Cargo fetches the pin from GitHub, so the commit must be there.
    if !submodule_pushed(&root)? {
        return Err(format!(
            "utils/ commit {} is on no remote branch: push it, then pin",
            short(&head)
        ));
    }
    let manifest = root.join("Cargo.toml");
    let text = read(&manifest)?;
    let old = pinned_rev(&text)?;
    if old != head {
        write(&manifest, &set_rev(&text, &head)?)?;
    }
    let mut switched = Vec::new();
    for path in day_manifests(&root)? {
        let text = read(&path)?;
        if is_local(&text) {
            write(&path, &switch(&text, LOCAL, PINNED)?)?;
            switched.push(shown(&root, path.parent().unwrap_or(&path)));
        }
    }
    if old == head {
        println!("pin:     already {}", short(&head));
    } else {
        println!("pin:     {} -> {}", short(&old), short(&head));
    }
    if !switched.is_empty() {
        println!("back on the pin: {}", switched.join(", "));
    }
    println!(
        "next:    ./aoc test, fix any day it breaks, then commit Cargo.toml, utils \
         and the days' Cargo.toml together"
    );
    Ok(())
}

fn is_local(manifest: &str) -> bool {
    manifest.lines().any(|line| line.trim() == LOCAL)
}

/// Replaces the one line that is `from` with `to`.
fn switch(manifest: &str, from: &str, to: &str) -> Result<String, String> {
    let mut found = 0;
    let lines: Vec<&str> = manifest
        .lines()
        .map(|line| {
            if line.trim() == from {
                found += 1;
                to
            } else {
                line
            }
        })
        .collect();
    if found != 1 {
        return Err(format!(
            "expected one line `{from}` in the day's Cargo.toml, found {found}"
        ));
    }
    let mut text = lines.join("\n");
    if manifest.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

/// The `srm-utils` line in the root `Cargo.toml`, and the `rev = "..."` in it.
fn rev_span(manifest: &str) -> Result<(usize, usize), String> {
    let mut offset = 0;
    for line in manifest.split_inclusive('\n') {
        if line.trim_start().starts_with("srm-utils =")
            && let Some(start) = line.find("rev = \"")
        {
            let start = start + "rev = \"".len();
            let len = line[start..]
                .find('"')
                .ok_or("the srm-utils rev in Cargo.toml has no closing quote")?;
            return Ok((offset + start, offset + start + len));
        }
        offset += line.len();
    }
    Err("no `srm-utils = { ..., rev = \"...\" }` line in the root Cargo.toml".into())
}

fn pinned_rev(manifest: &str) -> Result<String, String> {
    let (start, end) = rev_span(manifest)?;
    Ok(manifest[start..end].to_string())
}

fn set_rev(manifest: &str, rev: &str) -> Result<String, String> {
    let (start, end) = rev_span(manifest)?;
    Ok(format!("{}{rev}{}", &manifest[..start], &manifest[end..]))
}

/// Every day crate's manifest, `<root>/20*/day*/Cargo.toml`, in path order.
fn day_manifests(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for year in entries(root)? {
        if !name_of(&year).starts_with("20") {
            continue;
        }
        for day in entries(&year)? {
            let manifest = day.join("Cargo.toml");
            if name_of(&day).starts_with("day") && manifest.exists() {
                found.push(manifest);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let read = fs::read_dir(dir).map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
    Ok(read
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect())
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn submodule_head(root: &Path) -> Result<String, String> {
    if !root.join("utils/Cargo.toml").exists() {
        return Err("empty: run `git submodule update --init`".into());
    }
    git(root, &["rev-parse", "HEAD"])
}

fn submodule_dirty(root: &Path) -> Result<bool, String> {
    Ok(!git(root, &["status", "--porcelain"])?.is_empty())
}

/// Whether a remote-tracking branch holds the commit, as of the last fetch.
fn submodule_pushed(root: &Path) -> Result<bool, String> {
    Ok(!git(root, &["branch", "--remotes", "--contains", "HEAD"])?.is_empty())
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root.join("utils"))
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} in utils/ failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn short(rev: &str) -> &str {
    &rev[..rev.len().min(7)]
}

fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: &str = "[package]\nname = \"aoc2026-day05\"\n\n[dependencies]\naoc.workspace = true\nsrm-utils.workspace = true\n";
    const ROOT: &str = "[workspace.dependencies]\naoc = { path = \"crates/aoc\" }\n# srm-utils = comment, rev = \"nope\"\nsrm-utils = { git = \"https://github.com/SteveStyle/utils\", rev = \"aaaa111\" }\n\n[profile.release]\n";

    #[test]
    fn a_day_switches_to_local_and_back_unchanged() {
        let local = switch(DAY, PINNED, LOCAL).unwrap();
        assert!(is_local(&local));
        assert!(!is_local(DAY));
        assert!(local.ends_with('\n'));
        assert_eq!(switch(&local, LOCAL, PINNED).unwrap(), DAY);
    }

    #[test]
    fn a_day_without_the_line_is_refused() {
        let other = DAY.replace(PINNED, "srm-utils = \"0.2\"");
        assert!(switch(&other, PINNED, LOCAL).is_err());
        let twice = format!("{DAY}{PINNED}\n");
        assert!(switch(&twice, PINNED, LOCAL).is_err());
    }

    #[test]
    fn the_pin_is_read_and_moved_on_the_srm_utils_line_only() {
        assert_eq!(pinned_rev(ROOT).unwrap(), "aaaa111");
        let moved = set_rev(ROOT, "bbbb222").unwrap();
        assert_eq!(pinned_rev(&moved).unwrap(), "bbbb222");
        assert!(moved.contains("rev = \"nope\""));
        assert_eq!(moved.replace("bbbb222", "aaaa111"), ROOT);
    }

    #[test]
    fn a_root_without_a_rev_is_refused() {
        assert!(pinned_rev("[workspace]\nsrm-utils = { path = \"x\" }\n").is_err());
    }

    #[test]
    fn day_manifests_are_found_under_year_folders_only() {
        let dir = std::env::temp_dir().join(format!("aoc-utils-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for crate_dir in [
            "2026/day02",
            "2026/day01",
            "2025/day12",
            "crates/aoc",
            "2026/notes",
        ] {
            fs::create_dir_all(dir.join(crate_dir)).unwrap();
            fs::write(dir.join(crate_dir).join("Cargo.toml"), "").unwrap();
        }
        fs::create_dir_all(dir.join("2026/day03")).unwrap();
        let found: Vec<String> = day_manifests(&dir)
            .unwrap()
            .iter()
            .map(|p| shown(&dir, p.parent().unwrap()))
            .collect();
        assert_eq!(found, ["2025/day12", "2026/day01", "2026/day02"]);
        let _ = fs::remove_dir_all(dir);
    }
}
