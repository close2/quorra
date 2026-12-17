# 8373 — A character a face has no code for is lent by the typeface's stand-in

Session 3021. Status: **accepted**. Context: with the census's JPEGs decoded (ADR 8375's census
change), "a character a face has no code for" held back 11 of 53 linked `/NeedsRendering`
documents, the most of any construction. Of its 15 statements, eight are faces `/DR` supplies —
subsets that lack `é`, `ă`, `●` or `►` — and seven are stand-ins whose simple-font encoding gives
the character no code: `Arial` reached through §9.6.5.2's `StandardEncoding`, which has no accented
letter, and a Latin stand-in's `WinAnsiEncoding` (ADR 8350), which has no `ć`, `ś` or `ź`.

## What the texts state

XFA 3.3 page 58: "When the XFA processor is unable to supply the requested font it substitutes
whatever font is available that it considers the best match." ISO 32000-2 §9.6.5.1 makes an
encoding dictionary's `/Differences` an array of glyph names, by which a simple font reaches a
glyph its base encoding gives no code; Annex D's tables are written in the same names, and the
Adobe Glyph List names every character (`pdf_font::encoding::glyph_name`).

## Decision

1. **A reading**: a `/DR` font that is a subset supplies the requested font for the characters its
   producer set and not for the rest, and a stand-in whose 256 codes are given out supplies it for
   none past them. For such a character page 58's substitution applies.
2. **A choice — the granularity**: the substitution is made character by character, not for the
   whole run. The character is set in the face that stands in for the typeface where `/DR` holds
   none (`stand_in_name`), loaded with an `/Encoding` whose `/Differences` place the character's
   glyph name at code 1, and loaded once per name and character. The characters the document's own
   face draws stay in it.
3. **Said, not silent**: a `/DR` font a stand-in lent characters to is named among the generated
   page's `unsupplied` faces as `FaceSource::Supplemented`, with its key and the stand-in's name.
4. **Not lent**: a cursive letter's joined form, which a face's own code draws or which is drawn
   nominal and recorded as before (ADR 8318): a word's joined letters drawn in two faces would not
   meet. A character no stand-in on this machine has a glyph for stays unset by name.

## Consequences

The census's "unset" falls from 11 documents to 3 (`ć`, `ś`, `ź` in `Courier`, which the bundled
Courier's program lacks; U+2012 in `Arial`; U+25B6 in a pi font), and five documents turn
generated. A character set in a machine face depends on the machine's fonts, as every stand-in
already does (ADR 3067).
