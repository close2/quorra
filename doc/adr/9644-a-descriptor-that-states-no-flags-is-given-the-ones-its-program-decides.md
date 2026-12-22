# 9644 — A descriptor that states no Flags is given the ones its program decides

Status: accepted. Session 3193. Review 3171 findings T13 (its converter's half) and T12. Clauses: ISO 32000-2 §9.8.1,
§9.8.2, §9.6.5.4; ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2. Builds on ADRs 2686 and 9590.

## Context

Table 120 requires `/Flags`, and ADR 9590 has the validator report a simple font whose descriptor states none. The
converter answered that row by writing widths, so the output still failed it.

## Decision

The flags are written where the descriptor holds a program: the file's, or the face the embedding route wrote.

- **Derived from the program**: `FixedPitch` and `Italic`, as `post`, a CFF Top DICT or a Type 1 program states them, a
  program stating neither leaving both clear;
  `Serif` and `Script` where an sfnt's `OS/2` table classifies the face.
- **Derived from the font**: `Symbolic` or `Nonsymbolic`. §9.8.2 has a nonsymbolic font use the Standard Latin
  character set by its standard names, so the names the encoding gives the font's codes are asked, and not the glyphs
  of the program no code reaches.
- **Not derivable**: `AllCap` and `SmallCap`, which describe shapes no program states; `ForceBold`, an instruction on
  painting; `Serif` and `Script` of a CFF or Type 1 program. They are written clear. A processor reads these to choose
  a substitute, and the descriptors written here hold a program.
- **Proved before it is written**: the third and sixth bits choose a font's default encoding and its route into a
  TrueType program. The font is read with the flags and without them, and each of its 256 codes must select the same
  glyph by the same name.

The embedding route gives each font a copy of the descriptor, and that copy is the one written into. Where the route
stated whether the font is symbolic, for the encoding it wrote and proved, that pair is kept and the program's bits are
joined to it.

A descriptor holding no program, one the file writes directly inside its font and no route copied, one shared by two
fonts that need different flags, and one the proof does not hold for are refused by one sentence. A font reported for
its flags alone keeps the widths it states. The other entries Table 120 requires are another row's: pdf.js's
`issue2099-1.pdf`, whose descriptor holds its `/Type` and nothing else, is given its flags and is still refused by the
base standard's row for the rest.

T12: two sentences in `decision/fonts.rs` stood without the comment that belongs to them, one of them under the comment
of a third; each has its own.

Tests: `descriptor_flags::tests::a_program_states_its_pitch_its_slope_and_its_class`, and the integration tests
`descriptor_flags::an_embedded_program_decides_the_flags_its_descriptor_leaves_out`,
`the_face_embedded_for_a_font_decides_the_flags_its_descriptor_leaves_out`,
`flags_no_program_decides_are_refused_by_name`.
