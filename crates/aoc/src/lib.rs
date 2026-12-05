//! Runs one day's parts against its examples and its input, times each part
//! with the owner's `srm_utils::timer`, and checks answers against the day's
//! `data/answers.toml`.
//!
//! A day uses it in two lines:
//!
//! ```ignore
//! // src/main.rs
//! aoc::main!(aoc2026_day05::part1, aoc2026_day05::part2);
//! // src/lib.rs, after part1 and part2
//! aoc::tests!(part1, part2);
//! ```

mod answer;
mod files;
mod options;
mod runner;

pub use answer::Answer;
pub use files::{DayFiles, Source};
pub use options::Options;
pub use runner::{check_examples, check_input, run};

/// A part: takes the puzzle input, returns its answer.
pub type Part = fn(&str) -> Answer;

/// Writes the day's `main`, which runs both parts on every source.
///
/// `env!("CARGO_MANIFEST_DIR")` is expanded in the day's crate, so the binary
/// knows where its files are wherever it is run from.
#[macro_export]
macro_rules! main {
    ($part1:path, $part2:path $(,)?) => {
        fn main() {
            ::std::process::exit($crate::run(env!("CARGO_MANIFEST_DIR"), $part1, $part2));
        }
    };
}

/// Writes the day's tests from `data/answers.toml`: one test for every
/// example answer, and one for the input's answers, ignored unless asked for
/// (`cargo test -- --include-ignored`), as a clean clone has no input.
#[macro_export]
macro_rules! tests {
    ($part1:ident, $part2:ident $(,)?) => {
        #[cfg(test)]
        mod aoc_answers {
            #[test]
            fn examples() {
                $crate::check_examples(env!("CARGO_MANIFEST_DIR"), super::$part1, super::$part2);
            }

            #[test]
            #[ignore = "needs the puzzle input, which is not committed"]
            fn input() {
                $crate::check_input(env!("CARGO_MANIFEST_DIR"), super::$part1, super::$part2);
            }
        }
    };
}
