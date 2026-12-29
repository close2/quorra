# 3488 — Undo says what it takes back

2026-12-29, `pdf-viewer-lane3`, `round-3488` on `359a14475`. The first half of ADR 10840; the panel with the list, its picture under the pointer and the list written out as text are the next round's.

- **A sentence for every edit** (ADR 11256): *"30 May" to "3 June" on page 1*. `viewer-core` tells what was done as a value, `viewer-host` words it; a kind without its words does not compile.
- **The menus say it**, and the tips of the buttons and the list of *Find a Command*, in Qt, GTK and the own-drawn window. With nothing to take back both commands are dimmed and say why. Ctrl+Z,
  Ctrl+Shift+Z and Ctrl+Y were in the shared table already.
- **The list is there without a window** (ADRs 11257, 11258): `Viewer::past` with `viewer_host::past::lines`, *back to here* (`Command::BackTo`), one line taken out by itself (`Command::TakeOut`) or why
  it is held (`Event::HeldInPlace`), and the saves as lines of their own kind.
- **Two rules are tests.** Each of the fifteen kinds of edit is undone by one undo; and every command is named by what it can reach, with no arm for the rest.
- **Mended on the way.** The first version wrote a field's whole name out to shorten it. For a field two hundred megabytes of names deep the Qt test of that shape found it.

- **Left.** How a script makes a field look, or that it hides it, survives an undo of the act (the table in ADR 11256). The confined windows and the C interface show the plain names, since
  neither the confined protocol nor `viewer-ffi` carries the sentences; the C interface dims the two, the confined windows do not. In Qt, Alt+Q pressed in a field types a *q* there and opens nothing; that was so before.

**Gates.** On `359a14475` with this round's changes, nine crates (`pdf-model`, `viewer-core`, `-host`, `-confined`, `-accessibility`, `-gtk`, `-qt`, `-ui`, `-ffi`): clippy with every target and warnings
as errors, rustdoc, the Windows lint and formatting, exit 0. Their tests under Xvfb, of `pdf-model` those of the view: 3715 run, 3715 passed. The documents' tests: 612 run, 611 passed; the last wanted this
paragraph, and `records` passed after it. Looked at in the three windows. Not run: every walk, so `launch_path` is not measured: with nothing done the log is empty, and the labels ask nothing else; `pdf-model`'s
corpus and golden pages, since only three readers of a counter were added there; and the tests that draw on the graphics device, of which
`page_one_s_marks_are_drawn_on_the_graphics_device` was tried twice and ran out of its 120 seconds, the second time waiting in the queue for the device.
