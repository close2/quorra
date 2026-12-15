# 2923 — A script that throws keeps what it did, a calculated value is validated, and a keystroke's change is the change

2026-12-15, `pdf-viewer-lane6`, branch `round-2923` on `main` `8776da744`. ADRs 7589, 7590, 7591; ADRs 7592
to 7596 and Q2424 are unused. Queue Q030's 2336-S01, S02 and S03 (review 2336), each verified to hold first.

- **S01** (ADR 7589, §12.6.4.17): `Realm::run` kept a run's edits and read its `event` back only where the
  script finished, so `event.rc = false; this.mailDoc();` in a validate committed the refused value. A throw
  is the script's own ending: ECMA-262's `ScriptEvaluation` undoes nothing, and the reference's `Field.value`
  takes effect when written, so a thrown run's edits, its realm table and its `event.rc`/`value`/`change`
  stand. A budget stop still hands back nothing (ADR 1603's argument, kept for it alone). Four existing
  tests pinned the old rule and were brought to it: `realm.rs`'s page turn, `census_members.rs`'s layer
  switch, `fixtures.rs`'s `getField` null, `timers.rs`'s timer.
- **S02** (ADR 7590, §12.6.3 Table 199 `/V`, §12.7.3): `set_calculated` now runs the calculated field's
  own `/V` — one call or a script through the runner — on a value that differs from what it shows; a
  refusal keeps the field and says so, and a validation that waits on a question can be refused late.
  Every calculation path reaches it: a keystroke's one-call walk, a commit's script walk, a late answer.
- **S03** (ADR 7591, §12.6.3 Table 199 `/K`): `Typed` derives the selection and the inserted run from the
  old and new text by their longest common prefix and suffix; a rewritten `change` is merged into the old
  text, as `AFMergeChange` does; the library's one-call keystroke is handed the same event. A choice field
  keeps ADR 1786's whole option.
- Tests: `realm.rs` (`threw_after_rc_false_still_refuses`, `a_write_before_a_refused_call_stands`);
  `pdf-model/tests/calculated_and_typed_events.rs` (new, in `forms_suite`: two for S02, seven for S03).
- Ledger: §12.6.3, §12.6.4.17 and §12.7.3 stay `implemented`, each note and test list extended.
- Teaching: `how-a-form-field-is-filled.md` Stage 3 (a calculated total passes its `/V`) and Stage 4 (the
  keystroke's edit, the validated calculation, the two endings) corrected; those and *The whole walk*
  (unchanged) re-read whole and stamped.
- Owner audit files: none edited. `expected-failures-current.json` is empty and stays so.
- Left: S04 to S07 of review 2336 (fix groups `event-fields`' S04, `event-order`'s S07, `calculation-order`).

**Gates.** The round's `final.sh` over `-p pdf-model pdf-script pdf-script-worker viewer-core viewer-host
viewer-confined viewer-ui viewer-gtk viewer-ffi viewer-qt viewer-accessibility viewer-device print-windows
pdf-archive-convert pdf-transform`, on the final source: fmt=0, clippy=0, bins=0, windows=0, nextest=0 (7925
passed, 68 skipped; none against `expected-failures-current.json`), clippy_engine=0, nextest_engine=0 (286
passed, 4 skipped), doc=0; conf=100 on this paragraph's placeholder alone, then `cargo nextest run -p
conformance` on this record exit 0. A first run on an earlier source gave corpus=0, raster_golden=0,
drawn_while_read=0, script_corpus=0, and failed two tests still pinning ADR 1591's whole-value change
(`viewer-core` `script_keystrokes`, `pdf-script` `keys_words_and_console`), the repair census on
`edit_between`'s fallbacks, and a walk name; all four were corrected and the second run, walks skipped
since only the keystroke's derivation changed after them, is the one above. No public type changed, so no
fuzz check.
