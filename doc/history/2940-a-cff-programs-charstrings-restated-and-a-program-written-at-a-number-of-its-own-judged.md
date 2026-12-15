# 2940 — A CFF program's charstrings restated where nothing drawn changes, and a program written at a number of its own judged

Lane 4, `round-2940` from `main` at `c207d88e1`: round 2905's *Left* (1) and round 2889's *Left* (the six pdf.js CFF
refusals). ADRs 7725 and 7726; ADRs 7727 to 7732 and Q2441 unused.

**`issue11477_reduced` (ADR 7725).** Its font shows codes its subset lacks, so the notdef-glyph route
(`fonts/cff_notdef_glyph.rs`, under `CmapRestated`) writes the program again, glyphs appended, at a new object number
under a new descriptor; `type1_format` restated only the source's number and the metrics route's copies, so the
program written kept its uneven `vstem3`. `type1_format::followed` and `compact_layout::followed` now take the `cmap`
restatement's objects, as `sfnt_format` does (ADR 7621). `a_program_given_a_glyph_at_a_number_of_its_own_is_restated_too`
fails without it.

**The six (ADR 7726).** A probe of the judge over every program: `issue6132` (13 programs, 265 path operators with no
argument) and `endchar.pdf` (one `vvcurveto`): the operator removed; `issue18030`: `.notdef`'s second `endchar`
removed; `bug1529502`: `71 cntrmask` over no stem removed, the width passing to `rmoveto`; `issue10084_reduced`: 156
`hstem`s after `vstem`s in 69 glyphs with no mask or call, written horizontal first, each stem's bytes kept. No loss:
no segment, advance or stem changes. `issue8097_reduced`'s glyph 95 calls into an empty Global Subr INDEX: refused by
name (`Cause::CffCharstrings`, section 4.7). Built as `pdf_font::cff::with_charstrings_followed`, after the layout's
restatement: passes repeat on what the judge lists within its one budget, then every glyph and advance is drawn beside
the source. A moveto with no argument and stems under a mask are refused.

**Corpus.** `archive_corpus`, pdf.js, per profile: the CFF row's 7 `output-fails` (the six and `issue9278`) and 2
refusals become 4 refusals by name (`bug1146106`, `bug1308536`, `issue8097_reduced`, `issue9278`); `issue11477_reduced`
leaves the Type 1 row's `output-fails`. Written (2b/4): as-if-printed 893/906 → 899/912, as-shown 865/878 → 871/884,
state-every-loss 844/870 → 850/875, no-data-loss 708/737 → 713/741. Every other corpus line is unchanged. `issue9278`:
the notdef-glyph route's program has glyph 0 an empty charstring (`ends without endchar`), not argued here.

**Teaching and ledger.** Re-read whole and stamped: the PDF/A walk's whole walk and Stages 2, 3, 5 (Stage 2 gains the
format rows judging the program as written); the glyph walk's whole walk and Stage 2 (gains the new module). §9.9 stays
`implemented`, gaining a sentence, the module and six of the new tests (ten in `pdf-font`; three converter tests: a
hand-built CFF, a missing subroutine, the route); `doc/third-party-data.md` names both modules. No owner audit file edited.

**Gates.** `final.sh` on the final source, stamps equal at start and end: fmt 0, clippy 0, bins 0, windows 0, nextest 0
(9 931 passed, 85 skipped; audit-diff failed 0, expected 0), doc 0, fuzz 0, pdf-model corpus 0, raster_golden 0,
drawn_while_read 0, conformance 100 (this record's placeholder and length). The archive corpora ran with no `gates`
sandbox worker built (the lane's directory was pruned), so `final.sh` gained a `gates_bins` stage and those stages were
rerun on the same stamp: gates_bins 0, pdf-archive corpus 0, archive_corpus 0. Conformance alone on this record: 0.

**Left, in order.** (1) `issue9278`'s empty charstring, to argue. (2) Stems out of order under a mask, when a program
needs it. (3) Round 2905's refused Type 1 classes, if the owner wants any taken at a loss.
