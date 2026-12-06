//! Gets a day's input into `inputs/<year>/dayNN.txt`, which git ignores.
//!
//! From the site it uses the owner's session cookie, read from
//! `~/.config/aoc/session` (or the file `AOC_SESSION_FILE` names). The
//! cookie is never printed, logged or written anywhere else. With `--paste`
//! it takes the input from the Windows clipboard, when run in WSL with
//! nothing piped in, or else from standard input.

use std::fs;
use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::Command;

use crate::failure::Failure;
use crate::{Day, calendar};

/// Says who is asking, as the site asks of automated tools.
const USER_AGENT: &str = "github.com/delphside/advent-of-code (aoc tool)";

pub fn input(day: &Day, paste: bool) -> Result<(), Failure> {
    let path = day.input_path();
    if path.exists() {
        println!("input: already at {}", shown(&path));
        return Ok(());
    }
    let text = if paste {
        from_paste()?
    } else {
        from_site(day)?
    };
    let text = normalise(&text);
    if text.trim().is_empty() {
        return Err(Failure::Business(
            "the input is empty; nothing written".into(),
        ));
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("input: written to {}", shown(&path));
    Ok(())
}

fn from_site(day: &Day) -> Result<String, Failure> {
    let opens = calendar::opens(day.year, day.day);
    let wait = opens - calendar::now().seconds;
    if wait > 0 {
        return Err(Failure::Business(format!(
            "{} day {} opens in {}h {}m (05:00 UTC)",
            day.year,
            day.day,
            wait / 3600,
            wait % 3600 / 60
        )));
    }
    let cookie = session_cookie()?;
    let url = format!(
        "https://adventofcode.com/{}/day/{}/input",
        day.year, day.day
    );
    let mut response = ureq::get(&url)
        .header("Cookie", &format!("session={cookie}"))
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(400 | 401 | 403) => Failure::Permanent(
                "the site refused the session cookie: it has probably expired. \
                 Copy a fresh one (README.md, \"Fetching inputs\"), or use --paste"
                    .into(),
            ),
            ureq::Error::StatusCode(404) => {
                Failure::Business("the site has no input for that day yet".into())
            }
            ureq::Error::StatusCode(code @ (429 | 500..)) => {
                Failure::Transient(format!("the site answered {code}; try again later"))
            }
            ureq::Error::StatusCode(code) => {
                Failure::Permanent(format!("the site answered {code}"))
            }
            other => Failure::Transient(format!("fetching the input failed: {other}")),
        })?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|e| Failure::Transient(format!("reading the input failed: {e}")))
}

fn session_cookie() -> Result<String, String> {
    let path = std::env::var_os("AOC_SESSION_FILE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/aoc/session")))
        .ok_or("cannot find the home folder for the session cookie")?;
    let cookie = fs::read_to_string(&path).map_err(|_| {
        format!(
            "no session cookie at {}; README.md, \"Fetching inputs\", says how to save it, \
             or use --paste",
            path.display()
        )
    })?;
    let cookie = cookie.trim().trim_start_matches("session=").to_string();
    if cookie.is_empty() {
        return Err(format!("{} is empty", path.display()));
    }
    Ok(cookie)
}

fn from_paste() -> Result<String, String> {
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
            .output()
            .map_err(|_| {
                "cannot reach the Windows clipboard (powershell.exe); pipe the input in instead"
                    .to_string()
            })?;
        if !output.status.success() {
            return Err("powershell.exe could not read the clipboard".into());
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let mut text = String::new();
        stdin
            .read_to_string(&mut text)
            .map_err(|e| format!("reading standard input: {e}"))?;
        Ok(text)
    }
}

/// Unix line ends, and exactly one at the end, as the site serves it.
fn normalise(text: &str) -> String {
    let mut text = text.replace("\r\n", "\n");
    let trimmed = text.trim_end_matches('\n').len();
    text.truncate(trimmed);
    text.push('\n');
    text
}

fn shown(path: &std::path::Path) -> String {
    path.canonicalize()
        .unwrap_or(path.to_path_buf())
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::normalise;

    #[test]
    fn line_ends_are_unix_with_one_at_the_end() {
        assert_eq!(normalise("a\r\nb\r\n\r\n"), "a\nb\n");
        assert_eq!(normalise("a\nb"), "a\nb\n");
    }
}
