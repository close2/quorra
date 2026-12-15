# 2931 — `event.value` stays text, a calculation of either kind follows a change, and a cut or absent `/CO` is said

2026-12-15, `pdf-viewer-lane6`, branch `round-2931` on `main` `49babb67f`. ADRs 7653, 7654, 7655; ADRs 7656
to 7660 and Q2432 are unused. Queue Q030's 2336-S04 to S07 (review 2336), each verified to hold first.

- **S04** (ADR 7653, §12.6.3): `event.value` is text while `Field.value` reads a number. The reference
  gives `value` "Various" and states no rule. The round built the `Field.value` typing first; the script
  census then threw four more times, in `PDFBOX-4323-0.pdf` (three validates: `myString = event.value;
  myString.length`) and `PDFBOX-1592-0.pdf` (Adobe's designer's `FCNumber_Format(event.value)`), so
  producers' scripts read it as text. Reverted; ADR 7653 records text at every event as the choice, with
  that evidence; `event_value.rs` pins it. Answered, not changed.
- **S07** (ADR 7654, §12.6.3 Table 199, §12.7.3): one-call `/C` ran at every keystroke, script `/C` at the
  commit. Table 199 runs `/C` "when that of another field changes", the words `/V` has, and `/V` is the
  commit's. One walk runs both kinds: at a commit, at a whole entry (a clear, a button state), at a reset,
  import, template or refused commit; typing and `abandon_typing` calculate nothing.
- **S05/S06** (ADR 7655, §12.7.3 Table 224): a `/CO` past 4 096 references is cut and the cut said through
  `report_stop`, as the walk's wall-clock stop is. With `/C` fields and no `/CO` array (absent or not an
  array), Table 199 hands the order to `/CO`, so nothing calculates and a sentence names the first four
  fields; a form with no `/C` owes none.
- Tests: `pdf-script` `event_value.rs` (new, five), one in `hook.rs`; `pdf-model` `calculation_order.rs`
  (new, six). Four tests that read a total after typing now commit first (`aform.rs`, `max_len_model.rs`,
  two in `calculated_and_typed_events.rs`).
- Ledger: §12.6.3 and §12.7.3 stay `implemented`, each note and test list extended. `script_corpus`'s
  runs floor raised 21 162 → 21 166, as its ratchet asked on both walks of this source.
- Teaching: `how-a-form-field-is-filled.md` Stages 3 and 4 corrected; Stage 1 and *The whole walk* re-read,
  unchanged; all four stamped.
- Owner audit files: none edited. `expected-failures-current.json` is empty and stays so.
- Left: nothing of review 2336's S01 to S07. Noted, not filed: the reference makes `event.value` read-only
  at blur and focus, and the event installs it writable.

**Gates.** `final.sh` over `-p pdf-model pdf-script pdf-script-worker viewer-core viewer-host viewer-confined
viewer-ui viewer-gtk viewer-ffi viewer-qt viewer-accessibility viewer-device print-windows pdf-archive-convert
pdf-transform pdf-formcalc` (every reverse dependency whose tests set, commit or calculate a field), final
source: fmt=0, clippy=0, bins=0, windows=0, nextest=0 (8063 passed, 68 skipped; none against
`expected-failures-current.json`), clippy_engine=0, nextest_engine=0 (292 passed, 4 skipped), doc=0,
script_corpus=0 on the held documents (382 walked, 9315 threw, 21166 runs); conf=100 on this paragraph's
placeholder alone, then `cargo nextest run -p conformance` on this record exit 0. A first run, before the S04
revert, gave corpus=0, raster_golden=0, drawn_while_read=0 (`pdf-model`'s source is unchanged since, so the
rerun skipped them), clippy and windows 101 on two test lints, and script_corpus=101 on the four throws S04
records. No public type changed, so no fuzz check.
