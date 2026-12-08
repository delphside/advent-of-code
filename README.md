# Advent of Code

Stephen's Advent of Code solutions in Rust, one Cargo workspace for every
year from 2026. It is an application of the
[delphside programme](https://github.com/delphside/programme).

Stephen writes the solutions. The tooling (`crates/`, `./aoc`) fetches
inputs, creates a day's crate, runs it and checks its answers.

## Solving a day

```sh
./aoc start 5          # create 2026/day05, then fetch its input
# paste each example from the puzzle into 2026/day05/data/example-1.txt, -2, ...
# add the example's answer to 2026/day05/data/answers.toml
./aoc run 5            # both parts, on every example and the input
./aoc run 5 --part 2 --example 1 --runs 20
./aoc test 5           # the examples, and the input's accepted answers
./aoc asm 5 | less     # the optimised assembly, by Rust line
```

Commit after each part, or more often, straight to `main`. Submit answers on
the site by hand. CI runs clippy with warnings denied, so each `unsafe` block
needs a `// SAFETY:` comment saying why it is sound.

`--year YEAR`, or `AOC_YEAR`, picks another year; the default is the current
calendar year (UTC).

`./aoc help` lists the commands and their exit statuses, which follow the
programme's
[scheme](https://github.com/delphside/programme/blob/main/docs/1.10-development-standards.md#what-a-scripts-exit-status-means).
`run` and `test` map cargo's statuses the same way.

## The layout

```text
Cargo.toml                    the workspace: crates/* and 20*/day*
aoc                           runs the tooling at the version checked out
crates/aoc/                   the runner each day calls: files, timing, answers
crates/tools/                 the ./aoc command
inputs/2026/day05.txt         the input: git-ignored, never committed
utils/                        the utils submodule, for the day being coded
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
starts with, and the run prints `(not yet)` for it.
A part returns an answer with `Answer::from(x)` or `x.into()`, for any `x`
that is `Display`.

**The runner finds files from the day crate's `CARGO_MANIFEST_DIR`**, compiled
in, so a day runs from any directory. `AOC_ROOT` moves the `inputs/` folder to
another root, and `--input PATH` points at another input file.

**Tests come from `answers.toml`.** `aoc::tests!` writes two: `examples`, which
checks every example answer, and `input`, which checks the input's answers. A
plain `cargo test` skips `input`, because a clean clone has no input; `./aoc
test` includes it. With no input it passes only if `answers.toml` has no
`[input]` answers yet; otherwise it fails, so a pass always means the regression
ran.

## Timing

Each run times each part with the utils crate's `timer::time` and prints the
median over `--runs N` runs (default 1). Reading the file is outside the
timer. For finer detail, put the utils `time!` macro round any step inside a
part, and print what it returns (`.print_duration()`). A print
inside a part happens on every run, so keep `--runs` low while those are in.

## The utils crate

Solutions and the runner use Stephen's utils crate, package `srm-utils`
(library `srm_utils`), from
[SteveStyle/utils](https://github.com/SteveStyle/utils).

### Where it is used

| Where | What | Why |
| --- | --- | --- |
| `crates/aoc/src/runner.rs` | `srm_utils::timer::time` | times each part over `--runs` runs and reports the median |
| each day's `Cargo.toml` | `srm-utils.workspace = true`, or the `utils/` path while the day is local (see *Changing utils while coding a day*) | so a solution can use anything in it, such as `time!`, `grid` or `pos` |

### The pin

The root `Cargo.toml` names one release of utils, a semver tag, and every day
uses it through `srm-utils.workspace = true`:

```toml
[workspace.dependencies]
srm-utils = { git = "https://github.com/SteveStyle/utils", tag = "vX.Y.Z" }
```

A pinned tag never moves, so a pinned day always builds against the same code,
and the tags show the order of utils releases.

### Changing utils while coding a day

`utils/` is a git submodule of SteveStyle/utils, a working copy inside this
repository. While you code a day, only that day's solution sees your utils
edits; the other days stay on the pin, so nothing else can break. (The runner's
timer in `crates/aoc` stays on the pin too.)

```sh
git submodule update --init   # once after cloning, and after a pull that moves utils
git -C utils switch main      # the submodule starts on no branch: work on one
./aoc utils local 5           # day 5 now builds against utils/, edits included
./aoc utils status            # the pin, utils/'s commit, and which days are local
./aoc utils check             # fails if the commit recorded for utils is not the pin
```

`local` changes one line of the day's `Cargo.toml` to
`srm-utils = { path = "../../utils" }`.

### Pushing a local day

CI builds a local day against the utils commit this repository records for
`utils/`, not your working copy. So that CI builds what you built, commit and
push your utils changes inside `utils/` first, then commit the day with `utils`
(`git add utils`). Pushed without them, CI builds the day against older utils
and may fail.

### When the day is done

Make a utils release, with `vX.Y.Z` a version later than the pin:

1. Set `version` in `utils/Cargo.toml` to `X.Y.Z` and commit.
2. Tag the commit, push it and pin the tag, then test every day against the
   new utils:

   ```sh
   git -C utils tag -a vX.Y.Z -m vX.Y.Z
   git -C utils push origin main vX.Y.Z
   ./aoc utils pin               # pin vX.Y.Z; every local day goes back to the pin
   ./aoc test                    # every day against the new utils
   ```

3. Fix any day it breaks, then commit the root `Cargo.toml`, `utils` and the
   days' `Cargo.toml` together.

`pin` changes nothing, and says why, when:

- `utils/` has uncommitted or untracked files;
- `utils/` lacks the current pin: run `git -C utils fetch --tags`, then pin;
- its commit has no `vX.Y.Z` tag matching the `version` in `utils/Cargo.toml`;
- that tag is not on GitHub at that commit, as cargo fetches the pin from
  there (`pin` asks GitHub, so it needs the network);
- the tag is not a later version than the pin: after a pull that moved the
  pin, `utils/` is behind and `git submodule update` brings it up; where only
  the pin moved, `pin` says how to check `utils/` out at it. `pin --force`
  pins an earlier tag anyway;
- the tag's commit does not include the pinned one, as for a release made on
  a branch off it. `pin --force` pins it anyway;
- a day names utils with a line other than `srm-utils.workspace = true` or
  `srm-utils = { path = "../../utils" }`. A day that does not use utils is
  left alone.

Where the version's tag is already on another commit, in `utils/` or on
GitHub, `pin` says how to move it to this commit if it is not the pin, and to
set the next version if it is: a tag may move while it is being placed, never
once pinned.

### Keeping them in step

Unless a day is local, the commit this repository records for `utils` must be
the pinned one. `./aoc utils check` fails when it is not, and CI runs it; `./aoc
utils status` shows it too. Both ask GitHub when utils/ lacks the pinned tag.
Out of step after moving utils, run `./aoc utils pin`. Where the pin is ahead of
the recorded commit, check utils/ out at the pin and record it:

```sh
git -C utils fetch --tags && git -C utils checkout vX.Y.Z   # the pinned tag
git add utils
```

`Cargo.lock` is not committed: the pin is in `Cargo.toml`.

## Fetching inputs

`./aoc fetch 5` and `./aoc start 5` download the input with your session
cookie for the site, kept in `~/.config/aoc/session` (or the file
`AOC_SESSION_FILE` names), never in the repository. It refuses before the
puzzle opens (05:00 UTC) and does nothing once the input is there.

To save the cookie, once a season or when the site refuses it:

1. In the browser, signed in at
   [adventofcode.com](https://adventofcode.com), open the developer tools
   (F12), then **Application** (Chrome, Edge) or **Storage** (Firefox), then
   **Cookies**, and copy the value of `session`.
2. In Windows Subsystem for Linux (WSL):

   ```sh
   read -s AOC_SESSION && mkdir -p ~/.config/aoc \
     && printf %s "$AOC_SESSION" > ~/.config/aoc/session \
     && chmod 600 ~/.config/aoc/session && unset AOC_SESSION
   ```

   and paste at the hidden prompt.

Without a cookie, copy the input on the site and run `./aoc fetch 5 --paste`:
in WSL it reads the Windows clipboard through `powershell.exe`, or reads
standard input when something is piped in.

## Reading the assembly

`./aoc asm DAY` shows the assembly of the day's own functions as the release
binary runs them, after link-time optimisation has inlined code from `aoc`,
utils and the standard library. Each function starts with a heading naming it,
and each run of instructions in it is headed by the Rust line it came from,
inlined lines included. A name after the day keeps only the functions whose name
contains it, such as `./aoc asm 1 part1`. Pipe it to `less` for a long day.

An illustration, with a made-up line number:

```text
aoc2026_day01::part1  (N instructions)
                                  ; 2026/day01/src/lib.rs:NN  arr[value as usize] += 1;
        movzx	edi, cx
        cmp	edi, 999
        ja	.LBB0_37
        inc	word ptr [rsp + 2*rdi + 2032]
```

It builds in `target/asm`, so the normal build is kept. The build uses one
codegen unit and adds line tables for every crate. By hand that is:

```sh
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo rustc --release \
    -p aocYYYY-dayNN --bin aocYYYY-dayNN --target-dir target/asm \
    -- --emit asm -C codegen-units=1
```

On x86, add `-C llvm-args=-x86-asm-syntax=intel` after `-C codegen-units=1`.
Lines from the standard library show their text where the `rust-src` component
is installed (`rustup component add rust-src`), and only the file and line
otherwise. It reads Linux listings only, as on WSL.
