# 3416 — The confined worker answers while it reads a page, and a note's editor outlives its worker

2026-12-27, a build round over `e0d2feed1`. Item 0 was merged by itself (`0d411d1e0`); this is what came after it. ADR 10620 is new and
ADR 10619 is extended.

- **Item 0, review 3419 whole.** A save's number is the window's own (ADR 10618), what was typed stands in its control until a new worker has it
  (ADR 10619), and a save crosses in the bytes it did before.
- **Item 1, a page is read beside the answers (ADR 10620).** A second turn, a scroll, a pointer's move, a typed value, a save and a search's step
  are answered while the page they came to is still being read, and a page that never ends is left by the next key. GTK's confined window works so.
  The worker still speaks only when asked. The wire is `PDFVCF43`.
- **Review 3429's C01.** A note's editor whose window a click had opened, and the control being typed into, stand while a new worker takes a dead
  one's place. The window places nothing from an answer that is behind, and asks for the note's window again at the end.
- **`quorra.h`** says of `quorra_print_hold` what review 3423's C08 asked for, and that a worker's end after the queue took the job is an
  incomplete job (3433-C09, ADR 10613).
- **Small mends beside it.** Lints in two test files and two rustdoc links in `display_list.rs`, all of code already on `main`.
- **Found, not mended.** Two documents in one worker: a document come back to by `Command::Focus` is asked no drawing of, and the worker has
  forgotten the marks it held of it, so a frame has no page until something draws it again. No window in the tree opens two in one worker.
- **Left.** Item 2 (3360-N01 and 3386-C02's other half), item 3 (3377-N02, N03), item 4 (3224-S07), and review 3429's C02, C03 and C04.
- **What a taken-over worker can do now.** It can say for ever that a page is being read. The window then asks at most every 12 ms, sends what the
  person does in between, says the wait in its title, and Escape ends the worker. Each such answer can carry sentences to the terminal, which
  before needed a command from the person.

**Gates.** Formatting, the interop check and the fuzz workspace's check are green; so are rustdoc, the clippy of the seven crates changed and the
Windows lint, the last two with five lints allowed that are red on the base (`pdf-transform/src/redact.rs`). Of 10744 tests in the reader's
crates 10742 passed. One failure was a GTK test helper that took a worker still reading a page for a settled one; it is mended. The other is the
base's: `a_c_program_drives_the_abi` expects the send question's old first line. In the second run, over the changed code, 817 of 818 passed and
that one failed. Conformance: 604 of 607 passed, and the three failures (`repair_census`, the teaching stamps, `xfa_form_boundary`) are in files
this round did not change, but for the stamps, where some of the stale stages name its files too. The corpus, golden, drawn-while-read, strip and
selection walks are green. `turn_path` has 2 rows outside its bands and `launch_path` 2, all of them the base's. `confined_path` has 27: 25 were
outside after item 0, and two are this round's by a hair, `frame_host` of `PDF20_AN001-BPC.pdf` (776.3 against 775.6) and `back_host` of the
standard (20.405 against 20.4), since an exchange costs this side some 500 to 900 instructions more. No band was moved. `confined_wire` ran for a
minute without a finding and without seeds: its seeder refuses, because it lacks twelve questions the protocol has had since before this round.
