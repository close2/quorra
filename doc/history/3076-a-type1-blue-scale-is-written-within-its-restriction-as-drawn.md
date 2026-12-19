# 3076 — A Type 1 `BlueScale` is written within its restriction, as drawn

2026-12-19, `pdf-viewer-lane4`, `round-3076` (`main` at 79c5376c0), a normal round (lane 4). ADRs 8805 and 8806.

- **`BlueScale` (ADR 8805).** `pdf_font::type1::with_format_followed` writes a `BlueScale` past Adobe Type 1
  Font Format section 5.6's restriction as the largest six-place decimal within it, or adds the entry where
  the default is past it. A second structure pass follows, because the judge checks section 5.6 over integer
  zones only and `issue845r` needed it. `FormatFollowed::blue_scale_restated` carries the flag to the row,
  which takes `content-as-drawn` beside `counter-control-hint`. ADR 8023's singletons stay refused by name.
- **The drawing is unchanged.** A copy of each of the 8 sources changed in `BlueScale` alone, drawn against
  its source: all 553 pages byte-equal at 72 dpi, and three of them also at 300 dpi.
- **What converts.** `as-shown` and `as-if-printed` at 2b and 4: five of the eight, six under `as-if-printed`;
  `state-every-loss`: five; `no-data-loss` refuses all 8 (the loss is the row's). `issue845r` now stops on a
  `seac` departure and `3253-Article` on a real `/BlueShift`, both ADR 8023's kind. Before: all 8
  stopped on section 5.6. veraPDF 1.30.3: 32 of 32 outputs pass.
- **Tests.** Five in `type1_followed_tests.rs` and two in `tests/archive/type1_format_followed.rs` (they replace
  the refusal test); each of the 7 branches planted out fails its test.
- **Extension schemas (ADR 8806).** `named_types::form` reads values and items through `pdf_archive::unqualified`
  (now public). The 13 files' `desc:version` is a qualified text (ISO 16684-1 section 7.8), not a structure in two
  namespaces. Under `as-shown` and `as-if-printed` 9 of the 13 convert, the row gone from all 13; the other 4 stop
  on `forms/no-xfa-key`. UMURF and `carp2010-2` keep a real two-namespace structure under the stricter profiles.
  veraPDF: 63 of 63 pass. Test `a_qualified_text_is_text`; all three reads planted out.
- **Embedded-file row: proposed, priced** (`doc/todo/72` section 4): one sentence covers five causes, so the
  build starts by splitting them; no `pdf-font` change.
- **Walks.** `pdf-model`'s `raster_golden` held 974, moved 0; `corpus` passed. `drawn_while_read`'s pieces test
  failed once at load 75 on one pdf.js file whose resident image-raster byte count differed (no Type 1 font in
  it, no `pdf-font` path of this change); alone it passed. Archive corpora, refused at both parts, before then
  after: `as-if-printed` pdf.js 26 to 25, `corpora` 19 to 14; `state-every-loss` 57 to 56 and 48 to 44; `as-shown`
  55 to 54 and 55 to 51; `no-data-loss` unchanged (118).
- Ledger: no row changed. Teaching: `how-a-document-becomes-pdfa.md`'s The whole walk and Stages 1 to 4 re-read
  whole; Stage 2 names the `BlueScale` restatement (ADR 8805). All five stamped. Audit files: none.

**Gates.** `final.sh` on the final source (stamps equal at both ends), `-p` set `pdf-font`, `pdf-archive`,
`pdf-archive-convert` and their reverse dependencies (33 packages): fmt 0, clippy 0, bins 0, windows 0, nextest 0
(10297 passed, 85 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0, `pdf-model` corpus 0,
`raster_golden` 0 (held 974, moved 0), `drawn_while_read` 0, `pdf-archive` corpus 0, `archive_corpus` 0,
conformance 100: two failures, this paragraph's placeholder and the ledger's §9.9 row naming the refusal test
this round replaced (now the two tests that replace it). Conformance rerun on the record and the ledger alone: 563 passed.
