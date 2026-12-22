# Q2684 — Where does the daily clock run find its idle machine?

Source: the orchestrator, 2026-12-22; ADR 9366; `CLAUDE.md` principle 2.
Status: **open** — answered when `A2684-where-does-the-daily-clock-run-find-its-idle-machine.md` exists beside this file.

## What was found

ADR 9366 runs the perf gates' clock rows once a day on an idle machine, and gets that machine by letting
this project's lanes finish and launching no new one. It rests on the processors being this project's alone.
They are not at present: another account on the machine builds and runs its own test suites. On 2026-12-22 the
lanes were drained, the release programs were built beforehand, and the run then waited thirty minutes with
nothing of this project's running. The load stood between 35 and 60 and that account's processes held some
17 to 19 of the 32 processors throughout. The run ended NOT QUIET and measured nothing. By `sar`, the
lowest load of every hour since 22:00 on 2026-12-20 has been above 16; the run asks for a load under 4.

## What the tree does meanwhile

The counted rows gate every merge as before. The clock rows are recorded as not judged for the day, the
lanes are relaunched rather than kept idle for a window that draining them cannot make, and no band moves.
The run is tried again at the next day's first handover, and earlier if the machine is seen quiet. The
risk is the one ADR 9366 names: a slowdown only a clock can see is found later, over more merges.

## The ask

1. **An agreed hour** (recommended). The other account's owner leaves the machine alone for about an hour a
   day, at a time you name, and the lanes are drained for that hour.
2. **Reserved processors.** Some cores are set aside for the run by the system's administrator. Cheaper to
   keep, but the bands were taken on a whole machine and memory and the disk stay shared, so every clock
   band would have to be measured again.
3. **When it happens to be quiet.** The run is taken whenever a watcher sees the machine idle, with no daily
   promise; ADR 9366 is amended to say so.
