# 10058 — A picture says which marks it lacks, and not what is unusual about a font

Status: accepted, 2026-12-24; built in `pdf-model` `content/ledger.rs` (`Undrawn`), `content.rs`
(`report_glyph_coverage`), `content/text/show.rs`, `content/text/type3.rs`, and in `pdf-archive-convert`
`fonts/photographed.rs` (`missing_from`). Context: ADRs 9980, 2586, 0270; review 3290, finding C01. Tests:
`tests/archive/the_picture_is_always_had.rs`
(`a_glyph_the_picture_lacks_is_named_though_every_row_about_fonts_passed`), `pdf-model`
`tests/refused_glyphs.rs` and `tests/unhinted_glyphs.rs`.

## The question

A page kept as its picture is archived as far as this reader draws it, and `picture-incomplete` names what is
missing (ADR 9980). The converter set every report about a font aside, because "the font row answers for fonts".
That row holds only fonts that fail a requirement. Where the page was pictured for an operator, and a sound
embedded font on it holds a glyph whose outline this reader refuses, the picture lacked the glyph, the font left
the file with the page's content, and nothing named it. A profile that does not take the loss was given the file.

The reports could not simply be let through: `Unsupported::Font` carries both "glyph 2 is refused" and "its
instructions fail, so it is drawn unhinted", and the second costs the picture nothing.

## Decision

1. **The interpreter says which it is, where it knows.** The ledger, which only a caller that asks for one pays
   for, holds each font through which the page asked for a mark that was not made (`Ledger::undrawn`): a glyph
   refused or lost, one replaced by the program's `.notdef`, a code that reaches no glyph, a character a
   substituted face lacks, a font that could not be loaded, text shown with no font selected, a Type 3 glyph
   description that is damaged. ISO 32000-2 section 9.4.3 has a string's glyphs painted, so each of these is a
   mark owed. A glyph the program itself describes as empty is not: every reader draws nothing for it. Nor is
   text in rendering modes 3 and 7 (section 9.3.6), in a hidden layer, or of no size.
2. **What is unusual and drawn all the same stays a remark**: hinting that fails, widths supplied, a descriptor
   that is absent, the name of a stand-in.
3. **One function decides what a picture lacks** (`missing_from`), and the report, the history, the statement page
   and the refusal of a profile that does not take the loss read its one answer.
4. **One thing is left out of it**: the text of a font no reader can name, for which the page was pictured under
   the narrow gate. `text-as-image` is that very loss, and the font is named under it. A font that merely found no
   face is not left out.

## Cost

A page a viewer draws records nothing. A document whose profile does not take `picture-incomplete` is now refused
where such a glyph is missing, where it was converted in silence before; `as-shown`, `at-least-a-scan` and
`state-every-loss` take it and name it. The mark is judged by the glyph and not by its place: one refused off the
page's edge is named although no reader shows it.
