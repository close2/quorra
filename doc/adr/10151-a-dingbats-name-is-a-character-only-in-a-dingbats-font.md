# 10151 — A dingbat's name is a character only in a ZapfDingbats font

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.2 and Annex D.6; ADR 10098.
Code: `crates/pdf-font/src/substitute.rs` (`is_a_dingbats_font`), asked by `LoadedFont::stated_text` and by
`crates/pdf-archive-convert/src/to_unicode.rs` (`characters_for`). Tests: `tests/archive.rs`,
`a_dingbats_name_in_another_font_is_nobodys_character` and `a_dingbats_name_in_a_dingbats_font_is_its_tables_character`.

## The question

`dvips` names the glyphs of its Type 3 fonts `a` and the code: `a65` draws the letter A. Annex D.6 names a pointing hand or a star
so. The converter looked a name up in the Adobe Glyph List and then in that annex, whatever the font. It wrote dingbats, as the
file's own statement, for the letters of a page.

## Decision

**Annex D.6 is the character set of one font, and its names are read in that font alone**: one whose `/BaseFont`, a subset's tag
aside, holds `Dingbats` or is `D050000L`, the name URW gives its copy. A Type 3 font is never one, since its glyphs are its own
procedures (§9.6.4). Elsewhere such a name states no character, and the next source is asked (ADR 10098).

**The question is the name's meaning, and not which face stands in for a font.** A Dingbats font under a Latin `/BaseEncoding`
whose `/Differences` name `a12` means the pointing hand by it, though the search for a substitute takes such an encoding for a
Latin font's. And every route asks it: the one that needs a name for each code, and the one that goes on code by code where a
name is nobody's.

The Adobe Glyph List stays the list for every font, as §9.10.2 has it.
