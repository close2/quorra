# 2971 — Hint replacement's `OtherSubrs` written, and a `seac` pair's advances restated together

2026-12-16, `pdf-viewer-lane4`, `round-2971` (`main` at 58f86bba8), a normal round (lane 4). ADRs 7973, 7974.

- **The Type 1 row, re-derived** from `archive_corpus` on round 2963's final source (`main`'s Type 1 code):
  pdf.js 13, `doc/corpora` 8 at every sweep. By cause: `BlueScale` past section 5.6, 7;
  `OtherSubrs` called with none defined, 2 (`bug860632`, `issue4630`); a Flex joining point off the extreme,
  8.3 (`issue3207r`); a `seac` after another `hsbw`, 6.4 (`bug1157493`); nine singletons as ADR 7910 lists them.
- **ADR 7973.** Both `OtherSubrs` programs hold `Subrs` 0 to 3 as section 8.4 gives them and call entry 3 only,
  through `Subrs` 4. Chapter 8 has every interpreter read entries 0 to 3 by their meaning and asks a program
  using them to include some PostScript implementation: `[{} {} {} {pop 3}]` is written (Appendix 3's null
  procedures where Flex is unused, section 8.1's entry 3 for an interpreter that does not discard hints), as
  ADR 7325 writes a given entry; Appendix 3's own code is Adobe's, licensed on a condition a converter cannot
  know. A program calling Flex with none stays refused by name (`Judged::flex`). `issue3207r`'s `/N` states a
  Flex whose joining point (−4) is not at the extreme (−5): moving it moves the outline, dropping Flex drops
  section 8.3's small-size flattening; refused by name, unchanged.
- **ADR 7974.** `bug1157493`'s program states `74 600 hsbw` for `/eacute` and `/e` alike: the metrics route
  restated `/eacute`'s advance in one font's copy and kept `/e`'s. Where one glyph of a `seac` pair is
  restated, the other gets the same advance when its font shows no code of it (`pdf_font::type1::seac_bases`,
  `fonts.rs::with_seac_partners`). The file passes the row; where `model/restore-with-nothing-saved` is not
  authorised it stops on `conformance/adheres-to-the-base-standard` (§8.4.2), another row's.
- **Probes.** `bug860632` converts; `issue4630` with `counter-control-hint` (ADR 7445); `bug1157493` under
  `as-if-printed`. veraPDF passes all six outputs (both parts); each page 1 renders 0 pixels from its source's.
- **Corpus** (against round 2963's final run, sorted): pdf.js's Type 1 row 10 where 13 (`bug860632`,
  `issue4630`, `bug1157493` leave it); `counter-control-hint` unauthorised 22 where 21 (`issue4630`); converted
  `as-if-printed` 902→905 (2b), 915→918 (4), `as-shown` 874→877, 887→890, `state-every-loss` 853→856,
  878→881, `no-data-loss` 716→717, 744→745; either-part lines likewise. `doc/corpora` and the veraPDF
  corpus's sweeps: no change.
- Tests: three, in `type1_followed_tests.rs` and `type1_widths_tests.rs`. Converter sentences (`type1_format.rs`,
  `rewrite.rs`) name the array. Ledger: §9.9 note and tests, implemented → implemented. Teaching: the PDF/A walk's
  Stage 3 and The whole walk, the glyph walk's The whole walk re-read, nothing to correct; its Stage 2 re-read,
  the `type1_followed.rs` sentence corrected (entries written, ADRs 7910, 7973); all four stamped. Audit files: none.
- Left: the `BlueScale` group (a hint value, refused); the singletons; `bug1157493`'s next row.

**Gates.** `final.sh` (both stamps 573c4525de2d68a0), `-p` set `pdf-font` and its 32 reverse dependencies:
fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9 990 of 9 990, 85 skipped), audit-diff 0 (failed 0, expected 0),
doc 0, fuzz 0, gates bins 0, `pdf-model`'s corpus 0, raster_golden 0, drawn_while_read 0, the validator's corpus 0
and unchanged, the converter's corpus 0 with the lines above changed. Conformance 100: this paragraph's placeholder,
and the repair census naming four `.ok()`/`filter_map` sites in `seac_bases` with no class; each given its
`// not a repair:` reason (comments only), then fmt, clippy of `pdf-font` and conformance rerun alone: fmt 0, clippy 0, conformance 0 (555 of 555).
