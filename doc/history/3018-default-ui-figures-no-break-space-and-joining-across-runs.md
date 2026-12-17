# 3018 — A draw's default UI over rich text and figures, characters a face has no code for, joining across runs

2026-12-17, `pdf-viewer-lane7`, branch `round-3018` on `main` `3f157aa47`. ADRs 8349 to 8352;
ADRs 8353 to 8356 and Q2519 are unused.

- **The ranking** (census before, 60 `/NeedsRendering` documents): a character a face has no code
  for held back 33, a draw's `defaultUi` over a figure or rich text 20; then JPEGs the census binary
  cannot decode (no sandbox worker beside it), BMP images, a signed signature, spaced rich text.
- **A draw's `defaultUi`** (XFA 3.3 pages 220, 490–491, 673, 865, 877; ADR 8349): rich text is text,
  presented through a `textEdit`; a figure is drawn as itself, a choice. An unlisted value element
  and a `boolean` stay declined.
- **No code for a character** (ISO 32000-2 Table D.2 note 6, §9.6.2.2, §9.6.5.2; Unicode chapter
  6.2; XFA page 58; ADR 8350): U+00A0 is set with the face's space where the face has no code of
  its own; a stand-in for the twelve Latin standard faces is encoded `WinAnsiEncoding` plus the
  standard Latin set's twelve other glyphs at codes 1 to 12, a choice. Still unset by name:
  characters outside that set, glyphs a `/DR` subset lacks, codes a machine stand-in lacks.
- **Joining across runs** (ADR 8351): `TextRun::neighbours` carries the line's text either side of
  a run, `TextMetrics::advance_between` measures with it, and `FormFonts::glyphs` shapes with the
  nearest non-transparent neighbour as context. Across faces the letters join too, and a lam-alef
  ligature does not form across runs: choices both.
- **A hidden first child chooses no start** (pages 296 and 630; ADR 8352), found by the look:
  `xfa_dhl_shipment`'s page one drew nothing once its decline was lifted, its hidden first child
  having broken to a page area of its own. It now draws the shipment form.
- **Census after** (`final.sh`'s): "no code for" 33 → 11 documents, `defaultUi` 20 → 0, generated
  11 → 12 (`xfa_issue14150`); `xfa_dhl_shipment` is held only by its logo, a JPEG the census binary
  cannot decode. **The look** (throwaway examples, deleted before the gates): both pages drawn.
- **Tests**: `defaultUi` over rich text and a figure; U+00A0; `éñÓł` in a Courier stand-in; joining
  across run ends, a mark skipped, no lam-alef across runs; a run's neighbours; a hidden first child.
- Left: a `/DR` subset's missing glyphs; spaced, scaled or stretched rich text; a choice list shown
  open; a caption that is not text; a face's `GSUB`. Ledger: §9.6.2.2, §9.6.5.2 and D.2 stay
  `implemented`; no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz; pdf-model's
walks; the census), first run: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9807 of 9807;
audit-diff: 0 failed, 0 expected), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff
0, census 0 (the figures above); doc 101 (a bracket in a quotation read as a link), conf 100 (this
paragraph a placeholder, and ADR 3477's census missing a `not a repair` note above a clamp). After
those two fixes, a second run of the stages they could move, on the final source: fmt, clippy,
Windows lint, doc 0, ADR 3477's census test 0 (the record, trimmed during that run, moved its end
stamp). This paragraph was then written from the runs; conformance alone on it: conf 0 (559 of 559).
