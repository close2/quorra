# 3316 — A save carries what it appends, and a redaction asks every appearance

2026-12-25, `pdf-viewer-lane6`, `round-3316` at `b91ce5ae5`, goes on from round 3314, whose tree it read as a reviewer.

- **3303-P11** (ADR 10158). A save of a document on disk is `Event::Appended`: the section, and the length and digest of the file it follows. The host copies
  that file from the handle it holds. One field of a 64 MiB document: 201 647 611 bytes held at once before (round 3314's measurement), 411 116 after,
  held by `save_cost.rs` at 4 MiB. Through the confined pipe: 3 673 bytes for a document of 173 159, where the file went whole.
  Red with the section not asked for: `save_cost`, both tests of `save_of_a_file_on_disk`, the confined save. Red with the file system's word not asked:
  the refusal of a changed file, in `viewer-host` and in `quorra-confined`.
- **3304-C05** (ADR 10159). Each state, `/R`, `/D`, and what a membership shows with a layer off are judged. Red with the further appearances left out,
  and red at its last row with the layers' configuration kept.
- **3295-C05**. The test's comment and the fixture's README say which row judges what. The key that would make the forged rows go red without ADR 9955 was
  not made, and the finding's other half, that change taken out, was not run here: it lies in `pdf-signature`.
- **The red CI job of 2026-12-25** (run 51692341252). Its log says "the connection to the confined viewer failed: Broken pipe" where the other deaths say "stopped
  without answering", which is ADR 10114's cause. With that round's change taken out the test passed 40 times of 40 here, so the moment is
  rare; with the closed socket and a status one question late held still by hand, it failed after its
  two minutes with the job's two sentences, and passed in a second with the change put back. The test is left as it is. That base is not on `main` yet, so the job can go red there.
- **Left.** §12.8.4.3's store and the updates of `pdf-vfs` and `pdf-transform` still build the file in memory. 3304-C06 is not this round's.

**Gates.** One chain over the finished code, the same tree at its start and its end. Exit 0: fmt, clippy, bins, the Windows check, nextest
(14010 passed), the script engine suite, doc, .NET, fuzz check, raster_golden, drawn_while_read, corpus, save_round_trip, writer_corpus, turn_path.
launch_path ended 101 on one row, `opt_demo.pdf`'s `open_kinstructions`, 313.020 where the band ends at 313.000; round 3305 read 313.04 with its
own work and put the base within 40 instructions of that, so the row was at its ceiling before this round. No band moved.
Conformance ended 100 with three reds of 602, none in what this round wrote: `repair_census` on `appearance.rs`, `evidence` on review 3303 and its record, and the
teaching stamps, where every stale stage is stale through files of other rounds too and none was stamped. An earlier start of the chain was
stopped at two misses in `viewer-ffi`, mended (the new kind had no name by its number), and because the shared build directory held test programs that read another
worktree's sources; every source was dated anew, and no program of the last run names that worktree. `records` was run alone after this paragraph, exit 0.
