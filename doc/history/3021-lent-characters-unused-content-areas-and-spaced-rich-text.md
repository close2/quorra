# 3021 — Lent characters, an unused content area earlier on the page, spaced and scaled rich text

2026-12-17, `pdf-viewer-lane7`, branch `round-3021` on `main` `d74e4f081`. ADRs 8373 to 8375;
ADRs 8376 to 8380 and Q2522 are unused.

- **The census's instrument** (ADR 8375): `xfa_page_one_census` now finds `pdf-sandbox-worker`
  before reading a document, or refuses to run; `census.sh` builds it in release. Of 53 linked
  `/NeedsRendering` documents, the 17 the missing worker held back all decode: 4 turn generated
  (`bug1716047`, `bug1717668_3`, `bug1718725`, `dhl_shipment`), 13 stay held by other things.
- **issue14130** (pages 263 and 339–340): page one is empty because its only content is a subform
  of `occur min="0"` and no `initial`, in a form with no data — `initial` takes `min`, so the empty
  merge makes no instance. The empty letter page is correct; no clause is broken, nothing changed.
- **Unset characters** (page 58; §9.6.5.1; ADR 8373): a character a `/DR` subset or a stand-in's
  encoding has no code for is set in the typeface's stand-in, loaded with `/Differences` naming its
  glyph; the `/DR` font is said `Supplemented`. 11 documents → 3, 5 newly generated.
- **The look found** (pages 270 and 360; ADR 8374): `bug1717668_2`'s page one drew its banner alone —
  breaks to content areas earlier on the page began new pages. An unused one is now taken where it
  is; and an `lr-tb` row filling its line in millimetres fits within 1e-6 points (1.4e-14 over).
- **Spaced and scaled rich text** (pages 57, 1202, 1204; ADR 8375): `letter-spacing` and
  `xfa-font-horizontal-scale` ride on `template::Font`, measured and drawn by the host; a mark adds
  no room. 6 documents → 0, 3 newly generated. Vertical scale, stretch, `%` spacing stay declined.
- **Census after**: 4 → 20 linked documents generated whole over the round (corpus 4 of 7, no
  change); no generated page has 0 commands but issue14130. **The look** (throwaway example,
  deleted): all 12 newly generated pages draw their forms.
- **Tests**: a subset's missing `ł` lent by Helvetica; scale and spacing in the measure; a break to
  an unused earlier content area; members filling a 44mm line; spacing and scale on a span's run.
- Left: the template `font`'s `letterSpacing`/`fontHorizontalScale`/`fontVerticalScale` (unread,
  stated by census documents); a choice list shown open; characters no stand-in draws. Ledger: no
  row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz; pdf-model's
walks; the census), first run: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9818 of 9818;
audit-diff: 0 failed, 0 expected), fuzz 0, corpus 0, raster_golden 0, census 0 (the figures above);
doc 101 (a public doc linked the private `spacing`), conf 100 (this paragraph a placeholder, and the
census's doc spelling a worker build outside a walk's hold), drawn_while_read 101 (`bug1771477`, no
XFA and no JPEG, its pieces unequal to its whole). After the two text fixes, a second run on the final
source: fmt 0, clippy 0 (pdf-model, xfa-form), doc 0, Windows lint 101 then 0 (sccache "failed to fill
whole buffer", rerun once), drawn_while_read 0 (2 of 2, `bug1771477` equal: not reproduced). This
paragraph was then written from the runs; conformance alone on it: conf 0 (559 of 559).
