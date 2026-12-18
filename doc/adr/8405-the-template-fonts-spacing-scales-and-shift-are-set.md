# 8405 — The template font's spacing, scales and shift are set; its pair kerning is declined by name

Session 3025. Status: **accepted**. Context: the template `font` element (XFA 3.3 pages 741–743)
lists `letterSpacing`, `fontHorizontalScale`, `fontVerticalScale`, `baselineShift` and
`kerningMode`, and the reading took none of them: census documents state `95%` scales, `-0.03em`
spacing, `-2pt` shifts and `kerningMode="pair"` in eleven forms, and every one was ignored
silently. ADR 8375 had carried chapter 27's own spacing and horizontal scale on `template::Font`.

## What the pages state

Page 741: `baselineShift` shifts the font "up from the baseline (a positive measurement) or …
down"; `fontHorizontalScale` and `fontVerticalScale` are "a positive number representing a
percentage" scaling "all glyphs"; page 742: `letterSpacing` adjusts "the spacing that would
otherwise be used between successive grapheme clusters", "a relative measurement"; `kerningMode`
is `none` or `pair`. Page 37: a relative measurement adds `em`, "em width in the current font", and
`%`, "percentage of the width of a space (U+0020) in the current font". Page 57 gives the size
"before any horizontal or vertical scaling".

## Decision

1. **All five are read** onto `template::Font`, and the markup's root takes the first four from it
   (page 45), so rich text inherits them. `letter_spacing` becomes `LetterSpacing`: points (an `em`
   multiplied by the font's size), or a share of a space, which only the host knows.
2. **The host applies them where it measures and draws**: each glyph widened by the horizontal
   scale and heightened by the vertical one, the spacing after each grapheme cluster (a share of
   the face's space advance, at the font's size and widened by its scale), glyphs and decorations
   raised by the shift. This lifts chapter 27's two declines of a vertical scale and a `%` spacing.
3. **Choices**: a scale may be written with its percent sign, as chapter 27's must; the vertical
   scale heightens the line with its glyphs, as `pdf_model::rich_text` already does for chapter
   27's, so a taller glyph does not reach into the line above; the shift moves glyphs off the
   baseline and not the line, so a single-font container's shift is visible; the current font's
   space is the scaled one.
4. **Pair kerning is declined by name**, plain or rich, one decline for both: measuring by
   `pdf_font::pairs` needs a run's direction at measure time, which the plain text measure does not
   have before UAX #9 resolves its lines. A decline holds the page back; ignoring it would not.
