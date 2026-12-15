# 2946 — The document readers fuzzed, and a written text icon placed where the viewer draws it

2026-12-15, `pdf-viewer-lane6`, `round-2946` on `ad60f9c90`. ADRs 7773–7778 (7779, 7780, Q2447 unused); queue Q034.

- **2366-Z01** (ADR 7775): target `to_unicode`: `ToUnicode::parse`, then `parse_on` over itself, each
  one-byte code and each two-byte code the input spells looked up, no code's text longer than the
  stream. `seed_streams.py` follows `/ToUnicode n g R` to the stream (eight a document, to 4 MiB).
- **2366-Z02** (ADR 7776): target `rich_text`, through a document rather than a seam: markup and style
  (split at the first NUL) as a rich text field's `/V` and `/DS` and a free text note's `/RC` and
  `/DS`. The subsequence property needs the private runs and is not asserted. Seeds: the tests'.
- **2366-Z03** (ADR 7777): targets `signed_document` (every signature's readers, locks, permissions,
  the store) and `timestamp_token` (each `TSTInfo` slice is part of the input). "Every `/ByteRange`
  lies inside the file" is answered: the reader returns the file's statement; `coverage` judges it.
- **2366-Z04** (ADR 7778): target `open`: `Viewer` handed the file, then labels (each equal to
  `PageLabels::read`'s, a portfolio excepted), outline, name trees, articles, properties, signatures.
- **2366-Z05** (ADR 7774): `document`, `object`, `crypt`, `serialize`, `linearize` open under
  `Limits::DEFAULT` at `-rss_limit_mb=4096`; `every_fuzz_target_opens_under_the_products_limits`.
- **2367-E02** (ADR 7773): `for_annotation_in` constructs a `Text` note over `anchored_icon`'s square,
  `/BBox` `/Rect`; a `/Rect` of no area is `owed`. `appearance::text_icon_tests` holds both.
- **Seeds**: `fuzz/corpus` is this worktree's own directory (no link, no corpus for the ten anywhere);
  `rich_text`, `signed_document` by `fuzz/seeds.sh`, the rest by their seeders over `doc/corpora` and
  pdf.js (1 477 files): the `corpus-cache` census did not fit (`to_unicode` 31% in 30 minutes).
- **Runs** (`tools/fuzz.sh`, edges beyond the seeds): `rich_text` 180 s +2548, `to_unicode` +262,
  `timestamp_token` +367, `signed_document` +1990, `open` +3881; `document`, `object`, `crypt`,
  `serialize`, `linearize` 90 s each. Two crashes, both a target's property wrong and the product
  right, each file kept as a seed: `open` met a portfolio whose initial document labels its page `1`
  (§12.3.5.1; the comparison now skips a `/Collection`), and the gate's `to_unicode` run an unclosed
  `(` destination, UTF-16 read to three bytes of UTF-8 per two (bound now 3x the stream, ADR 7775;
  rerun 180 s +25, exit 0). Slow units otherwise, e.g. a nine-deep `RunLengthDecode` chain decoding
  to the 1 GiB bound (12 s under ASan): the budget at work, not filed.
- **Teaching** re-read whole, unchanged, stamped: form-field walk (whole, 5, 6), PDF/A Stage 3. Ledger:
  §12.5.6.4 stays `implemented`. **Found, not fixed**: on `main` four fuzz targets are not `cargo
  fmt`-clean and `sfnt_conformance`, `type1_conformance` fail clippy; left to their lane.

**Gates.** `final.sh` (the -p set is `pdf-model` and its 31 reverse dependencies, plus conformance's clippy, the
fuzz stages and the walks): fmt 0, clippy 0, clippy_conformance 0, bins 0, windows 0, nextest 0 (9250 run, 9250
passed; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, fuzz_fmt 0, fuzz_clippy 0, the ten short runs 0
but to_unicode 1 (above), corpus 0, raster_golden 0, drawn_while_read 0. conf's four: a §12.7.3.4 citation ISO
32000-2 lacks, a default with no `not a repair` mark, stale stamps, this placeholder; all mended (comments, two fuzz
properties, stamps), then clippy and conformance rerun on the final source: fmt 0, clippy 0, fuzz clippy 0, conformance 0 (only this sentence changed after).
