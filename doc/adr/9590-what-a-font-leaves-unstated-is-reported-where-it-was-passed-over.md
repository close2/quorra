# 9590 — What a font leaves unstated, or states where a row did not look, is reported

Status: accepted. Session 3182. Review 3171 findings T01, T02, T05, T06, T07, T10, T11, T13. Clauses: ISO 19005-2
sections 5.1, 6.2.11.2 to 6.2.11.7 and ISO 19005-4 section 6.2.10; ISO 32000-2 Tables 110, 114, 115, 118, 120, 124.

Eight rows read an absent or misplaced statement as agreement. Each now reports it.

- **Private use** (T01): a `ToUnicode` range names a character for each code, so every shown code that maps into
  the area owes replacement text, not the range's first. A font dictionary with no object is judged too.
- **Embedded programs** (T05): `/FontFile`, `/FontFile2` and `/FontFile3` are streams by Table 124; a dictionary
  there embeds nothing.
- **Embedded CMaps** (T06): a font's `/Encoding` stream is its CMap whether or not it states the `/Type` Table 118
  asks for, and the program's `usecmap` is what makes a CMap build on another, so an unlisted name there is
  reported where the dictionary's `/UseCMap` breaks nothing.
- **The collections** (T07): a side with no `/CIDSystemInfo`, or one lacking an entry, is not identical to the
  other. ISO 14289's reading shares it, its `Supplement` aside.
- **Type 3 widths** (T10): Table 110 has a glyph procedure open with `d0` or `d1`. The widths compared are
  displacements along the glyph x axis, so the scale is the length of what `/FontMatrix` makes of it, and a matrix
  that turns the glyph compares it too.
- **The four collections** (T11): section 6.2.11.7.2 names Adobe-GB1, Adobe-CNS1, Adobe-Japan1 and Adobe-Korea1.
  Adobe-KR is part 4's, and an ordering of theirs under another registry is not theirs.
- **`/Flags`** (T13): Table 120 requires it, and without it no encoding row can say whether a TrueType font is
  symbolic. Reported by `simple-font-states-its-widths`, which holds the descriptor, for every simple font shown.
- **Direct dictionaries** (T02): a `CIDFontType0` written into `/DescendantFonts`, and a program only a direct
  descriptor names, are judged.

**Witnesses that now fail**, all pdf.js test files: `issue5010.pdf` at 2a (6.2.11.7.2: registry `Unidocs`);
`issue5039.pdf` and `poppler-90-0-fuzzed.pdf` (5.1 and 6.2.10.5: procedures with no width); `bug946506.pdf` and
`issue13107_reduced.pdf` (6.2.11.2 and 6.2.10.2: programs of direct descriptors).

Tests: `survey_starts_and_bounds`'s; `pdf-font`'s `use_cmap_names_only_a_predefined_cmap` and
`a_side_that_states_no_collection_is_named`; `table::fonts`' `a_name_keyed_cidfonttype0_stating_a_map_*`.
