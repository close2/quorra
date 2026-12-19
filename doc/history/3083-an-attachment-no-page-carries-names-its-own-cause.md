# 3083 — An attachment no page carries names its own cause

2026-12-19, `pdf-viewer-lane4`, `round-3083` (`main` at 529dedc11), a normal round (lane 4). ADRs 8862 and 8863.

- **One sentence per cause (ADR 8862).** `attachments_to_lay_out` reads each file's cause as a `NoPage` value: not
  text, not decoded, text past 256 KiB, past the sixteenth, or a drawing refused. Under `discard` it is the removal's
  reason, as before; under `stop` each cause refuses with its own sentence, where one sentence listed all five. `stop`
  is the row's answer to every cause, so every sentence names it.
- **A drawing's own refusal is the cause (ADR 8863).** A PDF or image the drawing refused stops the row with
  `NotBuiltYetFrom` and `Cause::EmbeddedFileNotDrawn`, the drawing's sentence (ADR 3517's inner refusals), so the
  report prints `stopped on` and the inner refusal.
- **UTF-8 XML was already text.** `reads_as_text` sets MathML and HTML as written (ADR 2536). A test now holds it
  under `stop`. Office and spreadsheet formats stay `stop`: RFC 0014's `derive` names the program for them.
- **The 13 files under `no-data-loss`, by cause** (CLI before and after, each arm its own binaries and worker; 2b and
  4): not decoded `auth-event-ef-open` (`/EFOpen`); past the sixteenth `bug1997343` (19 UTF-8 MathML/HTML specs),
  `064034` (18 `.joboptions`); not text `multimedia_annotations` (MP3, MP4), `fileAttachment` (`.WQ2`),
  `fileAttachment_fileAttachmentAnnotation` (`.WK1`, 2b; at 4 a tagged-appearance row), `embedded_zip`,
  `null_PDComplexFileSpecification` (`.docx`); the drawing's refusal `issue18030` at 4 (inner `/Trapped` name),
  `digitally_signed_3D_Portfolio` (inner schema property at 2b, action at 4), `preEnc_20141025_105451` (inner
  signature), `testPDFPackage` and pdfbox `attachment.pdf` (a drawn page in a tagged document). All 28 exit statuses
  equal before and after. No file converts that did not.
- **Corpora** (`archive_corpus`, both sweeps, `gates` workers rebuilt before each arm): all 36 summary lines equal
  before and after. Refused at both parts: `as-if-printed` pdf.js 25, `corpora` 14; `as-shown` 54, 51;
  `state-every-loss` 56, 44; `no-data-loss` 188, 118. The veraPDF corpus sweep is unchanged too. No newly converting
  output. veraPDF 1.30.3 checked the three CLI outputs that convert (`attachment.pdf` at 2b and 4, `issue18030` at 2b): all pass.
- **Left, priced** (`doc/todo/72` section 4): the count bound at the page budget, 64. Every laid-out file spends at
  least one page, so 64 refuses no file the page budget admits. `bug1997343` would be laid out.
- **Tests.** `each_cause_stops_the_conversion_with_its_own_sentence`, `a_mathml_file_is_laid_out_as_the_text_it_holds_under_stop`
  and the not-text assertion added to the existing `stop` test (`attachments_as_pages.rs`);
  `a_drawn_file_that_stops_the_conversion_names_the_drawings_own_refusal` (`drawn_attachments.rs`).
- Ledger: no row changed (§7.11.3 and §7.11.4 are `implemented`; ISO 19005 rows are not in it). Teaching:
  `how-a-document-becomes-pdfa.md` Stage 2 re-read whole and stamped (`Cause` now also carries a drawing's refusal).

**Gates.** Before the run: fmt 0, clippy `pdf-archive-convert` 0, doc 0, `repair_census` 0. `final.sh` on the final
source (stamps equal): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3754 passed, 45 skipped), audit-diff 0 (0 failed,
0 expected), doc 0, fuzz 0; conformance 100 on this paragraph's placeholder alone (562 of 563), rerun after: 0.
Rebased onto `main` at 4ef484e07 (round 3081, Stage 2 re-read and stamped again): the 13 attachment tests 0,
conformance 0 (563 passed), fmt 0; the merge's recheck runs `final.sh` again.
