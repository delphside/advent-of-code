# Advent of Code: rules for Claude

An application of the delphside programme (delphside/programme#309
*Advent of Code 2026*), run with the lightest process the programme allows.

- **Stephen writes every solution.** Never write, complete or suggest
  solution code, or hint at an approach, unless he asks. Claude's part is the
  tooling: `crates/`, `./aoc`, the README, CI.
- **Never commit a puzzle input or puzzle text**, and never put the session
  cookie anywhere in the repository. Examples in `data/` are committed.
- **Version control only records changes over time**: no releases, semver,
  milestones or delivery log.
- Stephen pushes solutions straight to `main`. Tooling changes go by pull
  request, merged once CI is green and its review rounds find nothing
  material.
- Every commit subject starts with `AOC:` and a space.
- Timing stays in Stephen's utils timer; tooling never replaces it.
