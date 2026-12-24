# 10004 — A redrawn font holds what a constructed field shows in it

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/redrawn.rs`,
`redrawn/written.rs` and `prepare.rs`.
Context: ADRs 6629, 8709, 9901; review 3277, finding C04.

## The question

ADR 6629 has the fonts prepared from a survey that walks the appearances the conversion will
construct. The redrawing walked the pages alone. A font of the form's `/DR` was redrawn without the
characters only a field's value shows, the value could then not be laid out in it, and the document
was refused or lost its text to a picture.

## Decision

1. The first conversion hands the appearances it constructed to the redrawing, which surveys the
   document with them. They are now also constructed ahead where `program-redrawn` is granted, since
   the redrawing may follow. A document with nothing to construct pays nothing.
2. Where only the *output* fails a font row, the row names no font of the source. The fonts asked
   about are then those in which the constructed appearances show text the pages do not.
3. Where the source states no `/Ascent` or no `/Descent`, the descriptor written states 750 and -250,
   the split of the em `variable_text` uses for such a font, and not the extent of the ink. The entry
   decides where a constructed value stands in its box, so the value stands where the source's font
   would have put it. Table 120 requires both entries, so they cannot be left out.

## What is not carried

The value is encoded by the redrawn font's own `/ToUnicode`. A code whose character the source does
not state has no entry there (ADR 10001), so a value that could be laid out only by this reader's
guess at the font's encoding is reported as characters the font does not hold.
