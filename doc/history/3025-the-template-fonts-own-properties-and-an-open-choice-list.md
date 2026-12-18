# 3025 — The template font's own properties, and an open choice list

2026-12-17, `pdf-viewer-lane7`, branch `round-3025` on `main` `7140c5694`. ADRs 8405 and 8406;
ADRs 8407 to 8412 and Q2526 are unused.

- **The template `font`** (pages 37, 57, 741–743; ADR 8405): every property page 741 lists is read.
  `letterSpacing` (a relative measurement: `em` of the size, `%` of a space the host measures, or a
  length), `fontHorizontalScale`, `fontVerticalScale` and `baselineShift` ride on `template::Font`,
  measured and drawn by the host, the markup's root inheriting them; chapter 27's declines of a
  vertical scale and a `%` spacing are lifted. `kerningMode="pair"` was ignored silently and is now
  declined by name, plain or rich (the plain measure has no run direction for `pdf_font::pairs`).
  Linked census documents stating a value other than the default: 18 of 53.
- **An open choice list** (pages 198, 483, 653; ADR 8406): `open="always"` or `multiSelect` shows
  its display items one row each and highlights the selected rows in a light grey; the merge fills
  a multiple selection's value as page 198 states (it held none). Rich text in one stays declined.
- **Census after**: 20 → 20 linked documents generated whole (corpus 4 → 4): `issue13556` and
  `issue13994` newly generated (the open lists), `bug1717681` and `dhl_shipment` now held by the
  kerning decline that was silent before; it holds back 9 documents, the census's second row.
  **The look**: both newly generated pages draw their forms (their open lists are hidden fields);
  `issue13668` (a 95% scale) and `bug1717668_2` (a shift) were looked at too.
- **Tests**: the font's five properties read and refused; rich text inheriting them; pair kerning
  declined plain and rich; `%` spacing and vertical scale in the host's measure; an open list's
  rows and selection; the highlight's fill.
- Left: pair kerning (direction at measure time), characters no stand-in draws, a caption whose
  content is not text. Ledger: no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz;
pdf-model's walks; the census), one run on the final source: fmt 0, clippy 0, bins 0, Windows lint
0, nextest 0 (9833 of 9833; audit-diff: 0 failed, 0 expected), doc 0, fuzz 0, corpus 0,
raster_golden 0, census 0 (the figures above), audit_diff 0; conf 100 (this paragraph a
placeholder); drawn_while_read 101 (`bug1771477`, no XFA, its pieces unequal to its whole), rerun
alone: 0 (equal, not reproduced). This paragraph was then written from the runs; conformance alone
on it: conf 0 (559 of 559).
