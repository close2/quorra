# 7703 — The launch bands move for the predictor walked in step

Session 2937, a perf round. Status: **accepted**. Context: ADR 7701, which built the predictor's loop
this moves the bands for; ADR 7486, whose rule these bands follow; ADR 7526, the bands' last move;
`doc/checks/launch-path.toml`; ADR 2666.

## What moved

The launch walk ran on `round-2937`, release, once, on 2026-12-15, with the bands as ADR 7526 left
them. Four of its 49 banded figures left their bands, **every one lower**, and every one is an open or
a first frame that runs §7.4.4.4's PNG predictor:

| row | figure | band before | observed | band after |
|---|---|---|---|---|
| ISO 32000-2 (1023 pages) | `open_kinstructions` | 20835 .. 21257 | 18690.4 | 18503 .. 18878 |
| ISO 32000-2 | `frame_kinstructions` | 88512 .. 90302 | 87048.5 | 86178 .. 87919 |
| WTPDF 1.0 | `open_kinstructions` | 8611 .. 8786 | 8566.3 | 8480 .. 8652 |
| `bug1815476.pdf` | `frame_kinstructions` | 43891 .. 44780 | 42796.6 | 42368 .. 43225 |

The other 45 stayed inside their bands, among them every row's `read_kib` and `read_calls`, so the open
reads the same bytes in the same calls, and every allocation and heap figure. WTPDF opens through a
cross-reference stream of 2 985 records with `/Predictor`; `bug1815476.pdf`'s page one decodes streams
with `/Predictor`, whose rows are an image's rather than six bytes, and the loop's saving reaches them too.

## The walk against callgrind

ISO 32000-2's open falls by 2355.6 thousand in the walk and 2.81 M under callgrind (ADR 7701). The gate
counts this program's own object (ADR 2666), and every instruction this change removed is in it: the
library's `memcpy` and `memset` counts are unchanged between the two callgrind profiles. The 0.45 M
between them is the two instruments' (one simulates, the other reads hardware counters), as ADR 7526
found for the same figure.

## The rule each band follows

Instructions: the observed figure widened by one per cent on each side, rounded outwards, one child's
figure standing for the observed range, as ADR 7486 states and `launch-path.toml`'s header holds. No band
widened and none moved up. The ISO row's `why` stays: what still grows with the file is the stream's
inflate and its predictor, which ADR 7702 measured a lookup cannot stop early.

## Consequences

- The walk ran with its clocks, and every clock figure stayed inside its band; none was moved. A warm
  open's clock is expected to fall with its instructions, and the merge's walk judges it again.
