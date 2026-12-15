# 7758 — An OpenType program's `CFF ` table is restated as a bare CFF program is

Session 2944. Status: **accepted**, built in `crates/pdf-font/src/sfnt_followed.rs`
(`cff_table_followed`, run by `pdf_font::sfnt_conformance::with_format_followed`; new
`NotFollowed::CompactUnproved`), answered at the converter by
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`.
Context: ADR 7429 (the sfnt judge, which judges the `CFF ` table as a bare CFF), ADR 7557 (the
directory laid out again), ADRs 7277, 7726 and 7757 (the bare program's restatements). Clauses: ISO
32000-2 §9.9 (Table 124); ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; the
OpenType specification 1.9.1's *OpenType font file* and `CFF ` pages, standing for ISO/IEC 14496-22
(`doc/questions/A2310`).

## The question

`fonts/sfnt-programs-follow-their-format` judges a `/FontFile3` `OpenType` program's `CFF ` table
as a bare CFF program, and the converter refused every departure there by name
(`NotFollowed::CompactLayout` or `CompactCharstrings`). A bare program with the same departure is
restated. Should the table inside the sfnt be restated the same way, or stay refused?

## Decision

**The table is restated by the same two restatements a bare program takes**
(`pdf_font::cff::with_layout_followed`, then `with_charstrings_followed` over the table as laid
out), and written back in place of the program's by `crate::sfnt::with_tables`. That helper copies
every other table's bytes unchanged under a directory laid out again, and `checksummed` sums every
checksum and `checkSumAdjustment` over the new layout. The OpenType `CFF ` page makes the table a
#5176 program, so the bare program's argument for each restatement holds word for word, and
nothing in the sfnt reads the table's internal offsets.

**The proof is the program's**, not only the table's: each restatement draws its own glyphs beside
the table's, and then every glyph of the whole program is drawn through `skrifa` beside the
source's (`as_read::sfnt_draws_alike`, ADR 3642's proof). The program is judged again whole (the
directory, then the table's layout and charstrings). A departure neither restatement takes is
refused as before, and a restatement the budget left unjudged or that draws otherwise is
`NotFollowed::CompactUnproved`.

**Every written object is judged.** `sfnt_format::followed` already judges what each route writes
at the object (the metrics route's program, the refiling's face, the embedding's), the metrics
route's copies and the `cmap` restatement's programs (ADR 7621), and its result goes over them
last (`Prepared::write_followed_programs_over`). So no later route rewrites a restated table from
its source.

`fonts/compact-font-reals-state-a-number` does not read a program `/OpenType` wraps, so the table
is not run through `compact_reals`; a real in it is written as the program states it.

## Evidence

No file on this disk needs it yet. ADR 7429's census found no `CFF ` table departing, and this
round's list of standing font refusals (`doc/history/2944-*`) names none. It is built because the
restatements and the table helper already exist: the gap was a refusal of a program whose bare
form would be answered. Two `pdf-font` tests hold the answer and the refusal.

## Considered and not taken

- **Leaving it refused until a file needs it** (ADR 7726 did that for stems under a mask). There
  the arithmetic was new; here nothing is new but the splice, which ADR 7557's helper already
  proves.
