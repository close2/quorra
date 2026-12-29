# 3489 — A letter typed into a form does not read the page again

2026-12-29, `pdf-viewer-lane4`, `round-3489` on `359a14475`. Audit 3303's P01, P10 and P05; all three still held.

- **What a change reaches is asked of the state** (ADR 11264). A page nothing of the change is on keeps its reading. A page that is reached has its annotations run again over the content kept. The first letter on
  a page still reads it once; the later ones do not.
- **A test holds it over every kind of edit**, done, undone and done again, against a reading made from nothing, and over the pointer, a layer, a commit, a zoom and turns of the page.
- **The field under the pointer is looked up** (ADR 11265), and **a moved pointer asks only what is read** (ADR 11266).
- **Two tests asserted the old rule** and now state the new one: an edit forgets the text of the page it changed and of no other; a script's timer that writes no value a page shows asks for no drawing.

Instructions for one event, in thousands, by `crates/viewer-core/examples/gesture_cost.rs` under `perf stat`:

| event | before | after |
|---|---|---|
| a letter, small form | 392 | 198 |
| a letter, tax form (`prefilled_f1040.pdf`) | 20 283 | 5 522 |
| a letter, page of 40 000 marks with a field | 602 570 | about 12 000 |
| the field under the pointer, 500 / 1000 / 2000 fields | 497 / 1 046 / 2 117 | 4 / 4 / 4 |
| the same, tax form | 858 | 569 |
| a move, tax form | 1 595 | 881 |
| a move, a page of ISO 32000-2 | 683 | 82 |
| a drag there | 683, drawn 200 times of 200 | 588, drawn 37 times of 200 |

The third row is taken over 40 to 160 letters, since a run of that page varies by 160 million.

- **Left.** The first letter on a page, a page drawn in planes for a press, and one with a tiling laid for the magnification are read whole. A drag still passes over the page's glyphs. Two comments in
  `open/edits.rs` say that every reading goes stale; that file was another round's.

**Gates.** On `359a14475` with this round's changes. `pdf-model` and `viewer-core`: formatting, clippy with every target and warnings as errors, rustdoc and the Windows lint, exit 0; 5398 tests run and passed, 28
skipped. `viewer-host`, `viewer-ffi`, `viewer-accessibility` and `viewer-ui`, which hear fewer events: 1761 run and passed, 6 skipped. The documents' tests: 609 run and passed. `turn_path`'s counted rows inside
their bands. `launch_path`'s: two rows outside, both below their bands and known (Q2949). Its first run found the state's snapshot costing the open four kibibytes of heap, past two bands; the snapshot is boxed since.
Not run: the clock rows, GTK's and Qt's own tests, `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read`, the converter's tests, the scripts' engine tests.
