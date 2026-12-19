# 8734 — `PDF20_AN001-BPC.pdf`'s memory figure rose with the run, not with the program

Session 3067. Status: **accepted**. Answers `doc/questions/A2517` ("2, then 1 if the rise is accounted
for"). Changes `doc/checks/launch-path.toml`'s `peak_anon_mib` band on that row from `4.0 .. 6.5` to
`5.0 .. 7.0`.

## Context

The band was taken from 4.879 to 5.785 MiB over five runs in rounds 2259 to 2266 (commit
`f8603caa5`). `main` has since read 6.0 to 6.6, against the 6.5 ceiling. 885 commits lie between,
and ADR 3957 changed the method in that span: one first-page child less a median of bring-up
children became the median of nine children, each less its own device. ADR 3957 left the bands as
they were and recorded that its figure already came 0.09 MiB under this row's ceiling.

## What was measured

Both ends were built from `git archive` in directories of their own (release, fat LTO), and each
binary's memory child was run directly, with its huge pages off, under the shared walk lock.

| binary, method | median, MiB |
|---|---|
| `f8603caa5`, its own method, alone (9 pairs) | 5.41 |
| `f8603caa5`, its own method, interleaved with `main` (10 pairs) | 6.10 |
| `main`, the same method, interleaved (10 pairs) | 6.09 |
| `main`, ADR 3957's method, the same runs (10 children) | 5.96 |
| `main`, ADR 3957's method, five runs of nine | 5.855 to 6.078 |

The band's own commit reads what `main` reads when the two run side by side, and the same binary
moved by 0.7 MiB between two runs an hour apart. Its bring-up children alone spread 11.9 to 14.2 MiB
in one run. Neither method is the cause either: on one binary in the same runs they differ by 0.13.
Since the band was taken, the machine kept its kernel (6.12.117, running since before then) and its
Mesa. The one package on the path that moved is `libc6` (deb13u5 to deb13u6, 2026-12-09), and both
binaries ran on it.

## Decision

No MiB of the rise is a change of the program's, so there is nothing on the launch path to remove.
The band is re-taken by the file's allocation rule over five runs of `main`: 5.855 × 0.9 to 6.078 ×
1.1, rounded outwards to half a mebibyte, `5.0 .. 7.0`. The comment beside it cites A2517.

## Consequences

- The floor rises by a mebibyte. A fall to the old band's figures would now fail the gate, and it
  should be read as the run's spread first, as this rise was.
- What was not measured: the bisect between the ends, which the equal readings made unnecessary,
  and a counted heap at the old end, whose `launch_heap` example did not exist yet.
