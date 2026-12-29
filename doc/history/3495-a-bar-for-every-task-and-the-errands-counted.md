# 3495 — A bar for every task, and the errands counted

2026-12-29, `pdf-viewer-lane5`, `round-3495` on `54f94f9e4`. The task in the plain row (ADR 10752), and the check of ADR 11126's second sentence.

- **The choice of a task has the ribbon's six tabs** (ADR 11296), and each but *Read* has its bar, in Qt, GTK and the own-drawn window. *Pages* is not offered: it has no command yet.
- **The page stands still when a bar comes or goes** (ADR 11296). The bar lies over its top, above the message line, and gets a row of its own when the page moves anyway.
- **The own-drawn window has the row** (ADR 11297): page and size as fields, tips, lists, the lit tool, a double click that keeps it, F6 all round, and what a screen reader is told. Its room is there from
  the first frame, its tools from the second, and nothing is laid out twice. This window now obeys `/HideToolbar`.
- **The drive walks the everyday errands and counts the steps** (ADR 11298). It found seven ways by mouse that are too long, which stay red: taking back in all three windows, a note at a place and finding a
  command in the two toolkits.
- **Found on the way.** In the own-drawn window a file chosen with *Attach a File to a Page…* was never put down by the press; it is, and a test says so. The find bar's field had no name for a screen reader in
  Qt and GTK. Four steps of the drive took the row's zoom list for the form's combo box in Qt, `74-combo-arrows` among them: a control in a tool bar is now found by its name alone.

- **Left.** The confined windows have no row: their protocol lacks the marked words, the pages' names, the text box, moving things and the panel. The Windows window gets the six tasks through the calls it has,
  and its bar still moves the page: its interface has no call for the room over the page. *Go to Page…* has no key. In the toolkits Escape in the text box's dialogue drops what was typed.

**Gates.** On `54f94f9e4` with this round's changes: clippy with every target and warnings as errors and rustdoc over `viewer-host`, `-gtk`, `-qt`, `-ui` and `-ffi`, the Windows lint, and formatting, exit 0. Their
tests under Xvfb, those on the graphics device left out: 2205 run, 2203 passed; `viewer-ui` ran again after its last change, 407 run, 407 passed. The two are `viewer-gtk`'s and passed alone, three times of three:
`the_early_drawing_of_a_forms_first_page_is_used`, and `shift_a_converts_in_the_worker_and_shift_escape_ends_it`, which fails in every run beside others, since the conversion is over before the test asks for its
stop. A run of `viewer-gtk` alone had a third, `the_control_made_in_place_of_another_keeps_the_keyboard_and_commits_nothing`, which passed alone three times of three. `launch_path`, its counted rows: 49 figures, 47
inside, and the two of Q2949 below their bands, `PDF20_AN001-BPC.pdf` at 9457.605 and `xfa_filled_imm1344e.pdf` at 3072.372; they count no control of a window and ran before the own-drawn window's tools moved
to the second frame. The drive's steps `drive` and `errands` in the three windows, and `combo_arrows` in the two toolkits: nothing wrong but the seven ways that are too long. The documents' tests: 612 run, 610 passed; the two wanted this
paragraph and the teaching stages read, and passed once they were. Looked at under Xvfb: the own-drawn window wide and narrow, GTK light, and dark and narrow, Qt light. Not run: every other walk, the clocks,
Qt in dark, the drive's other steps, and a real screen reader.
