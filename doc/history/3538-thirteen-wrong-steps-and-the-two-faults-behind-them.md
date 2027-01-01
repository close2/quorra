# 3538 — Thirteen wrong steps of the drive, and the two faults behind them

2026-12-31, `pdf-viewer-lane4`, `round-3538`, from 284433c6a. The question: of the 29 wrong lines the seventh train's drive ended with, 13 steps in three windows, which are the program's?

- **Twelve steps asked for a program that has changed.** `34`, `40`, `58`, `61`, `83`, `97` and `98` waited for a sentence of before [ADR 11304](../adr/11304-a-window-speaks-in-the-readers-words-and-the-terminal-in-the-standards.md);
  each now waits for today's. `64` and `67` typed into the document's popup, for which a box now stands ([ADR 11354](../adr/11354-a-note-is-read-written-and-answered-in-one-box-beside-it.md)): they press the note, then *Change*, move the
  caret with the keys, keep with Ctrl and Enter, and read one edit and the saved words. `73` pressed at a place that the row of tools had moved
  ([ADR 11297](../adr/11297-the-own-drawn-window-has-the-row-and-the-bars.md)), and now asks where the field is and wants *Beta*, the second row. `105` took the window for the page area; it reads the size the window tells the core.
- **`82-turn-off-the-loop` was the program's.** While a document was still opening, `quorra` put up the row's bare ground as a frame of its own, in front of page one. The launch's timeline closed on it, and it started the later
  files of the command line and the accessibility tree, which are to wait for page one. The ground now comes with page one, as ADR 11297 has it, and
  `the_row_of_tools_puts_no_frame_in_front_of_page_one` fails without that.
- **One more, found by the proof**: `97` failed once in `quorra` because one press of `p` was two. winit makes a press up for each key that is down as its window gets the keyboard, and the window took it for one
  ([ADR 11573](../adr/11573-a-key-held-as-the-window-gets-the-keyboard-is-not-a-key-pressed.md)); trap 120 had known the sign of it and not the cause. Mended in both winit windows.

Not done: a key pressed while a document is still opening is dropped, in `quorra` as before.

**Gates.** `cargo fmt`, clippy over `viewer-ui` with `-D warnings`, the workers' build, the Windows lint and rustdoc: exit 0. `cargo nextest` over `viewer-ui`: 466 run, 466 passed. The mended steps alone, on software Vulkan:
`quorra-gtk` and `quorra-qt` as the seventh train built them, `quorra` from this branch; none wrong. A `p` held while `quorra` got the keyboard was taken once before and not after. Conformance without its records: 610 run, 609 passed, the
other the two teaching stages that rest on the changed files; both were read whole, one given a sentence, both stamped. Conformance whole after that, with its records: 613 run, 613 passed. No walk and no clock was run.
