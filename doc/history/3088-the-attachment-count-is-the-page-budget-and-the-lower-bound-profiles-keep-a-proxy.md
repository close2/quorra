# 3088 — The attachment count is the page budget, and the lower-bound profiles keep a proxy

2026-12-19, `pdf-viewer-lane4`, `round-3088` (`main` at bdc3c4611), a normal round (lane 4). ADRs 8902 and 8903.

- **The count bound at the page budget (ADR 8902, amending ADR 2536).** `MOST_ATTACHMENTS_AS_PAGES` is now
  `preserve::MOST_PAGES` (64), where it was 16. Every laid-out file spends at least one appended page, so the count
  refuses no file the page budget admits. The cost: up to 64 embedded PDFs converted per document in
  `Remedies::draw`, each under the same per-conversion budget. The tests at 17 moved to 65
  (`the_sixty_fifth_file_takes_on_failure_rather_than_a_layout`, the count cause in
  `each_cause_stops_the_conversion_with_its_own_sentence`), and `sixty_four_files_are_each_laid_out_under_stop` is new.
- **No verdict changes.** Both corpus sweeps (`archive_corpus`, `gates` workers rebuilt before each arm) are
  line-for-line equal before and after. The CLI under `no-data-loss` at 2b and 4 over ADR 8862's 14 files (each arm
  its own binaries and worker): all 28 exit statuses are equal. Two refusal sentences changed. `064034` meets the page
  budget (18 × 29 KiB of text). `bug1997343` gets past the count but meets the face rule: no font in the file and no
  shipped face can set every character of its MathML and HTML (ADR 1014, A47). So it is not laid out, which the
  brief expected it to be.
- **The next group: `graphics/no-reference-xobjects` under both lower-bound profiles (ADR 8903).** A census of
  section 4's sixteen `not-built-yet` sites over the veraPDF corpus found fifteen argued by an ADR. The sixteenth had
  ADR 1285's `preserve` built, and `keep-everything`, `no-data-loss` and `state-every-loss` answer it, but
  `as-shown` and `as-if-printed` stated no row and nothing argued why. No host supplies a referenced file by default
  (ADR 1101), so the window and a print both draw the proxy: both profiles now answer `preserve`. veraPDF census:
  `6-2-9-2-t01-fail-a` (2b) and `6-2-8-2-t01-fail-a` (4) convert under both profiles, one more conversion in each of
  the four counts, and nothing else moved. pdf.js and `doc/corpora` sweep unchanged. veraPDF 1.30.3 passes all four
  CLI outputs. Test: `both_lower_bound_profiles_keep_a_reference_xobjects_proxy`.
- `doc/todo/72` section 4 is rewritten as what is. `doc/pdf-a-mitigations.md`'s entry and `REFERENCE_XOBJECT_NOT_PROXIED`
  name the two profiles.
- Ledger: no row changed (§8.10.4.1 is `implemented`; ISO 19005 rows are not in it). Teaching:
  `how-a-document-becomes-pdfa.md` Stages 1 and 2 re-read whole and stamped, with no correction (the running example
  holds no reference XObject, and Stage 2 quotes no sentence that changed).

**Gates.** Before the run: fmt 0, clippy `pdf-archive-convert` 0, doc 0, teaching stamp check 0. `final.sh` on the final
source, at `main` bdc3c4611 (stamps equal at start and end): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3757
passed, 45 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, conformance 0 (562 passed, `records` left out),
fuzz 0. After this paragraph was written, `cargo nextest run -p conformance --test records` was run alone: 0 (3 passed).
