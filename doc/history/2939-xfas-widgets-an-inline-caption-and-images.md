# 2939 — XFA's widgets framed, an inline caption placed, and images drawn

2026-12-15, `pdf-viewer-lane7`, branch `round-2939` on `main` `882855fa2`. ADRs 7717 and 7718;
ADRs 7719 to 7724 and Q2440 are unused.

- **Template** (`xfa_form::template::drawing::widget`, new): a `ui`'s widget — its own `border`,
  `margin` and whether the margin states no inset (page 54); a `checkButton`'s `shape` and `mark`
  (pages 650–651); an `image`'s `aspect`, `contentType`, `href`, `transferEncoding` and data
  (pages 750–751). `Container::widget`, `Container::image`, `Draw::image`.
- **Layout**: `Node::widget` (`WidgetFrame`, `CheckBox`) and `Node::image` (`PlacedImage`), moved
  with their node (`Node::moved_by`). A widget's margin insets the value and adds to the natural
  size, page 54's default for a text widget in a border; a check box asserted by the on value
  (page 759). An `inline` caption of one line precedes the content's first line on its baseline
  (pages 643–644); one of more lines, or before a non-text content, stays declined by name. An
  unsized image takes 0 (page 54), lifting its decline; `imageEdit` is no longer declined.
- **Conversion**: the widget's border after the field's and before the value (pages 38, 54); a check
  box's outline and mark (`drawing::check`); images (`drawing::picture`) — JPEG through the
  confined worker, PNG through `png` (now a normal dependency of `pdf-model`) under a budget —
  placed by `aspect`. Refused by name in `Unpainted`: an `href` (never fetched), `package`, a CMYK
  JPEG, every other kind. A choice list shown open is drawn closed and said to be (page 653).
- **Choices** (ADRs 7717, 7718): where a check box lies (`hAlign`/`vAlign`), its outline and marks,
  a box with no `items`, an image's corner, `actual`'s resolution when none is stated.
- **Tests**: six new in `layout/tests.rs`, two rewritten there (an image field, an unsized image
  draw: 2489-Z02's and Z03's checks kept), six in `generated/drawing/tests.rs`, each naming its
  page or choice. Ledger: Annex K's rows `implemented` before and after.
- **Census**: `reservation_census`'s `READ` lists the PNG buffer, bounded by the budget above it.
- **Docs**: ADRs 7717, 7718; `doc/todo/78` §4b; `doc/stack.md` names `png` and `fdeflate` (no
  `unsafe`) and moves `crc32fast` and `simd-adler32` to a row of their own, now linked on Linux. **Left**: barcodes (`xfa-barcode`), a `draw`'s `ui`,
  a multi-line inline caption, a signature, a password's obscured value.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 reverse dependencies; fuzz, public types changed;
pdf-model's walks under `--profile gates`): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9516 run, 9516
passed; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0.
conf's two failures: this paragraph's placeholder, and `unsafe_dependencies` (`png`, `fdeflate` unnamed in
`doc/stack.md`), fixed in that file alone. The end stamp differs from the start's by `fuzz/Cargo.lock`, which
the fuzz stage wrote (`png` added). This paragraph written, conf rerun on the final source: conf 0.
