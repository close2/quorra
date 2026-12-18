# 8477 — A character no carried face draws is lent by a face installed on this machine

Session 3034. Status: **accepted**. Context: ADR 8446 lends a character neither a typeface's face
nor its stand-in draws from the faces this program carries for the fourteen, and left two census
characters unset by name: U+2012 (figure dash) in an Arial (`xfa_issue13611`) and U+25B6 (black
right-pointing triangle) in a pi font (`xfa_issue13597`). It named the route that would draw them
— this machine's faces — and left it as its own decision. This is that decision.

## What the texts state

XFA 3.3 page 58: "When the XFA processor is unable to supply the requested font it substitutes
whatever font is available that it considers the best match." A face installed on the machine is
available; a glyph drawn as nothing, or as a `.notdef` box, matches nothing. Page 58 does not
limit "available" to the faces a program carries, and ISO 32000-2 §9.10.2 gives a substituted
font characters and nothing else, which is what `pdf_font`'s per-character borrowing already does
for a composite font (`loading::Borrowing`, ADR 3067).

## Decision

1. **After the carried faces, the machine's.** Where no face of ADR 8446's order draws the
   character, the best installed face that covers it, in the family, weight and posture the
   typeface's stand-in name implies, lends it (`FormFonts::installed`), measured and drawn in that
   face's metrics as a carried lender's glyph is.
2. **The question a field's value already asks.** The face is
   `pdf_font::substitute::installed_covering_embeddable`'s answer, held in the composite font
   `variable_text::machine_font` builds — the route ADR 2548 settled for text this program lays
   out: only a face this program may write into a file is offered, so a generated page that is
   saved carries what it showed.
3. **Said by name**: `FaceSource::Installed` names the stand-in and the installed face's
   PostScript name, beside the font's own stand-in where the page lists substitutions.
4. **Deferred, and bounded.** The catalogue is read only when a character no carried face draws is
   met — a page naming a font it does not embed, which is when the startup rule permits a system
   font search — and at most 32 characters a form are asked for (`INSTALLED_CHARACTERS`), each a
   face read for that character; past the budget a character stays unset, said so.
5. **Confined, the broker answers** through its port by description (ADRs 0870, 0880); a process
   with neither the filesystem nor an armed port is answered nothing, and the character stays
   unset by name, as before.

## Consequences

What a generated page shows now depends on the machine's installed faces where its characters are
in no carried face, as every substituted unembedded font's already does (`substitute::find`). Two
tests that used a CJK character to stand for "a character no face draws" use the noncharacter
U+FDD0, which no face maps. `xfa_issue13597` is generated whole (U+25B6 in DejaVu Sans on this
machine); `xfa_issue13611`'s U+2012 is lent by Liberation Sans Bold, and the document stays held by
its unfollowed prototypes (ADR 8447, Q2533).
