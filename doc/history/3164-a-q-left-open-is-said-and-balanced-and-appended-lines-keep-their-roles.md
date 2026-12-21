# 3164 — A `q` left open is said and balanced, and an appended page's lines keep their roles

2026-12-21, `pdf-viewer-lane4`, `round-3164` off `round-3161` (9a33122af). ADRs 9511 to 9513 (9514 to 9518 unused).

- **C04 (review 2384), fixed, ADR 9511.** §8.4.2's other half: a stream ending with a `q` unbalanced is the new
  class `model/save-left-open`, said by the interpreter's `report_leftover` and read by `Grammar::end`
  (`COVERAGE`: the grammar's). `pdf-archive`'s `repairs.rs` holds it to section 5.1; `as_drawn` balances it with
  a `Q` per open `q` at the stream's end, after ADR 3734's `EMC`s, where the page draws the same, and
  `base_standard.rs` refuses by name otherwise. Tests (the class did not exist): `repaired_operators::`,
  `grammar`'s and `repair_classes::` `a_save_left_open_*`.
- **T10 (review 2370), fixed, ADR 9512.** Where the root's `/RoleMap` names `Part` or `P`, the appended elements
  state a new namespace dictionary for the PDF 1.7 namespace, listed in `/Namespaces`; a `Document` whose own
  namespace's `/RoleMapNS` maps either is refused by name. `a_page_appended_under_a_role_map_of_standard_names_keeps_its_part_and_p`
  read the group as `Division` before.
- **Y07 (review 2388), answered by its second option, ADR 9513.** `try = ["append-statement", "discard"]` was
  tried at `cmap-uses-only-predefined-cmaps`: a one-page CMap chain stayed refused at 2b by the fence, and so it
  does under `as-if-printed`'s authorisations alone, so ADR 3996's photograph does not reach the row today. The
  row keeps `stop` and the profile says why above it. `profiles::state_every_loss_says_why_it_stops_at_a_cmap_chain`
  failed (no comment); `state_every_loss_refuses_a_cmap_chain_by_the_fence_at_every_target` pins the refusal.
- **C05 (review 2384), open.** Figure 9's object states are three classes needing an object-state flag in the
  interpreter, and each refuses at section 5.1 every file breaking it — `q`, `cm` and `Do` inside `BT` are common
  in real files. Left for a round that measures both corpora first.
- **The corpora**, both walks before and after on the gates worker: the validator's the same lines, sorted. The
  converter's moves by the new class alone: eleven sources meet `model/save-left-open` (`issue6413.pdf`,
  `issue19971.pdf`, `issue1905.pdf`, `issue14438.pdf`, `issue6541.pdf`, `bug1795263.pdf`, `210260.pdf`,
  `498264.pdf`, `jper10458-sup-0002-figureS1B.pdf`, two PDFBOX reductions); each profile converts one to three
  fewer (`as-shown` refuses `issue6413.pdf` and `issue19971.pdf` by the class), and under `as-if-printed`
  `PDFBOX-5350-…-p1-reduced.pdf` joins the outputs the target still fails at 2b and 4. **Left**: C05; ADR
  3996's photograph missing a CMap chain; the `Q` not settling `PDFBOX-5350`'s and `issue6413.pdf`'s pages.
- Code: `pdf-model`'s `repair.rs`, `content/grammar.rs`, `content/run.rs`, `tests/repair_classes.rs`;
  `pdf-archive`'s `repairs.rs`; `pdf-archive-convert`'s `as_drawn.rs`, `base_standard.rs`, `tagged.rs` and tests.
  Docs: ADRs 9511–9513, the profile, `doc/pdfa-remedies.md`. Ledger: §8.4.2, §14.7.3 notes extended, `implemented`.
  Audit files: none. Teaching: page walk Stage 3, text walk's whole walk and Stages 1–2, PDF/A walk Stage 1 re-read
  whole, unchanged, stamped.

**Gates.** `final.sh` over the three crates and their 29 reverse dependencies on `round-3161` (stacked, not
brought to main), both stamps `5910db4d61127901`: fmt, clippy, bins, windows 0; nextest 0 (9 693 of 9 693, 85
skipped); audit-diff 0 (failed 0, expected 0); doc, conformance (563 of 563, records left out), fuzz, gates bins 0;
`pdf-model`'s corpus, raster_golden and drawn_while_read 0; the validator's corpus 0 and archive_corpus 0. Then
`records` alone, after this paragraph: 0.
