# 3494 — A save into the file, and what was not saved

2026-12-29, `pdf-viewer-lane4`, `round-3494` on `54f94f9e4`. ADR 10842's points 1 and 4 and ADR 10983.

- **Ctrl+S writes into the open file or beside it, asked once** (ADRs 11288, 11289), in all five windows of this program; *Save Goes* changes the answer. Into the file is a new file with the producer's bytes
  and one update, synced and renamed over; the document stays open with its place and its undo list, and a second save writes one update again. A file with a second name, one that may not be written, or one
  somebody else changed is left alone, and the save goes beside it and says why.
- ***Save a Copy…*, Ctrl+Shift+S.** After a save that replaced something one line says that the earlier text is still in the file (ADR 11290), and offers no clean copy, because there is none yet.
- **What was changed and not saved is written down** three seconds after the change (ADRs 11291 to 11293), and offered at the next opening once page one is up: *Put Them Back*, *Look First*, *Throw Away*. It goes
  back only into the bytes it was made in. What a field hides is never written, and a document with a password has no list unless the person says so.
- **In the two windows of a locked worker** the offer is a card and a no asks a second question. Putting back starts a new worker, as after a dead one, so the protocol carries nothing new.
- **A kill found what no test had.** Looking with real windows and `kill -9` showed two lines that stood in front of each other after a save, and a line in GTK that was not drawn again once its answer
  had changed it.
- **The first form of this cost the launch what page one does not need.** The two words about saving stood in the file read before page one, and `launch_path` had its read at 42.4 thousand instructions against
  a band of 36.8 to 39.7. They lie in a second file now, read once page one is up.

- **Left.** The Windows window: it has no line to ask in and no file of its own to swap, so it saves beside and keeps no list. The clean copy. A list whose document was moved or deleted lies where it is.

**Gates.** On `54f94f9e4` with this round's changes: clippy with every target and warnings as errors over six viewer crates, rustdoc, the Windows lint and formatting, exit 0. Tests of `viewer-host`, `-ui`, `-gtk`,
`-qt`, `-ffi` and `-confined` under Xvfb at the end: 2497 run, 2496 passed; the one, GTK's `shift_a_converts_in_the_worker_and_shift_escape_ends_it`, waited past its minute with a release build beside it and passed
three times of three by itself. In the run before that `the_early_drawing_of_a_forms_first_page_is_used` failed once in GTK and then passed six of six. `launch_path`, its counted rows: 49 figures, 47 inside, and the two of
Q2949 below their bands, `PDF20_AN001-BPC.pdf` at 9457.585 and `xfa_filled_imm1344e.pdf` at 3072.454. The documents' tests, `repair_census` among them: 612 run,
612 passed. Looked at in Qt and GTK, light and dark, in the own-drawn window and in the two confined ones, with a window killed and opened again. Not run: every other
walk, the clocks, the tests on the graphics device, and a real screen reader.
