# 9981 — The text of a page lies under its picture

> **Amended by ADR 10020**, on which codes lack a character, and by ADR 10021, on U+FFFD laid for one.

Status: accepted, 2026-12-24; built in `fonts/photographed/text_layer.rs` and, in `pdf-model`,
`content/ledger.rs` (`assumed_text`). Context: ADRs 2394, 9870;
`doc/questions/A694`. Tests: `tests/archive/the_picture_is_always_had.rs`
(`the_text_under_a_picture_lies_where_the_page_showed_it`, `the_text_of_a_page_lies_under_its_picture_…`,
`a_code_no_character_names_stops_level_u_with_the_level_that_converts`).

## The question

A page kept as a picture could no longer be searched, copied or read aloud, though this reader had read its
text before it drew it. And PDF/A-2u refused every such page.

## What A694 decides, and what it does not

The owner allowed the picture at 2b and at the part 4 flavours, and 2u and 2a kept the refusal. The question
put to them was a picture with no text under it. Level U asks a Unicode value of every character
(ISO 19005-2 section 6.2.11.7.2), and no picture met that then. It asks nothing against pictures. A page whose
every code has a character now meets the requirement A694's refusal rested on, so it is kept at 2u. Where one
code has none the refusal stands, and it names 2b as the level that converts. At 2a it stands for all:
section 6.7 asks a structure that describes the content, and the picture has none.

## Decision

1. **Each character lies where its glyph stood**, in the page's own direction and size, in text rendering
   mode 3 (§9.3.6), painted before the picture.
2. **Only what the producer's file says is written**: what §9.10.2 and §14.9.4 have a reader extract. Nothing
   is recognised in the picture and nothing is guessed. A code that names no character is left out and
   counted, and so is one whose character this reader assumed for its own use (ADR 10001): the interpreter's
   ledger says which those are. A replacement §14.9.4 has the file state is laid once, over the glyphs it
   stands for, because each of them reads back as the whole of it. Text a layer hides is left out, as in the
   picture. Text already invisible, which a scan keeps its read text in, is kept.
3. **The font is a Type 3 font whose glyphs mark nothing.** ISO 19005 asks no program of a font shown only in
   mode 3, so a name alone would do. A Type 3 font is its own program, so the file names no face it does not
   hold, and the widths it states are its own.

## Cost

A few bytes to the character. The text has no structure and no language, so what reads it aloud takes the
order in which the page showed it.
