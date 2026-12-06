//! The `aoc` command, run through `./aoc` at the workspace root.
//!
//! Exit statuses, by the programme's scheme (docs/1.10): 0 done, 1 refused
//! or a *no*, 2 a setting, cookie or file wrong, 64 a bad argument, 70 a
//! build, test, day or site failed unexpectedly, 75 try later, 128+N a
//! signal. USAGE says more.

mod asm;
mod calendar;
mod failure;
mod fetch;
mod scaffold;
mod utils;

use std::path::PathBuf;
use std::process::{Command, ExitCode, ExitStatus};

use failure::Failure;

const USAGE: &str = "\
usage: ./aoc <command> [DAY] [options]

  start DAY [--paste]   create the day's crate if absent, then fetch the input if absent
  fetch DAY [--paste]   fetch the input only; --paste takes it from the clipboard or stdin
  run DAY [OPTIONS]     run the day in release mode; OPTIONS are the day's own:
                        --part N, --example N, --input [PATH], --runs N
  test [DAY]            run the tests, the input regression included
  asm DAY [NAME]        show the day's functions as the release binary runs
                        them, each run of instructions headed by its Rust line;
                        NAME keeps only the functions whose name contains it
  utils status          show the utils pin, utils/'s commit and the local days
  utils check           fail if the commit recorded for utils/ is not the pin
  utils local DAY       build that day alone against the utils/ working copy
  utils pin [--force]   pin the vX.Y.Z tag on utils/'s commit and put every day
                        back on it; --force allows a tag that does not follow the pin
  help                  show this

  --year YEAR goes with any command; the default is AOC_YEAR, or this year.

exit status: 0 done; 1 refused, a wrong answer, or `utils check`'s answer no;
2 a setting, tool or file is missing or wrong; 64 a bad argument; 70 a build
or test failed, a day panicked, or the site answered unexpectedly; 75 the site
or network failed for now, or the day is not open yet; 128+N stopped by
signal N.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(args) {
        Ok(code) => code,
        Err(failure) => {
            eprintln!("aoc: {failure}");
            ExitCode::from(failure.code())
        }
    }
}

/// The puzzle a command is about.
pub struct Day {
    pub year: u32,
    pub day: u32,
}

impl Day {
    pub fn dir_name(&self) -> String {
        format!("day{:02}", self.day)
    }

    pub fn package(&self) -> String {
        format!("aoc{}-day{:02}", self.year, self.day)
    }

    /// The package's name as Rust code and file names spell it.
    pub fn crate_name(&self) -> String {
        self.package().replace('-', "_")
    }

    pub fn crate_dir(&self) -> PathBuf {
        root().join(self.year.to_string()).join(self.dir_name())
    }

    /// Where `crates/aoc` reads the input: `AOC_ROOT` moves it, as there.
    pub fn input_path(&self) -> PathBuf {
        aoc_root()
            .unwrap_or_else(root)
            .join("inputs")
            .join(self.year.to_string())
            .join(format!("{}.txt", self.dir_name()))
    }
}

/// `AOC_ROOT`, made absolute from where the command was typed, so the
/// command and the day binaries it starts agree on it.
pub fn aoc_root() -> Option<PathBuf> {
    std::env::var_os("AOC_ROOT").map(|r| std::path::absolute(&r).unwrap_or(PathBuf::from(r)))
}

/// The workspace root: two folders above this crate.
pub fn root() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

fn dispatch(args: Vec<String>) -> Result<ExitCode, Failure> {
    let (year, mut args) = take_year(args)?;
    if args.is_empty() {
        return Err(Failure::Usage(USAGE.into()));
    }
    let command = args.remove(0);
    match command.as_str() {
        "start" | "fetch" => {
            let paste = take_flag(&mut args, "--paste");
            let day = parse_day(year, args.first())?;
            if args.len() > 1 {
                return Err(unexpected(&args[1]));
            }
            // The crate first, so a day can be started before the input is out.
            if command == "start" {
                scaffold::day(&day)?;
            }
            fetch::input(&day, paste)?;
            Ok(ExitCode::SUCCESS)
        }
        "run" => {
            let day = existing(parse_day(year, args.first())?)?;
            let mut cargo = Command::new("cargo");
            cargo.args([
                "run",
                "--quiet",
                "--release",
                "--package",
                &day.package(),
                "--",
            ]);
            // cargo runs at the root, so a relative --input path is made
            // absolute from where the command was typed.
            let mut day_args = args[1..].to_vec();
            if let Some(i) = day_args.iter().position(|a| a == "--input")
                && let Some(path) = day_args.get_mut(i + 1)
                && !path.starts_with("--")
            {
                *path = std::path::absolute(&*path)
                    .map_err(|e| format!("{path}: {e}"))?
                    .display()
                    .to_string();
            }
            cargo.args(&day_args);
            status(cargo)
        }
        "test" => {
            if args.len() > 1 {
                return Err(unexpected(&args[1]));
            }
            let mut cargo = Command::new("cargo");
            cargo.arg("test");
            if let Some(day) = args.first() {
                let day = existing(parse_day(year, Some(day))?)?;
                cargo.args(["--package", &day.package()]);
            } else {
                cargo.arg("--workspace");
            }
            cargo.args(["--release", "--", "--include-ignored"]);
            status(cargo)
        }
        "asm" => {
            let day = existing(parse_day(year, args.first())?)?;
            if args.len() > 2 {
                return Err(unexpected(&args[2]));
            }
            asm::show(&day, args.get(1).map(String::as_str))?;
            Ok(ExitCode::SUCCESS)
        }
        "utils" => {
            let force = take_flag(&mut args, "--force");
            let usage =
                || format!("utils needs status, check, local DAY or pin [--force]\n{USAGE}");
            let (sub, expected) = match args.first().map(String::as_str) {
                Some("local") => ("local", 2),
                Some(sub @ ("status" | "check" | "pin")) => (sub, 1),
                _ => return Err(Failure::Usage(usage())),
            };
            if args.len() > expected {
                return Err(unexpected(&args[expected]));
            }
            if force && sub != "pin" {
                return Err(Failure::Usage("--force goes only with pin".into()));
            }
            match sub {
                "status" => utils::status()?,
                "check" => utils::check()?,
                "local" => utils::local(&parse_day(year, args.get(1))?)?,
                _ => utils::pin(force)?,
            }
            Ok(ExitCode::SUCCESS)
        }
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        other => Err(Failure::Usage(format!("unknown command {other}\n{USAGE}"))),
    }
}

