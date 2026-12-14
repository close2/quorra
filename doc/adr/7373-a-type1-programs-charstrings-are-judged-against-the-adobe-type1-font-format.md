# 7373 — A Type 1 program's charstrings are judged against the Adobe Type 1 Font Format

Session 2896. Status: **accepted**, built in `crates/pdf-font/src/type1_conformance/charstrings.rs`
(`pdf_font::type1::conformance::charstrings::judge`, `judge_within`, `BUDGET`, `Judged`, `Reach`, `Departure`,
`Fault`, `FlexShape`, `CounterOrder`), `crates/pdf-font/src/type1_conformance.rs` (`sources`) and
`crates/pdf-archive/src/table/fonts.rs` (`fonts/type1-programs-follow-their-format`, `type1_divided`,
`programs_not_judged`). Context: ADR 6439, which asked for an interpreter under a budget; ADR 7237, which judged the
structure and left the commands; ADR 7317, the Type 2 half, whose shape this follows. Clauses: ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Type 1 Font Format (1990, chapters 6 to
8) and Technical Note #5015 (section 2.2), cited by section and page and paraphrased — neither notice grants copying
(`doc/third-party-data.md`).

## The question

ADR 7237 located every charstring and counted its random bytes, and left what the commands say. What does judging
them take, where does the verdict go, and what bounds the work?

## Decision

**An interpreter of its own, beside the structure's reader.** `charstrings::judge` takes the program and the
portions `type1::conformance::judge` takes, reads the charstrings, `Subrs`, `lenIV`, `BlueShift` and whether
`OtherSubrs` is defined through the structure's own reader (`sources`), decrypts each charstring under section 7.3's
key 4330, and runs every glyph to its end through every subroutine it calls. Each departure is a typed `Fault`
with the section and page that state the rule: the encoding (sections 6.2 and 6.3, Appendix 2), the 24-number stack
(6.1), a number past 32 000 not divided below it (6.2's note), each command's operands (6.4), `hsbw` or `sbw` first
and once and `endchar` or `seac` last (pages 50 and 51), `hstem3` and `vstem3`'s restrictions and their exclusion of
the one-stem form (pages 53 and 54), `setcurrentpoint` after a `pop` (page 56), subroutines that return and nest ten
deep (pages 55, 67 and 68), `callothersubr` and its `pop`s (page 68), Flex's sequence and curve (section 8.3, with
`BlueShift` above the feature's height, page 74), hint replacement's subroutine (8.1), paired `dotsection`s (8.2),
section 8.4's first four `Subrs` entries, `seac`'s codes, components and sidebearings, and #5015's Counter Control
calls. Subroutine calls and returns are how a charstring reaches its commands, not commands of the outline, so a
`callsubr` may precede `hsbw`. An `OtherSubrs` entry other than 0 to 3 hands its arguments back to the `pop`s in
order, as chapter 8 says an interpreter that does not know the entry does. What is not judged — the stems' overlap and
ghost-stem geometry, `FontBBox` against `seac`, `seac`'s components in the font's own `Encoding` (the structure's
reader keeps where a name is put, not which), the `should`s — is the module comment's list, each with its reason.

**The same row.** The verdict is `fonts/type1-programs-follow-their-format`'s, whose `asks` now names the
charstrings: Table 124 holds the program to one specification, and a second row would claim a second half of one
text. One finding a program, the structure's first: only a program whose structure conforms is reported for its
charstrings. The umbrella `fonts/font-programs-conform-to-their-own-specifications` stays `Unchecked` (sfnt remains),
its reason narrowed; its population no longer names a Type 1 program whose charstrings ran whole, and names one past
the budget or whose structure hides its charstrings with that reason.

**The budget.** Every number and command costs one; `BUDGET` is ADR 7317's 50 000 000 a program. A program that
reaches it is `Reach::PastBudget`, named as not judged, never refused, and what was found before stands. The census
below found the most demanding Type 1 program at 100 293 (pdf.js `issue2462`, 848 glyphs, 8 ms): the budget is five
hundred times that, one number for both charstring judges.

## What a corpus says

Evidence, not the definition. Over ADR 7237's 4 485 documents: 548 Type 1 programs; 546 ran whole, 2 are not located
(their structure hides the charstrings, which ADR 7237's reader reports), none past the budget; 467 conform and 79
depart, 76 of them in programs whose structure conforms, in 36 files. All 546 ran in 0.35 s together. The readings to
know about, each the book read as written: 45 programs, most of them TeX's Computer Modern faces (`tracemonkey` and
its six variants, `cweb`, Isartor's fonts), state `vstem3` zones whose centres are one unit apart from even (`/T` in
`cweb`: `0 69 202 69 403 69`, centres 202 then 201 apart), where page 53 says they must be equal, and 29 mix `vstem3`
with `vstem`, in the ones read through a hint replacement subroutine, which page 54 forbids; six end a subroutine with `endchar` rather than `return`
(`issue3207r`, `bug1157493`), page 67; four state a `seac` `asb` other than the accent's own sidebearing
(Isartor's `/Agrave`: 10 against `/grave`'s 52); `bug860632` and `issue4630` call Flex with no `OtherSubrs` array;
`issue2462` writes Flex's points with `hmoveto` and `vmoveto`; `issue1453` an odd `dotsection`; `issue845r` bytes after
`endchar`; `issue18548_reduced` calls a `Subrs` entry it lacks; govdocs1's `303226` states a Flex feature taller than
20 units. Four (`cweb`, `issue3207r`, Isartor's `/Agrave`, `issue2462`) were decoded by hand, independently of this reader.

## Consequences

- No new row: `archive_unconsidered.txt` already names this one for lane 4, whose answer now meets the charstrings
  too; the converter's newly refused files are in the round's report.
- The fuzz target `type1_conformance` runs the charstrings too, under a budget of 100 000, and holds the work inside
  it.
- Left of ADR 6439: the sfnt validator.
