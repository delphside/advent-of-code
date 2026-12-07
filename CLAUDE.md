# Advent of Code: rules for Claude

An application of the [delphside programme](https://github.com/delphside/programme),
run with the lightest process it allows. Its versioning, routes and commit
stamp are in
[the profile](https://github.com/delphside/programme/blob/main/applications/advent-of-code/3.4.6-profile.md).

- **Stephen writes every solution.** Never write, complete or suggest
  solution code, or hint at an approach, unless he asks. Claude's part is the
  tooling: `crates/`, `./aoc`, the workspace `Cargo.toml`, the README, CI.
- **Never commit a puzzle input or puzzle text**, and never put the session
  cookie anywhere in the repository. Each day's `data/`, its examples and
  `answers.toml`, is committed.
- **The programme's releases, semver, milestones and delivery log are set
  aside** (owner, 2026-12-05): a commit is the only record of a change.
- Stephen pushes solutions straight to `main`. Tooling changes go by pull
  request. Claude merges one once CI is green and its review rounds find
  nothing material: the programme's reviewers rank each finding *material*
  or *minor*, and rounds repeat until one finds none material
  ([1.1](https://github.com/delphside/programme/blob/main/docs/1.1-programme-tooling.md#how-a-review-runs)).
- Every commit subject starts with `AOC:` and a space.
- Timing stays in Stephen's utils timer, `srm_utils::timer::time`; tooling
  never replaces it.
- Profiling waits on Stephen: its options, such as `cargo flamegraph` with
  `perf` in WSL or `samply`, go to him first.
- A session on the web leaves the local session its notes on #8 *Notes for
  the local session* when no other issue concerns its work.
