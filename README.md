# Advent of Code

Stephen's Advent of Code solutions in Rust, one Cargo workspace for every
year from 2026. It is an application of the
[delphside programme](https://github.com/delphside/programme), raised as
delphside/programme#309 *Advent of Code 2026*.

Stephen writes the solutions. The tooling (`crates/`, `./aoc`) fetches
inputs, creates a day's crate, runs it and checks its answers.

## A day, every day

```sh
./aoc start 5          # create 2026/day05, then fetch its input
# paste each example from the puzzle into 2026/day05/data/example-1.txt, -2, ...
# add the example's answer to 2026/day05/data/answers.toml
./aoc run 5            # both parts, on every example and the input
./aoc run 5 --part 2 --example 1 --runs 20
./aoc test 5           # the examples, and the input's accepted answers
```

Commit after each part, or more often, straight to `main`. Submit answers on
the site by hand: nothing here submits.

`./aoc help` lists the commands. `--year YEAR`, or `AOC_YEAR`, picks another
year; the default is this year.

## The layout

```text
Cargo.toml                    the workspace: crates/* and 20*/day*
aoc                           runs the tooling at the version checked out
crates/aoc/                   the runner each day calls: files, timing, answers
crates/tools/                 the ./aoc command
inputs/2026/day05.txt         the input: git-ignored, never committed
2026/day05/
  src/main.rs                 aoc::main!(aoc2026_day05::part1, aoc2026_day05::part2);
  src/lib.rs                  pub fn part1(input: &str) -> Answer, part2, aoc::tests!
  data/example-N.txt          the puzzle's examples: committed
  data/answers.toml           expected answers: committed
```

`answers.toml` has a section per source and a key per part, each a string or
a whole number:

```toml
[example-1]
part1 = 143

[example-2]
part2 = 48

[input]
part1 = 5208     # once accepted: the regression check
```

**A part not yet written returns `Answer::unsolved()`**, which the new crate
starts with, and the run prints `(not yet)` for it: nothing is commented out.
A part returns an answer with `Answer::from(x)` or `x.into()`, for any `x`
that is `Display`.

**Files are found from the day crate's `CARGO_MANIFEST_DIR`**, compiled in,
so a day runs from any directory. `AOC_ROOT` moves the `inputs/` folder to
another root, and `--input PATH` points at another input file.

**Tests come from `answers.toml`.** `aoc::tests!` writes two: `examples`,
which checks every example answer, and `input`, which checks the input's
answers. `input` is ignored by a plain `cargo test`, because a clean clone
has no input; `./aoc test` includes it. With no input it passes only if
`answers.toml` has no `[input]` answers yet; otherwise it fails, so a pass
always means the regression ran.

## Timing

Each run times each part with the utils crate's `timer::time` and prints the
median over `--runs N` runs (default 1). Reading the file is outside the
timer. For finer detail, put the utils `time!` macro round any step inside a
part, as before, and print what it returns (`.print_duration()`). A print
inside a part happens on every run, so keep `--runs` low while those are in.

## The utils crate

Solutions and the runner use Stephen's utils crate, package `srm-utils`
(library `srm_utils`), from <https://github.com/SteveStyle/utils>.

**Where it is used**

| Where | What | Why |
| --- | --- | --- |
| `crates/aoc/src/runner.rs` | `srm_utils::timer::time` | times each part over `--runs` runs and reports the median |
| each day's `Cargo.toml` | `srm-utils.workspace = true` | so a solution can use anything in it, such as `time!`, `grid` or `pos` |

**The pin.** The root `Cargo.toml` names one commit of utils:

```toml
[workspace.dependencies]
srm-utils = { git = "https://github.com/SteveStyle/utils", rev = "eca20bc..." }
```

Every build from a clean clone uses that commit. To move to a newer utils,
push it to GitHub, change `rev` to its commit and commit that one line.

**Developing utils alongside.** To build against your local working copy
instead, without touching `Cargo.toml`, create `.cargo/config.toml` at the
root (git ignores it):

```toml
[patch."https://github.com/SteveStyle/utils"]
srm-utils = { path = "/home/steve/utils" }
```

Point `path` at your utils worktree. While the file is there, every build uses
your working copy, edits included; delete or rename it to go back to the pin.
`cargo tree -i srm-utils` shows which one is in use. `Cargo.lock` is
git-ignored because it differs while the patch is on.

## Fetching inputs

`./aoc fetch 5` and `./aoc start 5` download the input with your session
cookie for the site, kept in `~/.config/aoc/session` (or the file
`AOC_SESSION_FILE` names), never in the repository. It refuses before the
puzzle opens (05:00 UTC) and does nothing once the input is there.

To save the cookie, once a season or when the site refuses it:

1. In the browser, signed in at <https://adventofcode.com>, open the developer
   tools (F12), then *Application* (Chrome, Edge) or *Storage* (Firefox),
   then *Cookies*, and copy the value of `session`.
2. In WSL:

   ```sh
   read -s AOC_SESSION && mkdir -p ~/.config/aoc \
     && printf %s "$AOC_SESSION" > ~/.config/aoc/session \
     && chmod 600 ~/.config/aoc/session && unset AOC_SESSION
   ```

   and paste at the hidden prompt.

Without a cookie, copy the input on the site and run `./aoc fetch 5 --paste`:
in WSL it reads the Windows clipboard through `powershell.exe`, or reads
standard input when something is piped in.

## Profiling

Not set up yet. When wanted, the options (such as `cargo flamegraph` with
`perf` in WSL, or `samply`) go to Stephen first.
