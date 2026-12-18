# 3055 — An XFA image's BMP is decoded, and what an invisible container holds is not drawn

2026-12-18, `pdf-viewer-lane7`, branch `round-3055` on `main` `88d1ed884`. ADRs 8637, 8638, 8639;
ADRs 8640 to 8644 and Q2555 are unused.

- **What XFA and the documents ask** (ADR 8637): XFA 3.3 leaves image formats to the processor
  (page 1502) and names BMP among those handled "in all image contexts" (page 1234), defined by
  Microsoft's `BITMAPFILEHEADER` and `BITMAPINFOHEADER` (its bibliography). The thirteen held
  documents carry ten distinct bitmaps: all `BITMAPINFOHEADER`, `BI_RGB`, bottom-up; nine at 24
  bits, one at 1 bit with a two-entry table; six state `bfOffBits` 0.
- **The decoder**: `pdf_model::xfa::bmp`, in-tree and no new dependency, under the bound a PDF
  image is held to, rows checked inside the data before anything is reserved. Built: 1, 4, 8 and
  24 bits a pixel, either row order; every other header, compression and depth declined by name.
  `bfOffBits` 0 is read as a packed bitmap's layout and recorded as the repair
  `model/xfa-bmp-offset-zero` (ADR 8638; `Converted::repaired`, `Generated::repaired`,
  `page_one`; its row in `pdf-archive`'s table). Fuzz target `xfa_bmp`.
- **Invisible containers** (ADR 8639): `xfa_hsbc_closure`, newly generated, drew its French and
  English texts over each other; page 68 makes inner containers inherit an outer one's restricted
  presence, so a node is now drawn only where its parent is (`xfa_form::layout`).
- **Census** (before: round 3049's final census, on the source `main` holds): linked generated
  24 → 27 (`xfa_bug1716380`, `xfa_bug1717668_4`, `xfa_hsbc_closure`), corpus 4 → 4; the BMP row
  (11 linked, 2 corpus documents) is gone; the presence change moved `xfa_hsbc_closure` (3162 →
  1643 commands) and `xfa_issue13556` (1441 → 1409). Looked at: all four page ones whole, every
  logo drawn, hsbc in French alone. Left: `xfa_bug1716380`'s narrow Courier captions wrap into
  their neighbours; `xfa_bug1717668_4`'s list items 2 and 3 start left of the page.
- **Tests**: `xfa::bmp::tests` (eight, page 147's Example 4.27 among them),
  `a_bmp_is_drawn_and_an_offset_of_zero_is_a_repair_said`, `what_an_invisible_container_holds_is_not_drawn`.
- Left: the next held construction is a signature widget's signed state (8 documents); Q2533's
  prototype references (6, the owner's); TIFF and GIF. Ledger: no row moved (none cites the files).
  Owner audit files: none edited. `xfa_bmp` fuzzed 301 s, 121326 runs, no crash.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model, pdf-archive and their reverse dependencies, 33;
fuzz; pdf-model's walks; the census), one run (both stamps equal): fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (9937 of 9937; audit-diff: 0 failed, 0 expected), doc 101, conf 100 (558 of 561),
fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, census 0 (the figures above), audit_diff 0.
Fixed after it: the module comment's bracketed names (rustdoc), the reservation's reading in
`reservation_census`, the target's `doc/verify.md` line and `fuzz/seeds.sh` arm. Recheck of what
those reach, on the final source (both stamps equal): fmt 0, clippy (pdf-model) 0, nextest (the BMP
tests) 0, doc (all 33) 0, fuzz 0, conf 100 (560 of 561, this paragraph's placeholder). Conformance
alone on this record is the report's.
