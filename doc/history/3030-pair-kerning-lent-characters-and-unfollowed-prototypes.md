# 3030 — Pair kerning in the template font, characters lent by a carried face, unfollowed prototypes

2026-12-18, `pdf-viewer-lane7`, branch `round-3030` on `main` `424661839`. ADRs 8445 to 8447;
ADRs 8448 to 8452 and Q2531 are unused.

- **Pair kerning** (pages 57, 741–743, 1203–1204; ADR 8445): `kerningMode="pair"` and
  `kerning-mode:pair` kern by the face's own pairs through `pdf_font::pairs` (ADRs 1682, 1916), plain
  or rich. `TextMetrics::advance_between` is handed each run's UAX #9 direction, which decides what
  a `kern` table's pair is, and a rich line's breaking measure resolves its levels as its runs do;
  `FormFonts::set` is the one computation the measure sums and the draw places, the room before a
  glyph read right to left. `TextMetrics::unkerned` says why a face gives no pairs: a stand-in that
  is not one of the fourteen, an unreadable or over-budget table, unread `kern` values, a vertical
  pair; a program stating none is kerned by none. Language system: the default one, a choice.
- **Characters no stand-in draws** (page 58; ADR 8446): after the typeface's face and its stand-in,
  the faces carried for the fourteen lend in a stated order (Helvetica's, Times, Courier, Symbol,
  ZapfDingbats), measured in the lender's metrics and said (`FaceSource::Lent`). `ć ś ź` are drawn;
  U+2012 and U+25B6 are in no carried face and stay unset by name (this machine's faces are left).
- **Unfollowed prototypes** (pages 226–229, 573; ADR 8447): the reading's record of references it
  does not follow was read by nothing, and two ECHR forms freed by kerning drew in the default
  Courier, overlapping off the page. Each such reference now declines the page by its text.
- **Census**: linked documents generated whole 20 → 19 (corpus 4 → 4). Newly generated:
  `bug1717681` (kerned), `bug1720888` (Polish letters lent). Newly held: `bug1718741`, `issue13213`,
  `issue13633` (a `use` of `designer__defaultHyphenation…`, a SOM expression). Pair kerning holds
  back 2 documents by the stand-in reason (was 9). **The look**: `bug1717681` draws whole;
  `bug1720888` draws its letters, its two header buttons' captions overrunning each other in
  Courier; `bug1716816` and `bug1721600`, generated before ADR 8447, were wrong, and are held.
- **Tests**: kerning host or not; each run's direction; Helvetica's pairs both ways; a stand-in's
  pairs said; a kerned run drawn as measured, both directions; a lent `ć`; an unfollowed reference.
- Left: a `usehref` of `.#som(...)` (the current document, read as external) and a `use` by SOM;
  U+2012 and U+25B6 through this machine's faces; a caption whose content is not text.
  Ledger: no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz;
pdf-model's walks; the census), one run on the final source: fmt 0, clippy 0, bins 0, Windows lint
0, nextest 0 (9845 of 9845; audit-diff: 0 failed, 0 expected), doc 0, fuzz 0, corpus 0,
raster_golden 0, census 0 (the figures above), audit_diff 0; conf 100 (this paragraph a
placeholder); drawn_while_read 101 (`bug1771477`, no XFA, its pieces unequal to its whole), rerun
alone at a load of 40: 101 again, the same page — the flake of rounds 3021 to 3025, reached by no
file this round changes. Written from the runs; conformance alone on it: conf 0 (559 of 559).
