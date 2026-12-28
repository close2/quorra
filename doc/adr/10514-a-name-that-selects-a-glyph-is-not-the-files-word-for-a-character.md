# 10514 — A name that selects a glyph is not the file's word for a character

Status: accepted, 2026-12-27. ISO 32000-2 §9.10.2, §9.6.5.1, §9.6.5.2. Code: `Refiled::keep_the_characters` in
`crates/pdf-archive-convert/src/font_files.rs`, `font_files/type1_names.rs`, `fonts/assumed_names.rs`. Tests: `archive/truetype_over_cff.rs`,
`archive/machine_face.rs`. Extends ADR 10272 and amends ADRs 3078 and 2147; mends `3365-C02` and `3365-C04`.

## Context

A name in an `/Encoding` does two things. It selects a glyph, and §9.10.2 reads the character by it where the font has no `/ToUnicode`. Two routes wrote names for
the first purpose and left the second to them:

- A `TrueType` font over an OpenType program with `CFF ` outlines is written as `Type1` (ADR 3078), and each code is named by its glyph's name in the program's
  charset. A producer may send U+0391 to a glyph the charset calls `A`. The page then read otherwise than in the source, and nothing said so.
- A face embedded for a font that states no encoding is selected by the names this reader drew it by. Where neither the file nor a clause gives them, they are this
  reader's choice, and the archive stated them as the producer's. A symbolic `TrueType` font takes no encoding (§9.6.5.4), and there the embedded program says the
  same: its `cmap` was made, or is asked, for the character the glyph was chosen by.

## Decision

The names stay, because they select the glyphs. A `/ToUnicode` goes beside them wherever a code shown would read otherwise than it does in the source. It is
`map_beside`, which an encoding given to an embedded font uses (ADR 10272): what the file states of a code stands, and a code shown that nothing states is U+FFFD. The
report has a line for each such map.

The assumed name of the second route is often the right word, because the glyph was chosen by it. It is not kept as text all the same. The fonts this meets are
symbolic, unembedded and without an encoding; a machine without the face draws a letter where the producer drew a sign, and the archive would be searched for a
word nobody wrote.

The rows about `/ToUnicode` write a map of their own at Levels U and A, and theirs is the one the font names.

## Consequences

A retyped font needs the survey of what is shown, which is made for it where no other repair asked for one.

A code whose character this reader only counts on to (ADR 10218) loses it where the charset's name for the glyph is a character's name: the encoding cannot go, as it
can from a `TrueType` font. That is the loss `unknown-character`, asked at the row that has the font written so (`fonts/font-programs-filed-by-their-format`, and
`fonts/font-programs-embedded` for the assumed names) as it is asked for an encoding this program gives. The profiles that take it there take it here:
`as-shown`, `at-least-a-scan` and `state-every-loss`. The others refuse the file by the name of the font.

**A producer's map this reader did not read whole costs none of this.** It may hold an entry that is no entry, be based on more maps than the reader follows, or state
more ranges than it reads. The first answer was to refuse the file, because such a map may say something of a code shown. That is the most expensive answer there is, for
a flaw that is mostly in codes no page shows. So:

- The maps past the reader's depth are read (`to_unicode/chain.rs`, ADR 10390), so what they state is known.
- Where the map goes on past a bound of this program's, it stays, and the characters it is not known to state go in beside it as entries.
- Where it holds an entry nobody can read, the map written holds what was read. That row asks its own loss, `font-maps-as-read`.
- A code shown that nothing read names is U+FFFD. The line about the font counts these codes and says which part of the map was not read and may name them.

A map written again at part 4 leaves out codes nothing is stated for, and the names of the `Type1` encoding would speak for those. `beside_the_names` puts U+FFFD there.
