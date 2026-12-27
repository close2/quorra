# 10302 — What the archive may say of a code is decided in one place

> **Amended by ADR 10626**: the one place also answers what becomes of a character only counted on to.

Status: accepted, 2026-12-26. Context: ISO 32000-2 §9.6.5.4, §9.10.2 and §9.10.3, ISO 19005-2 sections 6.2.11.6 and 6.2.11.7.2, ISO 19005-4
sections 6.2.10.6 and 6.2.10.7; ADRs 5038, 9869, 10001, 10021, 10098, 10218, 10272, 10278, 10279; review 3344, findings C01, C02 and C03.
Amends ADR 5038 (which targets), ADR 10272 (the counted code) and ADR 10279 (at which rows). Code:
`crates/pdf-archive-convert/src/to_unicode/said.rs`, `by_code.rs`, `beside_encoding.rs`, `unknown.rs`, `to_unicode.rs`, `sites.rs`,
`fonts/truetype_cmap.rs`, `fonts/made_symbolic.rs`, `redrawn.rs`, `redrawn/written.rs`, `decision.rs`, `prepare.rs`. Tests:
`tests/archive/characters_of_a_given_encoding.rs`, `tests/archive/redrawn.rs`.

## The question

Six routes write a `/ToUnicode`: for a font that owes one, beside an encoding given to a font, for a font whose encoding is removed, for one
whose `cmap` is restated, for a face made symbolic, and for a font redrawn. Each decided for itself what a code means, and they differed:

- the map beside an encoding wrote U+FFFD over characters this reader counts on to past a range's last defined code (ADR 10218), and the
  report said that nothing was lost (C02);
- an encoding given to a font named the codes that its rewritten map leaves out on purpose (C01);
- a redrawn font lost counted characters and nothing said so (C03);
- at Level B and part 4 a removed `/Encoding` took its characters with it. A font whose `/Differences` name `Euro` and `Lslash` read as `!`
  and `"` in the archive, with nothing said. ADR 5038 wrote the map only where Level U or A asks for one.

## Decision

1. **`said.rs` answers for every route.** A code is *stated* (the file gives a character, in ADR 10098's order), *counted* (this reader counts
   on to one) or *unknown*. A stated character is written. A counted one is never written as a mapping, since the file does not state it.
   It is kept by writing the count, and `by_code::gathered` is the one place that does so and that says which counts it could not keep.
2. **Beside an encoding**, for a code a page shows:

   | the file | the encoding | written | loss |
   |---|---|---|---|
   | states a character | either | that character | none |
   | nothing; counted | names no character | the count | none |
   | nothing; not counted | names no character | no entry | none |
   | nothing; not counted | names one | U+FFFD | none |
   | nothing; counted | names one | see 3 | see 3 |

3. **A counted code the encoding names.** §9.10.2 reads the name before any reader's choice, so no count can answer beside it. At Level B and
   part 4 the font is made symbolic instead, by the restated `cmap` of ADR 2520. It then states no encoding, so its map and its count
   answer as before and nothing is lost. Where not every font of the row can be restated, and at Levels U and A, the code is U+FFFD at the
   loss `unknown-character`. There a symbolic font owes a character for each code shown, so it would lose the same one. For the same reason
   a counted code that the encoding gives no glyph is U+FFFD at those levels: that font has to become symbolic.
4. **The loss is asked at the row of the encoding.** The font is named in the report, and on the statement page at that row, with how many
   of its codes were counted. Each profile that accepts `unknown-character` says so at that site (ADR 9869).
5. **A removed encoding leaves a map at every target.** It holds what the font said while it had the encoding, beside what its own map says,
   counts included. A code the producer's map calls U+FFFD stays so. Where an entry of the producer's map was not read, that map is kept
   whole and none is written, because the entry might be lost with it.
6. **A redrawn font that cannot keep a count takes the loss.** The profile is asked, the number is in the report, its JSON, the
   history and the statement page, and a font whose loss is not accepted is not redrawn.

## Not taken

- **The counted character as a mapping.** It would turn this reader's choice into the file's statement (ADR 10001).
- **The review's table as it stood.** It gives U+FFFD and the loss for every counted code the encoding names. At Level B and part 4 the
  symbolic font keeps the character, and what keeps more comes first.
- **The code left without an entry beside the encoding.** It would read as the encoding's name, a character nobody stated.
- **The font redrawn, or the page as a picture.** Each loses more than one character's value.

## Cost

A document whose encoding row is answered this way may have its fonts' `cmap`s restated twice, once to learn whether every font can be.
Fonts that lose an encoding gain a map stream of a few kilobytes at Level B and part 4.

## Left open

Whether a counted character may be stated at all is Q2839, the owner's.
