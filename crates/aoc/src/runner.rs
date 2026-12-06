use std::collections::BTreeMap;
use std::fs;
use std::time::Duration;

use srm_utils::timer;

use crate::files::{self, DayFiles, Source};
use crate::{Answer, Options, Part};

/// Expected answers by source name (`example-1`, `input`) and part (1, 2).
type Expected = BTreeMap<String, BTreeMap<u8, String>>;

/// How one part's answer compares with the expected one.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Right,
    Wrong(String),
    NoneExpected,
    NotYet,
}

/// Runs the day from its command line and prints one line per source and
/// part. Returns the process exit code, by the programme's scheme: 64 for
/// a bad option, 2 for a file named but not readable or a bad answers.toml,
/// otherwise 1 if any answer is wrong.
pub fn run(manifest_dir: &str, part1: Part, part2: Part) -> i32 {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return 64;
        }
    };
    let files = DayFiles::from_manifest_dir(manifest_dir);
    let expected = match load_expected(&files) {
        Ok(expected) => expected,
        Err(message) => {
            eprintln!("{message}");
            return 2;
        }
    };
    println!("{} {}", files.year, files.day);
    let mut wrong = false;
    let sources = sources(&files, &options);
    // A named example that is not there is a missing file, as for --input.
    let mut unreadable = options.example.is_some() && sources.is_empty();
    for source in sources {
        let text = match files::read(&source.path) {
            Ok(text) => text,
            Err(message) => {
                if source.name == "input" && options.input_path.is_none() {
                    println!(
                        "  input: none yet; fetch it with ./aoc fetch {}",
                        day_number(&files)
                    );
                } else {
                    println!("  {}: {message}", source.name);
                    unreadable = true;
                }
                continue;
            }
        };
        for (number, part) in [(1u8, part1), (2u8, part2)] {
            if !options.runs_part(number) {
                continue;
            }
            let tag = format!("{} part {number}", source.name);
            let timed = timer::time(|| part(&text), &tag, options.runs - 1);
            let answer: &Answer = &timed;
            let verdict = verdict(answer, expected_for(&expected, &source.name, number));
            wrong |= matches!(verdict, Verdict::Wrong(_));
            println!(
                "{}",
                line(&source.name, number, answer, &verdict, timed.duration())
            );
        }
    }
    if unreadable { 2 } else { i32::from(wrong) }
}

/// The test the `tests!` macro writes for the examples: every example
/// answer in answers.toml must come out right.
pub fn check_examples(manifest_dir: &str, part1: Part, part2: Part) {
    let files = DayFiles::from_manifest_dir(manifest_dir);
    let sources = files.examples();
    check(&files, &sources, part1, part2);
}

/// The test the `tests!` macro writes for the input: the regression check
/// of the accepted answers. Skips, saying so, when the input is absent.
pub fn check_input(manifest_dir: &str, part1: Part, part2: Part) {
    let files = DayFiles::from_manifest_dir(manifest_dir);
    let input = files.input();
    if !input.exists() {
        let expected = load_expected(&files).unwrap_or_else(|m| panic!("{m}"));
        // A pass must mean the regression ran: with input answers recorded
        // and no input, fail rather than pass silently.
        assert!(
            !expected.contains_key("input"),
            "no input at {}, but answers.toml has [input] answers to check",
            input.display()
        );
        return;
    }
    let source = Source {
        name: "input".into(),
        path: input,
    };
    check(&files, &[source], part1, part2);
}

