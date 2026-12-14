# 2884 — A CFF program restated in the layout Technical Note #5176 gives it

Lane 4, in `pdf-viewer-lane4`, branch `round-2884` from `main` at `7076595b7`. Round 2871's *Left* (1): the converter's
answer for `fonts/compact-font-programs-follow-their-format`.

**The answer (ADR 7277).** `pdf_font::cff::with_layout_followed` (`crates/pdf-font/src/cff_followed.rs`) restates
the two departures whose value the note's own default already gives: a Private DICT delta array with no operand
(Tables 6 and 23) is dropped, and a Font DICT locating no Private DICT is given the empty one sections 15 and 18
allow. It uses ADR 0808's rebuild (Top DICT in five-byte offsets, the rest shifted, `FDArray` and each Private DICT
with its Local Subr INDEX appended) and judges the result again. Every other departure is `NotFollowed`, naming it.
`crates/pdf-archive-convert/src/compact_layout.rs` answers per program *as this conversion writes it*: a program
`font_files` refiles as sfnt/`OTTO` is answered by the refiling, the embedding's as-read program is judged as written,
and the source's is judged with ADR 3426's reals restated. A restatement is written only where every glyph draws its
outline segment for segment (`Rewrite::CompactFontLayoutFollowed`). A refusal is `NotBuiltYetFrom` with the
departure as its `Cause::CffLayout`, which names the byte and the section.

**The eleven pdf.js files** (default profile, both parts). Restated: `issue1002`, `issue14048`, `issue3694_reduced`
(part 4: another row). As read, conforming: `issue9278`. Refiled: `issue4668`, `issue6782`, `issue7598`. Another row:
`issue9949`. Refused here by section: `bug1146106` (`FDSelect` past glyph 0, section 19), `bug1308536` (`FamilyName` in
a Private DICT, section 15); `bug866395`'s empty program is another row's. veraPDF `PASS`: `issue1002`, `issue14048`,
`issue3694_reduced`, `issue9278`, `issue4668` at 2b; `issue14048`, `issue9278` at 4.

**Tests.** Four in `pdf-font`'s `cff_followed_tests.rs`; the converter's `tests/archive/cff_layout_followed.rs`: a
shipped program's `StdHW` overwritten as two empty blues (restated, conforms, draws as before), an unended real (refused).

**Teaching.** Re-read whole, stamped: the PDF/A walk's stages and whole walk (unchanged); the glyph walk's stage 2
(a sentence: `cff_followed.rs` is off the drawing path) and whole walk (unchanged).

**Ledger.** §9.9 (`implemented`) gains both modules and five tests; the row leaves `archive_unconsidered.txt`; no owner
audit file edited; `expected-failures-current.json` unchanged (empty).

**Gates.** `final.sh` over `pdf-font` and its 32 reverse dependencies, stamps equal: fmt, clippy, bins, windows 0;
nextest 0 (9664 of 9664); audit-diff 0 (0/0); doc, fuzz 0; both archive corpora 0 (pdf.js: 2 refusals on the row per
profile, from 11); `pdf-model` corpus, `raster_golden`, `drawn_while_read` 0; conformance 100 (the placeholder, and
`repair_census`: new default sites). Fixed (an `if let`, ten `// not a repair:` markers), rerun on the final source: fmt,
clippy, `pdf-font` nextest, windows, `pdf-font` doc, conformance 0; conformance 0 again on this paragraph.

**Left, in order.** (1) `metadata/xmp-packets-describe-one-resource` and `…-use-only-the-rdf-xmp-presents`, not
started: read what `Xmp::rdf_serialisation` reports, restate only a spelling of one value. (2) A program the metrics
route restates from the as-read one is not re-judged before writing (the output's validation refuses). (3) Type 1.
