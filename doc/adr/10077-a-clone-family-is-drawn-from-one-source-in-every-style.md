# 10077 — A clone family is drawn from one source in every style

Status: accepted. Session 3294. Builds the owner's `doc/questions/A2715`; found by review 3203 as F12.
Code: `names_a_standard_font` in `crates/pdf-font/src/substitute.rs`.

## Decision

A document that names `TimesNewRomanPS-BoldMT`, `-ItalicMT` or `-BoldItalicMT` and embeds nothing is drawn
from the face this program carries, as `TimesNewRomanPSMT` already was, and the same for Courier New. The
`PS` those `PostScript` names put between the family and the style is read past before the style is.
A style that is not one of the four, `TimesNewRomanPS-Condensed`, is still looked for on the machine.

## Why it is a choice

ISO 32000-2 §9.6.2.2 names fourteen fonts, and neither family is among them. No clause says which face
stands in for a font a file names and does not embed. This reader had chosen the carried faces for the
regular of both families and for every style of Arial, so one family on one page came from two sources,
and what the page showed depended on the machine.

## What moved

Four pages of the pdf.js corpus: `issue12706.pdf` page 1, `issue6127.pdf` pages 1 and 2, and
`TAMReview.pdf` page 23. Each shows the same text in the same places, its bold and italic in the carried
face. The first page of each of the first two is a line of `raster_golden`, and both digests are the ones
the question printed.

A conversion to PDF/A embeds the carried face for such a font, as it did, and no longer reports the loss
that the page was drawn from a face of the machine's: `issue12706.pdf` and `TAMReview.pdf` had it at 2b
and 4 for this alone. A conversion that embeds the face the window drew embeds the carried one here.
