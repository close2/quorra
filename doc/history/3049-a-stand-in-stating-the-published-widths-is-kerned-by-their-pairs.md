# 3049 — A stand-in whose stated widths are the published ones is kerned by that face's pairs

2026-12-18, `pdf-viewer-lane7`, branch `round-3049` on `main` `022e80098`. ADR 8597; ADRs 8598 to
8604 and Q2550 are unused.

- **The stated-widths decline** (ADR 8597, narrowing ADR 8550 decision 2): §9.2.4 makes a font
  dictionary's widths "consistent with the actual widths given in the font program", so they are
  the document typeface's advances, and an AFM file's `KPX` pairs are stated against that file's
  own `WX` advances. Where every code selecting a glyph a pair names is stated at the published
  width (to the thousandth of an em, the AFM unit, a choice), the run is the one ADR 8550 kerns:
  applied. A pair scaled to a departing width is a number nothing states: not adjusted. Where one
  departs, declined, and the decline now says the stated widths are not the published widths the
  pairs were stated against.
- **What the two documents state** (`/DR` fonts with `/Widths`, no program): `ArialMT`,
  `Arial-BoldMT` and `Arial-ItalicMT` equal Helvetica's, Helvetica-Bold's and Helvetica-Oblique's
  widths at every glyph a pair names (they differ at `macron`, `plusminus`, `mu`,
  `periodcentered` and `divide`, which no pair names); `MyriadPro-*`, `Tahoma*` and
  `MinionPro-Regular` depart at 100 to 108 such glyphs.
- **Code**: `LoadedFont::stand_in_pairs` answers where `set_at_published_widths` holds; the resembled
  face and the published pairs are one `Resemblance` field; `UNKERNED_STAND_IN` sharpened; `doc/todo/78`.
- **Census** (before: round 3043's final census, run on the source `main` now holds): linked
  generated 23 → 24 (`xfa_dhl_shipment`, 2681 commands), corpus 4 → 4; the kerning row 2 → 1
  document (`xfa_annual_expense_report`, 4 declines, by its Myriad and Minion faces). Looked at:
  `xfa_dhl_shipment` page one whole, every section, field frame, radio button and caption drawn,
  where the producer's page is the "Please wait..." placeholder.
- **Tests**: `a_stand_in_stating_the_published_widths_is_kerned_by_their_pairs` (pdf-font, pdf-model),
  `a_stand_in_beside_the_documents_widths_is_not_kerned_and_is_said` re-documented; §9.2.4's ledger
  row lists the pdf-font test. Teaching: `how-a-glyph-reaches-the-screen.md` Stages 1 to 4 and the
  whole walk, and `how-text-is-selected-and-copied.md` Stage 1, re-read whole; nothing in them
  changed (pairs are not on either walk); stamped.
- Left: the next held construction by documents is an `image/bmp` decoder (11 documents);
  `xfa_dhl_shipment`'s button captions sit at their fills' left edge, to be read against the
  template's `para`; Q2533 (the owner's). Ledger: no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` pdf-font and its 32 reverse dependencies; fuzz; pdf-model's walks; the
census), one run on the final source (both stamps equal): fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (10216 of 10216; audit-diff: 0 failed, 0 expected), doc 0, conf 100 (560 of 561: this
record's placeholder Gates paragraph, `every_record_since_the_rule_states_its_gates`), fuzz 0,
corpus 0, raster_golden 0, drawn_while_read 0, census 0 (the figures above), audit_diff 0. Written
from the run; conformance alone on it is the report's.
