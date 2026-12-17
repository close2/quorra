# 2997 — What a signed view and an import gate reach, and a sound that ends

An audit round, lane 6: the three findings round 2987 left for after round 2983 (2387-Y09, 2388-Y01, 2388-Y02)
and queue Q044 (review 2389, S01 to S03). All six still held on main and are fixed.

- **2387-Y09** (ADR 8181): `keep_inherited` left every imported field to the import, which writes no `/V` where the
  FDF field states none (ADR 3965), so a reset beside it removed the parent's value from a sibling the view still
  showed it on. A field is now left to a later pass only where that pass writes a `/V`. Test `forms_suite`
  `reset_beside_a_valueless_import::a_sibling_an_import_gave_no_value_keeps_its_inherited_value_on_save`.
- **2388-Y01** (ADR 8182): `policy::importing` takes the purpose and answers `Read(None)` for §12.6.4.4's
  `TargetRoot`, so no window asks, refuses or words a `GoToE` root as §12.7.6.4's import. Test
  `policy::document_acts::tests::a_go_to_embeddeds_root_document_is_not_an_import_at_any_level`.
- **2388-Y02** (ADR 8183): on a signed revision's view, ResetForm and ImportData become out-loud
  `Action::Refused`, a submission's answer is refused (`FillInForm`), and no script runner is handed over. Note,
  reply, state, delete, move and resize are `Command::Edit`s and were already refused. Tests
  `viewer-core` `signed_revision_read_only` (both red without the fix).
- **2389-S01** (ADR 8184): the bound is counted on the section the sink holds, nothing is converted past its end,
  and it is 2²⁶ (256 MiB of `f32`; the old comment's six minutes were 174.8 s). `wire::MAX_SAMPLES` moves with it.
  Tests `played_sounds::a_four_minute_sound_on_a_stereo_48k_device_is_played`, `a_short_section_of_a_long_clip_is_played`.
- **2389-S02** (ADR 8185): a sink that served an earlier sound and fails its `load` is replaced once, and the
  playing sentence says why. Test `played_sounds::a_sound_after_the_helper_ended_starts_a_new_one`.
- **2389-S03** (ADR 8186): `Progress::Failed(why)` (so `Progress` is no longer `Copy`), wire reply `Broke` (tag 9)
  from `cpal`'s error callback, reported by the client's reader at a pipe's end too; the player stops the sound
  and says why. Tests `pipe::a_helper_that_dies_mid_pass_ends_the_pass`,
  `pipe::a_device_that_fails_mid_pass_ends_the_pass_with_its_reason`,
  `played_sounds::a_device_that_fails_mid_pass_ends_the_sound_and_says_why`.
- Ledger: §12.7.4.1, §12.7.6.3, §12.7.6.4, §12.6.4.4, §12.8.1, §13.3, §13.2.3.3 `implemented`, unchanged.

**Gates.** `final.sh` on the final source (stamps equal at start and end), -p set pdf-model, viewer-core, viewer-host,
quorra-sound and every reverse dependency: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9767 passed, 85 skipped;
audit-diff: failed 0, expected 0), doc 0, corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0. conf 100: this
paragraph's placeholder alone; conformance rerun on it: exit 0.

Re-read whole and stamped: the page walk's stage 7 and the signature walk's 5, unchanged; the form walk's 3 (the
signed view's other refusals, ADR 8183), 6 (a reset's sibling, ADR 8181) and its whole walk, unchanged.

**Left.** Q044's low findings S04 to S07. A `GoToE` root's own level stays the question ADR 8182 leaves.
