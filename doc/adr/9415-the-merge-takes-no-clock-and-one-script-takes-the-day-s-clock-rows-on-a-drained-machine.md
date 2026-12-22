# 9415 — The merge takes no clock, and one script takes the day's clock rows on a drained machine

> **Amended by ADR 9805**: the drain waits on this account's processes and on how busy its own processors
> are; the rules below are what it does where there are none (`doc/questions/A2684`).

Status: accepted. Builds what ADR 9366 (the owner's) left owed: a counted-only mode for the merge's
`launch_path` and `turn_path`, and the daily clock run's script and record.

## Context

ADR 9366 moved the clock rows of both perf walks out of the merge and into one run a day, on `main`,
on a machine the orchestrator drains for it. It left two things to build. The merge's
`tools/batch.sh gates` still set `PDFVIEWER_LAUNCH_CLOCKS=1`, and `turn_path` had no switch at all:
every run spawned three pinned children of five rounds for each of its twelve rows, waited up to
thirty seconds a child for the load to fall, and judged the clocks it took or declared NOT JUDGED.
The clerk was told to read the counted rows of that run and set the clocks aside — which still paid
for every clock, and that is where the merge's wall clock went.

## Decision

1. **Each walk takes its clocks only when asked, and a merge does not ask.** `launch_path` already
   had `PDFVIEWER_LAUNCH_CLOCKS`; without it the walk no longer takes the cold-shader-cache bring-up
   and first page either, the two figures it still measured and set aside. `turn_path` gets the same
   switch, `PDFVIEWER_TURN_CLOCKS`: without it the gate spawns no child, interprets each row's page
   once in its own process (`frame_cost::read`, the interpretation a child's round makes) and judges
   the one figure there is no clock in, the command-count witness. `tools/batch.sh gates --merge`
   runs both without their variables; `gates --merge --clocks` sets both, for a merge on a drained
   machine. Both stay in `clock_gates`, so a run that does ask is never taken beside a walk, and
   `tools/state.sh`'s sections keep declaring them `clock` walks to match.
2. **`tools/daily-clocks.sh` is the day's run.** It refuses a tree that is not `main` or has tracked
   changes; refuses to start while a `cargo`, `rustc`, `nextest`, `clippy-driver`, `rustdoc` or
   valgrind process, a `tools/bounded.sh` walk, a `tools/wait.sh --start` or a merge's gate run is in
   the process table, or while the one-minute load is over the physical cores the walks themselves
   use as their ceiling, printing each (`--wait <s>` re-reads every thirty seconds; `quiet` is the
   check alone); builds every program and test binary both walks start before either runs; asks the
   drain again before each walk; and walks `launch_path` then `turn_path`, one at a time, each with
   its variable, in the `tools/bounded.sh --lock --clock` hold a merge clock gate takes. `--dry-run`
   does every check and prints the plan.
3. **The rows the record holds are the walks' own lines.** Each walk prints every clock figure,
   judged or not, as `clock row: | <walk> | <figure> | <value> | <low> .. <high> | <verdict> |`, and
   the script copies them under one table. Its verdict: red where a row is OUTSIDE or a walk failed
   for anything but judging nothing (a counted row, a panic — a clock taken over a program that did
   not finish is no verdict on it), NOT JUDGED (status 3, as ADR 3958) where no clock row was judged,
   green otherwise. A red day prints `git log --oneline <from>..<to>`, the range to bisect within.
4. **The record is `doc/checks/clock-runs/<date>.md`.** `doc/history` is one file per round
   (its README), and a day's run is not a round. `doc/checks` is where the bands it judges against
   live and where a gate's claims are kept; the record is a dated file written once and never
   rewritten, a record in the sense `CLAUDE.md`'s *Where knowledge lives* gives the word, so it keeps
   its chronology. It is not an answer a round can read instead of measuring: no round judges a
   clock row any more, and the one reader of the directory is the next day's run, which takes from
   the newest record only the commit it stood at (`Tree: \`main\` at \`<sha>\``), the start of the
   next day's merge range. Where none exists, the range starts at the commit `main` stood at a day
   before. The orchestrator commits the file with the next merge; the script itself commits nothing.

## Consequences

- **A merge pays nothing for a clock.** The counted `turn_path` reads its twelve witnesses in about
  four seconds where the clock run took minutes and, under load, hours of waiting.
- **The witness is read under the gate's own profile.** A counted run under `release`, as the merge
  runs it, held all twelve witnesses. The same run under the `test` profile read five of them
  differently (`issue12841_reduced` 1 against 2, `22060_A1_01_Plans` 54 against 70, `issue13931`
  512 against 513, `issue14415` 958 against 959, the shared-resources page 3 against 4), and a
  clock-mode child of that build read the same 1, so the counted half reads what the clock half
  would under either profile. Why an interpretation's command count depends on the profile at all
  is not answered here; it is the next item, because a count that moves with the compiler's options
  is a weaker witness than the gate assumes.
- **The toolkit windows' launch and quorra's window stages are clock gates too**, and ADR 9366
  names only these two walks; they still run whole at every merge.
- `tools/daily-clocks.sh` is checked by `cargo test -p conformance --test daily_clocks`: the drain's
  reading of planted process tables and loads, the three verdicts from planted walk output, and the
  row prefix read out of both harnesses.
