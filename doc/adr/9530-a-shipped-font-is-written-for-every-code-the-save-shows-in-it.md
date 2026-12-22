# 9530 — A shipped font is written for every code the save shows in it

Session 3175. Status: **accepted**, built in `crates/pdf-model/src/view/writing/shipped_faces.rs` (`shipped_font`,
`write_shipped_fonts`). Answers review 3170's C08. Amends ADR 5341's sharing.

## Context

A save that keeps a PDF/UA claim embeds the face the window draws for a field's unembedded `/DA` font, once for each
producer's font. The program depends on the codes shown: only their glyphs' advances are restated to the dictionary's
widths, and the face goes in unmodified where those codes have its own. The first field's program was given to every
later field, so a second field's glyphs could state one width in the dictionary and another in the program, which ISO
14289-1 section 7.21.5 forbids and the check of the claim does not ask.

## Decision

The font is begun at the first appearance that names it and written after the last one is built. Each appearance adds its
codes, and the program is made again for the union where it adds any. Where no program can be made for the union (two
codes that reach one glyph at two widths), the later field gets a second font object for its own codes, and the claim
stands.

## Rejected

*Keying the shared font by its program*: right, and it embeds one program for each different text.

## Consequences

A field whose codes are already covered costs no program. Before, every field computed one and dropped it.
