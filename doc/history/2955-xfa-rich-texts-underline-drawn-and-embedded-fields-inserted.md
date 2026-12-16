# 2955 — XFA rich text's underline drawn, and its embedded fields inserted

2026-12-16, `pdf-viewer-lane7`, branch `round-2955` on `main` `fb4223cd4`. ADR 7845; ADRs 7846 to
7852 and Q2456 are unused.

- **Underline and line through** (page 1208, ADR 7845): `xfa_form::layout::TextRun` carries a
  `Decoration`, each rich run its span's; `pdf_model::xfa::generated` fills the lines in the run's
  colour after its glyphs, whole or word by word. Page 1208 states "on the baseline" and no offset
  or thickness: the geometry is the program's one choice, ADR 1634's constants, now `pub(crate)` in
  `pdf_model::rich_text`'s layout. A broken rich line's runs end at its last unit (CSS 2.1 section
  16.6.1), so no underline runs past a word.
- **Embedded objects** (pages 221, 228, 1222, ADR 7845): `markup::Piece::Embed` keeps the span's
  reference; the layout replaces a same-document `#ID` URI by the value of the field with that
  `id`, displayed through its picture. Every corpus embed is `uri`, `raw`, `#floatingField…`. A SOM
  expression, an outside URI, an unknown id and a non-plain field are declined by name. PDF
  fields' readers draw the span as before (ADR 1660).
- **Tests**: `layout::tests::rich`'s `a_decoration_travels_with_its_run` (Examples 27.29, 27.30)
  and `an_embedded_field_inserts_its_formatted_value` (Example 5.9 as a `#ID` URI);
  `generated::tests::rich_text_s_decoration_is_drawn_under_and_through_its_run`; the line-breaking
  test's broken line now ends without its space; the declines test no longer expects underline.
  Not looked at on a rendered page (trap 1): the converter test holds the rules' positions.
- **Census** (`census.sh`, before on `main`, after in `final.sh`): the embedded-object hold (30
  documents, 467 times) and the underline hold (28, 60) are gone, and no new line appears; no
  document's decision changed (generated: 3 in the corpora, 1 linked, before and after).
- **Not done**: tabs and tab stops (page 1205; 19 and 15 documents), then UAX #14 beyond LB18 (47);
  a `zz,zz9.99` picture the layout's fixture left unformatted, not looked into. Ledger: Annex K's
  rows and §12.7.4.3 `implemented` before and after.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz, public
types changed; pdf-model's walks under `--profile gates`; the census), one run on the final source:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9572 run, 9572 passed; audit-diff: 0 failed, 0
expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0,
census 0; start and end stamps equal. conf's one failure: this paragraph's placeholder. This
paragraph written, conf rerun on the final source: conf 0.