fn check(files: &DayFiles, sources: &[Source], part1: Part, part2: Part) {
    let expected = load_expected(files).unwrap_or_else(|m| panic!("{m}"));
    let mut failures = Vec::new();
    for source in sources {
        let text = files::read(&source.path).unwrap_or_else(|m| panic!("{m}"));
        for (number, part) in [(1u8, part1), (2u8, part2)] {
            let Some(want) = expected_for(&expected, &source.name, number) else {
                continue;
            };
            let got = part(&text);
            if got.text() != Some(want) {
                failures.push(format!(
                    "{} part {number}: expected {want}, got {}",
                    source.name,
                    got.shown()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn sources(files: &DayFiles, options: &Options) -> Vec<Source> {
    let mut sources = Vec::new();
    if !options.input_only {
        sources.extend(files.examples().into_iter().filter(|s| {
            options
                .example
                .is_none_or(|n| s.name == format!("example-{n}"))
        }));
    }
    if let Some(n) = options.example
        && sources.is_empty()
    {
        println!("  example-{n}: no data/example-{n}.txt");
    }
    if options.example.is_none() {
        let path = options.input_path.clone().unwrap_or_else(|| files.input());
        sources.push(Source {
            name: "input".into(),
            path,
        });
    }
    sources
}

fn load_expected(files: &DayFiles) -> Result<Expected, String> {
    let path = files.answers();
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(Expected::new());
    };
    parse_expected(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads answers.toml: a section per source, `part1` and `part2` keys, each
/// a string or a whole number.
fn parse_expected(text: &str) -> Result<Expected, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut expected = Expected::new();
    for (source, parts) in table {
        let parts = parts
            .as_table()
            .ok_or(format!("[{source}] should be a section"))?;
        for (key, value) in parts {
            let number = match key.as_str() {
                "part1" => 1,
                "part2" => 2,
                other => return Err(format!("[{source}] {other}: keys are part1 and part2")),
            };
            let answer = match value {
                toml::Value::String(s) => s.clone(),
                toml::Value::Integer(i) => i.to_string(),
                other => return Err(format!("[{source}] {key}: {other} is not text or a number")),
            };
            expected
                .entry(source.clone())
                .or_default()
                .insert(number, answer);
        }
    }
    Ok(expected)
}

fn expected_for<'a>(expected: &'a Expected, source: &str, part: u8) -> Option<&'a str> {
    expected.get(source)?.get(&part).map(String::as_str)
}

fn verdict(answer: &Answer, want: Option<&str>) -> Verdict {
    match (answer.text(), want) {
        (None, _) => Verdict::NotYet,
        (Some(_), None) => Verdict::NoneExpected,
        (Some(got), Some(want)) if got == want => Verdict::Right,
        (Some(_), Some(want)) => Verdict::Wrong(want.to_string()),
    }
}

fn line(source: &str, part: u8, answer: &Answer, verdict: &Verdict, took: Duration) -> String {
    let start = format!("  {source:<10} part {part}  {:<20}", answer.shown());
    match verdict {
        Verdict::NotYet => start.trim_end().to_string(),
        Verdict::Right => format!("{start} ok       {took:?}"),
        Verdict::NoneExpected => format!("{start}          {took:?}"),
        Verdict::Wrong(want) => format!("{start} WRONG    {took:?}  (expected {want})"),
    }
}

fn day_number(files: &DayFiles) -> String {
    files
        .day
        .trim_start_matches("day")
        .trim_start_matches('0')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_take_text_or_numbers() {
        let e = parse_expected("[example-1]\npart1 = 143\npart2 = \"abc\"\n[input]\npart1 = 7\n")
            .unwrap();
        assert_eq!(expected_for(&e, "example-1", 1), Some("143"));
        assert_eq!(expected_for(&e, "example-1", 2), Some("abc"));
        assert_eq!(expected_for(&e, "input", 2), None);
    }

    #[test]
    fn answers_refuse_unknown_keys_and_types() {
        assert!(parse_expected("[input]\npart3 = 1\n").is_err());
        assert!(parse_expected("[input]\npart1 = 1.5\n").is_err());
        assert!(parse_expected("input = 1\n").is_err());
    }

    #[test]
    fn verdicts() {
        assert_eq!(verdict(&Answer::unsolved(), Some("1")), Verdict::NotYet);
        assert_eq!(verdict(&Answer::from(1), None), Verdict::NoneExpected);
        assert_eq!(verdict(&Answer::from(1), Some("1")), Verdict::Right);
        assert_eq!(
            verdict(&Answer::from(2), Some("1")),
            Verdict::Wrong("1".into())
        );
    }
}
