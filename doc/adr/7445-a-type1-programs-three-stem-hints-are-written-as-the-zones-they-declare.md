# 7445 — A Type 1 program's three-stem hints are written as the zones they declare

Session 2905. Status: **accepted**, built in `crates/pdf-font/src/type1_hints_restated.rs`
(`HintsRestated`), `crates/pdf-font/src/type1_followed.rs` (`with_format_followed`, `NotFollowed::Runs`),
`crates/pdf-archive-convert/src/type1_format.rs` (`Followed::drops_counter_control`) and
`crates/pdf-archive-convert/src/decision.rs` (`Loss::CounterControlHint`, the loss
`counter-control-hint`). Context: ADR 7325, the converter's answer for the structure half of
`fonts/type1-programs-follow-their-format`; ADR 7373, which made the row judge the charstrings. Clauses:
ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Type 1
Font Format (1990) sections 5.1, 6.4 and 8.1, cited by section and page and paraphrased
(`doc/third-party-data.md`).

## The question

ADR 7373's judge refuses the row on programs whose charstrings depart, most of them TeX's Computer
Modern faces: 45 programs state `vstem3` zones whose centres are one unit uneven, 29 mix `vstem3` with
`vstem` across a hint replacement. What does the converter write for each departure class?

## Decision

**`hstem3` and `vstem3` against section 6.4's restrictions: written as the three zones, at a loss.**
Pages 53 and 54 give the three-stem form two restrictions (equal outer widths, equal centre spacing)
and forbid it beside the one-stem form of its direction in one charstring. `x0 dx0 x1 dx1 x2 dx2
vstem3` is written `x0 dx0 vstem x1 dx1 vstem x2 dx2 vstem`, the producer's bytes for every number,
and every such command of that direction in the program is, `Subrs` included, because a hint
replacement entry serves glyphs that conform and glyphs that do not. The one-stem form takes any
zones that do not overlap (page 54), so the result conforms and both classes go at once.

**No outline moves**, and that is the book's own division: section 6.4 lists the three-stem commands
under *Hint Commands*, apart from the path construction commands an outline is made of, and section
5.1 calls hints declarative constraints a rasterizer reads. The restatement is judged again and every
glyph drawn from both programs through `read-fonts`; a difference is refused.

**It is not lossless, and is not called so.** The three-stem form also says "these stems and the
counters between them will all be controlled"; three `vstem`s say nothing about the counters. A
hinting rasterizer at small sizes may space an `m`'s legs differently. That request, stated with
numbers the format does not let it be stated with, is the loss `counter-control-hint`, class
*presentation or behaviour*. This viewer draws Type 1 programs unhinted (`LoadedFont`'s `hinting`
cell, ADR 0727), so its window shows the same before and after: `as-shown` and `as-if-printed` take
it as `discard`, `state-every-loss` as `append-statement` then `discard`, as each profile's sentence
reads a presentation loss the window does not show (the `cid-to-gid-map-present` precedent, ADR 7157).
Considered and not taken: #5015's Counter Control (OtherSubrs 12 and 13), which states counter groups
without the equal-spacing precondition, needs `OtherSubrs` entries these programs do not define and a
reading of a supplement no reader here interprets; and moving one zone a unit to even the centres,
which chooses a value for the producer.

**Bytes after a glyph's `endchar` (or `seac`): removed, no loss.** Page 51 makes `endchar` the last
command of a character's outline; nothing reads what follows.

**Every other class is refused by name** (`NotFollowed::Runs`, cause `the Type 1 program's format`):
a `Subrs` entry ending in `endchar` (page 67; inlining it rewrites the call graph), Flex without
`OtherSubrs` or written with `hmoveto` (section 8.3), an odd `dotsection` (8.2), a `seac` `asb` other
than the accent's sidebearing, a feature taller than `BlueShift` allows, a missing `Subrs` entry. Each
states a value only the producer could correct.

**Where.** The scanner and rewrite live beside the structure's restatement in `pdf-font`, reusing
`type1_glyphs_given.rs`'s tokeniser (`blobs`); the judge (ADR 7373) is unchanged. A charstring keeps its
`lenIV` random bytes and only its count before `RD` changes; the encrypted portion keeps its four.

## Consequences

- The converter's refusals for the classes above now name the charstring departure; before, the
  program was written unchanged and refused by the output's own check.
- Left: the CFF row's six pdf.js files (round 2889's *Left*), the same treatment for Type 2.
