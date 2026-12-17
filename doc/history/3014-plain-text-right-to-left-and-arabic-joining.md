# 3014 — Plain text right to left, and Arabic joining when XFA text is drawn

2026-12-17, `pdf-viewer-lane7`, branch `round-3014` on `main` `3dcb329ee`. ADRs 8317 and 8318;
ADRs 8319 to 8324 and Q2515 are unused.

- **Plain text right to left** (XFA 3.3 pages 56–62, 282, 802; ADR 8317). Plain text whose
  object's locale flows right to left, or which holds a right-to-left character, is measured by
  `rich::measure_plain` as rich text of one span: the per-paragraph code is shared
  (`rich::Measuring`), so UAX #9's resolution, rules L1 and L2, the right margin, the first-line
  indent at the right, page 282's unstated alignment and page 60's `justify` are rich text's, not a
  copy. Left-to-right plain text keeps its own path, ASCII answered without a resolution. A
  right-to-left line holding a tab stays declined by name, now for plain text too, with pages 61–62
  and 802 (where the cursor and an opposite-direction group stand is unstated).
- **Arabic joining** (ADR 8318). `pdf-model`'s `FormFonts::glyphs` shapes a run by
  `pdf_font::shaping::shape` (Unicode section 9.2's joining over `ArabicShaping.txt`, forms as
  Presentation Forms code points, ADR 1414) and mirrors it by rule L4; the measure and the drawing
  both use it. A face's `GSUB` is not read — a choice; a joined form the face lacks, or one Unicode
  has no code point for, is drawn nominal and recorded in `unset`, holding the producer's page.
  `doc/stack.md` says so beside `rustybuzz`'s account.
- **Tests**: page 57's paragraph as plain text (stated `left` kept), Latin digits right aligned in
  `ar_SA`, a Hebrew phrase in left-to-right plain text, records and paragraphs at the right margin
  with indent and spacing, the tab decline; three beh joined initial/medial/final and measured so,
  a face without the forms recorded. **The look** (throwaway examples, deleted before the gates):
  an `ar_SA` form with DejaVu Sans in `/DR` — joined words, `سلام`'s lam-alef ligature, `(abc)` and
  `123` in order, right aligned, an Arabic phrase inside English, rich and plain alike.
  `xfa_issue13611`'s `ar_SA`/`fa_IR` draws lie on no laid-out page: none of its pages holds a
  right-to-left run.
- **Census** (linked; corpus): 970 and 96 lines, before and after identical but for a binary's path.
- Left: a right-to-left line holding a tab; joining across a style change inside a word; a face's
  `GSUB`; the tiled-flow direction (the owner's). Ledger: no ISO 32000-2 clause touched, no row
  moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz; pdf-model's
walks; the census), first run: fmt 0, clippy 0, bins 0, nextest 0 (9771 of 9771; audit-diff: 0 failed,
0 expected), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0, census 0
(identical to the census above); Windows lint 101 (the shared sccache server reset its connection, no
diagnostic), doc 101 (two public docs linked the private `FormFonts::glyphs`), conf 100 (this
paragraph a placeholder). After the doc-comment fix, a second run of the stages it could move, on the
final source (stamps equal): fmt 0, clippy 0, Windows lint 0, doc 0. This paragraph was then written
from the runs, and conformance alone rerun on it: conf 0 (559 of 559).
