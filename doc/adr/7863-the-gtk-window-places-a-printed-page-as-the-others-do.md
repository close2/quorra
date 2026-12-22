# 7863 — The GTK window places a printed page as the other printers do

> **Amended by ADR 9605**: a fitted page is fitted inside the printer's hard margins; the media stays the
> whole sheet.

Session 2957, an audit round (review 2372, finding R03). Status: **accepted and built**
(`placed_on_the_context`, `placed_on`, `opening_scaling` and the scaling list on `the_paper_tab` in
`crates/viewer-gtk/src/host/printing.rs`; `placement_tests` beside them).

## The question

The GTK window painted each printed page at the print context's corner at its own size, and opened
`AppDefault` at GTK's 100 %. A page larger than the sheet was cut at the paper's edge without a
word, while Qt's window and the windowless printer place pages through `print_job::sheet` and open
`AppDefault` on shrink to fit.

## What the standard says

Nothing about a sheet. Table 147's `/PrintScaling` names `None`, "no page scaling", and `AppDefault`,
"the interactive PDF processor's default print scaling", and states no default; no clause says where
on paper a page goes. So the placement is **a choice**, and it is this program's.

## Decision

The choice is the one ADRs 1204 and 4869 already made for the other two printers: one page per
sheet, centred, at one of RFC 0004 §6's three scalings, by `viewer_host::printing::cell` and
`placed`. The operation's own tab offers the three, opening on shrink to fit for `AppDefault` and
actual size for `None`; a held `/Enforce` fixes it at the document's. The tray box (paper of the
page's own size) places at actual size, as Qt's does. Each page's sheet — §12.5.6.22's media, now the
cell — is sent before the page is drawn wherever it changed, and the raster is painted into the
cell. A page larger than the paper at the scaling chosen is said to overhang. GTK's own percentage
stays the reader's, a scale the toolkit applies after the placement.

## Cost

The context is still the printable area rather than the sheet (review 2372's R04, left), so the
centring is within the printable area.
