# 10976 — Measurements stay, add up and can be taken along

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.9. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Set the scale by drawing over a known length, then distance, perimeter, area, with snapping to lines; the result is a comment on
the page [N-measure, W-measure, A-geo]. Bluebeam lists all with sums and a link to a spreadsheet [B-price]; SumatraPDF counts and writes CSV [S-new].
It goes wrong when page two has another scale.

**In special tools.** Bluebeam sells this to builders for more than Acrobat costs [B-price].

**In ours.** One measurement at a time, with the scale the file states and coordinates on maps (`crates/viewer-host/src/measuring.rs:45`,
`crates/pdf-model/src/measurement.rs`, `crates/pdf-model/src/geospatial/`). It is not kept, and there is no scale of one's own.

## Decision

Yes, the modest half.

1. **Set the scale**: draw over a known length, type it. The bar always shows the scale in use and whose it is: the file's or mine. It holds for this
   page until the person says for which pages.
2. Snap to ends, corners and crossings of the drawn lines, with a small mark; a key held switches it off.
3. Every measurement stays in a list until the window closes, with name, length, area and a sum for each group; **count** by clicks is one of them.
4. **Save the list** as CSV. **Leave it on the page** makes it a comment, with the scale beside it.

**Beneath the window.** §12.9's dictionaries for what is left on the page. The lines to snap to come from the display list.

**Scope.** None of `CLAUDE.md` needs to change: such a comment is a user's annotation, with an appearance as others have.

**Size.** Four rounds.

## Not chosen

- Take-off for builders: patterns, links to spreadsheets, packages of drawings. That is Bluebeam's whole product.
- Finding rooms or parts by a model.
