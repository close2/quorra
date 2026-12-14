# 2896 — A Type 1 program's charstrings judged against the Adobe Type 1 Font Format

Lane 5, `round-2896` from `main` at `5078447b4`: round 2889's *Left* (2). ADRs 7374 to 7380 and Q2397 unused.

**The interpreter (ADR 7373).** `pdf_font::type1::conformance::charstrings::judge`
(`crates/pdf-font/src/type1_conformance/charstrings.rs`) reads the charstrings, `Subrs`, `lenIV`, `BlueShift` and
`OtherSubrs` through the structure's own reader (`sources`), decrypts each under section 7.3's key, and runs every
glyph to its end through every subroutine it calls, naming each departure as a typed `Fault` with its section and
page: the encoding and Appendix 2's commands, the 24-number stack, numbers past 32 000, each command's operands,
`hsbw`/`sbw` first and once, `endchar`/`seac` last, `hstem3`/`vstem3`, `setcurrentpoint`, subroutines (return, ten
deep), `callothersubr` and `pop`, Flex (sequence, curve, `BlueShift`), hint replacement, `dotsection` pairs, section
8.4's first four `Subrs`, `seac`'s codes, components and sidebearings, #5015's Counter Control. Not judged, each said
why in the module: stem overlap and ghost stems, `FontBBox` against `seac`, `seac` against the font's own `Encoding`,
the `should`s, what `OtherSubrs` beyond 3 compute.

**The budget.** ADR 7317's 50 000 000; past it a program is `Reach::PastBudget`, named as unjudged, never refused.
The census's most demanding program ran 100 293 (pdf.js `issue2462`, 848 glyphs, 8 ms).
**The row.** The verdict is `fonts/type1-programs-follow-their-format`'s, its `asks` now naming the charstrings; the
structure's departure is reported first. No new row, so `archive_unconsidered.txt` is untouched. The umbrella stays
`Unchecked`, its reason narrowed to sfnt; a Type 1 program run whole leaves its population. `type1_divided` now
serves both. The fuzz target `type1_conformance` runs the charstrings under 100 000. 13 interpreter tests (the book's
`C` of section 6.6, Example 1 of section 8.1 and section 8.3's Flex conform), one row test.

**Evidence.** 4 485 documents, 548 Type 1 programs: 546 run whole, 2 not located, none past the budget; 467 conform,
79 depart (76 under a conforming structure, in 36 files) — mostly TeX Computer Modern faces whose `vstem3` centres are a
unit uneven (45) or mix `vstem3` with `vstem` (29); ADR 7373 names each reading. The converter refuses the row on 37
pdf.js files per profile (from 10) and 11 of its other corpora's (from 7). `type1_under_cid_font`'s fixture (lane 4's
crate, test file only) never defined its `Subrs`, wrote `Subrs` 3 as `3 return` and a Flex whose control points
leave the extreme with no `OtherSubrs`: it is now written to the book.

**Teaching and ledger.** No stamped teaching stage rests on a changed file (the stamp check passes untouched). §9.9
(`implemented`) gains the interpreter, a sentence and two tests; PDF/A's rows keep their status. No owner audit file.

**Gates.** `final.sh` over `pdf-font`'s 33 reverse dependencies and itself, on the final source, stamps equal: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (9 744 run, 9 744 passed), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, the
validator's corpus 0, the converter's corpus 0, corpus 0, raster golden 0, drawn-while-read 0; conformance 100 only on
this paragraph's placeholder, rerun alone after it was filled: 0. A first run failed nextest on the fixture alone.

**Left, in order.** (1) Lane 4's answer for the row's charstring findings. (2) The sfnt validator. (3) Round 2863's
`OpenType` `CFF ` `.notdef` and XMP forms.
