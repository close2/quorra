# 7741 — XFA's barcodes serialised, encoded and placed in their widget

Session 2942. Status: **accepted**. Context: ADRs 2877, 2900, 2901, 4294, 7685 and 7717,
`doc/todo/78` section 4b's drawing slice. It reads XFA 3.3 pages 418–444 (chapter 12) and 611–622
(the `barcode` reference), and moves no ISO 32000-2 ledger row (Annex K's rows stay `implemented`).

## What is built

- **The template** (`xfa_form::template::Barcode`) reads every property of `barcode` the drawing
  uses; `startChar`, `endChar`, `upsMode` and `encrypt` are not read, page 440 allowing no start or
  end character to a type drawn here.
- **The layout** (`xfa_form::layout::barcode`) calls `xfa-barcode`, as ADR 2877 planned. A
  two-dimensional symbol's data is the value serialised by `charEncoding` (pages 424, 611–612) and,
  for `flateCompress`, page 614's header 129, 1 before RFC 1951's Flate; a linear symbol takes the
  characters and refuses `flateCompress` (page 614: an error for a type that cannot carry bytes).
  Code 39's narrow bar is `moduleWidth`, else what fits `dataLength` characters (page 436) or the
  symbol to the widget (page 432), held to page 440's limits, else 0.25 mm (page 435); its bars are
  `moduleHeight`, else the widget's height less the legend, else 5 mm (pages 434–435, 614). Data
  Matrix's square modules and PDF417's columns are fitted to the widget (pages 437–438, 442–443).
  The node carries a `PlacedBarcode`: the rectangles, or a typed `BarcodeRefusal`.
- **The conversion** fills the rectangles in one path and reports a refusal in `Unpainted`, by
  name, which keeps `Remark` a static text (`flate2` and `xfa-barcode` join `xfa-form`'s
  dependencies; neither adds a package to the document process).

## Choices where the pages state nothing (CLAUDE.md principle 5)

1. **The symbol's corner**: the top-left of the region the widget's margin leaves; page 434's
   example shows a short symbol in the field's top part.
2. **The bars' colour**: the field's font colour, the colour page 734 gives its legend.
3. **Code 39's legend**: page 440 ticks no legend column for `code3of9`; the legend lies where
   `textLocation` says, an embedded place read as the plain one (page 616's permission, Code 39
   having no embedded region), centred on the symbol (page 431). `printCheckDigit` is not read: page
   440 ticks it for no type drawn here.
4. **Encodings**: UTF-16 and UCS-2 big-endian with no byte-order mark, as page 424 writes UTF-8
   with none; `none`, the ambient encoding, as UTF-8 on every system. The tables of Shift-JIS,
   Big-Five, GBK, GB-18030, GB-2312, KSC-5601 and the other ISO 8859 parts are not held, and each
   is refused by name, as is `fontSpecific`.
5. **No legend on a two-dimensional symbol**: neither ISO/IEC 15438 nor Data Matrix defines one, and
   page 430 says most two-dimensional types support none.
6. **PDF417's row height**: page 614's 5 mm default is not applied; pages 432–433 fit the rows to
   the field and page 437 makes such a height a function of the width. A row is `moduleHeight`, else
   the widget's height shared among the rows, never under three modules (clause 5.8.2). Without a
   stated module or matrix, the column count is the one whose symbol's shape is nearest the
   widget's (page 438: the processor "picks legal row and column counts").
7. **A field with no value** draws no symbol (page 182).

## What is left

A `signature` widget stays declined by name; `pdf417macro`, QR Code and every other identifier are
refused by `xfa-barcode` (ADR 2877).
