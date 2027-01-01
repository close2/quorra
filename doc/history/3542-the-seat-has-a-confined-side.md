# 3542 — The seat has a confined side

2026-12-31, `pdf-viewer-lane3`, branch `round-3542` from round 3537's 2591b1dbd with round 3540's f5149f40c.

- **`Seat::Confined`** ([ADR 11568](../adr/11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md)): a thread that holds the worker, an inbox with one state and no queue, `hear` when the window is woken, and the pages lent or asked for as in the other side. No window holds it and no program has an option for it. A missing worker is named, and the document is not read in the window's process instead.
- **The last answer is drawn and the current one decided on** ([ADR 11569](../adr/11569-a-window-draws-the-last-answer-and-decides-on-the-current-one.md)). `behind_a_pipe` stops the worker with a signal and asks every question there is and every other method of the seat; each returns.
- **Round trips**, with all a window asks after the act: a move of the pointer, a typed key, a scroll, a turn onto a page read before, a selection and a step of a search are one each. A window that draws its own caret asks once more after a key, and does not wait for it.
- **The two sides are the same** ([ADR 11570](../adr/11570-both-sides-of-the-seat-are-held-to-each-other.md)) over eighteen documents and one list of commands: events, answers and every pixel. What may differ is stated there with its reason.
- **A fault found by the test of kept presses** ([ADR 11571](../adr/11571-a-kept-press-waits-until-the-one-before-it-is-answered.md)): of several keys pressed before an answer, the ones after the first were passed over as though what they were for had gone. They wait for their turn's answer now, in the shared windows and in `quorra`. No window could meet it yet.
- GTK's confined window keeps its own courier until it moves onto the seat; the ADR says why.

Left: a worker for each document, its death and what follows, printing; what the confined side does not answer yet, listed in ADR 11568, with the machine's fonts among it; and the windows' move.

Teaching walks. Read again whole: the page walk's stage 7, the form field walk's stages 2, 3 and 6, the text walk's stages 3 and 5, the signature walk's stage 5, and the whole-walk section of the first three. The page walk's stage 7 and the form field walk's stage 2 say what this round added.

**`launch_path`**, the tree of round 3537 against this one, whose merge of round 3540 it includes. 49 figures in their bands, no band changed. Of the 41 counted: KiB read and calls to read the same; instructions within 0.003 %; the live heap of an open the same, and with page one between 0.04 % less and 0.33 % more. The clocks were not run.

**Gates.** `cargo nextest run` of `viewer-seat`, `viewer-confined`, `viewer-core`, `viewer-host`, `viewer-ui`, `viewer-gtk`, `viewer-qt`, `viewer-ffi`, `viewer-accessibility` and `viewer-device` under a virtual display: 4392 passed, 12 skipped; `cargo clippy --workspace --all-targets -D warnings`, the formatting, the documentation of the five crates touched, private items with it, and the Windows lint without a finding; `launch_path` as above; the conformance suite 613 of 613 with this record in the tree. Not run: a walk, `raster_golden`, `turn_path`, `confined_path`, and the new tests on Windows and macOS, where they do not compile in.
