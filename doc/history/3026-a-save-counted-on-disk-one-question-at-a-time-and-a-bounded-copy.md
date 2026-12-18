# 3026 — A save counted on disk, one question at a time, and a bounded copy

Audit round, lane 6: Q048 (review 2470 V01-V05, 2471 M01, 2472 T04), all seven holding on main 7942e4ded.

- **V01-V03** (ADR 8415, one construction). The core leaves the unsaved mark on when it hands the bytes over
  (`Open::handed_at`) and takes it off at `Command::Written`, the host's word that they are on disk. Every host that
  writes a save sends it on success: `NativeWindow::written`, quorra, quorra-confined and the GTK confined window
  (over the wire as `kind::WRITTEN`), and a C caller through `quorra_written`. `NativeWindow` writes beside the event's
  own document. `write_new` syncs the file and then its directory, and takes the file back on either error.
  `saved_update` checks against the `FileBytes` the broker handed the worker, which both brokers now keep. Tests:
  `viewer-core` `fresh_copy::the_unsaved_mark_comes_off_when_the_host_says_the_bytes_are_written`, `viewer-gtk`
  `host::typing_tests::a_save_the_window_could_not_write_leaves_the_unsaved_mark_on`, and `viewer-host`
  `saving::tests::a_save_the_disk_refuses_at_the_sync_is_not_written` and
  `a_worker_s_update_is_checked_against_the_file_it_was_handed_not_the_path`; `headless`'s save sends `Written`.
- **V04** (ADR 8416, after 0814's replacement rule). `editing::ask` refuses a second question out loud while one waits,
  naming both. A refused save fires its `postSave`, and a refused `postPrint` print fires `not_printed`. Test
  `attachment_offers::a_second_question_while_one_waits_is_refused_and_the_yes_answers_the_first`.
- **V05** (ADR 8417). `Command::SaveFreshCopy { document }`. `WindowState::fresh_copy_for` and the ffi `Session`
  keep the offered document, so the GTK, Qt and C ABI windows answer it unchanged; 2473-W02/W03 stay with Q049. Test
  `fresh_copy::the_copy_is_of_the_document_the_offer_named`.
- **M01** (ADR 8413). `Expansion` holds the path and a memo. It refuses a cycle, a nest past 256 and more than 65 536
  values as `FreshCopyError::EncryptionDictionary`, and never cuts to null. Four `encryption_fixtures` tests: a
  cycle, a diamond, a stack of 40 diamonds, and a direct nest 70 deep.
- **T04** (ADR 8414). `route::read_files` is the one list that `guard` and `fences` take. Tests:
  `route::tests::a_file_a_flag_reads_is_an_input_the_output_may_not_replace` (one case per flag class) and
  `verbs::an_output_named_as_an_attached_file_is_refused`.
- The few lines in `viewer-confined/src/protocol/command.rs` (the `WRITTEN` kind, `SaveFreshCopy`'s document) and in
  the GTK confined window were allowed by the orchestrator; rounds 3024 and 3028 rebase on whichever merges first.
- Ledger: §7.3.10, §7.5.6 and §7.6.2 stay `implemented`, and their notes still hold.

**Gates.** `final.sh` over the twelve touched crates: fmt, clippy, bins, windows, doc, the `gates` sandbox with
pdf-model's corpus, raster_golden and drawn_while_read, pdf-archive-convert and fuzz: each 0. nextest 100: 3201
passed, 3 failed, all viewer-ffi and all `quorra_written`'s (audit-diff: failed 3, expected 0). Two counts were raised
after the run and pass; the third test wants the entry point in `Native.Commands.cs`, which this round may not touch,
and is left to the merge. conformance 100: this paragraph, pending, and two `File::` paths in `saving.rs`'s doc
comments, since written as `std::fs::File`; rerun after, with form stage 6 restamped: 0 (559 passed). Stamps differ
(4e6d3957d0ace580, 813b914a19d00142): the counts changed mid-run.

**Left.** Q049's 2473-W02/W03 (the GTK and quorra windows' own dialogues can now read `fresh_copy_for`); review
2470's V06-V15.
