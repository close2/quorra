# 3110 — A test names what it pins

2026-12-20, `pdf-viewer-lane5`, branch `round-3110` on `main` `bc16cdb7d`. ADR 9078 (9079 to 9085
unused); Q2610. Lane 5. Review 2311's findings D04, T04, T08 and T09, each checked against `main` first.

- **D04 held, and was corrected at ten sites.** Each test that pinned a documented choice now says what
  the clause states and that the value is the choice's, naming the ADR: area-averaged reduction (0025),
  sub-pixel coverage proportional to area (2812), the grid-fit tie (3729), the dash bound's coverage
  (3334), word-gap thresholds (1502, 1515: the module sentence now separates the steps, which follow
  from §9.4.4's `tx`, from the threshold, which does not), the press's corners (6517), rich text's bold
  weight, generic families and line height (1634), the FDF refusal, and the page's rounding to pixels
  (0064, in `backend.rs` and the photographed-page test).
- **T04 held in spirit and its premise had moved.** `[52,62,79]` is gone: ADR 6517 replaced the corner
  table and the value is `[51,58,74,255]`, bare in eleven places and still `(52,62,79)` in one comment.
  It is now `pattern_tint_context::BLACK_GENERATED_PAIR`, whose comment gives §10.4.2.4's step and says
  the step from inks to pixel is the shipped press, not §10.4.2.5; a new test recomputes it.
- **T08 corrected at six of seven sites.** The nested-square fill is exact (every edge on a whole device
  unit): 1e-6, not 40. The anti-aliased step pixel is 127.5, so `127..=128` at both sites, not
  `96..=160`, for the radial as for the axial and the mesh. The three black-point tests assert
  `expected(DARK)` (profile A's last grid point, a grey of 89) where they asserted `> 60`. All passed
  at the tight bands; no value was changed to make one pass.
- **T09 corrected at four of seven sites.** The note's `/DS` is asserted on the picture; the Type 3
  glyph's refusal asserts the colour the document stated; `names_a_family` states its seven names and
  nine near-misses and loses its dead `let _`; the empty-document graphics test fails if it visited no
  row. The graphics test's name was kept: it says what it checks.
- **Left (Q2610).** `text_clip_pixels_spec_audit.rs` (T08), `need_appearances_all_visible_widgets_spec_audit.rs`
  and two tests of `silent_repairs_spec_audit.rs` (T09) are the owner's audit files, and a round does
  not edit them. The queue lines say so.
- **Teaching walks re-read whole and stamped:** `how-a-page-lands-on-the-screen` Stages 2, 3, 4 and the
  whole walk, `how-a-document-becomes-pdfa` Stage 2, `how-a-glyph-reaches-the-screen` Stage 3; no
  claim in them rested on what changed, so none was rewritten.

**Gates.** `final.sh` over the six crates changed and every reverse dependency of them (43 packages),
one run, the stamp equal at its start and its end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(13368 passed, 93 skipped, none failed), rustdoc 0, conformance 0 without `records` (562 of 562). The
audit difference against `expected-failures-current.json` is `failed 0, expected 0`; the manifest names
nothing in these crates, so it needed no edit. The teaching stamp check passed after the six stamps.
`raster_golden.tsv` untouched; no production code. Not run: fuzz (no public type changed) and `pdf-model`'s `corpus`, `raster_golden` and
`drawn_while_read` (the brief's gates are the fast ones; that crate's one non-test change is a
comment). Then `records` alone, on this paragraph: exit 0.
