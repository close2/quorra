# 8318 — Arabic joining when XFA text is drawn

Session 3014. Status: **accepted**. Context: ADR 8293 had `pdf-model`'s XFA conversion draw a
right-to-left run last character first, mirrored by rule L4, but each letter in its nominal form;
Arabic is a cursive script whose letters take isolated, initial, medial and final forms.

## What the standard and the stack say

- XFA 3.3 states no shaping rule; page 1242 names Arabic among the "complex script" support of a
  text engine, and page 57's segments are UAX #9's. The forms are the Unicode Standard's: section
  9.2's cursive joining, rules R1 to R7 and the obligatory lam-alef ligature, over
  `ArabicShaping.txt`.
- `doc/stack.md` keeps `rustybuzz` out (ADR 0348: a second sfnt stack beside `skrifa`) and has
  text this program writes shaped by `pdf_font::shaping` instead: the joining rules over the UCD's
  tables, each form reached as the Arabic Presentation Forms code point `UnicodeData.txt`
  decomposes to it (ADR 1414), compiled in by `build.rs` (CLAUDE.md principle 2).

## Decision

1. **Shaping happens in `pdf-model`, where the face is known**, not in `xfa-form`'s layout, which
   names no PDF type (A1607) and keeps stored text in its runs. `FormFonts::glyphs` shapes a run's
   text by `pdf_font::shaping::shape` and mirrors it by rule L4 where the run is right to left; the
   conversion draws those glyphs, reversed for a right-to-left run.
2. **The measure is the same function.** `TextMetrics::advance` sums the shaped glyphs' widths, so
   a line is broken and aligned by the widths it is drawn with. A run is shaped alone: a word that
   crosses a run boundary (a style change inside it) does not join across it.
3. **This is a choice, written down as one**: the forms are reached by character, as presentation
   forms in the face's encoding; a face's own `GSUB` is not read (executing it through
   `read-fonts` is priced in ADR 1414 and not built). Where the face has no code for a joined form,
   or Unicode gives the letter no presentation form in its position, the letter is drawn and
   measured nominal and recorded in `Generated::unset`, so `switch::shown` keeps the producer's page
   rather than show a page drawn unjoined.
4. Text with no joining letter is unchanged: ASCII takes no shaping pass at all, and every other
   character `shape` leaves alone is its own glyph.
