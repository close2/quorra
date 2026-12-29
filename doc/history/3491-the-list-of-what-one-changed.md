# 3491 — The list of what one changed

2026-12-29, `pdf-viewer-lane3`, `round-3491` on `c2f5ae99b`, the merge of `round-3488`. The second half of ADR 10840: the list one looks at.

- ***What I Changed*** (ADRs 11280, 11281) stands in the panel under *About* and in the *Edit* menu, in Qt, GTK and the own-drawn window: newest on top, a click goes to the place and changes nothing, and
  inside each line are *Back to Here* and *Take This One Out*, or the reason why not. What was taken back is pale, struck through and said in words. *Copy the List* writes it out as text.
- **The confined window says what Undo would take back** (ADR 11283), in *Find a Command*, and dims it where there is nothing.
- **A script's look goes back with the act that ran it** (ADR 11284). A form showed the fields for a spouse, the choice was undone, and the fields stayed. A replay now begins with no look at all.
- **Alt and a letter in a form field** are the window's (ADR 11282): in Qt, Alt+Q typed a *q* there.
- **A question that would have cost another program an entry.** What Undo would do was first a `Query`, and each of those owes the C interface a function; as a frame between the two confined processes it owes nothing.

- **Left.** The small picture of the place under the pointer: the pages' own miniatures show the page before the change and not the place, and ADR 11280 says what one of our own needs. The list in the Windows
  window and in the confined ones. The own-drawn window's panel has one light form only.

**Gates.** On `c2f5ae99b` with this round's changes: clippy with every target and warnings as errors, rustdoc and the Windows lint over nine crates, and formatting, exit 0. Tests of `viewer-core` and of
`pdf-model`'s library, view and scripts: 2742 run, 2742 passed. Those of the windows, the C interface, the confined pair, the screen reader's tree and `pdf-script`, under Xvfb: 2522 run, 2521 passed; the one
wanted the new answer awaited, was mended, and `viewer-ui`, `-qt` and `-host` ran again at the end: 1545 run, 1545 passed. `page_one_s_marks_are_drawn_on_the_graphics_device` passed four times of four on the
device. `launch_path`, its counted rows: 49 figures, 47 inside, and the two of Q2949 below their bands, `PDF20_AN001-BPC.pdf` at 9457.570 and `xfa_filled_imm1344e.pdf` at 3072.372. The documents' tests:
612 run, 611 passed; the last wanted the teaching stages read, and passed once they were. Looked at in Qt and GTK, light and dark, and in the two own-drawn windows, light. Not run: every other walk, the clocks, and a real screen reader.

## The join

Rounds 3489, 3490, 3492 and 3493 were merged onto this one, one commit each, on `join-3`.

- **What git merged without a word and was wrong.** Round 3489 asks the view state which pages a change reaches; the turned view is not in that state, so a turned page kept the reading it had. How the pages lie is compared now.
  The test that holds every kept reading against a fresh one also turns the view, hides a note, takes lines out and goes back to them.
- **The panel** says *No title, author or other details.* where a clause's number stood, and says it no longer above metadata that does state them.
- **`launch_path`.** `xfa_filled_imm1344e.pdf` went from 3031 to 3072 with `359a14475`: whether the line above the page gets its row is asked before page one (ADR 11214), and that reads the form's dictionary. Neither 3489 nor
  this round moved it: a program with 3489 alone and one with this round alone count the same.

**Gates.** On the joined tree: clippy with every target and warnings as errors over ten crates, the Windows lint and formatting, exit 0. Tests of the eight viewer crates under Xvfb: 3724 run, 3724 passed; `pdf-model`'s view, forms
and scripts with the first merge, `pdf-transform`'s `split` with the last, all passed. `launch_path`, its counted rows: 49 figures, 47 inside, and Q2949's two below their bands, 9458.255 and 3073.430. The documents' tests: 612 run,
610 passed; the two wanted a sign spelled otherwise in a test and twenty teaching stages read, and passed after it. Looked at in Qt, GTK and the own-drawn window. Not run: every other walk, the clocks, the Windows window.
