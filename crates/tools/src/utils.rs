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

/// How a day's `Cargo.toml` names utils.
#[derive(Debug, PartialEq)]
enum Uses {
    Pin,
    Local,
    /// Anything other than exactly one of the two lines above: edited by hand.
    Other,
}

fn uses(manifest: &str) -> Uses {
    let mut lines = manifest
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#') && line.contains("srm-utils"));
    match (lines.next(), lines.next()) {
        (Some(PINNED), None) => Uses::Pin,
        (Some(LOCAL), None) => Uses::Local,
        _ => Uses::Other,
    }
}

/// Shows the pin, the submodule's commit and the days not on the pin.
pub fn status() -> Result<(), String> {
    let root = root();
    let pin = pinned_rev(&read(&root.join("Cargo.toml"))?)?;
    println!("pin:     {pin}");
    match submodule_head(&root) {
        Ok(head) => {
            let mut notes = Vec::new();
            if submodule_dirty(&root)? {
                notes.push("uncommitted or untracked files".to_string());
            }
            if let Some(link) = gitlink(&root)
                && link != head
            {
                notes.push(format!(
                    "the repository records {}: `git submodule update` returns to it",
                    short(&link)
                ));
            }
            let notes = if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join("; "))
            };
            println!("utils/:  {head}{notes}");
        }
        Err(e) => println!("utils/:  {e}"),
    }
    let days = days(&root)?;
    let named = |want: Uses| -> Vec<String> {
        days.iter()
            .filter(|(_, uses)| *uses == want)
            .map(|(dir, _)| shown(&root, dir))
            .collect()
    };
    let (local, other) = (named(Uses::Local), named(Uses::Other));
    if local.is_empty() {
        println!("local:   none");
    } else {
        println!("local:   {}", local.join(", "));
    }
    if !other.is_empty() {
        println!(
            "edited by hand, neither the pin nor utils/ line: {}",
            other.join(", ")
        );
    }
    Ok(())
}

/// Switches one day to the submodule's working copy.
pub fn local(day: &Day) -> Result<(), String> {
    let root = root();
    switch_local(&root, &day.crate_dir(), day.day)
}

fn switch_local(root: &Path, day_dir: &Path, number: u32) -> Result<(), String> {
    if !root.join("utils/Cargo.toml").exists() {
        return Err("utils/ is empty: run `git submodule update --init` first".into());
    }
    let manifest = day_dir.join("Cargo.toml");
    if !manifest.exists() {
        return Err(format!(
            "no crate at {}: run `./aoc start {number}` first",
            shown(root, day_dir)
        ));
    }
    let text = read(&manifest)?;
    match uses(&text) {
        Uses::Local => println!("{} already uses utils/", shown(root, day_dir)),
        Uses::Other => return Err(edited_by_hand(root, &[day_dir.to_path_buf()])),
        Uses::Pin => {
            write(&manifest, &switch(&text, PINNED, LOCAL))?;
            println!(
                "{} now uses utils/; other days stay on the pin",
                shown(root, day_dir)
            );
        }
    }
    Ok(())
}

/// Moves the pin to the submodule's commit and switches every day back to it.
/// `force` allows a commit that is not a descendant of the current pin.
pub fn pin(force: bool) -> Result<(), String> {
    pin_at(&root(), force)
}

