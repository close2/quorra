# 9694 — An added template page is saved as it was shown

Session 3209. Status: **accepted**, built in `crates/pdf-model/src/view/{pages,writing}.rs`. Answers review 3199's D02
and D03; it rests on ADR 9693.

## Context

§12.7.8.3.3's import adds a page, the window shows it at once, and the save writes it under the last page's node. The two
disagreed three ways:

- The save wrote `/Rotate` only where it was not zero, and a template of this document with whatever it stated itself. A
  node stating `/Rotate 90` or a `/CropBox` then turned or cropped the saved page alone.
- A page §12.7.7's `/Pages` tree names stands in the page tree and inherits (§7.7.3.4). The save read its ancestors and
  the window did not, so the window showed it upright, without its resources, on this reader's substitute sheet.
- A page carried from a second file, or made of several templates, was composed of nine named entries, and `/UserUnit`,
  `/BleedBox`, `/TrimBox` and `/ArtBox` were not among them. A template of unit 10 was shown and saved at a tenth of its
  size, and nothing said so.

## Decision

1. **The save asks ADR 9693's two functions** for every page it adds, of this document or of another.
2. **The window asks the first of them**, so an added page of the tree is shown as it is shown where it stands.
3. **Table 31's four uninherited geometry entries are copied as the page states them.** For several templates they are the
   first one's, as its boxes and its rotation are (ADR 2816).

## Not done

A later template on a shared page is still painted unscaled in the first one's units (ADR 2816), so two templates of
different `/UserUnit` keep their numbers and not their sizes. Scaling the forms alone would move the marks away from the
templates' annotations, whose rectangles are carried as they stand.

The other entries a carried page states and this writer does not compose (`/Trans`, `/Dur`, `/VP`, `/AA`, `/Metadata`) are
still left out without a sentence.
