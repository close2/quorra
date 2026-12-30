# 11395 — A mark is the same where the same shape lands with the same paint

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.5.6, §12.5.2. Says how [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md), points 1 to 3, 5 and 6, are done.
Code: `crates/pdf-difference/src/{marks,words,place,reach,elsewhere}.rs`.

## Decision

1. **Marks are compared after their transform**, corner by corner to a hundredth of a point, and matched whatever their order. A program that sets a page anew writes other operators and rounds other numbers, and a signer saw the same page.
2. **Order counts where two marks overlap.** Two that change places show something else there and nowhere else.
3. **Colours differ from half a step of eight bits on**, for less than that no screen shows.
4. **White on white is a place.** A mark is compared as the renderer is told it, not as the eye sees it: a program reads the hidden words.
5. **Places on a line join up to 3.5 points apart, and one above another up to 1 point**: a space between two words is less than the first, the distance of two lines more than the second. A place then grows to the whole word.
6. **What lies over a page is a place of its annotation**, and says whether it is a signature's box and whether words lie under it. Whether a later signer's box is worth a word is the window's to decide (ADR 11104, point 5); the finder leaves
   none out.
7. **A changed object no rule names is counted**, and an entry of the catalog or the trailer that leads to one is named: *something in the file that we cannot show*. Only the parts of an update's own writing and of signing are passed over,
   by the kinds `Comparison` gives them.
8. **Anything the interpreter reports as not drawn makes the page *cannot say*.** That is more often than needed, for some reports are of small things. The other way round a blank would be called equal.

## Held by

Forty documents in `crates/pdf-difference/tests/support/changed_documents.rs`, the trial's made again by a generator of ours, and two more. Each says how it was changed, and the expected place is written from that and Helvetica's widths. The
scans are small grey rasters and not JPEGs, because the tree has no writer of the kind the trial used; that a compression moved every dot is made by moving every dot.
