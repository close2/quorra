# 7750 — The launch band moves for the classic table read by its layout

Session 2943, a perf round. Status: **accepted**. Context: ADR 7749, which built the reading this moves
the band for; ADR 7486, whose rule the bands follow; ADR 7703, the bands' last move;
`doc/checks/launch-path.toml`.

## What moved

The launch walk ran once with its clocks on `round-2943` (then on `main` `d1824a272`), release, on
2026-12-15, with the bands as ADR 7703 left them. One of its 49 banded figures left its band, and it
moved lower. It is the one row that opens a classic table:

| row | figure | band before | observed | band after |
|---|---|---|---|---|
| `opt_demo.pdf` (5 642 bytes, a 24-entry table) | `open_kinstructions` | 316 .. 324 | 309.607 | 306 .. 313 |

The other 48 stayed inside their bands. Among them are every row's `read_kib` and `read_calls`, so the
open reads the same bytes in the same calls, and every allocation and heap figure. The five other rows
open a cross-reference stream, and ADR 7749 measured them at about 2 thousand instructions lower,
inside their bands. `opt_demo.pdf`'s table fits in the first window, so all of its fall is the
fixed-layout reading of its 24 entries. In `callgrind_open` the same open falls by 10.3 thousand,
372.4 to 362.1 (ADR 7749's A/B). The walk's figure falls by about 10.4 thousand from the middle of its
old band (320) to 309.6. The two instruments count different programs around the open (ADR 2666), and
they agree on the change.

## The rule

The observed figure widened by one per cent on each side, rounded outwards, as ADR 7486 states and
`launch-path.toml`'s header holds. No band widened and none moved up.

## Consequences

- Round 2938 merged between this walk and the gate run, and the round was rebased onto it. The gate
  run's walk judges the band on that source. ADR 7709's change is in the scan and repair paths, which
  this row's open does not take.
- The walk ran under a load of 36.9 against a ceiling of 32, and every clock figure stayed inside its
  band. No clock band was moved.
