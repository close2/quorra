# 8519 — `xfa_issue13597`'s heading overlaps are its absent faces' widths

Session 3039. Status: **accepted**. Context: round 3034 generated `xfa_issue13597` (Form 941) and
saw its heading overlap the line below and its HelveticaNeue and Franklin Gothic set in stand-ins.
Each was traced before any change.

## What the template and pages state

1. **The title**: "Employer's QUARTERLY Federal Tax Return", `typeface="ITC Franklin Gothic Std
   Book"` `weight="bold"` 14 pt, in a draw of `w="96.52mm"` (273.6 pt) and a fixed `h="8.467mm"`
   with `vAlign="middle"`. `/AcroForm /DR` holds no such face (only Adobe Pi Std, Myriad Pro and
   three standard fonts). The stand-in asked for is `ITCFranklinGothicStdBook,Bold`, and pdf-font's
   family guess reads `book` in it as a serif word, so Times-Bold stands in: 275 pt, which wraps
   into two lines a box sized for one, and middle alignment spills them over "Department of the
   Treasury". A sans stand-in would not fit either: Helvetica-Bold sets it in 297 pt.
2. **"941 for 2012:"** is a span in `HelveticaNeueLT Std Blk Cn` 18 pt, a black condensed face,
   in a draw of `w="43.3mm"` and fixed `h="8.467mm"`; its stand-in is Helvetica of normal width,
   which is wider, so "2012:" wraps below the box over "(Rev. January 2012)".

Page 58: "When the XFA processor is unable to supply the requested font it substitutes whatever
font is available that it considers the best match". No page lets a processor shrink or scale
text to fit; pages 55 and 268 make overflow "implementation-defined" and its avoidance "the
responsibility of the form creator".

## Decision

Both are what the absent faces' widths and the fixed heights make of page 58's substitution: the
file carries neither face nor its widths, so no stand-in can be measured as the producer's face
would be. No constant is changed toward the picture. That `book` reads as a serif word where the
name also says `Gothic`, the sans style's own word (ADR 3146), is a defect of pdf-font's family
guess, held for a round that owns that crate: correcting it changes the face, not the overlap.

## Consequences

No code change for the heading. Line 1's overlap with line 2 was a layout defect and is ADR 8517.
