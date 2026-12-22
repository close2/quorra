# 3182 — A survey cut short says so, and a font row reads what is unstated

2026-12-22, `pdf-viewer-lane5`, `round-3182` off `round-3164` (00a7464f4, which main does not hold). ADRs 9583 to 9590.

- **Review 3171, F1** (G01, G02, G03, G04, G12, T04, T08, T09), all fixed: the survey's bounds are cuts the report
  prints, forms are followed 64 deep and a nested walk is charged for its length (9583); a nested stream is judged
  in each state it is begun in, an image in the blending space in force (9584); mode 3 excuses a string (9585); a
  direct property list's `ActualText` (9587); a stencil mask's paint (9588); a nested group's licence (9589).
- **F2** (T01, T02, T03, T05, T06, T07, T10, T11, T12, T13), fixed (9586, 9590) but for T12's two converter comments.
  ISO 14289's check shares T05, T06, T07 and T11's registry through `pdf-font`'s `stated`.
- **Reproduced**: `survey_starts_and_bounds` on the base's own source fails 21 of its 22; the one that passes there
  is the control that a form is not walked again for what it does not read.
- **The validator over 4 385 files, before and after at 2a and 4.** Now conform at 4: veraPDF's
  `6-2-4-3-t04-pass-d`, `6-2-4-3-t04-pass-f`, `6-2-4-4-t01-pass-g`. A row no longer failed: `issue19360.pdf`
  (part 4, 6.2.4.3). Rows newly failed: `issue5010.pdf` (6.2.11.7.2), `issue5039.pdf` and
  `poppler-90-0-fuzzed.pdf` (5.1, 6.2.10.5), `bug946506.pdf` and `issue13107_reduced.pdf` (6.2.11.2, 6.2.10.2). No
  file, and none of `doc/specs`, reaches a bound of the survey.
- **The corpora.** The validator's gate: the same table. The converter's: the three veraPDF files are copied as
  conforming; `issue5039.pdf` and `poppler-90-0-fuzzed.pdf` are refused on the Type 3 row too; `issue2099-1.pdf`'s
  output still states no `/Flags`; `bug1755507.pdf` and `issue9017_reduced.pdf` owe `grey-as-the-press-black` for a
  stencil's grey.
- **Left**, for the converter's round: a `/Flags` for a written descriptor, a width operator for a glyph procedure
  stating none, T12's comments over the wrong constants in `decision/fonts.rs`. For the survey: a form showing
  text without a `Tf` of its own looks the inherited font's name up in its own resources, not the parent's font.
- Code: `pdf-archive`'s `repairs.rs`, `survey.rs`, `survey/`, `table/fonts.rs`, `table/graphics.rs`; `pdf-font`'s
  `stated.rs`; `pdf-model`'s `pdfua/fonts.rs`, `content/reader.rs` (`offset` public). Ledger: §8.9.6.2, §8.10.1,
  §9.6.4, §9.7.3, §9.7.5.4, §9.8.1, §14.7.5.4 notes extended, `implemented`. Audit files: none. Teaching: page walk
  Stages 2 and 3 re-read, unchanged; PDF/A walk Stage 2 says what a survey's cut is; stamped.

**Gates.** `final.sh` over 33 crates: fmt, clippy, bins, windows 0; nextest 0 (10 503 of 10 503, 85 skipped);
audit-diff 0; doc 101, one comment's link to a private item, corrected, then 0; conformance, fuzz, gates bins 0;
`pdf-model`'s corpus, raster_golden and drawn_while_read 0; the validator's corpus 0 and archive_corpus 0. After that
comment, on stamp `619a530824208de0`: fmt, clippy 0; nextest over `pdf-model`, `pdf-archive` and
`pdf-archive-convert` 0 (5 735 of 5 735); conformance 0 (563 of 563, records left out). Then `records` alone: 0.
