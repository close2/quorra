# 10001 — A character this reader assumed is not written as the file's

> **Amended by ADR 10098**: the order in which the file's statements are asked, and that a placeholder answers nothing.
> **Amended by ADR 10626**: a character only counted on to is written under a loss of its own, `counted-character`, where the profile takes it.

Status: accepted, 2026-12-24; built in `crates/pdf-font/src/glyph_names.rs` (`assumed_names`),
`crates/pdf-font/src/loading/codes.rs` (`stated_text`, `stated_glyph_name`) and the writers of
`/ToUnicode` in `crates/pdf-archive-convert`.
Context: ADRs 4263, 5038, 9901; review 3277, finding C02.

## The question

ADR 9901 writes into an archive only the characters the file states. It told a statement from a
guess by asking whether the font has a naming gap for the code. That question belongs to text
extraction, and it answers "no gap" whenever a reader of text was given *something*, this reader's
own choices included. So the redrawn font of a subset numbered from 0x21, with no `/Encoding` and no
`/ToUnicode`, was given a `/ToUnicode` saying `!"#$`, and the file passed Level U with invented text.

ISO 32000-2 §9.10.2 permits a processor to choose a character where every method fails. The
permission is for that processor's own use. It does not make the choice the producer's.

## What the file states

| where a character comes from | whose it is |
|---|---|
| the font's `/ToUnicode` | the file's |
| a predefined `CMap` and its character collection | the file's |
| a glyph name in `/Differences`, or in a base encoding the font names | the file's |
| `StandardEncoding`, of a nonsymbolic font with no program embedded (§9.6.5.1, Table 112) | the file's: the clause makes it the font's encoding |
| `StandardEncoding`, in the gaps of a nonsymbolic TrueType font's encoding dictionary (§9.6.5.4) | the file's, by that clause |
| `StandardEncoding`, of any other font that names no base encoding | **this reader's** |
| the name or Unicode `cmap` entry an embedded program gives the glyph the code reached | the file's |
| the same, of a face standing in for a program that is not embedded | **this reader's**: the glyph was picked by the character it assumed |
| a name a symbolic TrueType font's `/Encoding` writes for the code | the file's |
| the code itself read as a character | **this reader's** |

The ninth row needs its reason. §9.6.5.4 has a symbolic font's `/Encoding` select no glyph, and ADR
4263 calls taking its name for the text a choice. The *name* is nevertheless the producer's, written
for that code; nobody guessed it. ADR 5038 already carries it when a rewrite removes the
`/Encoding`, and leaving it out would take text from a file whose producer named it.

## Decision

1. `LoadedFont::text` is unchanged: extraction, search and the window's selection keep every choice.
2. `LoadedFont::stated_text` gives the file's rows alone, by the same route, so the two cannot differ
   about a code the file does state. `stated_glyph_name` is the same question of the name.
3. Whatever writes a character or a glyph name into a file asks the second pair. In the converter
   these are the redrawn font, the `/ToUnicode` made from an encoding, the one that replaces a removed
   `/Encoding`, and the one written where a font is made symbolic.
4. What happens then is what the profiles already say. At Level U and A the font is not redrawn and
   the document keeps its first answer; at Level B and in part 4 the font is redrawn, and a code
   without a stated character has no entry in its `/ToUnicode`.

## Cost

Some documents counted as converted at Level U by the redrawing are refused again. Those archives
held invented characters.
