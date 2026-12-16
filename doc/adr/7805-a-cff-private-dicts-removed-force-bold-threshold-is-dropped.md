# 7805 — A CFF Private DICT's removed `ForceBoldThreshhold`, `12 15`, is dropped

Session 2950. Status: **accepted**, built in `crates/pdf-font/src/cff_followed.rs`
(`pdf_font::cff::with_layout_followed`, `private_restated`), answered at the converter by
`crates/pdf-archive-convert/src/compact_layout.rs` under the rewrite `compact-font-layout-followed`.
Context: ADR 7277 (the layout restatement this joins), ADR 7173 (the judge), ADR 7726 (bytes after
`endchar`, the same kind of statement). Clauses: ISO 32000-2 §9.9 (Table 124); ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2. Adobe Technical Note #5176 (4 December 2003), whose notice
grants no copying: paraphrased under its section numbers (`doc/third-party-data.md`).

## The question

Two corpus programs end a Private DICT with the real `.5` (`1e a5 ff`, a well-formed section 4
real) followed by the two-byte operator `12 15`: JHOVE's `10531_2004_Article_5096977`
(`KAKIJI+MathematicalPi-One`) and govdocs1's `507618` (`ENFGDD+BGsddV01`, `ENFELN+AGsddV01`). The
judge reports `ReservedOperator(Private, 12 15)` and the converter refused both files at
`fonts/compact-font-programs-follow-their-format`. Can the restatement leave the entry out without
deciding a value the producer did not state?

## What the note says

- Appendix H lists `12 15` among the reserved two-byte operators.
- Appendix A, *Changes in the 16 March 2000 document*, says section 15's Table 23 lost two entries,
  `ForceBoldThreshhold` and `lenIV`. `12 15` is the first of them, written by producers working to
  the 1998 edition; the 2003 edition ISO 32000-2 cites keeps the removal.
- Section 15's Table 23 gives no Private DICT operator that reads it, and no other section refers to it.

So under the edition the standard cites, the entry states nothing: a reader of that edition has no
operator to give the operand to, and no default is replaced when it goes. That is ADR 7726's bytes
after `endchar` in a DICT: the producer's bytes, carrying no value the format reads.

## The decision

`private_restated` drops the entry — operands and operator — and writes the rest of the DICT as
ADR 7277 writes it. Only `12 15` is dropped: another reserved operator (`12 16`, `lenIV` before 2000,
included) is a statement whose meaning a reader of this edition does not know, and stays refused
by name (`another_reserved_operator_is_refused_by_name`). The converter's proof stands as before:
every glyph of the restated program draws the outline the source drew, segment for segment, and the
result is judged again before it is written.

## Consequences

- `10531_2004_Article_5096977` and `507618` no longer refuse at this row; what they refuse at next,
  if anything, is the record's and §9.9's ledger note's.
- Tests: `the_removed_force_bold_threshold_is_dropped_and_every_glyph_draws_as_it_did`,
  `another_reserved_operator_is_refused_by_name`.
