# 3031 — An inline image's LZW data is written as Flate inside its `BI` … `EI`

2026-12-18, `pdf-viewer-lane4`, `round-3031` (`main` at bb427b064), a normal round (lane 4). ADR 8453.

- **The argument (ADR 8453).** ISO 32000-2 §8.9.7 has the bytes after `ID` "treated the same as a
  stream object's data" and lists `FlateDecode` for an inline image, so re-encoding LZW data as
  Flate changes the file's statement of how the samples are stored and no mark: the authoring
  line's test answers no, as for A50, A978 and ADRs 1176, 3533, 8302. A closed exception to ADR
  0816's fence: inside one image only `/F`, `/DP`, a stated `/L` and the data change. Never another
  key, the operators, a byte outside the image, an image read with a repair, LZW behind an image
  codec, `Crypt`, an unlisted name, or data that would hold `EI` between white-space.
- **Built.** `inline_filters.rs` reads each `BI` as `inline_smoothing` does, re-encodes through
  `reencoded_through_flate` (the stream route's), edits the four spans, and reads the stream back
  through `inline_image::scan`, every image's decoded bytes compared. `Rewrite::InlineFlateInsteadOfLzw`
  is `Mechanical`; the row leaves `refused_by_name`, its `LZWDecode` shape is answered, and a place
  naming another filter keeps the fence's sentence, asked or not (the first gate run's
  `archive_corpus` showed `/Lzw` under `as-if-printed` at 4 read "none was prepared"). Under `as-if-printed` the photograph still
  answers first at 2b and 4; at 2u it is now written (`content_stream_photographs` updated).
- **Tests.** Six unit tests (samples equal, bytes outside the image kept, `/EarlyChange` and a PNG
  predictor spent, `/L` restated, another filter untouched, LZW behind a codec refused) and
  `tests/archive/inline_lzw_as_flate.rs` (2b, 2u, 4: plain, predictor, `[/AHx /LZW]` in a form,
  each output decoded and compared; `Crypt` refused). veraPDF: the nine fixture outputs compliant.
- **Witnesses** (`quorra-transform archive --profile as-shown`, at 2b and 4): before, all 7 refused
  at the fence; after, 6 convert at both (the four LZW spellings and Isartor's `6-1-10-t01-fail-b`),
  all 12 outputs veraPDF-compliant; `6-1-9-t01-fail-c` (`/Lzw`) stays refused, named.
- Ledger §8.9.7: implemented → implemented (code, two tests, the sentence). Teaching: pdfa *The
  whole walk*, *Stages 1–5* re-read whole; Stage 2's `TheFence` sentence and Stage 3's first shape
  name ADR 8453; stamped. Audit files: none. `doc/todo/72` §2, `pdf-a-conversion-limits.md` §5.2,
  `pdf-a-mitigations.md` and `pdfa-remedies.md` updated.
- Left: `Crypt` and unlisted names (fenced); `doc/pdfa-remedies.md`'s R03 row still says refused
  though A978 built it.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies, run again on the
final source after that fix: fmt, clippy, bins, windows, fuzz, nextest (3671 passed), audit-diff
(failed 0, expected 0), doc, conformance, gates bins, raster_golden, the archive validator corpus
and `archive_corpus`: each 0. The stamps are equal at the run's start and end.
