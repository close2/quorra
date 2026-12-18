# 8446 — A character no stand-in draws is lent by another face this program carries

Session 3030. Status: **accepted**. Context: ADR 8373 sets a character a face has no code for in
the typeface's stand-in, by its glyph name. Three census documents held a character that stand-in
has no glyph for either: `ć`, `ś` and `ź` in the bundled Courier (`xfa_bug1720888`, held by it
alone), U+2012 in an Arial (`xfa_issue13611`) and U+25B6 in a pi font (`xfa_issue13597`). ADR 8350
left them unset by name.

## What the texts state

XFA 3.3 page 58: "When the XFA processor is unable to supply the requested font it substitutes
whatever font is available that it considers the best match." Neither page 58 nor chapter 27 says
what a processor does with a character no available face draws, and ISO 32000-2 §9.10.2 gives a
substituted composite font characters and nothing else, which `pdf_font`'s per-character borrowing
from this machine's faces carries out (`loading::Borrowing`).

## Decision

1. **The faces this program carries for the fourteen lend next**, after the typeface's own face
   and its stand-in, in a stated order (`form_fonts::LENDERS`): Helvetica's — the widest
   repertoire carried, Latin Extended-A, Greek and Cyrillic — then Times and Courier in the
   typeface's weight and posture, then Symbol and ZapfDingbats. A face that draws the character
   is a better match than none, and nothing, or a `.notdef` box, is no match at all.
2. **Measured and drawn in the lender's metrics**, as ADR 8373's lent glyphs are, so the line is as
   wide as it is drawn; a pair is not kerned across it (ADR 8445).
3. **Said**: `FaceSource::Lent` names the typeface's stand-in and the lender, beside the font's own
   stand-in where the page lists substitutions, each lender once.
4. **Not built: this machine's faces.** U+2012 and U+25B6 are in no carried face; they stay unset
   by name. The route that would draw them is the composite font's (`Borrowing`, by description
   through the broker's port where the process is confined); it ties a generated page to the
   machine's installed fonts and is its own decision.

## Consequences

`xfa_bug1720888` draws its Polish letters in the carried Helvetica and says so. A form whose
characters no carried face draws is still held back, by the characters.
