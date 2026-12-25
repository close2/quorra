# 10219 — A replacement text is laid under a picture without the characters no map may state

Status: accepted, 2026-12-25. Context: ISO 32000-2 §14.9.4, ISO 19005-2 section 6.2.11.7.2; ADRs 9981, 10021; review 3330, finding C01.
Amends ADR 10021. Code: `crates/pdf-archive-convert/src/fonts/photographed/pieces.rs`, `text_layer.rs`. Tests:
`tests/archive/the_picture_is_always_had.rs`, `fonts/photographed/pieces_tests.rs`.

## The question

A page kept as its picture has its text laid under it. A piece of text that holds U+0000, U+FEFF or U+FFFE cannot be laid whole, because
the map of the font under the picture may not state those three. The rule for a code of a font was applied to a whole `/ActualText` too: one
byte-order mark inside a sentence took the sentence away, and the report said that the characters were unknown.

## Decision

**A replacement text is laid without those characters and with all its others.** They stand for no mark and no sound, so what a person
searches, copies or hears is unchanged. A code of a font whose value is one of the three stays a code without a character: there the value
is all the file says of it. A replacement that holds nothing else is laid as nothing, and is not counted as unknown.
