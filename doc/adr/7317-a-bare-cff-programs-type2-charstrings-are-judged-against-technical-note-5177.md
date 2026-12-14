# 7317 — A bare CFF program's Type 2 charstrings are judged against Technical Note #5177

Session 2889. Status: **accepted**, built in `crates/pdf-font/src/cff_conformance/charstrings.rs`
(`pdf_font::cff::conformance::charstrings::judge`, `judge_within`, `BUDGET`, `Judged`, `Reach`, `Departure`, `Fault`),
`crates/pdf-font/src/cff_conformance.rs` (`locate`) and `crates/pdf-archive/src/table/fonts.rs`
(`fonts/compact-font-programs-follow-their-format`, `programs_not_judged`). Context: ADR 6439, which asked for an
interpreter under a budget; ADR 7173, which judged the layout and left the charstrings; ADR 7237, the Type 1 half.
Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Technical
Notes #5176 (section 14) and #5177 (16 March 2000), cited by section and paraphrased — the notice grants no copying
(`doc/third-party-data.md`).

## The question

#5176 section 14 hands a `CharStrings` INDEX's objects to the charstring format `CharstringType` names, Type 2 by
default, which #5177 defines. ADR 7173 judged everything of a bare CFF program but those objects. What does judging
them take, where does the verdict go, and what bounds the work?

## Decision

**An interpreter of its own.** `charstrings::judge` runs every glyph of every font in the program to its end: each
number and operator of the charstring, every subroutine it calls through section 4.7's bias, with the stack and the
transient array the note gives, and names each departure as a typed `Fault` with the section that states the rule —
the encoding and its reserved operators (3.2, 3.3, Appendix A), five of Appendix B's six limits (the sixth, 65 536
subroutines, an INDEX's Card16 count cannot pass), each operator's argument count (4.1 to 4.7), the optional width at the first stack-clearing
operator alone (3.1), section 3.1's order of hints, path and `endchar`, the masks' length and spare bits and the `hm`
stem forms a `hintmask` asks for (4.3), the subroutines' ends and `return` (2.3, 4.7), and Appendix C's `seac` form
(codes `StandardEncoding` names, components the font holds, no nesting). The drawing readers are not shared: they stop
at what they cannot draw, and the layout is found by `cff_conformance`'s own readers (`locate`), which accept exactly
what `judge` does not report. What is not judged — the hints' geometry, what the note leaves undefined rather than
forbids, a `seac` component by name in a CID-keyed or Expert-charset font, `CharstringType` 1, the `should`s — is the
module comment's list, each with its reason. Where the note leaves a value undefined (division by zero, `random`), the
run takes a fixed one so the verdict is a function of the bytes.

**The same row.** The verdict is `fonts/compact-font-programs-follow-their-format`'s: #5176 section 14 makes the
charstrings part of the format the row already holds a program to, its `asks` now says so, and a new row would claim a
second half of one text. One finding a program still, the layout's first: a layout that departs is reported as before,
and only a program whose layout conforms is reported for its charstrings. The umbrella row stays `Unchecked` (sfnt and
the Type 1 commands remain), its reason narrowed; its population no longer names a bare CFF program whose charstrings
ran whole, and names one past the budget, unlocatable, or of `CharstringType` 1 with that reason.

**The budget.** Every number and operator run costs one; `BUDGET` is 50 000 000 a program. A program that reaches it
is `Reach::PastBudget` — named as not judged, never refused, as ADR 6439 asked — and what was found before stands. The
census below found the most demanding program on this disk at 4 680 605 (pdf.js `issue8795_reduced`, a CID-keyed font
of 19 916 glyphs, 0.07 s); the next three ran 2.7 M, 1.7 M and 0.5 M. The budget is that work ten times over, so no
producer's font is expected to stop short, and at about 15 ns a step a crafted program whose subroutines call each
other ten deep stops within a second.

## What a corpus says

Evidence, not the definition. Over the 4 485 documents round 2879 counted: 1 368 bare CFF programs; 1 347 ran whole,
21 are not located (their layout departs, ADR 7173's row reports them), none is past the budget and none states
`CharstringType` 1; 1 314 conform and 33 depart. All 1 347 ran in 0.57 s together. The departing programs are in nine
files: govdocs1's error set (`020747`, `178360` with twelve, `477139`), built broken; pdf.js `issue6132` (thirteen
programs whose curves and lines run with an empty stack), `endchar.pdf` (a `vvcurveto` with none), `issue18030` (two
`endchar`s, the second after the end), `issue8097_reduced` (a `callgsubr` into an empty Global Subr INDEX),
`bug1529502` (a `cntrmask` before any stem) and `issue10084_reduced` (an `hstem` after `vstem`). Each is the note's text
read as written; two were checked byte by byte.

## Consequences

- No new row: the converter's `archive_unconsidered.txt` already names this one for lane 4, whose answer now has the
  charstrings to meet as well.
- The fuzz target `cff_conformance` runs the charstrings too, under a budget of 100 000, and holds the work inside it.
- Left of ADR 6439: the Type 1 charstrings' commands (chapter 6, and #5015 where a program uses it) under a budget
  of the same kind, and the sfnt validator.
