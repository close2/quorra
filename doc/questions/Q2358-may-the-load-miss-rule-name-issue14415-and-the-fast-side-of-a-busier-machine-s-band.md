# Q2358 — May ADR 7061's list of load rows name `issue14415`, and may a figure below its band at load hold nothing?

Source: round 2857; ADR 7061, ADR 6766, `doc/checks/turn-path.toml`.
Status: **open** — answered when `A2358-may-the-load-miss-rule-name-issue14415-and-the-fast-side-of-a-busier-machine-s-band.md` exists beside this file.

Round 2857's `turn_path` run left two rows outside their bands that ADR 7061 does not name, on a branch whose sources differ
from `main`'s in `viewer-ui` only, which the turn test does not link.

- **`issue14415.pdf` p1**, turn 43.42 and seventh 44.08 ms against 26.1 .. 41.0 and 24.6 .. 37.9, at a load of 15 to 20. Six
  children an arm, each under `perf stat -e instructions:u`: `main` 18.776 / 18.934 / 20.029 thousand million, the branch
  18.385 / 19.049 / 19.541 (least ratio 0.979, median 1.006), `commands` 959 and `step_bytes` 1 767 084 in all twelve.
- **`issue12841_reduced.pdf` p1**, turn 70.19, seventh 70.18 and step 4.40 ms, each **below** its band (78.10 .. 152.40,
  77.60 .. 152.90, 6.52 .. 11.00). A figure below the band is not a slow tree. The bands were taken at a busier load than this
  run's, and ADR 6766 allows a retake only at a load under ten, which the machine did not reach in the round (the other
  rounds' builds held it at 40 to 220).

Questions: **(a)** may `issue14415` join the list, on the same counts rule? **(b)** may a figure *below* its band, at any load,
hold nothing, since it names no slowdown?

**Suggested answer: yes to both.** (b) needs no counts, only the figure's direction; (a) rests on the counts above.
