# 7173 — A bare CFF program's layout is judged against Technical Note #5176

Session 2871. Status: **accepted**, built in `crates/pdf-font/src/cff_conformance.rs`
(`pdf_font::cff::conformance::judge`, `Judged`, `Departure`, `Fault`) and `crates/pdf-archive/src/table/fonts.rs`
(`fonts/compact-font-programs-follow-their-format`). Context: ADR 6439, which said what each of the three
validators would take and left where they live to the building round; `doc/questions/A2310` item 1, which put
Technical Notes #5176 and #5177 and the Type 1 texts on this disk; ADR 3426, the one corner of #5176 already a row.
Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Tables 124 and 125, and its
one-font sentence); Adobe Technical Note #5176 (4 December 2003), cited by section and paraphrased — its notice grants
no copying (`doc/third-party-data.md`).

## The question

Which of #5176's rules can a program's bytes be held to, where does the reader that holds them live, and does the
umbrella row `fonts/font-programs-conform-to-their-own-specifications` become `Implemented`?

## Which rules, clause by clause

Read section by section, the note states three kinds of sentence. **Rules about the bytes**, which a reader can hold
a program to: the header's version, size and offset size (section 6); an INDEX's offset size, first offset of 1,
non-decreasing offsets and data in range (section 5); at least one name and one Top DICT per name (sections 7 and 8);
a DICT's bytes — no reserved byte or reserved operator (section 4, Appendix H), at most 48 operands before an
operator, a real ended by 0xf padding its byte, no reserved nibble — and each operator in its own DICT's table with
the operands Table 6 gives its type (Tables 9, 10 and 23); a SID inside 0 to 64 999 that names a string the program
holds (section 10); the required entries — `CharStrings`, `Private` (section 15 requires a Private DICT, though an empty one),
and for a CID-keyed font `ROS` first, `FDArray`, `FDSelect`, a Private DICT per Font DICT, no `Encoding`, no predefined
charset (sections 13 and 18); a `SyntheticBase` first and naming a usable base (section 17); glyph 0 present
(sections 11 and 14); the charset's three formats, its names unique and none `.notdef`'s again, a predefined charset no
shorter than the font (section 13); the encoding's two formats and supplements, no more codes than glyphs, no code past
255, a supplement naming a glyph the main table encodes (section 12); `OtherBlues` after `BlueValues` and
`FamilyOtherBlues` after `FamilyBlues` (section 15); `FDSelect`'s two formats, its indexes inside the Font DICT INDEX,
format 3's first range at 0, increasing ranges and a sentinel equal to the glyph count (section 19). All are judged,
and ISO 32000-2 §9.9's one font beside them.

**Advice**, which is not a rule: the name's length and characters (section 7 says *should*), which format suits which
ordering (sections 12, 13, 19). Not judged. **Rules a single-font file cannot engage**: the Name INDEX's sort order is
about a set, which §9.9 already refuses, so a second name is one departure under §9.9 rather than two.

Two are **left, and said so**. The charstrings: section 14 hands them to their own text, #5177 for the default Type 2,
and judging them is interpreting every glyph under a budget — ADR 6439's third concern and its own reader. And a
supplement over the predefined Expert charsets: which glyph a SID names there is Appendix C's table, not carried here,
so that supplement is not judged rather than guessed at. Where a DICT operand's form reads the same in Tables 9 and 10
— a Font DICT is not given a table of its own — a Font DICT is held to Tables 9 and 10, which Table 10's note on `FontName`
and section 18's Font DICT `Private` make the table it is written from.

## Where it lives

In `pdf-font`, beside the readers that draw, as `cff::conformance`. The layer rule is that `pdf-archive` judges a file
against ISO 19005 and `pdf-font` owns font programs' bytes; the departures are facts about a program under its own
format, true whatever standard asks, and a second consumer (a PDF/UA or a plain ISO 32000-2 check) would want the same
list. It shares only the leaf decoders `index_offset` and `small_operand` with the drawing readers — never their
tolerances: those decline what they cannot use and read on, which is the right shape for drawing and the wrong one for
a verdict (ADR 6439). The DICT tokeniser is its own for that reason: the drawing reader ends a real where `read-fonts`
does (ADR 2610), and this one where the note does. `pdf-archive` maps the list to a row; the clause mapping stays there.

## Why a row of its own, and the umbrella stays `Unchecked`

`Check` has no partial state, and an `Implemented` umbrella would leave `unjudged`'s population (ADR 5637), which is
held to unchecked rows only: every sfnt and Type 1 program would stop being named as unjudged, and the converter's
licence would cover them silently. So the CFF half is a row of its own, both parts, beside ADR 3426's real-number row,
and the umbrella keeps its reason, narrowed to sfnt, Type 1 and the Type 2 charstrings. A bare CFF program still falls
in its population — its charstrings are unjudged — and the place now says that much rather than "no specification".
A defect the reals row already reports is not repeated here; the finding is one per program, at its stream, with the
first departure and the count, since a converter answers a program, not a byte.

## What a corpus says

Evidence, not the definition. A census over the 4 391 documents on this disk (pdf.js, veraPDF's suite, the
format corpora, `doc/pdfa`) found 934 bare CFF programs: 889 follow the layout, 45 depart. Most departing files are
the govdocs1 and JHOVE error sets, built broken (a Private DICT past the program's end, 18). The rest are readings to
know about: `12 15`, `ForceBoldThreshold`, in four Private DICTs — the 2003 note removed it from Table 23 and Appendix H
lists it reserved, and ISO 32000-2 cites that edition; blues operators with no operand (pdf.js `issue1002`,
`issue3694_reduced`, `issue14048`), where Table 6 makes an array one or more numbers; a major version other than 1
(pdf.js `issue4668`, `issue6782`, `issue7598`); a Font DICT without `Private` (`issue9278`); an `FDSelect` not starting
at glyph 0 (`bug1146106`). Each is the note's text read as written. veraPDF's suite moved nothing: its 6.2.11.2 files
are about the font dictionaries, not the programs.

## Consequences

- A new row the converter has no answer for: `archive_unconsidered.txt` names it for lane 4.
- A new fuzz target, `cff_conformance`, holds the reader to never panicking, a verdict that is a function of the
  bytes, the departure bound and every departure inside the program; it takes `cff_write`'s seeds.
- The Type 1 validator (`T1_SPEC.pdf`, #5015) and the charstring interpreter (#5177) are the two halves left;
  ADR 6439's budget applies to both. The Type 1 one is planned as this one was built: a `pdf-font` module beside
  `type1.rs`, judging Chapter 2's clear-text portion (the `%!` comment line it requires first, a font dictionary
  with its required entries — `FontType` 1, a `FontMatrix`, a `FontBBox`, `Encoding`, `Private`, `CharStrings` —
  and the `eexec` hand-over), Chapter 7's decryption of the encrypted portion and the 512 zeros that end it, and
  Chapter 5's Private dictionary (`BlueValues` required, pairs in order, `MinFeature` and `password` as
  section 5.13 requires them), with each CharString decrypted but not interpreted — the charstring command list of
  Chapter 6 is the interpreter's, under the same budget as #5177's. It becomes a row of its own beside this one,
  and the umbrella's reason narrows again.
