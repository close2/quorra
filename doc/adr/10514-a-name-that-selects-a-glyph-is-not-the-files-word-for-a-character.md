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

No profile changes. A retyped font needs the survey of what is shown, which is made for it where no other repair asked for one.

A code whose character this reader only counts on to (ADR 10218) loses it where the charset's name for the glyph is a character's name: the encoding cannot go, as it
can from a `TrueType` font. The line in the report says how many. It is not asked as a loss, which `standard_encodings` does for the font it is given beside.
