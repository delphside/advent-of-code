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
        return Err(Failure::Transient(format!(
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
        .map_err(classify)?;
    response.body_mut().read_to_string().map_err(classify)
}

/// What a failed request means, by docs/1.10's error types: the site
/// refusing the cookie is permanent until it is renewed; the site busy or
/// unreachable (429, 502 to 504), or the network failing on the way, may
/// pass; any other answer, or a reply that cannot be read, is unexpected;
/// anything else (a bad address, TLS or proxy settings) is wrong until fixed.
fn classify(error: ureq::Error) -> Failure {
    use ureq::Error::*;
    match error {
        StatusCode(400 | 401 | 403) => Failure::Permanent(
            "the site refused the session cookie: it has probably expired. \
             Copy a fresh one (README.md, \"Fetching inputs\"), or use --paste"
                .into(),
        ),
        StatusCode(404) => Failure::Business("the site has no input for that day yet".into()),
        StatusCode(code @ (429 | 502..=504)) => {
            Failure::Transient(format!("the site answered {code}; try again later"))
        }
        StatusCode(code) => Failure::Unexpected(format!("the site answered {code}")),
        e @ (Io(_) | Timeout(_) | HostNotFound | ConnectionFailed | BodyStalled) => {
            Failure::Transient(format!("fetching the input failed: {e}; try again later"))
        }
        e @ (BodyExceedsLimit(_) | Protocol(_) | Decompress(..)) => {
            Failure::Unexpected(format!("the site's reply could not be read: {e}"))
        }
        other => Failure::Permanent(format!("fetching the input failed: {other}")),
    }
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
    use super::{Failure, classify, normalise};

    fn code(error: ureq::Error) -> u8 {
        classify(error).code()
    }

    #[test]
    fn a_failed_request_is_classed_by_what_will_fix_it() {
        use ureq::Error::*;
        assert_eq!(code(StatusCode(400)), 2);
        assert_eq!(code(StatusCode(401)), 2);
        assert_eq!(code(StatusCode(403)), 2);
        assert_eq!(code(StatusCode(404)), 1);
        assert_eq!(code(StatusCode(429)), 75);
        assert_eq!(code(StatusCode(500)), 70);
        assert_eq!(code(StatusCode(502)), 75);
        assert_eq!(code(StatusCode(503)), 75);
        assert_eq!(code(StatusCode(504)), 75);
        assert_eq!(code(StatusCode(418)), 70);
        assert_eq!(code(HostNotFound), 75);
        assert_eq!(code(ConnectionFailed), 75);
        assert_eq!(code(BodyStalled), 75);
        assert_eq!(code(Io(std::io::Error::other("reset"))), 75);
        assert_eq!(code(BodyExceedsLimit(10)), 70);
        assert_eq!(code(BadUri("x".into())), 2);
        assert_eq!(code(RequireHttpsOnly("x".into())), 2);
        assert!(
            matches!(classify(StatusCode(401)), Failure::Permanent(m) if m.contains("--paste"))
        );
    }

    #[test]
    fn line_ends_are_unix_with_one_at_the_end() {
        assert_eq!(normalise("a\r\nb\r\n\r\n"), "a\nb\n");
        assert_eq!(normalise("a\nb"), "a\nb\n");
    }
}
