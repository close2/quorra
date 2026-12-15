# 2919 — An sfnt program's font directory laid out again where every table keeps its bytes

Lane 4, `round-2919`: round 2903's commit rebased onto `main` at `a1a2de3dd` (one conflict, the §9.9 ledger row,
taken as the union), and the converter's answer for its row `fonts/sfnt-programs-follow-their-format` on top, so
the two merge as one. ADR 7557; ADRs 7558 to 7564 and Q2420 unused.

**The answer (ADR 7557).** `pdf_font::sfnt_conformance::with_format_followed` restates the six departures that are
the font directory's own — search fields, record order, a table off its four-byte boundary, padding not zero, a
table's checksum, `checkSumAdjustment` — by laying the program out again: every table's bytes copied unchanged in
tag order, each on a boundary padded with zeros, the fields derived and the sums written by `sfnt::checksummed`.
It proves every table equal byte for byte (`checkSumAdjustment` excepted) and judges the result again. Refused by
name, cause `the sfnt program's format`: any departure inside a table (a glyph, a `cmap` segment, a `head` field),
a table past the end, a tag named twice (`TableTwice`), and an `OpenType` `CFF ` table departing from #5176/#5177.
`pdf-archive-convert`'s `sfnt_format` (rewrite `sfnt-font-format-followed`, no loss) judges what is written at the
object, as ADR 7325's Type 1 answer does, restates `/Length1`, and skips a program the embedding drops for a face:
`Substitutes::dropped` now names it (ADR 2636's cut programs, which the row otherwise refused at the source).

**Tests.** `pdf-font`: ten in `sfnt_followed_tests.rs`, one per kind restated (each back to the builder's program
byte for byte) and one per kind refused. `pdf-archive-convert`: `archive/sfnt_format_followed.rs`, Liberation Sans
with zero checksums and with two records swapped converted at 2b and 4 (tables equal, `Length1`, every glyph drawn
as before) and a zeroed `magicNumber` refused under the `head` page. `archive_unconsidered.txt` loses the row.

**Fixtures, corpus.** `with_vertical_metrics` stated zero search fields and checksums; it now states both texts'
values. `archive_corpus`'s width property reads a font section 6.2.2's exemption removed (ADR 3410) as gone, as it
reads a photographed page's (veraPDF's `6-2-4-4-t01-fail-a`: an unused font whose program departs). The row's
refusals there fall from 202 to 56 pdf.js files a profile and from 155-157 to 40-41 elsewhere, each named.

**Teaching and ledger.** `how-a-document-becomes-pdfa.md`: every stage and the whole walk re-read whole and
stamped; the running example rerun, its counts corrected (153 met, 161 over the output; were 151 and 159). §9.9
stays `implemented`, gaining both modules, three tests and a sentence. No owner audit file edited.

**Gates.** One `final.sh` (round 2903's stages on this lane) for both commits, stamps equal at start and end: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (9 830 passed, 85 skipped; audit-diff failed 0, expected 0), doc 0, fuzz 0,
pdf-archive corpus 0, archive_corpus 0, pdf-model corpus 0, raster_golden 0, drawn_while_read 101 (`bug1771477`, the
intermittent of rounds 2829 and 2889; rerun alone 0), conformance 100 (five census sites in `sfnt_followed.rs`, since
marked `not a repair`, and this placeholder). After those comments: fmt 0, conformance alone on this record 0.

**Left, in order.** (1) The 37 programs refused on composite flag bit 4 and the 22 on `cmap` record order: each a
value inside a table, a remedy for either its own argued decision. (2) Round 2903's *Left* (2) and (3).
