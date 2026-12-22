# 3191 — A graph a file states is walked as a graph

2026-12-22, `pdf-viewer-lane4`, `round-3191` off the landing branch (6ce3a7e5f). ADRs 9621 to 9625, no question.

- **3184-N01, fixed** (ADR 9621): the validator's reading of lent names remembers a direct value by where it is
  written, the object and the entries down to it. The soft mask overflowed the stack on the old code. The test of two
  direct fonts passes on the old code too: it guards against remembering too much.
- **3176-S1, fixed** (ADR 9621): a shading's functions are counted in a loop before they are built, and a tree past
  the reader's budget or depth, or an array where a function is asked for, refuses the page. It overflowed before.
- **3176-S2, fixed** (ADR 9622): five walks had a depth and no count, and one more had neither a set nor a count
  (a structure element's own arrays, which overflowed). Each now remembers objects, pairs of objects, or spends a
  budget and refuses. The font copy existed twice; the converter uses `pdf-font`'s now. `prune` was done already.
- **3185-K05, K06, K07, fixed** (ADR 9623): a `Screen` annotation's payload is its rendition; describing attributes go
  from an array or a stream reached by reference, and one the class map gives is named. The check for runs of spaces
  found a third, and a fourth stood in `update.rs`.
- **3168-R07, fixed by refusal** (ADR 9624): a page whose own file hides part of it is not appended with that part
  shown; a hidden annotation is left off. Importing the file's optional content configuration is not built.
- **3168-R09, R17, R21, fixed** (ADR 9625): `/Info` is read by the bytes of its keys, each value as Table 349 types it,
  and a restated packet drops the old `/DL`.
- **On the old code** each new test failed, by overflow, by the clock or by its assertion, but for the guard above and
  the font copy's, whose type is new.
- **Left**: `undrawn.rs` asks what each drawing operator reaches, which is polynomial and has no count.
- Teaching: no stage's text names what changed; the stages stale at the base are stale still, and none was stamped.
- **The corpora**: the validator's moved no line. The converter's refuses five files it used to convert when the
  operator has not answered `unreadable`, all by R17: `calrgb.pdf` (`/Trapped` is a string), `poppler-742-0-fuzzed.pdf`,
  `0000490.pdf`, `PDFBOX-3042-003177-p2.pdf` and `S2053273314007578.pdf` (text its encoding does not define; in the
  third and fourth it is one trailing zero byte). Converted under `state-every-loss`: 433 to 430 and, for pdf.js,
  904 to 902; under `no-data-loss`: 352 to 350 and 760 to 759.

**Gates.** One run on the final source. Exit 0: fmt, clippy, bins, windows, nextest over `pdf-font`, `pdf-archive`,
`pdf-archive-convert`, `pdf-transform` and every dependent (10708 passed), audit (failed 0, expected 0), doc, fuzz, both
archive corpora, `corpus`, `raster_golden`, `drawn_while_read`. Conformance exit 100: 571 of 572 passed, and the one
failure is the teaching stamps, with the same stages as before the first edit. This paragraph was written after them and
`records` run over it.
