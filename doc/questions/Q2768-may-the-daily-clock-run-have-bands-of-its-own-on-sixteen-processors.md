# Q2768 — May the daily clock run have bands of its own, taken on its sixteen processors?

Source: the first daily clock run, 2026-12-24, on `main` at `a0b2fd2b5`; ADRs 9366, 9805, 2662; `doc/checks/clock-runs/2026-12-24.md`.
Status: **open** — answered when `A2768-may-the-daily-clock-run-have-bands-of-its-own-on-sixteen-processors.md` exists beside this file.

## What was found

The daily run walks on processors 0-15, which no other account reaches. Its bands were taken in November on all
thirty-two. ADR 9805 left open whether they hold on sixteen, and for the pages the processors draw they do not. The same programs, minutes
apart on the same quiet machine:

| page | on 0-15 | on 0-31 | band |
|---|---|---|---|
| `ContentStreamNoCycleType3insideType3.pdf`, turn | 3 210 ms | 2 709 ms | 1 925 .. 2 968 |
| the same, seventh | 3 559 ms | 2 656 ms | 1 928 .. 3 040 |
| the same, step | 1 185 ms | 1 035 ms | 720 .. 1 084 |
| `bug1743245.pdf`, turn | 55.8 ms | 43.9 ms | 32.1 .. 54.6 |
| the same, seventh | 56.6 ms | 43.7 ms | 31.4 .. 54.6 |
| the same, step | 45.9 ms | 30.8 ms | 23.1 .. 38.9 |

- **So these six are the processors, not a merge.** They read outside every day until the bands fit, and a row that
  is red every day says nothing on the day it should.
- **About half of the nineteen rows outside are faster than their bands**: the standard's own open takes 6.6 ms where the band
  begins at 12.6. A regression to twice today's time would pass there.
- **The two windows' launches scatter by themselves.** Qt's window on the processor read 133 ms and, minutes later on the
  same sixteen, 101; its band ends at 111.6.

## The ask

1. **A set of bands for this machine on sixteen processors, beside the ones there** (recommended). `tools/bands.sh retake` takes
   them on `main` by ADR 1969's rule from the readings of several daily runs, not from one. A walk on thirty-two
   keeps today's bands; the daily run uses its own. Rows that are faster today get a band around today's figure, so what was gained is held.
   Lost: a slowing between November and today that is inside today's bands is taken as the starting point.
2. **Keep the bands and name the six rows** as known on sixteen processors. Nothing moves; those pages have no clock.
3. **Run the daily walk on all thirty-two.** The other account shares sixteen of them, so the run is quiet only when that account is.

Until it is answered no band moves, and the daily run's six rows above are read against the figures in this table.
