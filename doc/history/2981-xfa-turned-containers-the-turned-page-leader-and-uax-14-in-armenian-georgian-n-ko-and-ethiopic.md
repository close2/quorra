# 2981 — XFA's turned containers, the turned page leader, and UAX #14 in Armenian, Georgian, N'Ko and Ethiopic

2026-12-16, `pdf-viewer-lane7`, branch `round-2981` on `main` `3333bc386`. ADRs 8053 and 8054;
ADRs 8055 to 8060 and Q2482 are unused.

- **Turned containers** (XFA 3.3 pages 55, 56, 291 and 732; ADR 8053). An object is turned "about
  its anchor point" by a multiple of 90 degrees counterclockwise. It is placed unturned in its own
  coordinates and carries a `layout::Turn`. `Page::matrix` composes its turn with every turn it
  lies in, and a positioned parent grows to its turned footprint. Pagination reads footprints, and
  moves a turned subtree whole and uncut. The host draws every command of the node under the
  matrix. A leader piece's nodes now move by `Node::moved_by`, widgets and images with them.
  Declined by name: a turned member of a flow (page 286), which keeps its old decline and is no
  longer drawn turned where it is placed unturned, and an angle that is not a multiple of 90.
  Tests: Example 2.15, each angle, the anchor, a growing parent, a turn inside a turn, the
  decline, a flow member, pagination by footprint, and the drawn glyphs and fill. The parent and
  pagination tests were seen to fail with footprints replaced by extents.
- **The page leader in turned text** (page 65, ADR 8053). The grid starts at "the edge that
  corresponds", the page edge the text's own x axis points toward, mapped into the text's own
  coordinates. Tested for 90, 180 and 270, and seen to fail with the right edge forced. Text laid
  unturned against its `rotate` keeps the margin grid and is declined by name.
- **UAX #14** (page 56, ADR 8054). `text::classes` grows by the same script to 120 blocks, adding
  Armenian, the three Georgian blocks, N'Ko and the five Ethiopic blocks. That is 1 094 ranges,
  checked against `LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0: 182 845 code
  points, 0 disagreements. The check named a planted wrong class. There is no new class. `LB20`
  takes U+FFFC (`CB`), and `LB20a` counts it. The `LB20` test was seen to fail with the rule
  removed. The unread example moves to Samaritan.
- **Census, by template**: 77 rotated `draw`s in 9 of 60 documents (76 at 90, 1 at 180): 75 in
  positioned parents, now turned, and 2 in table rows, declined. The census before (round 2976's,
  on `main`) and after are byte for byte equal: the 75 were never declined, only drawn unturned.
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, since public types
changed; pdf-model's walks; the census), one run, before the three fixes below: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9667 of 9667; audit-diff: 0 failed, 0 expected), doc 0, conf 100,
fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0, census 0; stamps equal.
conf's four failures were this paragraph's placeholder and three findings in xfa-form, all fixed:
a reservation sized by a count, two defaults without their `not a repair` note, and an ISO 32000
citation in `turn.rs`. A recheck on the final source (fmt; clippy of xfa-form and pdf-model;
the Windows lint; xfa-form's nextest; its doc; conformance): fmt 0, clippy 0, windows 0, nextest 0
(395 of 395), doc 0, conf 0 (559 of 559). This paragraph written, conformance rerun: conf 0.
