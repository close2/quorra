# 2889 — A bare CFF program's Type 2 charstrings judged against Technical Note #5177

Lane 5, `round-2889` from `main` at `eb42d7df8`: round 2879's *Left* (2), the CFF half. ADRs 7318 to 7324 and Q2390 unused.

**The interpreter (ADR 7317).** `pdf_font::cff::conformance::charstrings::judge`
(`crates/pdf-font/src/cff_conformance/charstrings.rs`) runs every glyph of a bare CFF program to its end, through
every subroutine it calls under section 4.7's bias, and names each departure from #5177 as a typed `Fault` with its
section: the encoding and reserved operators (3.2, 3.3, Appendix A), Appendix B's stack, stem, nesting, length and
transient-array limits, each operator's argument count (4.1 to 4.7), the width at the first stack-clearing operator
alone and the order of hints, path and `endchar` (3.1, 4.2), the masks' length, spare bits and `hm` forms (4.3), the
subroutines' ends and `return` (2.3, 4.7), and Appendix C's `seac` form. The layout is found by `cff_conformance`'s
own readers (`locate`), never the drawing readers'. Not judged, each said why in the module: the hints' geometry,
what the note leaves undefined, a `seac` component by name where no name is held, `CharstringType` 1, the `should`s.

**The budget.** `BUDGET` is 50 000 000 numbers and operators a program; past it the program is `Reach::PastBudget`,
named in the umbrella's unjudged population, never refused. The census's most demanding program ran 4 680 605
(pdf.js `issue8795_reduced`, 19 916 CID-keyed glyphs, 0.07 s): the budget is ten times that.

**The row.** The verdict is `fonts/compact-font-programs-follow-their-format`'s (#5176 section 14 hands it the
charstrings): its `asks` says so, the layout's departure is reported first, then the charstrings'. No new row, so
`archive_unconsidered.txt` is untouched. The umbrella stays `Unchecked`, its reason narrowed to sfnt and the Type 1
commands; a bare CFF run whole leaves its population. The fuzz target `cff_conformance` runs the charstrings under a
budget of 100 000 and holds the work inside it. 14 reader tests, one row test.

**Evidence.** Over 4 485 documents: 1 368 bare CFF programs, 1 347 run whole (21 not located: their layout departs),
none past the budget; 1 314 conform, 33 depart, in nine files (ADR 7317 names each reading).
The converter's pdf.js corpus refuses 6 more files per profile on the row (16, from 10: the six pdf.js files the census
names); its other corpora are unchanged (5).

**Teaching and ledger.** No stamped teaching stage rests on a changed file (the stamp check passes untouched). §9.9 (`implemented`) gains the interpreter, a sentence and two tests;
PDF/A's rows are unchanged in status. No owner audit file edited.

**Gates.** `final.sh` over `pdf-font`'s 33 reverse dependencies and itself, on the final source, stamps equal: fmt 0, clippy 0,
bins 0, windows 0, nextest 0 (9 705 run, 9 705 passed), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, the
validator's corpus 0, the converter's corpus 0, corpus 0, raster golden 0, drawn-while-read 0; conformance 100 only on
this paragraph's placeholder, rerun alone after it was filled: 0. A first run's drawn-while-read failed once on `bug1771477`.

**Left, in order.** (1) Lane 4's answer for the row's charstring findings. (2) The Type 1 charstrings' commands
(chapter 6, #5015) under a budget of the same kind, in `type1_conformance.rs`. (3) The sfnt validator. (4) Round 2863's
`OpenType` `CFF ` `.notdef` and XMP forms.
