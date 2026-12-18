# 3046 — Annex F's figure did not move, and `place` is split by its parts

2026-12-18, `pdf-viewer-lane3`, branch `round-3046` on `main` `fa082cc3e`. ADRs 8573 and 8574 (8575
to 8580 unused); no question. Lane 3, general, bottom-up from `doc/todo/`.

- **Measured first** (`doc/todo/42` item 7): `linearised_census`, release, built from `git archive
  main` outside the tree, over `doc/corpora`, `doc/pdf.js/test/pdfs` and `doc/specs`, warm and cold
  (load 27.6). 1591 documents, 408 state `/Linearized`, 82 of 398 measured fail `L`; of the other
  316, 241 read more than `E` and 308 resolve an object at or beyond it — almost always exactly one,
  the page tree node. Cold, page one is located in 0.131, 0.258 and 0.080 ms on the three
  launch-path rows that are linearised, against `first_page_ms` bands about 40 ms wide.
- **Declined** (ADR 8573): `/N` and `/O` would save that one object's read, under one per cent of a
  band's width. The figures are in the ADR and item 7 says where they stand; the §6.3.2.1 row's
  note points at the ADR.
- **Taken** (`doc/todo/74` item 16): `linearize.rs::place`, 505 lines under an `expect`, split into
  `place` — §F.3's order as a sequence of calls — and `page_tree_nodes`, `part_four`, `walk_pages`,
  `parts_seven_and_eight`, `part_nine` with its six category helpers, the structs `Boundaries` and
  `Walks`, `claim` as a function and `Graph::reserved_by_default` (ADR 8574). No `too_many_lines`
  expect is left; `Walks::others` carries an `option_option` one with its reason.
- **Proof**: the multiset of code tokens and comment words, before against after, every removed
  token accounted for in ADR 8574; and a probe that linearised the corpus through
  `pdf_transform::apply` in both shapes, built against `main` and against the change: 3062 outputs
  from 1531 documents and 120 refusals, length and hash identical line for line.
- **Ledger**: §6.3.2.1 (`implemented`, note re-pointed); Annex F's rows unchanged, still naming
  `linearize.rs`. **Teaching**: no stamped stage reads the file.
- **Premise that did not hold**: none; the census's shape is ADR 1225's, its cost smaller.
- **Next, by the same walk**: `linearize.rs::lay_out` (418 lines), then the rest of item 16.

**Gates.** `final.sh` over `pdf-syntax` and its 37 reverse dependencies, stamps equal: fmt 0, clippy
0, bins 0, Windows lint 0, nextest 0 (11 918 of 11 918; audit-diff failed 0, expected 0), rustdoc 101
(two `[t]` in new doc comments read as links), conformance 100 (557 of 559: this paragraph's
placeholder, and a scratch path in ADR 8574), fuzz 0, `pdf-model` corpus 0, raster_golden 0,
drawn_while_read 0. Then, after escaping the two brackets (doc comments only) and the record's edits:
fmt 0, clippy `-p pdf-syntax` 0, rustdoc 0, nextest `-p pdf-syntax` 0 (565 of 565), and conformance
0 (559 of 559), rerun alone on the record after this paragraph.
