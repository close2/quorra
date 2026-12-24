# Review 3298 — Typing, closing and assistive technology, read as changes

2026-12-24. A read-only audit of round 3289 (`bf060dbd8`; ADRs 10050 to 10056): the questions a window asks before it closes, typing
in a field, undo, the keys of a focused field, what assistive technology is told, and the text half of the print check. It was worked
in the worktree `pdf-viewer-audit3298` at `bf060dbd8`. Nothing was built or run: the findings rest on the code read, and each names the
test a fix round writes first.

Findings: [findings.json](3298-typing-closing-and-assistive-technology-read-as-changes-audit/findings.json). **0 high, 5 medium, 5 low.**

| id | severity | what | group |
|---|---|---|---|
| 3298-C01 | medium | A reset that asks first is no step of its own: undo takes the last field filled with it, or cannot undo it | G1 |
| 3298-C02 | medium | In a full field whose file states CR, the first key typed is taken and a line break is lost | G2 |
| 3298-C03 | medium | Space turns a check box and never runs its action | G3 |
| 3298-C04 | medium | Down stays for ever on a radio button whose twin is on with it | G3 |
| 3298-C05 | medium | In quorra, typing after Tab goes to the field lying on top of the focused one | G4 |
| 3298-C06 | low | The second paste cut by the same count is cut in silence | G2 |
| 3298-C07 | low | An undo can stop with a field typed and not committed | G1 |
| 3298-C08 | low | Space turns a check box that an action has hidden | G3 |
| 3298-C09 | low | After an arrow the focus stays on the radio button that was left | G3 |
| 3298-C10 | low | A sliver of picture over a field excuses the loss of its whole text | G5 |

## The two that matter most

**3298-C01.** ADR 10051 makes what a person sets off a step to undo, and asks which command it was. It leaves out the answer to a
script's question. A form's button that asks before it clears is a common one: nothing moves at the press, everything moves at
the answer, and the answer counts as nobody's act. Undo then takes back the clearing and the last field filled as one step. With
nothing filled, what the script did cannot be undone. A redo restores both, so nothing is lost for good.

**3298-C02.** ADR 10052 finds what was entered by comparing the text sent with the text held. The Qt editor spells every line break
as LF, and the field's value keeps what its file states. Where that is CR, the first key in a full field makes everything up to the last
break look newly entered, and the end of that is cut. The old text is damaged, which is what the ADR set out to end.

## The join made by hand

3289 was joined to the train by hand in `appearance.rs` (`accepted_run`, and the widget's characteristics it is given). It was compared
with both parents, `ef3a9c513` and `d9c4ea820`. The joined text does what each side did. The other differences are the train's own.

## Whether the tests are red with their fix taken out

Read, not run. The tests of undo, of the full field, of radio buttons and check boxes, of the focus, and
`a_form_drawn_as_the_oracles_raster_has_lost_no_text` would be red. The new tests of closing cannot compile on the old code. Four gaps:

- `an_annotation_no_element_names_is_a_node_past_the_elements` (C interface) opens a page without elements, so the numbering past a
  count that is not nought is untested.
- No test holds that the text of a hidden layer is left out of a link's name.
- The arrow half of `a_locked_check_box_says_so` passes without the change.
- No test of undo has a script that waits for an answer, and none of a full field has a line break in the file's own spelling.

## What was attacked and held

- **Unsaved work.** A document put in place of another by a link is refused over unsaved work in the core. The question before closing
  waits behind another that is up and is not dropped. A dialogue dismissed answers no, and the next close asks again.
- **The hosts' windows.** GTK's close request inside a turn of its own, Qt's close event while it is busy and the Windows host's
  closing are sound. An older C host is asked through the kind of question it has.
- **Undo and saved work.** The mark compares the work and not the place in the log. The opening's values come back, and a new edit after an
  undo drops the redo with what lay beside it.
- **A full field.** `/MaxLen` counts characters and not bytes, a deletion in a field that is too full is taken, and the search for the
  part that fits ends on one that does.
- **The C interface.** Null pointers, numbers out of range, ownership and the C# declarations agree with `quorra.h`.
- **Assistive technology.** Popups and annotations without a field are not offered, each annotation comes once and in tab order, and
  pages after the current one share its origin.

## Doubts not filed

- A click on a link whose target page's `/O` script writes a field makes a step to undo, though the person only turned the page.
- A window's question names one document; a tab changed while the question stands is closed with the rest.
- A replay reads the indices chosen in a list against the options as they are now, as before this commit.
- A cut can fall between a letter and its combining mark. Table 232 counts characters and says nothing of it.
- How GTK's editor and the Windows control spell a line break was not settled; C02 was traced for Qt.

## What was read, and what was not

Read whole: `view/beside_the_log.rs`, `view/fields.rs`, `open/edits.rs`, `native_window/closing.rs`, the seven ADRs and the record. The
whole diffs of the source of `pdf-model`, `viewer-core`, `viewer-host`, `viewer-ffi` with its header and C# hosts, `viewer-gtk`,
`viewer-qt` and `viewer-accessibility`, and of the tests of the mark, the length, the variable text, the tree, the untagged widgets and
closing.

In part: `appearance.rs` 2199–2232 and 5550–5750, `scripts.rs` 590–775, the diff of `viewer-ui` (all but its last sixth), `aiming.rs`,
`geometry.rs`, `printing.rs`, `navigation.rs` and `editing.rs` around the changes, `steps.rs` and `check.rs` around the text half.

Not read: the rest of those files, `typing_and_its_field.rs` but for its start and its last test, `field_keys.rs` 1–160, the
confined windows beyond GTK's, `Controls.cs`, the C programs that drive the interface, the conformance ledger's changed rows, the
teaching stages and `doc/state-of-play.md`. The imported templates are round 3297's and were left.

## Fix groups

No two share a source file.

1. **G1, the steps of an undo** (C01, C07): `viewer.rs`, `viewer/printing.rs` and `open.rs` of `viewer-core`, `tests/unsaved_mark.rs`. Round
   3287 works in the same crate.
2. **G2, what a full field takes** (C02, C06): `view/fields.rs`, `view/scripts.rs`, `tests/max_len_model.rs`. Round 3297 works in the same
   crate.
3. **G3, the keys of a focused field** (C03, C04, C08, C09): `form.rs` and `keys.rs` of `viewer-host`, `tests/field_keys.rs`. C08 meets
   round 3297's change to the list of fields, and is looked at again after it.
4. **G4, the field a tab reaches in quorra** (C05): `typing/aiming.rs`, `headless/typing_and_its_field.rs`.
5. **G5, the text half of the print check** (C10): `steps.rs` of `print-windows`.
