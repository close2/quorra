# 2871 — A bare CFF program's layout judged against Technical Note #5176

Lane 5, in `pdf-viewer-lane5`, branch `round-2871` from `main` at `e56777164`. Round 2863's *Left* (5), the CFF half.

**The reader (ADR 7173).** `pdf_font::cff::conformance::judge` (`crates/pdf-font/src/cff_conformance.rs`) reads a bare
CFF program whole and names each departure from #5176 as a typed `Fault` with its section: the header (6), every INDEX
(5), one Top DICT per name (7, 8) and §9.9's one font, each DICT's bytes, operators and operand kinds (4, Appendix H,
Tables 6, 9, 10, 23), SIDs (10), required entries and CID-keyed structure (9, 15, 17, 18), glyph 0 (11, 14), charset
(13), encoding (12), the blues' order (15) and `FDSelect` (19). Not judged: the Type 2 charstrings (#5177, the
interpreter ADR 6439 budgets), the note's *should*s, and a supplement over a predefined Expert charset. It shares only
`index_offset` and `small_operand` with the drawing readers, never their tolerance. At most 64 departures are listed.

**The row.** New `fonts/compact-font-programs-follow-their-format` (both parts, `Implemented`), one finding per program
at its stream; an empty program stays `fonts/font-programs-embedded`'s. The umbrella row stays `Unchecked` because
`Check` has no partial state and `unjudged` holds only unchecked rows; its reason narrows to sfnt, Type 1 and the
charstrings, and its population now says a bare CFF's charstrings are what went unjudged. Coverage and editions carry
the row; `archive_unconsidered.txt` names it for lane 4. A fuzz target, `cff_conformance`, seeded as `cff_write`.

**Evidence.** A census over the 4 391 documents here: 934 bare CFF programs, 889 follow the layout, 45 depart (most
in the govdocs1 and JHOVE error sets; the rest in ADR 7173). The validator's corpus is unchanged against round 2863's
run. The converter's pdf.js corpus refuses 11 more files per PDF/A-2b profile (10 or 11 at part 4) on the new row,
files it wrote before under a claim their CFF programs did not meet; its other corpora are unchanged.

**Type 1.** Not started: its plan is ADR 7173's consequences.

**Teaching.** Re-read whole and stamped: the glyph walk's stage 2 (one sentence added: the validator is off the
drawing path) and the whole walk (unchanged).

**Ledger.** §9.9 (`implemented`) gains the reader and two tests. PDF/A: one new `Implemented` row; the umbrella stays
`Unchecked`. No owner audit file edited; `expected-failures-current.json` unchanged (empty).

**Gates.** `final.sh` over `pdf-font`'s 33 reverse dependencies and itself, one run, stamps equal: fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (9623 of 9623), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, the validator's corpus 0, the
converter's corpus 0, `pdf-model` corpus 0, `raster_golden` 0, `drawn_while_read` 0; conformance 100 on this paragraph's
placeholder alone, rerun 0 on this record.

**Left, in order.** (1) Lane 4's answer for the new row (re-judging a restated program, since a program the reals
restatement repairs is still refused here until then). (2) The Type 1 validator, ADR 7173's plan. (3) The Type 2
charstring interpreter under #5177 and a budget. (4) Round 2863's `OpenType` `CFF ` `.notdef` and XMP value forms.
