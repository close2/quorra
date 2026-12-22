# 9585 — A rendering mode excuses the string shown in it, not the font

Status: accepted. Session 3182. Review 3171 finding T09. Clauses: ISO 19005-2 section 6.2.11.4.1; ISO 19005-4
sections 6.2.10.4.1 and 6.2.10.5.

Mode 3 was excused for a font only where the font was used in no other mode, so a glyph shown invisibly in a font
that is also painted was held to the rows on rendered glyphs. The clauses speak of the glyphs referenced for
rendering. **Each shown string keeps whether some showing of it painted** (`Replacement::painted`), and the
glyph-definition, vertical-metric and part 4 width rows judge the painted ones.

**Part 2's width row still judges every string of a rendered font**: section 6.2.11.5 has no exemption for the
glyphs of mode 3, which section 6.2.10.5 adds in a sentence of its own.

Test: `a_glyph_shown_only_in_mode_three_is_excused`.
