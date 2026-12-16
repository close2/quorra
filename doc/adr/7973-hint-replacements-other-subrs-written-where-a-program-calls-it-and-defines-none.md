# 7973 — Hint replacement's `OtherSubrs` written where a program calls it and defines none; Flex's joining point refused

Session 2971. Status: **accepted and built** in `crates/pdf-font/src/type1_followed.rs` (`OTHER_SUBRS_DECLINING`,
`with_other_subrs_given`) and `crates/pdf-font/src/type1_conformance/charstrings.rs` (`Judged::flex`), reached through
`pdf_font::type1::with_format_followed` and answered at the converter by `crates/pdf-archive-convert/src/type1_format.rs`
under the rewrite `type1-font-format-followed`. Context: ADRs 7237, 7325, 7445, 7837, 7910. Clauses: ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Type 1 Font Format (1990), chapter 8 and
sections 8.1, 8.3 and 8.4 and Appendix 3, cited by page and paraphrased (`doc/third-party-data.md`).

## The question

Two programs of pdf.js's corpus, `bug860632` (a Helvetica of Adobe's notice) and `issue4630` (a Verdana `ttf2pt1` wrote),
are refused on `fonts/type1-programs-follow-their-format` because their charstrings call `OtherSubrs` entry 3 and the
Private dictionary defines no `OtherSubrs`. Can the program be made to state one without changing a drawn figure, and
which array?

## What the programs state

Both hold `Subrs` 0 to 3 exactly as section 8.4 gives them, and `Subrs` 4 is `1 3 callothersubr pop callsubr return`,
section 8.1's hint-replacement sequence, which glyphs call with the index of a stems-only entry. No glyph reaches
entries 0 to 2: neither uses Flex.

## What the text says

- Chapter 8 (page 68): a program using Flex or hint replacement must include some PostScript implementation of the
  `OtherSubrs` entries, for the Type 1 BuildChar of a PostScript interpreter; rasterizers such as ATM choose internal code
  by the entry number and ignore the procedures; and in any case the first four entries must be handled according to
  the semantics the document defines. The program's departure is the missing implementation, not anything a glyph runs.
- Section 8.1 (pages 69 and 70) defines entry 3's semantics: the procedure leaves `subr#` where the interpreter can
  discard hints mid-outline, and otherwise removes it and leaves 3, so `callsubr` runs `Subrs` 3, which does nothing and
  the new hints are ignored.
- Appendix 3 (page 96): where Flex is not used, entries 0 to 2 may be null procedures `{ }`; the appendix's code is
  Adobe's, licensed only as printed and only to a font whose outlines are not derived from an Adobe font's, which a
  converter cannot know (`bug860632`'s notice names Adobe). It also asks code of one's own not to use the name `FlxProc`.

## Decision

**Where the Private dictionary defines no `OtherSubrs`, every charstring was judged, and no run calls entry 0, 1 or 2,
the array `[{} {} {} {pop 3}]` is written directly after the `begin` opening the Private dictionary**, its stated size
raised by one, as ADR 7325 writes a given entry. Entries 0 to 2 are the appendix's null procedures; entry 3 is section
8.1's answer for an interpreter that does not discard hints, the one answer correct on every interpreter. No outline
command, operand or charstring byte changes. An interpreter that reads the entries by number (section 8's "in any case")
draws and hints as it did; a PostScript BuildChar, which could not run the program before (the array was undefined),
now runs it with the hints in force at the start kept — section 8.1's own outcome for it. The program is judged again
whole and every glyph drawn from both through `pdf_font::type1::Program` at the program's own points (ADR 7837).

Not written, refused by name as before: a program whose runs call Flex's entries 0 to 2 with no array. Flex's procedures
compute the curve's points; a null procedure would leave a PostScript BuildChar drawing no curve, and Appendix 3's code
is Adobe's under the condition above, so the converter has no array of its own to state there.

## Flex's joining point, `issue3207r`

Janson Text Bold's `/N` states a Flex whose joining point sits 4 units below its ends while its control points sit at 5
and 3. Section 8.3 (page 72) makes a curve a Flex candidate only where the joining point and the two control points
beside it are at the extreme. Moving them moves the outline; writing the two curves as plain `rrcurveto`s drops the
flattening at small sizes the producer asked for (section 8.3, page 74: below the height control the curves become one
line). Either is this converter's choice. **Refused by name**, unchanged.

## Consequences

`bug860632` converts at both parts; `issue4630` is restated on this row and then asks for `counter-control-hint` (ADR
7445's loss, for its `vstem3`s), and converts at both parts with it. veraPDF passes the four outputs, and page 1 of each
renders pixel for pixel as the source's. `issue3207r` stays refused by section 8.3.
