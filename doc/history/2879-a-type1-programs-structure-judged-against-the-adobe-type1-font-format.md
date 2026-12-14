# 2879 — A Type 1 program's structure judged against the Adobe Type 1 Font Format

Lane 5, `round-2879` from `main` at `2c9eecc8a`: round 2871's *Left* (2), ADR 6439's Type 1 half, as ADR 7173 planned.

**The reader (ADR 7237).** `pdf_font::type1::conformance::judge` (`crates/pdf-font/src/type1_conformance.rs`)
takes a program and §9.9's division into portions and names each departure from the specification as a typed
`Fault` with its section: the `%!` comment and the clear text ending in `eexec` (2.3); the encrypted portion's
random bytes and form (7.2), decrypted and read to its `closefile` (2.4); the 512 zeros and `cleartomark` (2.3),
not asked where `/Length3` is 0; `FontType` 1, `Private`, `CharStrings`, `.notdef`, glyph names, each
charstring's one blank, extent and definition (2.2 to 2.4); Figure 2b's types; `Encoding` (2.3); chapter 5's
and Appendix 1's required entries, blues, zone distance, §5.6's `BlueScale` restriction, stems, `RndStemUp`,
`lenIV`; `Subrs` indexes and every charstring's random bytes (7.3). Not judged, each said why in the module
and the ADR: chapter 6's commands and what needs a charstring run, the full required-entry list (the
PostScript manual is not on this disk), `RD`/`ND`/`NP` (section 2.4 allows `userdict`), the `should`s,
`UniqueID`, a dictionary's capacity, #5015's additions. At most 64 departures are listed.

**The row.** New `fonts/type1-programs-follow-their-format` (both parts, `Implemented`), one finding per
program at its stream; framing, hexadecimal form and lengths stay `fonts/font-programs-filed-by-their-format`'s.
The umbrella stays `Unchecked` (ADR 7173's reason); its reason narrows to sfnt and the charstrings' commands,
and its population names a Type 1 program's charstrings as unjudged. Coverage, editions and `archive_unconsidered.txt`
(for lane 4) carry the row; fuzz target `type1_conformance`, seeded as `type1_write`, reads two bytes as the division.

**Evidence.** A census over the 4 485 documents here: 548 Type 1 programs, 523 follow the structure, 25 depart (ADR
7237 names each reading). The validator's corpus does not name the row. The converter's corpora refuse on it the
files the census names: 10 pdf.js files per PDF/A-2 profile and 7 per PDF/A-4 one. **The writer.** The converter's
corpus caught `with_advances` writing `ESUjulyaugust2002.pdf`'s stray carriage return past `/Length2` back as a
`/Length3` of 1; the Type 1 writers' shared `Sections` now leaves out a trailer of white space alone (`/Length3`
0), with a test. Three converter fixtures that built a Type 1 program without `FontType`, `BlueValues`,
`MinFeature` or `password` now state them (not owner audit files).

**Teaching and ledger.** Re-read whole and stamped: the glyph walk's stage 2 (one sentence: the Type 1 reader is
off the drawing path) and the whole walk (unchanged). §9.9 (`implemented`) gains the reader and two tests;
PDF/A gains one `Implemented` row, the umbrella stays `Unchecked`; no owner audit file edited.

**Gates.** On the final source: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9 674 run, 9 674 passed), audit-diff 0
(failed 0, expected 0), doc 0, fuzz 0, both archive corpora 0 (no output fails on the row), corpus 0, raster golden 0,
drawn-while-read 0; conformance 100 only on this record's placeholder, rerun alone after it was filled: 0.

**Left, in order.** (1) Lane 4's answer for the new row. (2) The charstring interpreter for both formats (#5177,
chapter 6) under ADR 6439's budget. (3) The sfnt validator. (4) Round 2863's `OpenType` `CFF ` `.notdef` and XMP forms.
