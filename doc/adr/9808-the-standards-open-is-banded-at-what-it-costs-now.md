# 9808 — The standard's open is banded at what it costs now

Status: accepted. Session 3232. The owner's `doc/questions/A2644`, for three figures of one row and no others.
Amends ADR 9350's *What it leaves*.

`doc/ISO_32000-2_sponsored_EC3.pdf`'s row in `doc/checks/launch-path.toml` stood under two of its floors
because the open had become cheaper: the predictor's output is held once (ADR 9128), and its row loop is a
function of its own (ADR 9350). A band whose floor the program is under no longer says when the program gets
slower: the open could have given back all of ADR 9350's gain and read inside.

| figure | old band | read | new band | rule |
|---|---|---|---|---|
| `open_kinstructions` | 18503 .. 18878 | 18365.0 | 18181 .. 18549 | one per cent each side, rounded outwards |
| `open_heap_mib` | 1.99 .. 2.44 | 1.583 | 1.42 .. 1.75 | a tenth each side, rounded outwards to a hundredth |
| `peak_anon_mib` | 13.5 .. 17.5 | 13.469 to 13.828 | 12.0 .. 15.5 | a tenth each side, rounded outwards to half a mebibyte |

The answer lets `peak_anon_mib` be retaken only if it read under its floor of 13.5. The walk read 13.492. It is the median
of nine children and moves between runs, so its band is taken as the last one was, over five runs of nine:
the walk's, and four of the same child the gate starts, run by themselves (13.828, 13.469, 13.645, 13.523).
Two of the five are under the old floor.
