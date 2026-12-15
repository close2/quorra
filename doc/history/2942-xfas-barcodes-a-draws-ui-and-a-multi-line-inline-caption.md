# 2942 — XFA's barcodes drawn, a draw's ui, a multi-line inline caption and a password's echo

2026-12-15, `pdf-viewer-lane7`, branch `round-2942` on `main` `5b3e8deb3`. ADRs 7741 and 7742;
ADRs 7743 to 7748 and Q2443 are unused.

- **Template** (`xfa_form::template::drawing::barcode`, new): a `ui`'s `barcode` — `type`,
  `charEncoding`, `dataPrep`, `checksum`, the module sizes, `dataLength`, `wideNarrowRatio`'s
  `wide[:narrow]`, `textLocation`, the two-dimensional properties and `truncate` (pages 611–622).
  `Container::barcode`, `Container::password_char`; `Draw::ui`, `Draw::widget`, `Draw::barcode`.
- **Layout** (`xfa_form::layout::barcode`, new; `xfa-form` now depends on `xfa-barcode` and
  `flate2`): the value serialised by `charEncoding` and `dataPrep` (pages 424, 611–614); Code 39's
  bars sized by `moduleWidth`, `dataLength` or the widget within page 440's limits, its legend by
  `textLocation` (pages 430–436, 615–616, 622); Data Matrix and PDF417 fitted, PDF417's columns from
  the width (pages 437–443). `Node::barcode` holds the rectangles or a typed `BarcodeRefusal`.
  A `draw`'s text-widget `ui` frames its value and a `barcode` `ui` draws it (page 877); an
  `inline` caption of several lines ends on the content's first line (page 643); a password shows
  its `passwordChar` (page 805), lifting its decline.
- **Conversion** (`pdf_model::xfa::generated::drawing::barcode`, new): the bars filled in one path;
  a refusal said by name in `Unpainted`.
- **Choices** (ADR 7741): the symbol's corner and colour, Code 39's legend place, UTF-16's byte
  order and `none`'s encoding, no legend on a two-dimensional symbol, PDF417's row height and its
  column count without a stated module. ADR 7742: what a draw's other widgets do.
- **Tests**: 15 in `layout/tests/barcodes.rs` (one per symbology built, each refusal by name), three
  serialisation tests in `layout/barcode.rs`, two in `layout/tests.rs` (a draw's ui, a password), the
  multi-line inline caption test replacing its decline, two in `generated/drawing/tests.rs`.
  Ledger: Annex K's rows `implemented` before and after.
- **Docs**: ADRs 7741, 7742; `doc/todo/78` section 4b and its barcode paragraph. **Left**: a
  `signature` widget.

**Gates.** `final.sh` (`-p` xfa-form, xfa-barcode and xfa-form's 33 reverse dependencies; fuzz, public
types changed; pdf-model's walks under `--profile gates`), on the final source: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9581 run, 9581 passed; audit-diff: 0 failed, 0 expected), doc 0, conf 100,
fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0; start and end stamps equal. A first run failed
clippy and the Windows lint 101 on two lints in `generated/drawing/tests.rs`, fixed before the second.
conf's one failure: this paragraph's placeholder. This paragraph written, conf rerun on the final
source: conf 0.
