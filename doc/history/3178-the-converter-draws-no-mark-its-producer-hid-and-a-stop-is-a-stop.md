# 3178 — The converter draws no mark its producer hid, and a stop is a stop

2026-12-21, `pdf-viewer-lane4`, `round-3178` off `round-3164` (00a7464f4). ADRs 9551 to 9558.

- **F1 of review 3166, fixed.** A01 and A05 (ADR 9551): a forbidden annotation's marks go where the profile's
  flag row takes the annotation, stay in their layer where it has an `/OC`, and are refused by name where no
  device drew them and the profile shows hidden ones; two placements that failed take an appended page, and a
  `/Contents` naming an array object no longer nests it. A02 (ADR 9552): the marks keep the annotation's `/BM`.
  A03 and A04 (ADR 9553): the statement page lists no loss the decisions did not take, and a packet only
  restated is laid out nowhere. Tests: `hidden_marks::` (nine) and `no_loss_no_statement::` (three), every one
  failing on the old code.
- **F2, fixed.** A06 (ADR 9554): a site a profile answers `stop` keeps its refusal whatever another row accepts;
  `--authorise` still answers it. A07 (ADR 9555): `as-shown`, `no-data-loss` and `state-every-loss` stop where one
  ink is defined two ways, and a supplied winner is reported as a change of colour. The review's new loss word is
  argued against there. A08 (ADR 9556): the converter took any row at
  `annotations/printable-and-visible` for a `preserve`, so under `no-data-loss` and `state-every-loss` a hidden
  note was shown while the appended page said it had been removed. The first now answers `preserve`; the second
  removes and states it. Tests: `what_a_profile_answers::` (five); the note's words were kept before as well.
- **3164's leftover, settled** (ADR 9557). The `Q` did settle `PDFBOX-5350-…`; its descriptor's `/Descent` above
  zero did not, because that write waited for a decision naming another rewrite. `issue6413.pdf` was refused
  because one of its page's two streams had nothing to change.
- **A13, fixed** (ADR 9558): both crates walk the field tree and `/Next` to their end; a `/Parent` climb past 256
  links is a recorded cut in the validator and a refusal by name in the converter. Tests: `deep_field_trees::`.
- **Found on the way.** Marks lost from a file that already claimed its target were not in its `xmpMM:History`.
  An annotation two rows removed was reported twice. A page given only a `Q` was reported "0 done".
- **The corpora**, against 3164's run of the same source. Validator: no line moved. Converter: `issue6413.pdf` and
  `PDFBOX-5350-…` convert wherever `content-as-drawn` is granted. `6-2-4-4-t03-fail-a` to `-d`, `bug1721218_reduced`
  and `issue6127` now stop at the two-definition ink. `PDF-Sample-Document-Fully-Featured-Layout_Redacted` converts
  at 2b under `state-every-loss`, not at 4 alone. A first run also refused `6-2-5-t01-fail-a` and
  `issue6931_reduced`: a stop had blocked the photograph ADR 2889 promises. Fixed, tested; both convert again.
- **Left**: A14 (waits for Q2666); A09 to A12 (F3); `as-if-printed` removes a `NoView` annotation with `Print`
  set, which a printer drew; `pdf-signature`'s `MAX_FORM_DEPTH` cuts a field tree at 32 levels unsaid.
- Teaching: the five stages of the PDF/A walk re-read whole; stages 1 to 3 corrected.

**Gates.** All exit 0. `final.log`: fmt, clippy, bins, windows, nextest (9715), audit, doc, conformance, fuzz, model
corpus, raster golden, drawn while read, both archive corpora. After the photograph fix, inside `pdf-archive-convert`,
`final2.log` re-ran that crate, its dependents (3866), conformance and the converter corpus.
