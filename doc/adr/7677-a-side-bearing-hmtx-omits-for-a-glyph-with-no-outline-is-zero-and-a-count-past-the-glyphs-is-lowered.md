# 7677 — A side bearing `hmtx` omits for a glyph with no outline is written as zero, and a `numberOfHMetrics` past the glyph count is lowered to it

Session 2934. Status: **accepted**, built in `crates/pdf-font/src/sfnt_followed.rs`
(`pdf_font::sfnt_conformance::with_format_followed`, `NotFollowed::BearingUnstated`,
`NotFollowed::DrawsOtherwise`), answered at the converter by `crates/pdf-archive-convert/src/sfnt_format.rs`
under the rewrite `sfnt-font-format-followed`. Context: ADR 7429 (the judge and its row
`fonts/sfnt-programs-follow-their-format`), ADRs 7557, 7621 and 7622 (what the row already restates), ADR
3621 (a missing advance is never written as zero) and ADR 3642 (a missing bearing taken from the glyph's
box, proved). Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9
(Table 124) and §9.2.4. The `hmtx` and `hhea` pages of the TrueType Reference Manual's chapter 6 and of the
OpenType specification 1.9.1, read on their sites and paraphrased (`doc/third-party-data.md`).

## The question

After ADR 7622, 15 pdf.js files a profile stop first on an `hmtx` table shorter than `numberOfHMetrics`
and the glyph count make it, and one more (`issue2537r`, among round 2927's five others) on an `hhea`
stating 2 194 pairs for 60 glyphs. Is any of them recoverable without inventing a value — by writing the PDF's own `/Widths` into
`hmtx`, by a reduced `numberOfHMetrics`, or otherwise?

## What the texts say

- **Both `hmtx` pages** size the table from two counts: `numberOfHMetrics` advance-and-bearing pairs, then
  a bearing alone for each glyph past them, their number the glyph count `maxp` states less
  `numberOfHMetrics`. OpenType has the last pair's advance apply to every glyph past the pairs; the Manual
  says a monospaced font needs one pair and may not omit it.
- **OpenType's `hmtx`** says a glyph with no contours has no `xMin` or `xMax`, and that its bearing
  should be zero. The Manual says nothing of such glyphs.
- **`hhea`** names `numberOfHMetrics` as the count of pairs in `hmtx`; neither page bounds it otherwise,
  but a count above the glyph count leaves the bearing array a negative number of entries.
- **Neither text says what a reader does with a table shorter than its counts.**

## What the programs hold (a debug probe of each file's programs)

Every one of the 24 short tables in those 15 files holds **every advance**: the table holds all its pairs and ends inside, or at the
start of, the bearings that follow. The missing values are bearings only. In 23, every glyph whose
bearing is missing has no outline — `loca` gives it an empty range (subsets that kept the glyph count and
dropped the glyphs). In the 24th (`bug868745`) `loca` is itself shorter than the glyph count, a `loca`
departure refused by name (ADR 7679). In `issue2537r`, `hmtx` holds all 2 194 pairs, so a reader takes
each of the 60 glyphs' pairs at its own index and the 2 134 past them belong to no glyph.

## Decision

**`/Widths` are not written into `hmtx`.** No program here lacks an advance, so the question has no
instance; where one does, it stays refused (ADR 3621). `/Widths` state an advance for a *code*, in text
space, for the codes the font dictionary names: a glyph no code reaches has none, and a width scaled to
`unitsPerEm` is the converter's rounding, not the producer's number.

**A bearing the table omits is written as zero for a glyph with no outline, and nothing else is.** For
such a glyph the bearing positions nothing: OpenType gives it the value zero, its box is the empty box
`sfnt::bearing_from_box` already answers zero for (ADR 3642), and the reader this tree draws with
(`skrifa`, which places a glyph's points by `xMin` less the bearing, reading an absent bearing as zero)
draws it the same before and after. A glyph with an outline whose bearing is missing is refused by name
(`NotFollowed::BearingUnstated`): its bearing moves its points in such a reader, and neither its box nor
the absent value is a statement the program makes of it. The table keeps every byte it had; the bearings
are appended.

**A `numberOfHMetrics` above the glyph count is lowered to the glyph count, where `hmtx` holds every
pair it states.** Every glyph keeps the pair the producer wrote for it, at its own index; the pairs past the glyph count were read by no glyph, and stay
in the table as they are, so `hmtx` is unchanged and `hhea` changes in that one field. A lower value
(the last advance repeated, as OpenType allows) is not taken: it would also drop bearings the producer
wrote, and no departure asks for it — where the bytes do say it, they say it as well at the glyph count.
Where `hmtx` holds fewer pairs than the stated count, it stays refused: `read-fonts` reads the pairs as
one array or not at all, so such a source is drawn with no advances, and the lowered count would give
every glyph one.

**What is proved.** `hhea` the source's but for `numberOfHMetrics`, written as the glyph count below
the stated one; `hmtx` the source's bytes followed by zeros only, up to the length the counts take; every
other table as ADRs 7557, 7621, 7622 and 7678 prove them. Where `hhea` or `hmtx` was written, every glyph drawn through
`skrifa` unhinted is compared point for point (`as_read::sfnt_draws_alike`, ADR 3642's proof), and the
result is judged again.

## Considered and not taken

- **The glyph's box for a glyph with an outline** (ADR 3642's answer on the metrics route). There it
  comes with an advance restated and is proved to draw alike; here the bearing would move the glyph in
  `skrifa`, so the proof would refuse it anyway, and no program in the corpus needs it.
- **Truncating `hmtx` to the lowered count.** It drops bytes the row does not ask to drop.

## Consequences

- 23 of the 24 short tables are restated (the debug probe, before the corpus run), and so is
  `issue2537r`'s count, whose program then stops on `head`'s `indexToLocFormat` (ADR 7679).
- Reopened by a text saying what a reader does with a short `hmtx`, or a reader here that reads a glyph
  with no outline's bearing.