fn pin_at(root: &Path, force: bool) -> Result<(), String> {
    let head = submodule_head(root)?;
    if submodule_dirty(root)? {
        return Err(
            "utils/ has uncommitted or untracked files: commit them and push, then pin".into(),
        );
    }
    // Cargo fetches the pin from GitHub, so the commit must be there.
    if !submodule_pushed(root)? {
        return Err(format!(
            "utils/ commit {} is on no remote branch that utils/ knows of: push it \
             (or `git -C utils fetch` if it was pushed from elsewhere), then pin",
            short(&head)
        ));
    }
    let manifest = root.join("Cargo.toml");
    let text = read(&manifest)?;
    let old = pinned_rev(&text)?;
    if old != head && !force && !descends(root, &old)? {
        return Err(format!(
            "utils/ is on {}, which does not include the pin {}: run \
             `git submodule update` after a pull, or `./aoc utils pin --force` to move \
             the pin there anyway",
            short(&head),
            short(&old)
        ));
    }
    // Check every day before changing anything.
    let days = days(root)?;
    let other: Vec<PathBuf> = days
        .iter()
        .filter(|(_, uses)| *uses == Uses::Other)
        .map(|(dir, _)| dir.clone())
        .collect();
    if !other.is_empty() {
        return Err(edited_by_hand(root, &other));
    }
    if old != head {
        write(&manifest, &set_rev(&text, &head)?)?;
    }
    let mut switched = Vec::new();
    for (dir, uses) in &days {
        if *uses == Uses::Local {
            let path = dir.join("Cargo.toml");
            write(&path, &switch(&read(&path)?, LOCAL, PINNED))?;
            switched.push(shown(root, dir));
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

fn edited_by_hand(root: &Path, dirs: &[PathBuf]) -> String {
    let names: Vec<String> = dirs.iter().map(|dir| shown(root, dir)).collect();
    format!(
        "{}: Cargo.toml must name srm-utils with exactly `{PINNED}` or `{LOCAL}`; \
         put one of them back, then try again",
        names.join(", ")
    )
}

/// Replaces each line that is `from` with `to`, keeping its line end.
fn switch(manifest: &str, from: &str, to: &str) -> String {
    manifest
        .split_inclusive('\n')
        .map(|line| {
            let body = line.trim_end_matches(['\r', '\n']);
            if body.trim() == from {
                format!("{to}{}", &line[body.len()..])
            } else {
                line.to_string()
            }
        })
        .collect()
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

/// Every day crate, `<root>/20*/day*`, in path order, with how it uses utils.
fn days(root: &Path) -> Result<Vec<(PathBuf, Uses)>, String> {
    let mut found = Vec::new();
    for year in entries(root)? {
        if !name_of(&year).starts_with("20") {
            continue;
        }
        for day in entries(&year)? {
            let manifest = day.join("Cargo.toml");
            if name_of(&day).starts_with("day") && manifest.exists() {
                let uses = uses(&read(&manifest)?);
                found.push((day, uses));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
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
        return Err("utils/ is empty: run `git submodule update --init`".into());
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

/// Whether utils/'s commit includes `rev`. A rev utils/ has never fetched
/// cannot be shown to be included, so it counts as not.
fn descends(root: &Path, rev: &str) -> Result<bool, String> {
    let status = Command::new("git")
        .arg("-C")
        .arg(root.join("utils"))
        .args(["merge-base", "--is-ancestor", rev, "HEAD"])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?
        .status;
    Ok(status.success())
}

/// The commit the repository records for utils/, if any.
fn gitlink(root: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD:utils"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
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

    fn root_manifest(rev: &str) -> String {
        format!(
            "[workspace.dependencies]\n# srm-utils = comment, rev = \"nope\"\nsrm-utils = {{ git = \"https://github.com/SteveStyle/utils\", rev = \"{rev}\" }}\n"
        )
    }

    #[test]
    fn a_day_switches_to_local_and_back_unchanged() {
        let local = switch(DAY, PINNED, LOCAL);
        assert_eq!(uses(&local), Uses::Local);
        assert_eq!(uses(DAY), Uses::Pin);
        assert_eq!(switch(&local, LOCAL, PINNED), DAY);
    }

    #[test]
    fn line_ends_are_kept() {
        let crlf = DAY.replace('\n', "\r\n");
        let local = switch(&crlf, PINNED, LOCAL);
        assert_eq!(local, switch(DAY, PINNED, LOCAL).replace('\n', "\r\n"));
        assert_eq!(uses(&local), Uses::Local);
        let no_end = DAY.trim_end();
        assert!(switch(no_end, PINNED, LOCAL).ends_with(LOCAL));
    }

    #[test]
    fn any_other_way_of_naming_utils_is_edited_by_hand() {
        for line in [
            r#"srm-utils = { path = "../../utils/" }"#,
            "srm-utils = { path = '../../utils' }",
            r#"srm-utils = "0.2""#,
            "[dependencies.srm-utils]",
        ] {
            assert_eq!(uses(&DAY.replace(PINNED, line)), Uses::Other, "{line}");
        }
        assert_eq!(uses(&format!("{DAY}{PINNED}\n")), Uses::Other);
        assert_eq!(uses(&DAY.replace(PINNED, "")), Uses::Other);
        assert_eq!(uses(&format!("{DAY}# srm-utils notes\n")), Uses::Pin);
    }

    #[test]
    fn the_pin_is_read_and_moved_on_the_srm_utils_line_only() {
        let manifest = root_manifest("aaaa111");
        assert_eq!(pinned_rev(&manifest).unwrap(), "aaaa111");
        let moved = set_rev(&manifest, "bbbb222").unwrap();
        assert_eq!(moved, root_manifest("bbbb222"));
        assert!(pinned_rev("[workspace]\nsrm-utils = { path = \"x\" }\n").is_err());
    }

    /// A workspace in a temporary folder: a root Cargo.toml pinned at utils/'s
    /// first commit, day01 and day02, and utils/ as a git repository whose
    /// first commit is pushed to a bare "remote".
    struct Scratch {
        root: PathBuf,
        first: String,
    }

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("aoc-utils-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let remote = root.join("remote.git");
            fs::create_dir_all(root.join("utils")).unwrap();
            git_in(&root, &["init", "-q", "--bare", remote.to_str().unwrap()]);
            let utils = root.join("utils");
            git_in(&utils, &["init", "-q"]);
            fs::write(utils.join("Cargo.toml"), "[package]\n").unwrap();
            let first = commit(&utils, "first");
            git_in(
                &utils,
                &["remote", "add", "origin", remote.to_str().unwrap()],
            );
            git_in(&utils, &["push", "-q", "origin", "HEAD:refs/heads/main"]);
            git_in(&utils, &["fetch", "-q", "origin"]);
            fs::write(root.join("Cargo.toml"), root_manifest(&first)).unwrap();
            for day in ["2026/day01", "2026/day02"] {
                fs::create_dir_all(root.join(day)).unwrap();
                fs::write(root.join(day).join("Cargo.toml"), DAY).unwrap();
            }
            Scratch { root, first }
        }

        fn day(&self, n: u32) -> PathBuf {
            self.root.join(format!("2026/day{n:02}"))
        }

        fn uses(&self, n: u32) -> Uses {
            uses(&read(&self.day(n).join("Cargo.toml")).unwrap())
        }

        fn pin(&self) -> String {
            pinned_rev(&read(&self.root.join("Cargo.toml")).unwrap()).unwrap()
        }

        fn utils(&self) -> PathBuf {
            self.root.join("utils")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(dir: &Path, message: &str) -> String {
        fs::write(dir.join("change.txt"), message).unwrap();
        git_in(dir, &["add", "-A"]);
        git_in(dir, &["commit", "-q", "-m", message]);
        git_in(dir, &["rev-parse", "HEAD"])
    }

    #[test]
    fn local_then_pin_moves_the_pin_and_puts_every_local_day_back() {
        let s = Scratch::new("pin");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        switch_local(&s.root, &s.day(1), 1).unwrap();
        assert_eq!((s.uses(1), s.uses(2)), (Uses::Local, Uses::Pin));
        let second = commit(&s.utils(), "second");
        git_in(
            &s.utils(),
            &["push", "-q", "origin", "HEAD:refs/heads/main"],
        );
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), second);
        assert_eq!((s.uses(1), s.uses(2)), (Uses::Pin, Uses::Pin));
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), second);
    }

    #[test]
    fn pin_refuses_uncommitted_untracked_and_unpushed_work() {
        let s = Scratch::new("refuse");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        fs::write(s.utils().join("notes.txt"), "x").unwrap();
        assert!(pin_at(&s.root, false).unwrap_err().contains("untracked"));
        fs::remove_file(s.utils().join("notes.txt")).unwrap();
        commit(&s.utils(), "unpushed");
        assert!(pin_at(&s.root, false).unwrap_err().contains("push it"));
        assert_eq!(s.pin(), s.first);
        assert_eq!(s.uses(1), Uses::Local);
    }

    #[test]
    fn pin_refuses_to_go_backwards_unless_forced() {
        let s = Scratch::new("back");
        let second = commit(&s.utils(), "second");
        git_in(
            &s.utils(),
            &["push", "-q", "origin", "HEAD:refs/heads/main"],
        );
        pin_at(&s.root, false).unwrap();
        git_in(&s.utils(), &["checkout", "-q", &s.first]);
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .contains("does not include")
        );
        assert_eq!(s.pin(), second);
        pin_at(&s.root, true).unwrap();
        assert_eq!(s.pin(), s.first);
    }

    #[test]
    fn pin_changes_nothing_while_a_day_is_edited_by_hand() {
        let s = Scratch::new("hand");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        let hand = DAY.replace(PINNED, r#"srm-utils = { path = "../../utils/" }"#);
        fs::write(s.day(2).join("Cargo.toml"), &hand).unwrap();
        let second = commit(&s.utils(), "second");
        git_in(
            &s.utils(),
            &["push", "-q", "origin", "HEAD:refs/heads/main"],
        );
        let error = pin_at(&s.root, false).unwrap_err();
        assert!(error.contains("2026/day02"), "{error}");
        assert_ne!(s.pin(), second);
        assert_eq!(s.uses(1), Uses::Local);
        assert!(switch_local(&s.root, &s.day(2), 2).is_err());
    }

    #[test]
    fn local_refuses_an_empty_utils_and_a_missing_day() {
        let s = Scratch::new("empty");
        assert!(
            switch_local(&s.root, &s.day(3), 3)
                .unwrap_err()
                .contains("start 3")
        );
        fs::remove_file(s.utils().join("Cargo.toml")).unwrap();
        assert!(
            switch_local(&s.root, &s.day(1), 1)
                .unwrap_err()
                .contains("--init")
        );
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .starts_with("utils/ is empty")
        );
        assert_eq!(s.uses(1), Uses::Pin);
    }

    #[test]
    fn days_are_found_under_year_folders_only() {
        let s = Scratch::new("find");
        for dir in ["2025/day12", "crates/aoc", "2026/notes"] {
            fs::create_dir_all(s.root.join(dir)).unwrap();
            fs::write(s.root.join(dir).join("Cargo.toml"), DAY).unwrap();
        }
        fs::create_dir_all(s.root.join("2026/day03")).unwrap();
        let found: Vec<String> = days(&s.root)
            .unwrap()
            .iter()
            .map(|(dir, _)| shown(&s.root, dir))
            .collect();
        assert_eq!(found, ["2025/day12", "2026/day01", "2026/day02"]);
    }
}
