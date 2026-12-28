# 9605 — A fitted page is fitted to what the printer can mark

Status: accepted, amended by ADR 10711. Session 3188. Amends ADR 7863. Answers review 3185's L03. Clauses: ISO 32000-2 §12.2,
Table 147; §12.5.6.22, Table 194. Code: `placed_on` in `crates/viewer-gtk/src/host/printing.rs`.

## Context

ADR 7863 gave GTK's print the whole sheet as its context, because Table 194's percentages are of the target
media. The page was then fitted to that sheet too. Most printers cannot mark a strip along each edge, so "shrink
to fit", which a document that states nothing opens on, put an A4 page on A4 paper at its full size and the
printer dropped what lay in its margins. Nothing said so, because the page did not overhang the *paper*.

## Decision

1. **Shrink to fit and fit to page are to the rectangle inside the printer's hard margins**, which GTK answers
   with `gtk_print_context_get_hard_margins`. A file has none, and is placed as before.
2. **The media the viewer is told is still the whole sheet**, in the page's space, so a watermark's percentages
   do not move with the printer.
3. **Actual size stays centred on the sheet**: a person who asked for no scaling asked for no shift either, and a
   printer's margins are rarely alike on two sides. Where the page passes into a margin the window says its edges
   are cut.
4. **Margins that leave no rectangle are no margins.** The page is placed on the sheet and the cut is said.

Where a page goes on paper is this program's choice; no clause states it.

## Consequences

An A4 page on an A4 printer now prints a few per cent smaller by default. Qt's window and the windowless printer
fit to the whole sheet as GTK's did; both are in the queue.
