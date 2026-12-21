# 3134 — A program decoded only in part is not judged as its producer's layout

2026-12-21, `pdf-viewer-lane4`, `round-3134` off `round-3128` (5f3e4e706), stacked. ADR 9270 (9271 to 9277
unused); no question.

- **The five** `doc/corpora` refusals at `fonts/compact-font-programs-follow-their-format` (`020747`, `178360`,
  `477139`) and `fonts/sfnt-programs-follow-their-format` (`435321`, `498264`), all `govdocs1-error-pdfs`. A probe
  over this reader and both judges shows each judge reads its format right and every departure is real in the bytes
  judged, but each refusing program's `FlateDecode` data is damaged: it stops short, or its Adler-32 disowns it. The
  place named is where the data stops, not the producer's layout (ADRs 2619 and 2636's reading). `020747`'s program 112
  and `477139`'s 114 belong to a shown font whose face `font-programs-embedded` already writes; `compact_layout` still
  judged the source's bytes there, where `sfnt_format` had passed over `Substitutes::dropped` since ADR 7557. `435321`'s
  104 and `498264`'s 40 and 60 belong to fonts selected and never shown, so no face replaces them.
- **Decision** (ADR 9270): `compact_layout` passes over a dropped program. In both modules a source program whose
  stream decodes only in part, and that no face replaces, is refused by a sentence naming the damage
  (`DECODED_IN_PART`), not the byte as a departure. `pdf_archive::program_stream_stopping_short` is the stream-level
  half of `program_stopping_short`, so both rows ask the same question of the same bytes. Writing the front of such a
  program is not open: `damaged-data-as-decoded` would write it as a stream that decodes whole.
- **Proof.** `020747` and `477139` convert under `as-if-printed` at 2b and 4; veraPDF passes all four outputs and
  `435321`'s 2b. Rendered at 150 dpi against the source, `477139` differs on 3 of 29 pages, each inside one text box
  (page 1's is the substituted font's line: same glyphs, same places, anti-aliasing apart, delta up to 59), and
  `020747` on all 12; a crop of its page 2 shows the same glyphs in the same places, other rows' colour apart.
- **Corpus** (`archive_corpus` against round 3128's final run): `doc/corpora` under `as-if-printed` 460→462 converted
  at 2b, 470→472 at 4, refused at both 14→12; under `state-every-loss` 423→425, 431→433, 43→41: `020747` and
  `477139`. The CFF row is gone from every `doc/corpora` section; `178360` stays refused by its fence (a function
  stream no filter decodes), and `020747` and `477139` under `as-shown` and `no-data-loss` by theirs. The sfnt row
  keeps `498264` (and `435321` under those two), each now with the new sentence. pdf.js unchanged.
- Code: `pdf-archive`'s `table/fonts.rs`, `lib.rs`. `pdf-archive-convert`'s `compact_layout.rs` and `sfnt_format.rs`.
  Three tests, each failing on the unfixed source: two in `tests/archive/cff_layout_followed.rs`, one in
  `sfnt_format_followed.rs`. `doc/pdfa-remedies.md` (both rows), `doc/todo/66`. Ledger: §9.9 implemented →
  implemented, three tests added. Audit files: none. Teaching: the PDF/A walk's Stage 2, Stage 4 and The whole walk
  re-read whole, nothing to correct, stamped.
- Left: whether a font selected and never shown may lose its damaged program (`435321`, `498264`) is a loss for the
  owner to grant, not asked here; the next refusing site rows of `doc/todo/66`, not started.

**Gates.** `final.sh` over `pdf-archive`, `pdf-archive-convert` and their 17 reverse dependencies on `round-3128`
(stacked, not brought to the moved main), both stamps `de213d58a214c6d7`: fmt, clippy, bins, windows 0; nextest 0
(5 388 of 5 388, 51 skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; `pdf-model`'s corpus,
raster_golden, drawn_while_read 0; the validator's corpus 0; archive_corpus 0; conformance (records left out) 0
(563 of 563); then `records` alone, after this paragraph was written: 0.
