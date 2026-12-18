# 3043 — A weight word decides no family, and a stand-in is kerned by the pairs of the widths it is set with

2026-12-18, `pdf-viewer-lane7`, branch `round-3043` on `main` `bf6edcfaa`. ADRs 8549 and 8550;
ADRs 8551 to 8556 and Q2544 are unused.

- **The family guess** (ADR 8549): `pdf_font::substitute::family_of` read `book` as a serif word,
  so `ITCFranklinGothicStdBook,Bold` (`xfa_issue13597`'s title) got Times-Bold. A family word
  names a typeface or class and says whether its glyphs have serifs. A style word names a member
  and does not, and the crate's own `names_a_style` lists `book` as a weight, the regular of
  Franklin Gothic and Futura as of Caslon. `book` leaves the serif words; `bookman`,
  `bookantiqua` and `schoolbook` enter. `gothic` stays out (ADR 3146: Letter Gothic is the
  flags'). The title is now set in Helvetica-Bold and still wraps in its fixed-height draw, as
  ADR 8519 measured: that overflow stays written down there.
- **Kerning in a face this program chose** (pages 58, 742; ADR 8550): a stand-in whose font states
  no `/Widths` is set with the published widths of one of the fourteen (`SuppliedWidths::standard`).
  Page 58 makes the substitute the font the text is set in, and the 2.8 change list kerns "the two
  adjacent glyphs", so the same AFM file's `KPX` pairs are what `pair` asks for, with no number of
  the document's beside them. `LoadedFont::stand_in_pairs` gives them, and the form's layout asks
  for them where `pairs` answers `NotTheDocuments`. A stand-in beside widths the document states
  keeps the decline, now saying why. ADR 1916 still governs an annotation's rich text.
- **Held documents**: `xfa_issue13500` is generated (its typefaces `Arial` and `Arial Black` are
  not in `/DR`). `xfa_dhl_shipment` (`/DR`'s `ArialMT`, `/Widths` stated, no program) and
  `xfa_annual_expense_report` stay declined by the sharpened reason, the latter by others too.
- **Census** (before: `bf6edcfaa`): linked generated 22 → 23, corpus 4 → 4; the kerning row
  3 → 2 documents (`issue13500` 7 declines → 0). Looked at: `issue13500` page one whole, kerned;
  `issue13597` page one, title in Helvetica-Bold wrapping as ADR 8519 states, the rest unchanged.
- **Tests**: `a_weight_word_decides_no_family`, `a_stand_in_set_by_published_widths_is_kerned_by_their_pairs`
  (pdf-font); `a_stand_in_the_template_asks_to_kern_is_kerned`, and the decline beside stated widths
  (pdf-model). Teaching: `how-a-glyph-reaches-the-screen.md` Stages 1 and 4 and the whole walk
  re-read whole, nothing in them changed (pairs are not on that walk), stamped.
- Left: Q2533 (the owner's); the two documents' stated-width decline; issue13597's heading overflow.
  Ledger: no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` pdf-font and its 32 reverse dependencies; fuzz; pdf-model's walks; the
census), one run on the final source (both stamps equal): fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (10208 of 10208; audit-diff: 0 failed, 0 expected), doc 0, conf 100 (558 of 559: this
record's placeholder Gates paragraph, `every_record_since_the_rule_states_its_gates`), fuzz 0,
corpus 0, raster_golden 0, drawn_while_read 0, census 0 (the figures above), audit_diff 0. Written
from the run; conformance alone on it: conf 0 (559 of 559).
