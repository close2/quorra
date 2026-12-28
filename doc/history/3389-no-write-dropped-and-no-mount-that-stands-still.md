# 3389 — No write dropped, no old copy kept, no mount that stands still

2026-12-27, `pdf-viewer-lane3`, `round-3389` at `723240737`. ADRs 10482 to 10487. Mends `3208-B11`, `3208-B12`, `3208-B13`, `3208-B15`, `2387-Y34`
and the rest of ADR 10415.

- **B11.** A second write through the Windows mount replaces what the first filed, or is refused in a sentence. The Linux mount cut the wrong
  program's write when two had one name open.
- **B12.** A name Windows keeps is said once and asked for until it goes.
- **B15.** Another program's lock holds up the write that needs it, for ten seconds. The Linux mount answered one question at a time, which made
  every wait everybody's.
- **B13.** On Windows the access list, the integrity label and the streams are carried, or the write is refused by name. **Compiled for Windows, not run.**
- **Y34.** A question has two minutes of processor time and five of the clock. The worker is ended, and what waited is asked of the next one.
- **ADR 10415's rest.** What a page's elements state is published to eight megabytes, and the page says so.
- **The attacker's pass** found one thing, mended: the look that discards a written file could release the write while another close of the
  file was being answered. A document replaced while a write waits for its lock is left as it is, and that has a test. A full disk was read, not run.
- **Question.** None. Q2884 is unused.
- **Mended of the join, in files not this round's.** Four lint expectations nothing fulfils (`pdfua/filing.rs`, `redact/traces.rs`,
  `claim_beside_an_import.rs`, `viewer-ui`'s `confined_path.rs` on Windows) and the test helpers of `report_beside_the_document.rs` that only Linux uses.

**Gates.** Once, on the final tree but for the mends named below, whose own checks ran again. fmt, clippy, doc, the Windows lint, `fuzz` and the
script engine's 326 tests pass; the lint and the doc failed first, on the join's two test files and on two links of this round's. nextest over the
reverse dependencies: 12240 run, 12238 passed. One failure was this round's, a constant the C# layer lacked, added and green. One is
`viewer-gtk`'s `the_reading_through_the_worker_is_the_in_process_reading`, which failed once beside the other suites and passed three times of three
alone; its cause was not looked for. Conformance without `records`: 603 of 607. Three of the four are the join's and are mended on the
branch above it: two repair-class tests, and a test name in §8.6.5.5's row. The fourth is the teaching stamps: this round restamped three stages, and
Stages 3 and 5 of the text's walk and Stage 7 of the page's stay stale, with the stages the join left. `records` passes for
this file and is red on five older ones (3351, 3352, 3355, 3358, 3381), which state no gates. Walks, all green: `corpus`, `raster_golden`,
`drawn_while_read`, `accessibility_census`, `read_corpus` and `write_corpus` of `pdf-vfs`, and both `pdf_ua_claim`. Counted rows, no clock:
`turn_path` is red on `find_page` alone (15.73, `doc/questions/Q2821`). `launch_path` is red on the first frame of two documents, 10265.724
over 9962 and 32229.937 over 32049. Profiled against a build without commit `915256fb2`, the first document's rise is that commit's walk of each
embedded glyph (`pdf_font::embed::reach`), 324 thousand instructions of 330. The second's walk costs 230 thousand more, and its row is 181 thousand
over; the other build had no image worker beside it, so the rest of that document was not compared. No band was moved.
