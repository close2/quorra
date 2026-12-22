# 9366 — The perf gates' clocks run once a day, and their counted rows at every merge

> **Amended by ADR 9805**: the machine is shared with another account, so the daily run walks on the
> processors no other account's cpuset reaches and waits for those (`doc/questions/A2684`).

Status: accepted. Decided by the project owner on 2026-12-21. Amends `CLAUDE.md` principle 2's
"Perf gates run at every merge" and `doc/todo/02` §2's rule 5 ("a merge runs everything, always").

## Context

`launch_path` and `turn_path` hold two kinds of row. A **counted** row — instructions under
callgrind, a counted MiB — is a function of the code and the document; it does not move with the
machine's load. A **clock** row — a turn, a step, a first page in milliseconds — is a function of
the code, the document and everything else the machine is doing at that moment.

With five lanes building and testing on one machine, the merge's clock rows stopped judging. On
2026-12-21 train G ran `turn_path` three times on the merged tree and once on `main` for an A/B,
about two hours of wall clock at load averages of 75 to 366, and judged nothing: the walk declares
a run NOT JUDGED when no child fits its calibration, and its verdict when one does is dominated by
load. Train F before it judged 3 rows of 36 and was landed on an A/B against `main`, which itself
missed 14 rows at the same load. Fourteen rounds waited behind that train for five hours.

Over the same days the counted rows caught every regression that was real: the three
`frame_kinstructions` rows that round 3064's second caller pushed out of band (ADR 9246), and the
ISO 32000-2 open's instruction count from train F.

## Decision

1. Every merge runs the perf gates' **counted** rows and judges them as before: a counted row out of
   band fails the merge.
2. The **clock** rows run **once a day**, on `main`, on an idle machine. The machine's processors are
   reserved to this project's agents, so no hour is quiet by itself — the load is the lanes' own.
   The orchestrator makes the window: at the day's first handover it launches no new round, lets the
   running rounds and any clerk finish, runs the clock rows (one walk at a time, nothing else
   building), and only then relaunches the lanes. A clock row out of band is a regression exactly as
   before: it is bisected within that day's merges and fixed, or put to the owner; no band is
   widened.
3. A clock row run at a merge anyway (a round that measures what it changed) is evidence for that
   round, not the merge's verdict.

## Consequences and what is left

- **The cost.** A regression only a clock can see — device bring-up, thread scheduling, I/O, a lock
  held across a frame — is found up to a day late, and its bisect spans that day's merges (about a
  dozen) rather than one train. Most slowdowns also move an instruction count, which still gates
  every merge, so the window is narrow; it is not empty, and this ADR is where to look if one slips.
- **The drain's own cost.** Lanes that finish early stand idle until the longest running round ends
  and the walks are done — up to a few hours of lane time a day. Fewer, cheaper launches near the
  window (a short round rather than a five-hour one) narrow it; the orchestrator chooses.
- **What it buys.** A merge's wall clock no longer depends on the other lanes' load, and the clock
  rows give a verdict again instead of NOT JUDGED.
- **Owed tooling.** `tools/batch.sh gates`' `t2-launch_path` and the clerk's `turn_path` line still
  run with their clocks; until a counted-only mode exists, the merge clerk judges the counted rows of
  that run and records the clock rows as not judged (the clerk's procedure says so). The daily run's
  script and its record are the perf lane's next item.
