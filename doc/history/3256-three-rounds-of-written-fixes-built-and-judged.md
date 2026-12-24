# 3256 — Three rounds of written fixes, built and judged

2026-12-23, `pdf-viewer-lane3`, `round-3256` off `bc15e90fd`. Rounds 3249 (drawing and colour), 3250 (forms, scripts, media) and 3251
(signatures, syntax, transforms) wrote fixes they could test only in part; this round compiled, read, mended and gated them together.

- **Taken in.** Reviews [3249](../reviews/3249-drawing-and-colour-read-and-fixed.md),
  [3250](../reviews/3250-forms-scripts-and-media-read-and-fixed.md) and
  [3251](../reviews/3251-signatures-syntax-and-transforms-read-and-fixed.md); ADRs 9877 to 9895 and 9897 to 9900.
- **Dropped.** 3251's versions of 3237-C03 and 3207-S02 (its ADR 9896): 3249's ADRs 9879 and 9880 cover the same cases.
- **Held out.** 3198-R13, a rectangle's far corner taken from the file's numbers: it alone moves 67 lines of `raster_golden`. Q2757 has
  the pictures and the patch.
- **Mended.** `min_stretch` of a non-finite matrix; the xref chain's total, which now counts decoded bytes; a reader of references in
  the redaction that took a sign before the digits; a unit test of 3198-R10 that was green on the old code; two cost tests that made more edits than ADR 9885
  allows a run.
- **3254-C02.** An edit of a page is of one listing of it (ADR 9917), failing test first.
- **A2708, A2721.** Their patches are applied, ADRs 9685, 9691 and 9728 accepted, and exactly the 15 golden lines they name taken.
- **The `raster-gpu --lib` crash** is the test harness: 32 threads each make a device and reserve 19 GiB between them, past the 12 GiB
  data limit. No program a person runs meets it (`doc/environment.md`).
- **Censuses.** 1345 signed files answer the same on the base and here, all 6513 lines, so no honest signature reads as changed. Of 1477
  held documents, 22 paint a tiling pattern on their first eight pages; redacting half of each met no new refusal.

**Gates.** fmt, clippy, bins, Windows lint, nextest (14 522 passed), GPU suites (1109 passed), engine tests, rustdoc, fuzz check: all 0.
rustdoc was 101 for one link in a comment; after that one line fmt, clippy and rustdoc ran again, 0. conformance 100: 590 of 591, the one
red being teaching stages that files of earlier rounds made stale; the nine this change alone made stale are re-read and stamped. Walks,
all 0: raster_golden (974 held, 0 moved), drawn_while_read, corpus, oracle, merge, pages, optimize, writer, split, foreign, both
pdf_ua_claim, script_column, both script_corpus, write_corpus, turn_path (counted rows, 12 of 12 inside), launch_path. records alone 0.
