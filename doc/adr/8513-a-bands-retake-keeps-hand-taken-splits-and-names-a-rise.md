# 8513 — A bands retake keeps hand-taken splits and names a rise

Session 3038. Status: **accepted**, built in `tools/bands.py` (`render`, `held_upper`, `--widen`) and `tools/bands.sh`
(`retake --widen`, `write <logs> --widen`). Answers review 2474's G01 and G02. Tests: `conformance` `bands`
`a_retake_keeps_the_clock_level_split_its_file_states` and `a_retake_names_a_band_whose_upper_bound_rises`.

## Context

ADR 4255 says a retake "keeps the keys its own file states". `render` dropped every `<figure>_lowest_ms` and
`<figure>_raised_mhz` (ADR 2402's split by the device's clock level, which no run prints) and still exited 0. The RX
580 under OpenGL states two such splits. And a retake wrote each band from its own runs without comparing it with the
band the machine's file held, so the tool meant for recalibration could also absorb a regression without a word.

## Decision

- **G01.** A split key is copied from the template unchanged, with the comment lines above it, and each one kept is
  said on standard error.
- **G02.** Where the template is the directory being written, the machine's own, `render` reads each held `a .. b`
  and names every band whose upper bound rises: `bands: <gate>: <row> <key> upper bound rises A -> B`. Nothing is
  written unless `--widen` says the rise is meant. Another machine's template states that machine's numbers, so
  nothing is compared against it.

## Consequences

- `tools/bands.sh retake --again` after a driver upgrade that slows a gate stops with the named lines, and
  `tools/bands.sh write <logs> --widen` writes them. That is the deliberate act a widening is owed.
- A split kept by hand can grow stale against a retaken `step_ms`. Retaking it is ADR 2402's procedure, still by hand.