fn unexpected(arg: &str) -> Failure {
    Failure::Usage(format!("unexpected {arg}"))
}

/// The day, once its crate is there to build.
fn existing(day: Day) -> Result<Day, Failure> {
    let dir = day.crate_dir();
    if !dir.join("Cargo.toml").exists() {
        return Err(Failure::Business(format!(
            "no crate at {}: run ./aoc start {}",
            dir.display(),
            day.day
        )));
    }
    Ok(day)
}

/// Runs cargo and exits as the scheme says: cargo's 101 (a build or a test
/// failed, or the day panicked) is 70, a signal N is 128+N, and the day's
/// own statuses pass through.
fn status(mut command: Command) -> Result<ExitCode, Failure> {
    command.current_dir(root());
    if let Some(aoc_root) = aoc_root() {
        command.env("AOC_ROOT", aoc_root);
    }
    let status = command
        .status()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    Ok(ExitCode::from(exit_code(status.code(), signal(&status))))
}

#[cfg(unix)]
fn signal(status: &ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(status)
}

#[cfg(not(unix))]
fn signal(_: &ExitStatus) -> Option<i32> {
    None
}

fn exit_code(code: Option<i32>, signal: Option<i32>) -> u8 {
    match (code, signal) {
        (Some(101), _) => 70,
        (Some(code), _) => code.clamp(0, 255) as u8,
        (None, Some(n)) => (128 + n).clamp(0, 255) as u8,
        (None, None) => 70,
    }
}

fn take_year(mut args: Vec<String>) -> Result<(u32, Vec<String>), Failure> {
    let mut year = match std::env::var("AOC_YEAR") {
        Ok(y) => y
            .parse()
            .map_err(|_| format!("AOC_YEAR={y} is not a year"))?,
        Err(_) => calendar::now().year,
    };
    if let Some(i) = args.iter().position(|a| a == "--year") {
        let value = args
            .get(i + 1)
            .ok_or(Failure::Usage("--year needs a year".into()))?;
        year = value
            .parse()
            .map_err(|_| Failure::Usage(format!("{value} is not a year")))?;
        args.drain(i..=i + 1);
    }
    Ok((year, args))
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != flag);
    args.len() != before
}

fn parse_day(year: u32, arg: Option<&String>) -> Result<Day, Failure> {
    let arg = arg.ok_or(Failure::Usage("which day?".into()))?;
    let day: u32 = arg
        .parse()
        .map_err(|_| Failure::Usage(format!("{arg} is not a day")))?;
    let last = calendar::last_day(year);
    if !(1..=last).contains(&day) {
        return Err(Failure::Business(format!("{year} has days 1 to {last}")));
    }
    Ok(Day { year, day })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    fn kind(result: Result<ExitCode, Failure>) -> u8 {
        result.err().map(|f| f.code()).unwrap_or(0)
    }

    #[test]
    fn bad_arguments_are_usage_failures() {
        for line in [
            "",
            "foo",
            "--year",
            "--year 20x6 run 1",
            "run",
            "run x",
            "fetch 1 2",
            "asm 1 a b",
            "utils",
            "utils local",
            "utils check extra",
            "utils check --force",
            "test 1 extra",
        ] {
            assert_eq!(kind(dispatch(args(line))), 64, "{line:?}");
        }
    }

    #[test]
    fn a_day_outside_the_year_is_refused() {
        assert_eq!(kind(dispatch(args("run 13 --year 2026"))), 1);
        assert_eq!(kind(dispatch(args("run 0 --year 2026"))), 1);
    }

    #[test]
    fn a_day_with_no_crate_is_refused_before_cargo_runs() {
        let failure = dispatch(args("run 1 --year 1999")).unwrap_err();
        assert_eq!(failure.code(), 1);
        assert!(failure.to_string().contains("./aoc start 1"), "{failure}");
    }

    #[test]
    fn child_statuses_map_to_the_scheme() {
        assert_eq!(exit_code(Some(0), None), 0);
        assert_eq!(exit_code(Some(1), None), 1);
        assert_eq!(exit_code(Some(64), None), 64);
        assert_eq!(exit_code(Some(101), None), 70);
        assert_eq!(exit_code(None, Some(2)), 130);
        assert_eq!(exit_code(None, None), 70);
    }
}
