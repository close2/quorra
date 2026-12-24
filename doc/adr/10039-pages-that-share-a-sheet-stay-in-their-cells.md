# 10039 — Pages that share a sheet stay in their cells

Status: accepted. Session 3286. Review 3200 finding P13. Clauses: ISO 32000-2 §12.2 (Table 147, `/PrintScaling`), §12.5.6.22. Extends ADR 1204.

## Context

A sheet that takes two or four pages is divided into cells. At actual size a page was centred in its cell at a scale of one,
whatever the cell's size. Two Letter pages on a Letter sheet each covered most of the other. A document can ask for this
without the person doing so: `/PrintScaling` `None` "indicates no page scaling", and the person asks only for two pages a sheet.

## Decision

**With more than one page to a sheet, actual size is the page's own size where that fits its cell, and the cell's where it
does not.** This is a choice. §12.2 states what the print dialogue selects for the scaling of a page, and no clause states
what several pages on a sheet are. To cut each page at its cell would keep the scale and lose marks, and the person asked for
the pages.

One page to a sheet is as it was: a page larger than the paper hangs over the edge, which is what actual size means there.

## Consequences

Actual size and shrink to fit are the same for a sheet of several pages. The card still offers both, because the setting stands
when the person goes back to one page a sheet.

**What is printed smaller is said.** The Qt dialogue says it beside the choice, GTK and Qt say it in the note about a scaling
the document holds, and the Windows report states how many pages were made smaller and by how much, read from where the pages
were placed. An enforced `/PrintScaling` `None` holds the setting and not the size, and no sentence says otherwise.
