# 8445 — The template font is kerned by its face's pairs, in its run's direction

Session 3030. Status: **accepted**. Context: ADR 8405 read `kerningMode` and declined `pair` by name,
plain or rich, because the host's measure had no run direction to pair glyphs by. It held nine
census documents back alone. `pdf_font::pairs` already reads a face's pairs for chapter 27's
`kerning-mode` in an annotation's rich text (ADRs 1682, 1696, 1708 and 1916).

## What the pages state

Page 742: `kerningMode` "specifies the type of kerning to be applied": `none`, "No kerning is
applied", and `pair`, "Pair kerning is applied"; page 1203 gives rich text's `kerning-mode` the same
two values, and page 1204 points the container back at page 57. The version 2.8 change list defines
pair kerning as kerning by the two adjacent glyphs alone (ADR 1682). Page 57 makes the direction of
text the locale's, and page 58 lets the host substitute "whatever font is available that it
considers the best match" for a typeface it cannot supply. Neither page states a pair of its own:
the numbers are the face's.

## Decision

1. **The host kerns, and says why where it does not.** `TextMetrics` gains `unkerned(font, text)`:
   the phrase the layout declines a container by where the host does not kern its text, `None`
   where it does. Its default says the host kerns nothing, so a host is never silently unkerned.
2. **The measure is handed the run's direction.** `advance_between` takes `right_to_left`, the run's
   UAX #9 level (ADR 8317's one resolution); a rich line's breaking measure resolves each candidate's
   levels as its placed runs do. Plain text measured by `advance` is left to right: text with any
   right-to-left character is measured through the rich path (ADR 8317). The direction decides what
   a pair is — a `kern` table's and a published pair's left-hand glyph is the logical second where
   the run reads right to left — and which glyphs are mirrored (UAX #9 rule L4), so the measure is
   the draw's.
3. **One computation for measure and draw.** `FormFonts::set` gives each glyph its advance, its
   pair room and its placement; the measure sums it and the draw places it. The room stands after
   the glyph as displayed, or before it in a run read right to left (`GPOS`'s introduction: the
   second glyph of a right-to-left pair begins at minus the first's advance; ADR 1682 section 2).
   It is in ems and scales by the size and the font's horizontal scale, as §9.4.4 scales `TJ`.
4. **Whose pairs.** The run's own face's, two adjacent glyphs of it: a glyph a stand-in lends
   (ADR 8373) pairs with nothing. A face whose program states no pairs is kerned by none and nothing
   is said — its own metrics carried out (ADR 1916 choice 3). A face this program chose for a
   typeface the document does not supply is not kerned by its own pairs, which are another
   typeface's, unless it is one of §9.6.2.2's fourteen, kerned by Adobe's published pairs (ADR
   1916 choice 1); it is declined by that reason. So are an unreadable table, one over
   `pdf_font::pairs::MAX_SUBTABLES`, a `kern` table of minimum or cross-stream values, and a pair
   that moves a glyph vertically, which a line's horizontal pen cannot carry.
5. **The language system is the default one, a choice.** The measure is handed a font and its
   text, not the container's locale; each glyph's script still selects the script table (ADR 1696).
   The cost: a program registering a language-specific `kern` lookup is kerned by its default one.

## Consequences

Plain and rich text in the template kern alike; ADR 8405's blanket decline is gone. A form that
names a typeface `/DR` supplies without its program is still declined, by the stand-in reason, and
is what the census counts.
