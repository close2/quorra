# 7237 — A Type 1 program's structure is judged against the Adobe Type 1 Font Format

Session 2879. Status: **accepted**, built in `crates/pdf-font/src/type1_conformance.rs`
(`pdf_font::type1::conformance::judge`, `Portions`, `Judged`, `Departure`, `Fault`) and
`crates/pdf-archive/src/table/fonts.rs` (`fonts/type1-programs-follow-their-format`). Context: ADR 6439,
which said what each of the three validators would take; ADR 7173, which built the CFF half and planned this
one; `doc/questions/A2310` item 1, which put `T1_SPEC.pdf` and Technical Note #5015 on this disk; ADR 3375,
whose `fonts/font-programs-filed-by-their-format` already reads a program's PFB framing, hexadecimal
encrypted portion and lengths. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2;
ISO 32000-2 §9.9 (Tables 124 and 125, NOTE 2); Adobe Type 1 Font Format (version 1.1), cited by section and
paraphrased — its notice grants no copying (`doc/third-party-data.md`).

## The question

Which of the specification's rules can a program's bytes be held to, where does the reader live, how does
it meet §9.9's division into portions, and what becomes of the umbrella row?

## Which rules, chapter by chapter

**Rules about the bytes**, each judged. Chapter 2: the `%!` comment first, the clear text ending in
`eexec` (section 2.3), `FontType` 1 (section 2.3), `Private` and `CharStrings` (section 2.2, the two
entries it names itself), a `.notdef` charstring, no glyph named as the procedures that read or define
charstrings, each charstring's bytes after exactly one blank, inside the portion and then defined (section
2.4), 512 zeros and `cleartomark` after the encrypted text (section 2.3), and the types Figure 2b gives
the font, `FontInfo` and Private dictionaries' entries where a value is written as a literal. Section 2.3's
`Encoding` array assigns names, at codes inside its length. Chapter 7: four random bytes, the first
ciphertext byte not white space, in the binary form not all four hexadecimal digits, in the hexadecimal
form digits and white space only and none among the first eight characters (section 7.2); every
charstring holding its `lenIV` random bytes (section 7.3). Chapter 5 and Appendix 1: `BlueValues`,
`MinFeature`, `password` present, `Subrs` where `OtherSubrs` is; blues even, integer, ascending pairs,
at most seven or five; zones 2 × `BlueFuzz` + 1 apart (section 5.8's note); section 5.6's mandatory
restriction, (pointsize − 0.49) × the tallest zone below 240, which with its own formula `BlueScale` =
(pointsize − 0.49) ÷ 240 is `BlueScale` × the tallest zone below 1; `StdHW` and `StdVW` one number,
`StemSnapH` and `StemSnapV` at most twelve and sorted (section 5.9); `RndStemUp` in language group 1
(section 5.11); `lenIV` not negative. `Subrs` entries inside the declared array and none twice.

**Not judged, and why.** The charstrings' commands (chapter 6), the first four `Subrs` chapter 8 asks of
Flex and hint replacement, `FontBBox` against `seac` and `BlueShift` against Flex: each needs a charstring
run, which is the interpreter ADR 6439 budgets, beside #5177's. The font dictionary's full list of
required entries: section 2.2 gives it by reference to the PostScript Language Reference Manual, which is
not on this disk, so only the entries the specification names are required here. `RD`, `ND`, `NP`:
Appendix 1 requires them, and section 2.4 lets them live in `userdict`, outside the program. The
`should`s (the `%!FontType1-` line, `MinFeature`'s and `password`'s values, `lenIV` 4, `RndStemUp`
outside group 1) and section 2.5's `UniqueID`, a registry rather than a byte. A `CharStrings` dictionary
holding more glyphs than it was made for: PostScript's, not the format's. #5015's additions: an entry
Figure 2b does not list is not judged either way.

## Where it lives, and the division

In `pdf-font`, beside `type1.rs`, as `type1::conformance`, for ADR 7173's layer reason. The division into
portions is the caller's (`Portions`), because §9.9 states it beside the program: the PDF/A row takes it
from `pdf_archive::type1_sections`, which already reads where the program's own portions meet, so the
framing, the hexadecimal form and lengths that do not divide the program stay
`fonts/font-programs-filed-by-their-format`'s and are not repeated. An unframed program is judged as
written, a hexadecimal portion in its own form; a framed one as its segments hold it. Where the encrypted
portion ends is the stream's `/Length1` and `/Length2` wherever they divide the program where its portions
meet: read off the bytes alone, a ciphertext ending in bytes that happen to be `0` or white space would lose
them to the fixed-content portion's run, and the decrypted text its end. A `/Length3` of 0
says the fixed-content portion was left out for the processor to add (§9.9), so its absence is then no
departure. Nothing is shared with the drawing reader (`read-fonts`), whose tolerance is a drawing choice.

## The row, and its name

`fonts/type1-programs-follow-their-format`, both parts, `Implemented`, beside ADR 7173's
`fonts/compact-font-programs-follow-their-format`: the same shape of sentence with the format Table 124
files under `/FontFile` as its subject, so the two read as one pair. One finding a program, at its stream,
the first departure and the count. The umbrella `fonts/font-programs-conform-to-their-own-specifications`
stays `Unchecked` for ADR 7173's reason (`Check` has no partial state); its reason narrows to sfnt and the
charstrings' commands, and its population names a Type 1 program's charstrings as what went unjudged.

## What a corpus says

Evidence, not the definition. A census over the 4 485 documents on this disk (pdf.js, veraPDF's corpus,
the format corpora, `doc/pdfa`) found 548 Type 1 programs: 523 follow the structure, 25 depart. Readings to
know about, each the specification read as written: `CMSY10` and its kin (and two Cairo fonts), `BlueScale`
0.04379 over a 24-unit zone, past section 5.6's restriction (ten programs, nine in the JHOVE error set);
`BlueShift` written as a real in two Minion Pro subsets, where Figure 2b gives an integer; Bera fonts and
`issue18548_reduced` with no `BlueValues`; `issue7769`'s `lenIV -1`, which no edition of the specification
defines; `issue845r`'s real-valued blues; `issue1905`'s overlapping zones; `issue11740_reduced`'s family
zones; `issue14462_reduced`, whose charstrings are read and never defined; `bug1157493`, a `/Length3` of
532 over a program holding no zeros; and `504076`'s two Goudy programs, whose decrypted text never reaches
`closefile`.

## Consequences

- A new row the converter has no answer for: `archive_unconsidered.txt` names it for lane 4.
- A new fuzz target, `type1_conformance`, holds the reader to never panicking, a verdict that is a function
  of the bytes, the departure bound and every departure inside the program; it takes `type1_write`'s seeds
  and reads their two request bytes as the division, so divisions the program disagrees with are fuzzed.
- The Type 1 writers' trailer (`type1_glyphs_given.rs`'s `Sections`, which `with_glyphs_given` and
  `with_advances` share) is left out where it holds only white space, `/Length3` then 0. The converter's
  corpus found it: `ESUjulyaugust2002.pdf` states `/Length3 0` over programs ending in one carriage return
  past `/Length2`, and the width restatement wrote that byte back as a `/Length3` of 1 — a fixed-content
  portion of white space, which section 2.3 does not describe. The three converter fixtures that built a
  Type 1 program without `FontType`, `BlueValues`, `MinFeature` or `password` now state them.
- What is left of ADR 6439 is the sfnt validator and the charstring interpreter for both formats (#5177
  and chapter 6), under one budget.
