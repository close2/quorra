# 8888 — The confined instrument gives its device up across each wait, and warms the next one untimed

Session 3086. Status: **accepted, built** (`viewer-ui`'s `examples/confined_against_in_process.rs`). The owner's
`doc/questions/A2558` part 2; ADR 8663, which kept the device and asked; ADRs 2675, 4256, 4270.

## The decision

The confined child held the shared card from bring-up to its end, through waits that draw nothing (ADR 8663). The owner
answered "yes" to dropping it, *"provided the warm-up draw is untimed and the figures are compared against one run of the
present instrument first"*.

- **`across_a_wait`** drops the device, runs the wait, brings a second device up and draws the page showing once, untimed,
  before handing the device back. It wraps the 200 ms wait after page one, the 200 ms wait after the second worker's first
  page, and each `rest_until_read` before a read-ahead turn.
- **The second worker starts with no device held** (`second_worker`); the device comes up after its open and resize, and
  that worker's first page, already untimed, is the new device's warm-up.
- **What the warm-up changes, said so the figures are read rightly.** The warm-up's frame query is the worker's next frame,
  so it takes in the preparation the worker made during the wait; the first timed turn no longer carries it, which is why
  `turn_frame_ms`' boundary falls. And a fresh device's outline cache holds only the warm-up page's outlines, so a timed draw
  after a wait meets an outline cache the old device had filled further; `turn_outlines_held` counts what the turn found.
- **What it costs**: one bring-up and one draw per wait, outside every figure, and each bring-up may raise the host's
  memory high-water, which `peak_kib` counts.

## Proof

The present instrument first, then this one, one run each (`--runs 1`, `doc/specs/PDF20_AN001-BPC.pdf`, release, the default adapter with no software selection — the instrument does not print which),
in-process → confined medians and the boundary:

| figure | present instrument | this instrument |
|---|---|---|
| `first_page_ms` | 111.9 → 84.9 (−27.0) | 41.1 → 85.1 (+43.9) |
| `turn_ms` | 18.1 → 28.4 (+10.3) | 12.5 → 17.6 (+5.1) |
| `turn_frame_ms` | 0.000 → 1.679 (+1.679) | 0.000 → 0.604 (+0.604) |
| `turn_draw_ms` | 15.8 → 22.6 (+6.8) | 10.8 → 14.6 (+3.7) |
| `turn_ahead_ms` | 18.1 → 17.9 (−0.2) | 10.1 → 12.9 (+2.8) |
| `turn_back_ms` | 12.9 → 11.0 (−2.0) | 7.2 → 6.3 (−0.9) |
| `peak_kib` | 95 168 → 103 380 (+8 212) | 94 436 → 112 980 (+18 544) |
| `turn_list_kib`, `turn_outlines`, `turn_outlines_held` | 61.8, 85/84, 81/82 | the same |

Load average fell from about 90 to 28 across the first run and stood near 44 through the second. The in-process arm, which
this change does not touch, moved as far as the confined one (`first_page_ms` 111.9 → 41.1), so one run of each does not
separate the change from the machine's load, and no timing above is stated as the change's effect. What the code itself
predicts and the pair agrees with: the lists and outline counts are unchanged, `turn_frame_ms`' boundary falls because the
warm-up took the preparation in, and `peak_kib`'s boundary rises with the extra bring-ups. Not measured: the card's hold
time per child, which `PDF_VIEWER_GPU_LOCK_LOG` would give.
