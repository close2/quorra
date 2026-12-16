# 7910 — A `Subrs` entry that finishes the glyph is written ending with `return`

Session 2963. Status: **accepted and built** in `crates/pdf-font/src/type1_hints_restated.rs`
(`returned`, `HintsRestated::returning`), reached through `pdf_font::type1::with_format_followed`
and answered at the converter by `crates/pdf-archive-convert/src/type1_format.rs` under the rewrite
`type1-font-format-followed`. Context: ADRs 7237, 7325, 7373, 7445, 7837. Clauses: ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Type 1 Font Format
(1990), section 6.4 and chapter 8, cited by page and paraphrased (`doc/third-party-data.md`).

## The question

`fonts/type1-programs-follow-their-format` refuses 14 pdf.js documents and 9 of `doc/corpora`'s in
every `archive_corpus` sweep. By the cause each stops on (`quorra-transform archive`, sorted):

| cause | files |
|---|---|
| `BlueScale` × the tallest zone (24 units) ≥ 1, section 5.6 | 7: `issue17540`, `arsimon_1`, `joie12092-sup-0001-si`, `mattgib_1`, `meeram_1`, `Montenegro2021`, `3253-Article Text-…` |
| a subroutine that does not end with `return`, chapter 8 | 4: `bug1157493`, `issue11150_reduced`, `issue3207r`, `12884_2006_Article_120` |
| `OtherSubrs` 0 to 3 called, none defined, chapter 8 | 2: `bug860632`, `issue4630` |
| one each | `issue1453` (odd `dotsection`s, 8.2), `issue18548_reduced` (a `Subrs` entry not held), `issue1905` (zones 0 apart, 5.8), `issue2176` (`BlueShift` real, Figure 2b), `issue2462` (`vmoveto` in Flex, 8.3), `issue7769` (`lenIV -1`), `issue845r` (real blues, 5.3), `issue14462_reduced` (charstring never defined, 2.4), `303226` (Flex 96 units tall, 8.3), `504076` (no `closefile`, 2.4) |

The largest group states a hint parameter of the producer's: section 5.6 gives `BlueScale` as the point size
below which overshoots are suppressed, and the restriction on it against the zones as mandatory; any other
value is a different point size, chosen here (ADR 7325 refuses it). The next is a question of form.

## What the four programs state

In each, one `Subrs` entry ends `closepath endchar return` (`dotsection endchar return` in `bug1157493`),
and every glyph calling it (2, 2, 2 and 22 glyphs) calls it by a literal index as its last command. The
`endchar` finishes the glyph inside the call; the `return` after it is reached by nothing.

## What the text says

Chapter 8 (page 67) has a charstring subroutine end with the `return` command. Section 6.4 (pages 50 and 51)
has `endchar` finish a character's outline as its last command. A glyph `… n callsubr` whose entry `n` ends
`… endchar` runs the same commands in the same order as a glyph `… n callsubr endchar` whose entry ends
`… return`: the only command added to the run is the `return`, which draws nothing.

## Decision

**Where every charstring calling such an entry by a literal index calls it last, the entry is written
ending with `return` where its `endchar` stood, and each glyph calling it gains the `endchar` after its
call.** An entry ending with a call of such an entry finishes the glyph the same way and is written
ending with `return` after that call. Nothing a producer stated is chosen: the outline commands, their
operands and their order are the program's. The program is judged again whole (structure and charstrings),
and every glyph's name, advance and outline is drawn from both programs through `pdf_font::type1::Program`,
whose points are the program's own (ADR 7837); any difference refuses.

Not restated, refused by name as before: an entry that runs out with neither `return` nor `endchar`
(what follows was never stated); one called where commands follow the call (they never ran, and would);
one reached only by an index the charstring computes (no call site to give the `endchar`).

## Consequences

The four programs are restated at their entries and judged again. `issue11150_reduced` and
`12884_2006_Article_120` convert at both parts (veraPDF passes all four outputs; page 1 of each renders
pixel for pixel as the source's). `issue3207r` stops next on a Flex curve whose joining point is not at the
extreme (section 8.3), and `bug1157493` on an accented glyph's `seac` after a sidebearing other than its base
glyph's (section 6.4): each a value of the producer's, refused by name. The other 19 stay refused by the
cause above.
