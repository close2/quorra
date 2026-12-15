# 2936 — A destination lands on its page in every row, `/FitBH` shows its box whole, and a selection crosses XFDF

2026-12-15, `pdf-viewer-lane6`, branch `round-2936` on `main` `edc42c75f`. ADRs 7693 to 7697; ADRs 7698 to 7700
and Q2437 are unused. Queue Q031's 2340-O01, O02 and 2343-C05, C07, C08, each verified to hold first.

- **O01** (ADR 7693, §12.3.2.2): the horizontal scroll is the row's, and `scroll_to` wrote it from the named
  page's own left edge, so a destination on a right-hand page landed on the left-hand one. `layout::left_in_row`
  (from `measure`, the arithmetic `lay` uses) is added on the way in and taken off in `window_corner`.
- **O02** (ADR 7694, Table 149 by cell): a null `top`/`left` keeps its current value; the row's "fit the entire
  width of its bounding box within the window" holds at one position only, so the free direction is the
  fitted box's edge — the page's for `/FitH`/`/FitV` (which a spread no longer clamps into place), the
  bounding box's for `/FitBH`/`/FitBV`.
- **C05** (ADR 7696): XFDF 3.0's `field` content model `value*` is the spelling; `xfdf::selected` builds the
  array on import and `submission::values_of` writes one `<value>` per item. A signature's dictionary is
  still owed.
- **C07** (ADR 7695, §7.9.2.2.1, Table 246): `EF BB BF` is the same U+FEFF prefix the table excepts, so
  `Encoding::decode` reads both markers as text strings. `/RV` is not among the entries `/Encoding` names and
  is read as a text string (ADR 1648's point on `/RV` superseded; its two refusal sentences went).
- **C08** (ADR 7697, Table 240 bits 4 and 9): bit 4 defines a GET only for field names and values, so
  `SubmitPDF` with `GetMethod` sends the document by POST and says why on `Submission::owed` — a choice,
  recorded as one. Who allows a transmission is unchanged.
- Tests: `viewer-core` `destinations_in_a_row.rs` (new, seven); `pdf-model` `xfdf.rs` and `forms_data.rs` one
  each; `tests/submission.rs` two, one replacing `submit_pdf_still_reads_the_get_method_flag`. Calibrated:
  with the fixes planted out every new test fails but the left-page control.
- Ledger: §12.3.2.2, §12.7.6.2 and §12.7.8.3.1 stay `implemented`, note and test list extended.
- Teaching: `how-a-page-lands-on-the-screen.md` Stage 7 re-read whole (`layout.rs` changed), unchanged, stamped.
- Owner audit files: none edited. `expected-failures-current.json` is empty and stays so.
- Left: nothing of Q031. Rotation: the free direction is taken in the shown page's space, as the fit is.

**Gates.** `final.sh` over `pdf-model`, `viewer-core` and every reverse dependency of either (33 packages), one run:
fmt=0, clippy=0, bins=0, windows=0, nextest=0 (9222 passed, 85 skipped; audit-diff: failed 0, expected 0), doc=0,
fuzz=0, corpus=0, raster_golden=0, drawn_while_read=0 (`--profile gates`), conf=100: this paragraph's placeholder
and two XFDF content-model blockquotes no `§` attributes. Those became code spans (doc comments only); fmt=0,
`pdf-model` clippy=0 and rustdoc=0 rerun on them, then `cargo nextest run -p conformance` on this record exit 0.
