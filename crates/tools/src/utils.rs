//! `./aoc utils`: which utils each day builds against (README.md, "The utils
//! crate").
//!
//! Every day uses the utils release pinned in the root `Cargo.toml`, a semver
//! tag such as `v0.2.4`, unless it has been switched to the `utils/`
//! submodule's working copy with `local`. `pin` moves the pin to the tag on the
//! submodule's commit and switches every day back.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::failure::Failure;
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
    /// The day does not use utils.
    None,
    /// Anything other than exactly one of the two lines above: edited by hand.
    Other,
}

fn uses(manifest: &str) -> Uses {
    let mut lines = manifest
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#') && line.contains("srm-utils"));
    match (lines.next(), lines.next()) {
        (None, _) => Uses::None,
        (Some(PINNED), None) => Uses::Pin,
        (Some(LOCAL), None) => Uses::Local,
        _ => Uses::Other,
    }
}

/// A `vMAJOR.MINOR.PATCH` tag, ordered by its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version(u64, u64, u64);

impl Version {
    fn parse(text: &str) -> Option<Version> {
        let mut parts = text.split('.').map(|p| p.parse::<u64>().ok());
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(Some(a)), Some(Some(b)), Some(Some(c)), None) => Some(Version(a, b, c)),
            _ => None,
        }
    }

    /// Only the plain form: `v01.2.3` or `v+1.2.3` would not round-trip.
    fn from_tag(tag: &str) -> Option<Version> {
        Version::parse(tag.strip_prefix('v')?).filter(|v| v.tag() == tag)
    }

    fn tag(self) -> String {
        format!("v{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What the root `Cargo.toml` pins utils to.
#[derive(Debug, PartialEq)]
enum Pin {
    Tag(String),
    Rev(String),
}

impl Pin {
    /// What git can resolve to the pinned commit.
    fn git_name(&self) -> String {
        match self {
            Pin::Tag(tag) => format!("refs/tags/{tag}"),
            Pin::Rev(rev) => rev.clone(),
        }
    }

    fn shown(&self) -> String {
        match self {
            Pin::Tag(tag) => tag.clone(),
            Pin::Rev(rev) => format!("commit {}", short(rev)),
        }
    }
}

/// Shows the pin, the submodule's commit and the days not on the pin.
pub fn status() -> Result<(), String> {
    let root = root();
    let pin = read_pin(&read(&root.join("Cargo.toml"))?)?;
    println!("pin:     {}", pin.shown());
    match submodule_head(&root) {
        Ok(head) => {
            let mut notes = Vec::new();
            for version in head_tags(&root)? {
                notes.push(version.tag());
            }
            if submodule_dirty(&root)? {
                notes.push("uncommitted or untracked files".to_string());
            }
            if let Some(note) = recorded_note(&root, &head)? {
                notes.push(note);
            }
            let notes = if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join("; "))
            };
            println!("utils/:  {}{notes}", short(&head));
        }
        Err(e) => println!("utils/:  {e}"),
    }
    match in_step(&root) {
        Ok(Step::Same) => {}
        Ok(Step::Local) => {}
        Ok(Step::Apart(problem)) => println!("OUT OF STEP: {problem}"),
        Err(e) => println!("in step?  cannot tell: {e}"),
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

/// What to say when the repository records another commit than utils/'s.
fn recorded_note(root: &Path, head: &str) -> Result<Option<String>, String> {
    let Some(link) = recorded(root).filter(|link| link != head) else {
        return Ok(None);
    };
    let local = days(root)?.iter().any(|(_, uses)| *uses == Uses::Local);
    let advice = if !known(root, &link) || is_ancestor(root, head, &link) {
        "utils/ is behind it, as after a pull: run `git submodule update`"
    } else if local {
        "commit `utils` with the local day so CI builds this one"
    } else {
        "utils/ has moved from it: `./aoc utils local DAY` to build a day against \
         utils/, or `./aoc utils pin` once it is tagged"
    };
    Ok(Some(format!(
        "the repository records {}; {advice}",
        short(&link)
    )))
}

/// Whether the commit the repository records for utils/ is the pinned one.
#[derive(Debug, PartialEq)]
enum Step {
    Same,
    /// A day is local, so the recorded commit may be ahead of the pin.
    Local,
    Apart(String),
}

/// Fails when the commit recorded for utils/ is not the pinned one, unless a
/// day is local. CI runs it.
pub fn check() -> Result<(), Failure> {
    println!("utils: {}", answer(in_step(&root())?)?);
    Ok(())
}

/// `check`'s answer: yes, or the answer no as a business failure, which CI
/// stops on.
fn answer(step: Step) -> Result<&'static str, Failure> {
    match step {
        Step::Same => Ok("the recorded commit is the pin"),
        Step::Local => Ok("a day is local, so the recorded commit is not checked"),
        Step::Apart(problem) => Err(Failure::Business(problem)),
    }
}

fn in_step(root: &Path) -> Result<Step, Failure> {
    if days(root)?.iter().any(|(_, uses)| *uses == Uses::Local) {
        return Ok(Step::Local);
    }
    if !root.join("utils/Cargo.toml").exists() {
        return Err("utils/ is empty: run `git submodule update --init`".into());
    }
    let recorded = recorded(root).ok_or(Failure::Permanent(
        "the repository records no commit for utils/".into(),
    ))?;
    let pin = read_pin(&read(&root.join("Cargo.toml"))?)?;
    // A tag utils/ already has wins over the remote's: a tag moved on the
    // remote while it was being placed is seen after `git -C utils fetch
    // --tags --force`.
    let pinned = match &pin {
        Pin::Rev(rev) if known(root, rev) => {
            git(root, &["rev-parse", &format!("{rev}^{{commit}}")])?
        }
        Pin::Rev(rev) => rev.clone(),
        Pin::Tag(tag) if known(root, &pin.git_name()) => {
            git(root, &["rev-parse", &format!("refs/tags/{tag}^{{commit}}")])?
        }
        Pin::Tag(tag) => remote_tag(root, tag)?.ok_or_else(|| {
            Failure::Permanent(format!(
                "the pin {tag} is neither in utils/ nor on its remote"
            ))
        })?,
    };
    if recorded.starts_with(&pinned) || pinned.starts_with(&recorded) {
        return Ok(Step::Same);
    }
    let to_pin = to_pin_advice(&pin);
    let to_utils = "move the pin to utils/: `./aoc utils pin`".to_string();
    let remedy = if is_ancestor(root, &recorded, &pinned) {
        to_pin
    } else if is_ancestor(root, &pinned, &recorded) {
        to_utils
    } else {
        format!("if utils/ is right, {to_utils}; if the pin is right, {to_pin}")
    };
    let pin_is = match &pin {
        Pin::Tag(tag) => format!("the pin {tag} is commit {}", short(&pinned)),
        Pin::Rev(_) => format!("the pin is commit {}", short(&pinned)),
    };
    Ok(Step::Apart(format!(
        "the repository records utils commit {}, but {pin_is}: {remedy}",
        short(&recorded)
    )))
}

/// How to bring utils/ and the commit the repository records to the pin.
fn to_pin_advice(pin: &Pin) -> String {
    let checkout = match pin {
        Pin::Tag(tag) => tag,
        Pin::Rev(rev) => rev,
    };
    format!(
        "check utils/ out at the pin and record it: `git -C utils fetch --tags && \
         git -C utils checkout {checkout}`, then `git add utils`"
    )
}

/// Whether utils/ has both commits and `older` is an ancestor of `newer`.
fn is_ancestor(root: &Path, older: &str, newer: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", older, newer]).is_ok()
}

/// Switches one day to the submodule's working copy.
pub fn local(day: &Day) -> Result<(), Failure> {
    let root = root();
    switch_local(&root, &day.crate_dir(), day.day)
}

fn switch_local(root: &Path, day_dir: &Path, number: u32) -> Result<(), Failure> {
    if !root.join("utils/Cargo.toml").exists() {
        return Err("utils/ is empty: run `git submodule update --init` first".into());
    }
    let manifest = day_dir.join("Cargo.toml");
    if !manifest.exists() {
        return refuse(format!(
            "no crate at {}: run `./aoc start {number}` first",
            shown(root, day_dir)
        ));
    }
    let text = read(&manifest)?;
    match uses(&text) {
        Uses::Local => println!("{} already uses utils/", shown(root, day_dir)),
        Uses::None | Uses::Other => return refuse(edited_by_hand(root, &[day_dir.to_path_buf()])),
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

/// Moves the pin to the semver tag on the submodule's commit and switches
/// every day back to it. `force` allows a tag that does not follow the pin.
pub fn pin(force: bool) -> Result<(), Failure> {
    pin_at(&root(), force)
}

fn pin_at(root: &Path, force: bool) -> Result<(), Failure> {
    let head = submodule_head(root)?;
    if submodule_dirty(root)? {
        return refuse("utils/ has uncommitted or untracked files: commit them and push, then pin");
    }
    let package = package_version(&read(&root.join("utils/Cargo.toml"))?)?;
    let tags = head_tags(root)?;
    let tag = package.tag();
    if tags.is_empty() {
        // The version's tag may be on another commit, here or only on the remote.
        let local = format!("refs/tags/{tag}");
        let elsewhere = if known(root, &local) {
            Some(git(root, &["rev-parse", &format!("{local}^{{commit}}")])?)
        } else {
            remote_tag(root, &tag)?
        };
        if let Some(at) = elsewhere {
            return refuse(format!(
                "utils/ commit {} has no vX.Y.Z tag, and {tag}, the version in \
                 utils/Cargo.toml, is the tag of commit {}. {}",
                short(&head),
                short(&at),
                taken_advice(root, &tag)?
            ));
        }
        return refuse(format!(
            "utils/ commit {} has no vX.Y.Z tag. Set the version in utils/Cargo.toml if \
             it has not moved since the last tag, commit, then: git -C utils tag -a {tag} \
             -m {tag} && git -C utils push origin HEAD:main {tag}",
            short(&head)
        ));
    }
    if !tags.contains(&package) {
        let names: Vec<String> = tags.iter().map(|v| v.tag()).collect();
        return refuse(format!(
            "utils/ commit {} is tagged {}, but utils/Cargo.toml says version {}",
            short(&head),
            names.join(", "),
            &tag[1..]
        ));
    }
    let version = package;
    // Cargo fetches the pin from GitHub, so the tag must be there.
    match remote_tag(root, &tag)? {
        Some(commit) if commit == head => {}
        Some(commit) => {
            return refuse(format!(
                "the remote's {tag} is on commit {}, not utils/'s {}. {}",
                short(&commit),
                short(&head),
                taken_advice(root, &tag)?
            ));
        }
        None => {
            return refuse(format!(
                "tag {tag} is not on utils/'s remote: git -C utils push origin {tag}"
            ));
        }
    }
    let manifest = root.join("Cargo.toml");
    let text = read(&manifest)?;
    let old = read_pin(&text)?;
    let same = old == Pin::Tag(tag.clone());
    if !same && !force {
        if let Pin::Tag(old_tag) = &old
            && Version::from_tag(old_tag).is_none_or(|old| old >= version)
        {
            // A recorded commit utils/ has not fetched is one a pull brought.
            let behind = recorded(root).is_some_and(|link| {
                link != head && (!known(root, &link) || is_ancestor(root, &head, &link))
            });
            let advice = if behind {
                "utils/ is behind the commit the repository records, as after a pull: \
                 run `git submodule update`"
                    .to_string()
            } else {
                format!("if the pin is right, {}", to_pin_advice(&old))
            };
            return refuse(format!(
                "{tag} does not follow the pin {old_tag}: {advice}; otherwise tag a later \
                 version, or `./aoc utils pin --force` to pin {tag} anyway"
            ));
        }
        if !known(root, &old.git_name()) {
            return refuse(format!(
                "utils/ does not have the pin {}: git -C utils fetch --tags, then pin",
                old.shown()
            ));
        }
        if !descends(root, &old.git_name()) {
            return refuse(format!(
                "{tag} does not include the pin {}, as from a branch off it: \
                 `./aoc utils pin --force` to pin {tag} anyway",
                old.shown()
            ));
        }
    }
    // Check every day before changing anything.
    let days = days(root)?;
    let other: Vec<PathBuf> = days
        .iter()
        .filter(|(_, uses)| *uses == Uses::Other)
        .map(|(dir, _)| dir.clone())
        .collect();
    if !other.is_empty() {
        return refuse(edited_by_hand(root, &other));
    }
    if !same {
        write(&manifest, &set_pin(&text, &tag)?)?;
    }
    let mut switched = Vec::new();
    for (dir, uses) in &days {
        if *uses == Uses::Local {
            let path = dir.join("Cargo.toml");
            write(&path, &switch(&read(&path)?, LOCAL, PINNED))?;
            switched.push(shown(root, dir));
        }
    }
    if same {
        println!("pin:     already {tag}");
    } else {
        println!("pin:     {} -> {tag}", old.shown());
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

/// `pin` refuses: a rule stops it, and the message says what to do.
fn refuse<T>(message: impl Into<String>) -> Result<T, Failure> {
    Err(Failure::Business(message.into()))
}

/// What to do when the version's tag is on another commit. A tag may move
/// while it is still being placed, never once pinned.
fn taken_advice(root: &Path, tag: &str) -> Result<String, String> {
    if read_pin(&read(&root.join("Cargo.toml"))?)? == Pin::Tag(tag.to_string()) {
        Ok(format!(
            "{tag} is the pin, so it stays: set the next version in utils/Cargo.toml, \
             commit, then: git -C utils tag -a vX.Y.Z -m vX.Y.Z && git -C utils push \
             origin HEAD:main vX.Y.Z"
        ))
    } else {
        Ok(format!(
            "Nothing here pins {tag}, so move it to this commit: git -C utils push \
             origin HEAD:main && git -C utils tag -f -a {tag} -m {tag} && git -C utils \
             push --force origin {tag}"
        ))
    }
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

/// Where the `tag = "..."` or `rev = "..."` of the root `Cargo.toml`'s
/// `srm-utils` line is: the span of `key = "value"`, and the value.
fn pin_span(manifest: &str) -> Result<(usize, usize, Pin), String> {
    let mut offset = 0;
    for line in manifest.split_inclusive('\n') {
        if line.trim_start().starts_with("srm-utils =") {
            for key in ["tag", "rev"] {
                let open = format!("{key} = \"");
                if let Some(start) = line.find(&open) {
                    let value_start = start + open.len();
                    let len = line[value_start..]
                        .find('"')
                        .ok_or("the srm-utils pin in Cargo.toml has no closing quote")?;
                    let value = line[value_start..value_start + len].to_string();
                    let pin = if key == "tag" {
                        Pin::Tag(value)
                    } else {
                        Pin::Rev(value)
                    };
                    return Ok((offset + start, offset + value_start + len + 1, pin));
                }
            }
        }
        offset += line.len();
    }
    Err("no `srm-utils = { ..., tag = \"...\" }` line in the root Cargo.toml".into())
}

fn read_pin(manifest: &str) -> Result<Pin, String> {
    Ok(pin_span(manifest)?.2)
}

fn set_pin(manifest: &str, tag: &str) -> Result<String, String> {
    let (start, end, _) = pin_span(manifest)?;
    Ok(format!(
        "{}tag = \"{tag}\"{}",
        &manifest[..start],
        &manifest[end..]
    ))
}

/// The `version` in a crate's `[package]` table.
fn package_version(manifest: &str) -> Result<Version, String> {
    let mut in_package = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package
            && let Some(value) = line.strip_prefix("version")
            && let Some(value) = value.trim_start().strip_prefix('=')
        {
            let value = value.trim().trim_matches('"');
            return Version::parse(value)
                .ok_or(format!("utils/Cargo.toml has version {value}, not X.Y.Z"));
        }
    }
    Err("utils/Cargo.toml has no [package] version".into())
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

/// The `vX.Y.Z` tags on utils/'s commit, lowest first.
fn head_tags(root: &Path) -> Result<Vec<Version>, String> {
    let mut tags: Vec<Version> = git(root, &["tag", "--points-at", "HEAD"])?
        .lines()
        .filter_map(Version::from_tag)
        .collect();
    tags.sort();
    Ok(tags)
}

/// The commit `tag` is on at utils/'s remote, if it is there. Asks the remote.
fn remote_tag(root: &Path, tag: &str) -> Result<Option<String>, Failure> {
    // Reaching the remote can fail for now; a later try may work.
    let listed = git(
        root,
        &[
            "ls-remote",
            "--tags",
            "origin",
            &format!("refs/tags/{tag}*"),
        ],
    )
    .map_err(Failure::Transient)?;
    // An annotated tag is listed twice; its `^{}` line is the commit.
    let commit = |suffix: &str| {
        listed.lines().find_map(|line| {
            let (sha, name) = line.split_once('\t')?;
            (name == format!("refs/tags/{tag}{suffix}")).then(|| sha.to_string())
        })
    };
    Ok(commit("^{}").or_else(|| commit("")))
}

/// Whether utils/ has the commit `name` names.
fn known(root: &Path, name: &str) -> bool {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{name}^{{commit}}"),
        ],
    )
    .is_ok()
}

/// Whether utils/'s commit includes the pinned one. A pin utils/ has never
/// fetched cannot be shown to be included, so it counts as not.
fn descends(root: &Path, pinned: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(root.join("utils"))
        .args(["merge-base", "--is-ancestor", pinned, "HEAD"])
        .output()
        .is_ok_and(|out| out.status.success())
}

/// The commit the repository's index records for utils/, if any.
fn recorded(root: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", ":utils"])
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

    fn root_manifest(pin: &str) -> String {
        format!(
            "[workspace.dependencies]\n# srm-utils = comment, rev = \"nope\"\nsrm-utils = {{ git = \"https://github.com/SteveStyle/utils\", {pin} }}\n"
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
        assert_eq!(uses(&DAY.replace(PINNED, "")), Uses::None);
        assert_eq!(uses(&format!("{DAY}# srm-utils notes\n")), Uses::Pin);
    }

    #[test]
    fn the_pin_is_read_as_a_tag_or_a_rev_and_set_as_a_tag() {
        let by_rev = root_manifest("rev = \"aaaa111\"");
        assert_eq!(read_pin(&by_rev).unwrap(), Pin::Rev("aaaa111".into()));
        let by_tag = set_pin(&by_rev, "v0.2.4").unwrap();
        assert_eq!(by_tag, root_manifest("tag = \"v0.2.4\""));
        assert_eq!(read_pin(&by_tag).unwrap(), Pin::Tag("v0.2.4".into()));
        let again = set_pin(&by_tag, "v0.3.0").unwrap();
        assert_eq!(again, root_manifest("tag = \"v0.3.0\""));
        assert!(read_pin("[workspace]\nsrm-utils = { path = \"x\" }\n").is_err());
    }

    #[test]
    fn versions_parse_and_order_by_number() {
        assert_eq!(Version::from_tag("v0.10.2"), Some(Version(0, 10, 2)));
        assert!(Version(0, 10, 0) > Version(0, 9, 9));
        for bad in [
            "0.2.4", "v0.2", "v0.2.4.1", "v0.2.x", "release", "v01.2.3", "v+1.2.3",
        ] {
            assert_eq!(Version::from_tag(bad), None, "{bad}");
        }
        let manifest = "[package]\nname = \"srm-utils\"\nversion = \"0.2.4\"\n\n[dependencies]\nversion = \"9.9.9\"\n";
        assert_eq!(package_version(manifest).unwrap(), Version(0, 2, 4));
        assert!(package_version("[package]\nname = \"x\"\n").is_err());
    }

    /// A workspace in a temporary folder: day01 and day02 on the pin, and
    /// utils/ as a git repository with a bare "remote", whose first commit is
    /// version 0.1.0, tagged v0.1.0, pushed and pinned.
    struct Scratch {
        root: PathBuf,
    }

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("aoc-utils-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let remote = root.join("remote.git");
            fs::create_dir_all(root.join("utils")).unwrap();
            git_in(&root, &["init", "-q", "--bare", remote.to_str().unwrap()]);
            let s = Scratch { root };
            git_in(&s.utils(), &["init", "-q"]);
            git_in(
                &s.utils(),
                &["remote", "add", "origin", remote.to_str().unwrap()],
            );
            s.release("0.1.0");
            fs::write(s.root.join("Cargo.toml"), root_manifest("tag = \"v0.1.0\"")).unwrap();
            for day in ["2026/day01", "2026/day02"] {
                fs::create_dir_all(s.root.join(day)).unwrap();
                fs::write(s.root.join(day).join("Cargo.toml"), DAY).unwrap();
            }
            s
        }

        /// Commits utils at `version`, with no tag.
        fn commit(&self, version: &str) {
            fs::write(
                self.utils().join("Cargo.toml"),
                format!("[package]\nname = \"srm-utils\"\nversion = \"{version}\"\n"),
            )
            .unwrap();
            fs::write(self.utils().join("change.txt"), version).unwrap();
            git_in(&self.utils(), &["add", "-A"]);
            git_in(
                &self.utils(),
                &["commit", "-q", "--allow-empty", "-m", version],
            );
        }

        /// Commits utils at `version`, tags it and pushes the tag.
        fn release(&self, version: &str) {
            self.commit(version);
            let tag = format!("v{version}");
            git_in(&self.utils(), &["tag", "-a", "-m", &tag, &tag]);
            git_in(&self.utils(), &["push", "-q", "origin", &tag]);
        }

        fn day(&self, n: u32) -> PathBuf {
            self.root.join(format!("2026/day{n:02}"))
        }

        fn uses(&self, n: u32) -> Uses {
            uses(&read(&self.day(n).join("Cargo.toml")).unwrap())
        }

        fn pin(&self) -> Pin {
            read_pin(&read(&self.root.join("Cargo.toml")).unwrap()).unwrap()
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
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn tag(name: &str) -> Pin {
        Pin::Tag(name.into())
    }

    /// Makes the scratch root a repository recording utils/ at its HEAD.
    fn record_utils(s: &Scratch) {
        let _ = git_in(&s.root, &["init", "-q"]);
        let head = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        git_in(
            &s.root,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{head},utils"),
            ],
        );
    }

    #[test]
    fn in_step_compares_the_recorded_commit_with_the_pin_unless_a_day_is_local() {
        let s = Scratch::new("step");
        record_utils(&s);
        assert_eq!(in_step(&s.root).unwrap(), Step::Same);
        s.release("0.2.0");
        record_utils(&s);
        let Step::Apart(problem) = in_step(&s.root).unwrap() else {
            panic!("expected out of step");
        };
        assert!(problem.contains("the pin v0.1.0 is commit"), "{problem}");
        assert!(problem.contains("./aoc utils pin"), "{problem}");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        assert_eq!(in_step(&s.root).unwrap(), Step::Local);
        pin_at(&s.root, false).unwrap();
        assert_eq!(in_step(&s.root).unwrap(), Step::Same);
    }

    #[test]
    fn in_step_finds_a_pin_tag_only_on_the_remote() {
        let s = Scratch::new("step-remote");
        record_utils(&s);
        git_in(&s.utils(), &["tag", "-d", "v0.1.0"]);
        assert_eq!(in_step(&s.root).unwrap(), Step::Same);
        fs::write(s.root.join("Cargo.toml"), root_manifest("tag = \"v9.9.9\"")).unwrap();
        assert!(
            in_step(&s.root)
                .unwrap_err()
                .to_string()
                .contains("neither in utils/")
        );
    }

    #[test]
    fn in_step_says_how_to_follow_a_pin_ahead_of_the_recorded_commit() {
        let s = Scratch::new("step-ahead");
        record_utils(&s);
        s.release("0.2.0");
        fs::write(s.root.join("Cargo.toml"), root_manifest("tag = \"v0.2.0\"")).unwrap();
        git_in(&s.utils(), &["checkout", "-q", "v0.1.0"]);
        let Step::Apart(problem) = in_step(&s.root).unwrap() else {
            panic!("expected out of step");
        };
        assert!(
            problem.contains("git -C utils checkout v0.2.0"),
            "{problem}"
        );
        assert!(!problem.contains("./aoc utils pin"), "{problem}");
        // Following the remedy brings them into step.
        git_in(&s.utils(), &["checkout", "-q", "v0.2.0"]);
        record_utils(&s);
        assert_eq!(in_step(&s.root).unwrap(), Step::Same);
    }

    #[test]
    fn in_step_reads_the_recorded_commit_not_the_utils_checkout() {
        let s = Scratch::new("step-index");
        record_utils(&s);
        s.commit("0.1.1");
        assert_eq!(in_step(&s.root).unwrap(), Step::Same);
    }

    #[test]
    fn in_step_compares_a_rev_pin() {
        let s = Scratch::new("step-rev");
        record_utils(&s);
        let head = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        for rev in [head.clone(), head[..7].to_string()] {
            fs::write(
                s.root.join("Cargo.toml"),
                root_manifest(&format!("rev = \"{rev}\"")),
            )
            .unwrap();
            assert_eq!(in_step(&s.root).unwrap(), Step::Same, "{rev}");
        }
        s.commit("0.1.1");
        record_utils(&s);
        let Step::Apart(problem) = in_step(&s.root).unwrap() else {
            panic!("expected out of step");
        };
        assert!(
            problem.contains(&format!("the pin is commit {}:", &head[..7])),
            "{problem}"
        );
        assert!(problem.contains("./aoc utils pin"), "{problem}");
        fs::write(
            s.root.join("Cargo.toml"),
            root_manifest("rev = \"0123456789abcdef\""),
        )
        .unwrap();
        assert!(matches!(in_step(&s.root).unwrap(), Step::Apart(_)));
    }

    #[test]
    fn check_answers_no_as_a_business_failure() {
        assert!(answer(Step::Same).is_ok());
        assert!(answer(Step::Local).is_ok());
        assert_eq!(
            answer(Step::Apart("apart".into())),
            Err(Failure::Business("apart".into()))
        );
    }

    #[test]
    fn an_unreachable_remote_is_a_transient_failure() {
        let s = Scratch::new("step-offline");
        record_utils(&s);
        git_in(&s.utils(), &["tag", "-d", "v0.1.0"]);
        let gone = s.root.join("gone.git");
        git_in(
            &s.utils(),
            &["remote", "set-url", "origin", gone.to_str().unwrap()],
        );
        assert!(matches!(in_step(&s.root), Err(Failure::Transient(_))));
    }

    #[test]
    fn in_step_says_when_utils_is_empty() {
        let s = Scratch::new("step-empty");
        record_utils(&s);
        fs::remove_file(s.utils().join("Cargo.toml")).unwrap();
        assert!(
            in_step(&s.root)
                .unwrap_err()
                .to_string()
                .contains("git submodule update --init")
        );
    }

    #[test]
    fn local_then_pin_moves_the_pin_and_puts_every_local_day_back() {
        let s = Scratch::new("pin");
        fs::create_dir_all(s.root.join("2026/day03")).unwrap();
        fs::write(s.root.join("2026/day03/Cargo.toml"), "[package]\n").unwrap();
        switch_local(&s.root, &s.day(1), 1).unwrap();
        switch_local(&s.root, &s.day(1), 1).unwrap();
        assert_eq!((s.uses(1), s.uses(2)), (Uses::Local, Uses::Pin));
        s.release("0.2.0");
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), tag("v0.2.0"));
        assert_eq!(
            (s.uses(1), s.uses(2), s.uses(3)),
            (Uses::Pin, Uses::Pin, Uses::None)
        );
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), tag("v0.2.0"));
    }

    #[test]
    fn pin_moves_a_rev_pin_to_a_later_tag() {
        let s = Scratch::new("rev");
        let first = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        let manifest = root_manifest(&format!("rev = \"{first}\""));
        fs::write(s.root.join("Cargo.toml"), manifest).unwrap();
        s.release("0.2.0");
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), tag("v0.2.0"));
    }

    #[test]
    fn pin_refuses_uncommitted_untagged_mismatched_and_unpushed_work() {
        let s = Scratch::new("refuse");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        fs::write(s.utils().join("notes.txt"), "x").unwrap();
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
                .contains("untracked")
        );
        fs::remove_file(s.utils().join("notes.txt")).unwrap();
        s.commit("0.2.0");
        let error = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(
            error.contains("no vX.Y.Z tag") && error.contains("tag -a v0.2.0"),
            "{error}"
        );
        git_in(&s.utils(), &["tag", "v0.3.0"]);
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
                .contains("says version 0.2.0")
        );
        git_in(&s.utils(), &["tag", "-d", "v0.3.0"]);
        git_in(&s.utils(), &["tag", "v0.2.0"]);
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
                .contains("push origin v0.2.0")
        );
        assert_eq!(s.pin(), tag("v0.1.0"));
        assert_eq!(s.uses(1), Uses::Local);
    }

    #[test]
    fn pin_refusal_tells_a_pull_from_a_pin_ahead_of_the_recorded_commit() {
        let s = Scratch::new("pull");
        let first = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        s.release("0.2.0");
        pin_at(&s.root, false).unwrap();
        record_utils(&s);
        // As after a pull: the pin and the recorded commit moved, utils/ did not.
        git_in(&s.utils(), &["checkout", "-q", &first]);
        let refusal = pin_at(&s.root, false).unwrap_err();
        assert_eq!(refusal.code(), 1);
        let refusal = refusal.to_string();
        assert!(refusal.contains("run `git submodule update`"), "{refusal}");
        // Only the pin moved: the recorded commit is behind it too.
        record_utils(&s);
        let refusal = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(
            refusal.contains("git -C utils checkout v0.2.0"),
            "{refusal}"
        );
        assert!(!refusal.contains("git submodule update"), "{refusal}");
        // A pull recorded a commit utils/ has not fetched.
        record_unknown(&s);
        let refusal = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(refusal.contains("run `git submodule update`"), "{refusal}");
    }

    /// Records for utils/ a commit utils/ does not have, as a pull can.
    fn record_unknown(s: &Scratch) {
        let _ = git_in(&s.root, &["init", "-q"]);
        git_in(
            &s.root,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                "160000,0123456789abcdef0123456789abcdef01234567,utils",
            ],
        );
    }

    #[test]
    fn recorded_note_says_what_to_do_for_each_way_utils_differs() {
        let s = Scratch::new("note");
        let first = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        record_utils(&s);
        assert_eq!(recorded_note(&s.root, &first).unwrap(), None);
        s.commit("0.1.1");
        let head = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        let note = recorded_note(&s.root, &head).unwrap().unwrap();
        assert!(note.contains("./aoc utils local DAY"), "{note}");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        let note = recorded_note(&s.root, &head).unwrap().unwrap();
        assert!(note.contains("commit `utils` with the local day"), "{note}");
        record_utils(&s);
        let note = recorded_note(&s.root, &first).unwrap().unwrap();
        assert!(note.contains("run `git submodule update`"), "{note}");
        record_unknown(&s);
        let note = recorded_note(&s.root, &head).unwrap().unwrap();
        assert!(note.contains("run `git submodule update`"), "{note}");
    }

    #[test]
    fn pin_refuses_to_go_backwards_unless_forced() {
        let s = Scratch::new("back");
        let first = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        s.release("0.2.0");
        pin_at(&s.root, false).unwrap();
        git_in(&s.utils(), &["checkout", "-q", &first]);
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
                .contains("does not follow")
        );
        assert_eq!(s.pin(), tag("v0.2.0"));
        pin_at(&s.root, true).unwrap();
        assert_eq!(s.pin(), tag("v0.1.0"));
    }

    #[test]
    fn pin_refuses_a_later_tag_off_the_pins_line_unless_forced() {
        let s = Scratch::new("branch");
        let first = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        s.release("0.2.0");
        pin_at(&s.root, false).unwrap();
        git_in(&s.utils(), &["checkout", "-q", "-b", "side", &first]);
        s.release("0.3.0");
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
                .contains("does not include")
        );
        pin_at(&s.root, true).unwrap();
        assert_eq!(s.pin(), tag("v0.3.0"));
    }

    #[test]
    fn pin_takes_a_pushed_lightweight_tag_matching_the_version_among_several() {
        let s = Scratch::new("light");
        s.commit("0.2.0");
        git_in(&s.utils(), &["tag", "v0.2.0"]);
        git_in(&s.utils(), &["tag", "v0.9.0"]);
        git_in(&s.utils(), &["push", "-q", "origin", "v0.2.0"]);
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), tag("v0.2.0"));
    }

    #[test]
    fn pin_says_to_move_a_version_tag_still_being_placed_but_never_the_pin() {
        let s = Scratch::new("taken");
        s.release("0.2.0");
        s.commit("0.2.0");
        let error = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(error.contains("is the tag of commit"), "{error}");
        assert!(error.contains("tag -f -a v0.2.0"), "{error}");
        git_in(&s.utils(), &["tag", "-f", "-a", "v0.2.0", "-m", "v0.2.0"]);
        git_in(&s.utils(), &["push", "-q", "--force", "origin", "v0.2.0"]);
        pin_at(&s.root, false).unwrap();
        assert_eq!(s.pin(), tag("v0.2.0"));
        s.commit("0.2.0");
        let error = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(error.contains("v0.2.0 is the pin, so it stays"), "{error}");
        assert!(!error.contains("tag -f"), "{error}");
    }

    #[test]
    fn pin_finds_a_version_tag_that_is_only_on_the_remote() {
        let s = Scratch::new("remote-only");
        s.release("0.2.0");
        let at = git_in(&s.utils(), &["rev-parse", "HEAD"]);
        git_in(&s.utils(), &["tag", "-d", "v0.2.0"]);
        s.commit("0.2.0");
        let error = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(
            error.contains(&format!("is the tag of commit {}", short(&at))),
            "{error}"
        );
        assert!(error.contains("tag -f -a v0.2.0"), "{error}");
    }

    #[test]
    fn pin_refuses_a_tag_the_remote_has_on_another_commit() {
        let s = Scratch::new("moved");
        s.release("0.2.0");
        git_in(&s.utils(), &["tag", "-d", "v0.2.0"]);
        s.commit("0.2.0");
        git_in(&s.utils(), &["tag", "v0.2.0"]);
        let error = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(
            error.contains("the remote's v0.2.0 is on commit"),
            "{error}"
        );
        assert_eq!(s.pin(), tag("v0.1.0"));
    }

    #[test]
    fn pin_refuses_to_move_from_a_tag_pin_that_is_not_a_version_unless_forced() {
        let s = Scratch::new("odd");
        fs::write(s.root.join("Cargo.toml"), root_manifest("tag = \"latest\"")).unwrap();
        s.release("0.2.0");
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
                .contains("does not follow")
        );
        pin_at(&s.root, true).unwrap();
        assert_eq!(s.pin(), tag("v0.2.0"));
    }

    #[test]
    fn pin_changes_nothing_while_a_day_is_edited_by_hand() {
        let s = Scratch::new("hand");
        switch_local(&s.root, &s.day(1), 1).unwrap();
        let hand = DAY.replace(PINNED, r#"srm-utils = { path = "../../utils/" }"#);
        fs::write(s.day(2).join("Cargo.toml"), &hand).unwrap();
        s.release("0.2.0");
        let error = pin_at(&s.root, false).unwrap_err().to_string();
        assert!(error.contains("2026/day02"), "{error}");
        assert_eq!(s.pin(), tag("v0.1.0"));
        assert_eq!(s.uses(1), Uses::Local);
        assert!(matches!(
            switch_local(&s.root, &s.day(2), 2),
            Err(Failure::Business(_))
        ));
    }

    #[test]
    fn local_refuses_an_empty_utils_and_a_missing_day() {
        let s = Scratch::new("empty");
        assert!(
            switch_local(&s.root, &s.day(3), 3)
                .unwrap_err()
                .to_string()
                .contains("start 3")
        );
        fs::remove_file(s.utils().join("Cargo.toml")).unwrap();
        assert!(
            switch_local(&s.root, &s.day(1), 1)
                .unwrap_err()
                .to_string()
                .contains("--init")
        );
        assert!(
            pin_at(&s.root, false)
                .unwrap_err()
                .to_string()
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
