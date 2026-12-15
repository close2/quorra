# 7734 — A bound is compared with the commit it was written against

Session 2941. Status: **accepted**. Answers 2346-Q09. Context: ADR 1075 (a bound is printed beside its
population), ADR 1226, `crates/gate-ratchet`, `tools/conformance/tests/ratchets.rs`.

## The finding

`gate_ratchet::ceiling` fails where the bound is not the population. It compares with *today's*
population, so one commit that adds a violation and raises the bound by one passes it. A plain
`assert!(n <= UNNAMED_SECTION_CEILING)` has no check at all.

## Decision

The comparison with yesterday is made over the source, not inside the test binaries. A gate's run
has no business reading git, and the bound's history is a property of the change, not of the run.
`ratchets.rs`'s `no_bound_moved_against_its_direction_since_the_base_without_an_adr` does it:

- **The base** is where `HEAD` left `main` (or `origin/main`). On `main` itself, and in CI's
  checkout of a pull request, whose first parent is the branch it merges into, the base is `HEAD`'s
  first parent. A round's uncommitted edit is then compared with `main`'s previous commit, which
  covers both.
- **The population** is every Rust file the change touched, not only the §2 gate files. That is
  how `UNNAMED_SECTION_CEILING` comes under it. In each file, every named integer bound (the
  `MAX_…`, `MIN_…`, `…_FLOOR` and `…_CEILING` the file's first rule reads) is compared with its
  value at the base.
- **The rule**: a ceiling that rose or a floor that fell must cite, on the ten lines above it, an
  ADR number that the same window did not cite at the base. That is trap 5's rise-on-purpose,
  paying for its argument where the next reader meets it.
- CI's `test` job checks out with `fetch-depth: 2`. At depth one there is no parent, and the test
  fails saying so rather than comparing with nothing.

Planted both ways in `a_bound_moved_against_its_direction_is_named_and_an_argued_one_is_not`. It
was also planted live: `UNNAMED_SECTION_CEILING` raised to 47 was named, then restored.

## What it cannot see

A push of several commits is compared at its last commit only. `ci.yml` cancels all but the last
run of a burst anyway, so each round's own run against its merge base is the check that sees every
commit. A bound renamed in the same commit as it is loosened is a new name, with no base to compare.
