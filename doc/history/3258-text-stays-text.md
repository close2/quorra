# 3258 — Text stays text where a font cannot be archived, and numbering that is kept

2026-12-24, `pdf-viewer-lane5`, `round-3258` off `5072dd58a`. ADRs 9901 to 9903, drafted by round 3253, and 9921 to 9924. Findings 3254-C01,
C03, C04, 3260-C03, 3262-C07 to C15.

- **A font no rewrite can archive is redrawn before its page is pictured.** Rewrite, then outlines, then the picture. The glyphs the
  document shows are written as a new CID-keyed program with the advances the page uses; its pages are drawn before and after, and a
  difference leaves the font as it was. `program-redrawn` admits it (ADR 9901 to 9903, 9921).
- **A stand-in's outlines are not the file's (ADR 9922).** `no-data-loss` stops there: the shapes would be a face this machine chose.
- **What reviewing the draft found.** Replaced objects stayed in the file; an old program came back at the price of a picture; a font was
  redrawn on a page pictured anyway; pictures taken for other font rows were not seen; a second conversion refused in silence; one row's
  answer admitted the loss for the whole document; a numbered object was reported as the source's. Each has its test.
- **Numbering (3254-C04).** A requirement the source failed and the numbered reading meets keeps the source's judgement (ADR 9924, over
  ADR 9853's third point). `/F 2.0` and every other integer written as a real is read by its value (3254-C01, 3260-C03). Inherited page
  entries are looked for as deep as the reader looks (3254-C03).
- **Pictures (3262-C07, C08, C10).** At most eight pictures are weighed for giving back and the report says how many were not (ADR 9923).
  A row the marks' picture leaves says why. A layer of an annotation drawn into a picture is named.
- **Profiles (3262-C09, C11 to C15).** A `preserve` step resolves with its row's placement; the profiles' texts say what the program does.
- **Red first.** With the fixes undone in three sets, 26, 4 and 1 tests fail, the vertical font's among them. Not seen red: the text tests
  of C11, C12, C13 and C15, `one_font_written_in_two_pages_becomes_one_object`, `a_row_no_picture_answered_says_why…`,
  `a_fault_in_an_object_two_pages_use…` and `a_font_on_a_page_that_is_a_picture_anyway`: they guard what already held.
- **Against the base.** 4485 documents, eight profiles, 2b, 2u, 2a, 4 and 4f, 179400 conversions: none is lost, 629 are gained over 131
  documents, 153 at `at-least-a-scan` take fewer pictures and none takes more. The most gained are at 2u, where a picture may not answer.
- **veraPDF.** 777 outputs, gained or redrawn, each at its own level: 775 pass. The two that fail are `AIAA-2005-6173-712.pdf` under
  `no-data-loss` at 2b and 4, for the width of a hyphen in a substituted Helvetica; the base's own `as-shown` output fails with the same
  eight findings.
- **Cost.** A clean file is converted once, 0.4 % more instructions. Of the forty largest held ones with
  a font redrawn, at `at-least-a-scan`, the dearest is `303226.pdf`, 215 G to 234 G; the most added is `3253-Article…`, 92 G to 205 G, and
  the highest ratio `hesr13613…`, 4.7 G to 17.1 G. Redrawing takes 18 conversions at most.
- **The walk.** `archive_corpus` asked that no stated width change, and failed on the first font redrawn: `6-1-13-t10-fail-a.pdf`, a
  picture before and text now. It leaves out the fonts the report says were redrawn, whose place on the page the drawing holds.
- **Left.** The veraPDF finding above. `pdf-syntax/src/linearize.rs` still bounds inheritance at 256, which its ratchet lets change
  only with an ADR. `fenced.rs` reads `HalftoneType` by spelling and takes no picture for a page dictionary's fault; lane 3 holds that
  file. Fonts inside derived or attached files are not redrawn. Four stages of `how-a-document-becomes-pdfa.md` were not re-read.

**Gates.** fmt, clippy, bins, the Windows lint, the engine stage and fuzz exit 0; nextest 0 over 33 crates (11624 passed). After it only a doc
comment and the `archive_corpus` test changed: fmt, clippy of the converter and rustdoc of the 33 crates exit 0 on that source.
Conformance exits 100, one test red: teaching stages stale before this round, 32 of them. The seven walks (`archive_corpus`, the
validator's, both `pdf_ua_claim`, `pdf-model`'s corpus, `drawn_while_read`, `raster_golden`) exit 0; no floor or baseline moved.
