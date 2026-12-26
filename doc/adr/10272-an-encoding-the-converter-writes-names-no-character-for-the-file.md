# 10272 — An encoding the converter writes names no character for the file

Status: accepted. Session 3339. Finding 3279-L01. Clauses: ISO 19005-2 sections 6.2.11.6 and 6.2.11.7.2, ISO 19005-4 section 6.2.10.6; ISO
32000-2 §9.6.5.4, §9.10.2. Extends ADRs 0965, 10001 and 10021. Code: `crates/pdf-archive-convert/src/to_unicode/beside_encoding.rs`, `sites.rs`.
Tests: `tests/archive/characters_of_a_given_encoding.rs`.

> **Amended by ADR 10302**: a code this reader counted on to keeps its count, or its loss is said.

## The problem, for any PDF

A nonsymbolic TrueType font has to state `WinAnsiEncoding` or `MacRomanEncoding`. Where it does not, the converter wrote whichever left every shown
code on its glyph. An encoding also names a character for each code, and §9.10.2 reads text by those names. A subset numbered from 0x21 reaches its
glyphs by the codes alone: the archive then said `!` for what is drawn as an `A`, and said it as the file's own statement. The clause exempts a
nonsymbolic TrueType font from `/ToUnicode` at Levels U and A, so no check met it there either.

## The mitigations

| mitigation | what it costs |
|---|---|
| the encoding alone | text nobody wrote, which reads as the producer's |
| **the encoding, and a `/ToUnicode` beside it** saying what the source says | one stream a font; U+FFFD where the file states nothing |
| the font made symbolic, its `cmap` restated (ADR 2520) | a new program and a changed flag, for a font that needs neither |
| the font redrawn from its outlines (ADR 9901) | the producer's program |
| the page as its picture | the page's text as text, and its sharpness |
| a refusal | the archive |

## Decision

**The second, under every profile.** It is the only one that loses nothing and says nothing false. §9.10.2 has the map answer before the encoding.
It holds every code the source states a character for, shown or not, and U+FFFD for a shown code it states none for. The report names the font and counts
those codes.

- **It is no loss.** The source had no character for the code and the archive says so. The loss `unknown-character` (ADR 10021) is for a code
  a clause asks a character of, and none asks one here. So `refuse-any-loss` converts too.
- **No map is written** where the encoding names what the source states already, which is the ordinary font; where the rows for `/ToUnicode` write
  the font's map; where the font is made symbolic after all, so that the encoding goes; and where this reader did not read the producer's own map
  whole, since what it did not read may name the code. That last font keeps its map, and the encoding speaks for what that map leaves out.
- **At Level A** a private-use value read from the program is not added, since the clause asks a replacement text of it (ADR 10220): the code
  reads as unknown.

The choice between the encodings alone is not offered as an answer of its own: it would be a way to ask for the false statement.

## Consequences

A reader of the archive's text meets U+FFFD where this viewer's own guess stood before. The other routes to such an encoding were read: the
restated `cmap` leaves the font without one, and `standard-route-names` takes its names from the producer's `/ToUnicode`.
