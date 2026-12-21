# 3160 — Icons, point arrays, the readback and two masks, each said as read

2026-12-21, `pdf-viewer-lane5`, branch `round-3160` off `main` `81b06b9bf`. ADRs 9479 and 9482 to
9485 (9480, 9481 and 9486 unused); no question. Lane 5, the audit queue from the back: § Q075's lows of
reviews 2367, 2368 and 2369, each re-checked and found still open on `main`.

- **2367-E03, E07** (ADR 9479): Table 166's `/C` is filled behind a file attachment's and a sound
  annotation's icon, through one `icon_background` shared with the text annotation's; `text_icon`'s
  comment no longer calls those two refused. **E06**: `pairs` logs `ANNOTATION_ENTRY_UNUSABLE` for
  a point array cut short or odd, and `text_markup` for a partial quadrilateral.
- **2368-X12** (ADR 9482): a line break is a step across of half the larger of the two shows'
  sizes, the last one carried on the page. **X09** (ADR 9485): a copy spells U+FB00 to U+FB06
  as their letters.
- **2369-G02**, colour-key half (ADR 9483): a `JPXDecode` image with no `/ColorSpace` keys on its
  codestream's colour channels. **G03** (ADR 9484): a soft mask with no `/ColorSpace` is read as
  its values, the departure named. **G05**: `ycck_to_cmyk`'s comment states the convention once;
  the choice of output space is explained where `decode_to` makes it.
- **Left open**: **X08** (tiling-cell text) — rewinding the cell's reading, as a group's second
  run is, also took the cell's `/MCAF` association, which the owner's `nested_mcaf_spec_audit::
  mcaf_inside_tiling_cell_is_reported_alongside_unmarked_page_text` requires; held out. A rewind of
  the text alone, with the spans the cell recorded clamped to it, is owed. **X07** (fake bold) — deduplicating a repeated show means cutting its text while
  keeping its quads, inside the inlined show path the launch rows measure; a round of its own.
  **X10** (text outside the crop box) — the interpreter's text layer has no crop box to test
  against; it needs one carried in, and the choice made. **G02**'s `/Matte` half —
  `soft_mask_entry` holds the parent's dictionary, not its stream, so its codestream is out of
  reach until the stream is carried there.
- **Tests**, each failing first on `main`'s code: in `pdf-model`, `a_file_attachment_or_sound_icon_
  paints_its_c_background`, `a_quadpoints_array_with_a_bad_entry_is_reported`, `a_superscript_set_
  smaller_is_no_line_break`, `a_colour_key_over_a_jpeg_2000_image_stating_no_colour_space_is_applied`
  and `a_soft_mask_stating_no_colour_space_is_read_as_its_values`; in `viewer-core`, `a_latin_
  ligature_is_copied_as_the_letters_it_is_found_as`. G05 is comment-only; the ledger is untouched.
- **Teaching**: re-read whole the page walk's 1 and 3, the form walk's 2, 3, 5, 6 and whole, the
  text walk's 1 to 5 and whole, the PDF/A walk's 3 and the glyph walk's 3; the text walk's 1 now
  states the larger-size line rule and its 5 the ligature spelling. All stamped.
**Gates.** `final.sh` on `81b06b9bf` plus this tree, 38 crates (`pdf-model`, `pdf-sandbox`,
`viewer-core` and every reverse dependency), with `pdf-model`'s gates-profile stages: fmt 0, clippy
0, bins 0, Windows lint 0, nextest 0 (10 295 run, none failed; the manifest's difference is none),
doc 0, conformance 0 (566 passed), fuzz 0, corpus 0, raster_golden 0 (no page moved), drawn_while_read
0. A first run had nextest 100 (X08's rewind, held out) and conformance 100 (a quotation cited under
§12.5.6.4, now §12.5.2); `records` was run alone after this paragraph: 0.
