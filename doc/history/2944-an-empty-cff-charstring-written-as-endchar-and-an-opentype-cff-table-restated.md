# 2944 — An empty CFF charstring written as `endchar`, and an OpenType program's `CFF ` table restated

Lane 4, `round-2944` from `main` at `847cec2ad`: round 2940's *Left* (1) and (2), round 2903's *Left* (3). ADRs 7757
and 7758; ADRs 7759 to 7764 and Q2445 unused.

**The standing list.** Every file `archive_corpus` refused on a font-program row at main, converted alone to 2b
(`quorra-transform archive`, its cause read): sfnt 34 (pdf.js 17, govdocs1 and jhove 17), each inside a table or past
the program (`cmap` 21, format 4's offsets, lengths, order or `reservedPad`; `loca` or `glyf` 9, a reserved flag bit
among them; `maxp`'s version 1; a table or directory past the end 3), the producer's statement, refused by name (ADR
7557); Type 1 15, round 2905's refused classes (the owner's call); CFF 9: `issue9278` (an empty charstring),
`issue8097_reduced` (a call into an empty Global Subr INDEX, ADR 7726), and seven layouts stating a value the file does
not hold (FDSelect not from glyph 0, a Private DICT outside the program, operator 12 15, `FamilyName` in a Private
DICT). None has masked stems out of order or a departing `CFF ` table inside an sfnt.

**`issue9278` (ADR 7757).** Two CID-keyed programs of 65 535 glyphs, most charstrings zero bytes, the subsetter's
dropped glyphs. #5177 sections 3.1 and 4.2 end every charstring with `endchar` and call a lone `endchar` the smallest
legal one: no width (so `defaultWidthX`), no path, which is what no bytes state. `with_charstrings_followed` first
writes each as `endchar` in one sweep (64 departures a pass could not reach 65 000). No loss; two tests fail before it;
the output passes veraPDF (2b, 0 failed rules).

**OpenType `CFF ` (ADR 7758).** Built, not refused: `sfnt_followed::cff_table_followed` runs the bare program's two
restatements over the table, `sfnt::with_tables` writes it back under a re-laid, re-summed directory, every glyph of the
program is drawn beside the source's and the whole is judged again; `NotFollowed::CompactUnproved` names an unproved
restatement. `sfnt_format::followed` already judges every written object, last. No file needs it yet; two tests.
Stems under a mask: not built, no file on the list needs it (ADR 7726's condition).

**Corpus.** `archive_corpus`, pdf.js: `issue9278` leaves the CFF row's refusals (4 → 3 by name) and is written at every
profile and part: as-if-printed 2b 899 → 900, 4 912 → 913; as-shown 871/884 → 872/885; state-every-loss 850/875 →
851/876; no-data-loss 713/741 → 714/742. Every other corpus line is unchanged.

**Teaching and ledger.** Re-read whole and stamped: the PDF/A walk's whole walk and Stage 3 (neither changed). §9.9 stays
`implemented`, its note naming ADRs 7757 and 7758, four tests added. No owner audit file edited.

**Gates.** `final.sh` on the final source, stamps equal at start and end: fmt 0, clippy 0, bins 0, windows 0, nextest 0
(9 951 passed, 85 skipped; audit-diff failed 0, expected 0), doc 0, fuzz 0, gates_bins 0, pdf-archive corpus 0,
archive_corpus 0, pdf-model corpus 0, raster_golden 0, drawn_while_read 0, conformance 100 (this record's placeholder).
Conformance alone on this record: 0.

**Left, in order.** (1) Stems under a mask, when a file needs it. (2) The sfnt and CFF departures above, each the
producer's statement, refused by name. (3) Round 2905's refused Type 1 classes.
