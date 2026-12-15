# 7526 — The launch bands move for the in-place predictor

Session 2915, a measure round. Status: **accepted**. Context: ADR 7525, which built the predictor
this moves the bands for; ADR 7486, whose rules these bands follow; `doc/checks/launch-path.toml`;
ADRs 2666, 2944.

## What moved

The launch walk ran on `round-2915`, release, once, on 2026-12-15, with no clock bands. `tools/state.sh
launch` prints its figures. Three figures left their bands, **every one lower**, and every one is in an
open that decodes a cross-reference stream:

| row | figure | band before | observed | band after |
|---|---|---|---|---|
| ISO 32000-2 (1023 pages) | `open_kinstructions` | 23060 .. 23527 | 21046.0 | 20835 .. 21257 |
| ISO 32000-2 | `frame_kinstructions` | 90737 .. 92571 | 89406.9 | 88512 .. 90302 |
| `bug1815476.pdf` | `open_kinstructions` | 1491 .. 1522 | 1489.5 | 1474 .. 1505 |

The other 46 banded figures stayed inside their bands, among them every row's `read_kib` and
`read_calls`, so the open reads the same bytes in the same calls, and every allocation and heap figure.
AN001, WTPDF and `xfa_filled_imm1344e` open through a cross-reference stream of a few rows and moved by
less than their bands' width.

## Why the walk's figure is smaller than callgrind's

ADR 7525 measures the predictor's saving as 6.26 M instructions under callgrind, and the walk reads
2.25 M. The launch gate counts "this program's own object" (ADR 2666), so the `memcpy` and `memset`
calls the old row copies made, which are in `libc`, are not in its figure. Callgrind's profile of the
two builds has `libc`'s `memcpy` 4.76 M to 1.61 M and `memset` 2.98 M to 1.44 M, 4.69 M of the 6.26 M;
what is left for the program's own object is 1.57 M, against the walk's 2.25 M. **The two do not match
exactly**, and the 0.7 M between them is not accounted for here: callgrind simulates and the gate reads
hardware counters, and the two disagree most on the library's `rep`-prefixed copies. The band follows
the gate's figure, which is the one a regression in this code would be caught by.

## The rule each band follows

Instructions: the observed figure widened by one per cent on each side, rounded outwards, one child's
figure standing for the observed range, as ADR 7486 states and `launch-path.toml`'s header holds. No band
widened and none moved up. The ISO row's `why` stays as it is: what still grows with the file is the
stream's inflate and its predictor's loop.

## Consequences

- The clock bands were not judged. A warm open's clock is expected to fall with its instructions, and
  the merge's walk judges it.
- What is left of the open of ISO 32000-2 is the inflate (9.39 M under callgrind) and the predictor's
  loop (9.0 M), each of which a lookup cannot skip.
